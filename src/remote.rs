//! The window's side of the background host (`host.rs`): an
//! `AgentBackend` whose agents run in the host, so they go on running when
//! the window closes. And `Agents`, which is either this or the agents the
//! window runs itself, so the rest of Lillignode sees one backend.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Exit, Size, StartError};
use crate::host::{b64_decode, b64_encode, Address, VERSION};
use crate::local::LocalAgents;

/// How long a start may take the host to answer.
const START_WITHIN: Duration = Duration::from_secs(15);

/// Agents that run in the background host.
pub struct RemoteAgents {
    stream: TcpStream,
    next_request: u64,
    replies: Receiver<Value>,
    /// Agents the host gave back already running, not started anew.
    back: HashSet<AgentId>,
    /// Agents the host says have ended, so a send to one fails as a send
    /// to a gone agent does.
    gone: Arc<Mutex<HashSet<AgentId>>>,
    /// Agents this window holds in the host, so that if the host ends each
    /// is said to have ended.
    live: Arc<Mutex<HashSet<AgentId>>>,
    /// How many agents the host held when this window attached.
    pub running_at_attach: usize,
    /// Said once when the host could not be started outside this window's
    /// job: closing the terminal may end it, and the agents with it.
    pub warning: Option<String>,
    /// The host has ended: every start from now on fails at once.
    host_gone: bool,
}

/// Why the window could not attach to the background host.
pub enum NotAttached {
    /// Another window is attached: this one must not run the agents itself.
    Busy(String),
    /// Nothing usable answered and no host could be started.
    Failed(String),
}

impl RemoteAgents {
    /// Attaches to the host for this state folder, starting one if none
    /// answers. `events` gets each agent's output and its end.
    pub fn attach<E: From<AgentEvent> + Send + 'static>(
        state: &Path,
        events: Sender<E>,
    ) -> Result<Self, NotAttached> {
        // A host file is used only while the process it names still runs
        // and is this program: otherwise its port may be anyone's now.
        if let Some(a) = Address::read(state).filter(|a| crate::host::is_running_host(a.pid)) {
            match Self::connect(&a, events.clone()) {
                Ok(me) => return Ok(me),
                Err(Refusal::Final(why)) => return Err(NotAttached::Busy(why)),
                Err(Refusal::NoAnswer(_)) => {}
            }
        }
        let (address, left_job) = crate::host::spawn(state).map_err(NotAttached::Failed)?;
        let mut me = Self::connect(&address, events).map_err(|r| match r {
            Refusal::Final(why) => NotAttached::Busy(why),
            Refusal::NoAnswer(why) => NotAttached::Failed(why),
        })?;
        if !left_job {
            me.warning = Some(
                "Agents keep running after you quit (the menu key, then q; Shift+Q quits and stops them). This \
                 terminal would not let the background program leave it, so closing the terminal itself, rather \
                 than quitting, could end them."
                    .into(),
            );
        }
        Ok(me)
    }

    fn connect<E: From<AgentEvent> + Send + 'static>(
        address: &Address,
        events: Sender<E>,
    ) -> Result<Self, Refusal> {
        let stream = TcpStream::connect_timeout(
            &(std::net::Ipv4Addr::LOCALHOST, address.port).into(),
            Duration::from_secs(2),
        )
        .map_err(|e| Refusal::NoAnswer(format!("nothing answered ({e})")))?;
        let _ = stream.set_nodelay(true);
        let mut writer = stream.try_clone().map_err(|e| Refusal::NoAnswer(e.to_string()))?;
        writeln!(writer, "{}", json!({ "hello": VERSION, "key": address.key }))
            .map_err(|e| Refusal::NoAnswer(e.to_string()))?;
        let mut lines = BufReader::new(stream.try_clone().map_err(|e| Refusal::NoAnswer(e.to_string()))?);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut first = String::new();
        let _ = lines.read_line(&mut first);
        let _ = stream.set_read_timeout(None);
        let welcome: Value = serde_json::from_str(first.trim()).unwrap_or_default();
        if let Some(busy) = welcome["busy"].as_str() {
            return Err(Refusal::Final(format!("the background host is in use: {busy}")));
        }
        if welcome["welcome"] != VERSION {
            // A wrong key is closed without a word: from here, the same as
            // something else answering on that port.
            return Err(Refusal::NoAnswer("the background host did not answer as expected".into()));
        }
        let running_at_attach = welcome["running"].as_u64().unwrap_or(0) as usize;
        let (reply_tx, replies) = mpsc::channel();
        let gone = Arc::new(Mutex::new(HashSet::new()));
        let gone_seen = gone.clone();
        let live = Arc::new(Mutex::new(HashSet::<AgentId>::new()));
        let live_seen = live.clone();
        std::thread::spawn(move || {
            let mut line = String::new();
            loop {
                line.clear();
                match lines.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
                let id = |name: &str| v[name].as_u64().and_then(|n| u32::try_from(n).ok()).map(AgentId);
                if let Some(id) = id("out") {
                    if let Some(bytes) = v["b"].as_str().and_then(b64_decode) {
                        if events.send(AgentEvent::Output(id, bytes).into()).is_err() {
                            break;
                        }
                    }
                } else if let Some(id) = id("exited") {
                    gone_seen.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
                    let code = v["code"].as_u64().and_then(|c| u32::try_from(c).ok()).unwrap_or(u32::MAX);
                    let _ = events.send(AgentEvent::Exited(id, Exit { code }).into());
                } else if reply_tx.send(v).is_err() {
                    break;
                }
            }
            // The host is gone: every agent it held for this window is said
            // to have ended, with a code that is never read as a clean end.
            let left: Vec<AgentId> = live_seen.lock().unwrap_or_else(|p| p.into_inner()).drain().collect();
            for id in left {
                if gone_seen.lock().unwrap_or_else(|p| p.into_inner()).insert(id) {
                    let _ = events.send(AgentEvent::Exited(id, Exit { code: u32::MAX }).into());
                }
            }
            let _ = reply_tx.send(json!({ "host_gone": true }));
        });
        Ok(RemoteAgents {
            stream: writer,
            next_request: 1,
            replies,
            back: HashSet::new(),
            gone,
            live,
            running_at_attach,
            warning: None,
            host_gone: false,
        })
    }

    fn say(&mut self, v: Value) -> std::io::Result<()> {
        writeln!(self.stream, "{v}")
    }
}

enum Refusal {
    /// Nothing usable answered: a host may be started.
    NoAnswer(String),
    /// Something answered and said no: no second host is started.
    Final(String),
}

impl AgentBackend for RemoteAgents {
    fn start(&mut self, spec: &AgentSpec, size: Size) -> Result<AgentId, StartError> {
        // The same checks the window would make, before the host is asked.
        if !spec.folder.is_dir() {
            return Err(StartError::FolderMissing(spec.folder.clone()));
        }
        if self.host_gone {
            return Err(StartError::Failed("the background host has ended".into()));
        }
        let request = self.next_request;
        self.next_request += 1;
        self.say(json!({
            "start": request, "command": spec.command, "args": spec.args,
            "folder": spec.folder, "rows": size.rows, "cols": size.cols,
        }))
        .map_err(|e| StartError::Failed(format!("the background host could not be reached ({e})")))?;
        loop {
            let v = self
                .replies
                .recv_timeout(START_WITHIN)
                .map_err(|_| StartError::Failed("the background host did not answer".into()))?;
            if v["host_gone"] == true {
                self.host_gone = true;
                return Err(StartError::Failed("the background host has ended".into()));
            }
            if v["started"].as_u64() == Some(request) {
                let id = AgentId(v["id"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0));
                if v["back"] == true {
                    self.back.insert(id);
                }
                self.live.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
                return Ok(id);
            }
            if v["refused"].as_u64() == Some(request) {
                let why = v["why"].as_str().unwrap_or_default().to_string();
                return Err(match v["kind"].as_str() {
                    Some("folder") => StartError::FolderMissing(PathBuf::from(why)),
                    Some("not-found") => StartError::CommandNotFound(why),
                    Some("refused") => StartError::Refused(why),
                    _ => StartError::Failed(why),
                });
            }
        }
    }

    fn would_refuse(&self, command: &str, args: &[String]) -> Option<String> {
        // The host runs the same `LocalAgents`, so the same refusals.
        let probe: LocalAgents<AgentEvent> = LocalAgents::new(mpsc::channel().0);
        probe.would_refuse(command, args)
    }

    fn send(&mut self, id: AgentId, bytes: &[u8]) -> std::io::Result<()> {
        if self.gone.lock().unwrap_or_else(|p| p.into_inner()).contains(&id) {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "agent is not running"));
        }
        self.say(json!({ "send": id.0, "b": b64_encode(bytes) }))
    }

    fn resize(&mut self, id: AgentId, size: Size) {
        let _ = self.say(json!({ "resize": id.0, "rows": size.rows, "cols": size.cols }));
    }

    fn close(&mut self, id: AgentId) {
        let _ = self.say(json!({ "close": id.0 }));
    }

    fn was_running(&self, id: AgentId) -> bool {
        self.back.contains(&id)
    }

    fn keeps_running(&self) -> bool {
        true
    }
}

/// Lillignode's agents: run by this window, or by the background host.
pub enum Agents<E> {
    Here(LocalAgents<E>),
    Host(RemoteAgents),
}

impl<E: From<AgentEvent> + Send + 'static> AgentBackend for Agents<E> {
    fn start(&mut self, spec: &AgentSpec, size: Size) -> Result<AgentId, StartError> {
        match self {
            Agents::Here(a) => a.start(spec, size),
            Agents::Host(a) => a.start(spec, size),
        }
    }
    fn would_refuse(&self, command: &str, args: &[String]) -> Option<String> {
        match self {
            Agents::Here(a) => a.would_refuse(command, args),
            Agents::Host(a) => a.would_refuse(command, args),
        }
    }
    fn pid(&self, id: AgentId) -> Option<u32> {
        match self {
            Agents::Here(a) => a.pid(id),
            // Kept by the background host: not a process this window started.
            Agents::Host(_) => None,
        }
    }
    fn send(&mut self, id: AgentId, bytes: &[u8]) -> std::io::Result<()> {
        match self {
            Agents::Here(a) => a.send(id, bytes),
            Agents::Host(a) => a.send(id, bytes),
        }
    }
    fn resize(&mut self, id: AgentId, size: Size) {
        match self {
            Agents::Here(a) => a.resize(id, size),
            Agents::Host(a) => a.resize(id, size),
        }
    }
    fn close(&mut self, id: AgentId) {
        match self {
            Agents::Here(a) => a.close(id),
            Agents::Host(a) => a.close(id),
        }
    }
    fn was_running(&self, id: AgentId) -> bool {
        match self {
            Agents::Here(a) => a.was_running(id),
            Agents::Host(a) => a.was_running(id),
        }
    }
    fn keeps_running(&self) -> bool {
        match self {
            Agents::Here(a) => a.keeps_running(),
            Agents::Host(a) => a.keeps_running(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's backend names the process of an agent it started
    /// itself: a seat's key is given to that agent's connector only.
    #[test]
    fn an_agent_started_here_has_its_process_named() {
        let mut agents: Agents<AgentEvent> = Agents::Here(LocalAgents::new(mpsc::channel().0));
        #[cfg(windows)]
        let spec = AgentSpec {
            command: "cmd".into(),
            args: vec!["/c".into(), "ping -n 5 127.0.0.1 >NUL".into()],
            folder: std::env::temp_dir(),
        };
        #[cfg(unix)]
        let spec =
            AgentSpec { command: "sleep".into(), args: vec!["5".into()], folder: std::env::temp_dir() };
        let id = agents.start(&spec, Size { rows: 24, cols: 80 }).unwrap();
        assert!(agents.pid(id).is_some_and(|p| p != std::process::id()));
        agents.close(id);
    }
}
