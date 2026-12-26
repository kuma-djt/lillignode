//! The window's side of the background host (`host.rs`): an
//! `AgentBackend` whose agents run in the host, so they go on running when
//! the window closes. And `Agents`, which is either this or the agents the
//! window runs itself, so the rest of Lillignode sees one backend.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Exit, Size, StartError};
use crate::door::{Conn, Runs};
use crate::host::{b64_decode, b64_encode, Address, VERSION};
use crate::local::{LocalAgents, Room};
use crate::seat_key::{HostTicket, Proven};

/// How long a start may take the host to answer.
const START_WITHIN: Duration = Duration::from_secs(15);

/// How long closed agents are waited for with none of them ending. The host
/// ends them one after another, and one can take seconds.
const END_WITHIN: Duration = Duration::from_secs(15);

/// Agents that run in the background host.
pub struct RemoteAgents {
    conn: Conn,
    next_request: u64,
    replies: Receiver<Value>,
    /// Agents the host gave back already running, not started anew, each
    /// with the options it was started with.
    back: HashMap<AgentId, Vec<String>>,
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
    /// Whether the host holds seats' keys ("ties" in its welcome), and why
    /// not when it said so. A host from before ties says nothing.
    ties: Result<(), Option<String>>,
    /// Whether the host sets the variables an agent is to be started with
    /// ("env" in its welcome). One from before 0.6 would pass over them.
    sets_env: bool,
    /// The seat the next start is for: the one a ticket was last given for.
    seat_next: Option<String>,
    /// Agents given back running whose connector holds no key their seat's
    /// ticket stands for.
    untied_back: HashSet<AgentId>,
    /// Seats whose connector asked the host's desk for its key, each with
    /// whether it was refused, not yet taken.
    key_asks: Arc<Mutex<Vec<(String, bool)>>>,
    /// Held to for output as for an agent of the window's own. One thread
    /// reads every agent and every answer, so it must not wait for room
    /// while an answer, or an agent's end, is waited for.
    room: Arc<Room>,
}

/// Why the window could not attach to the background host.
pub enum NotAttached {
    /// Another window is attached: this one must not run the agents itself.
    Busy(String),
    /// The host that runs is from another Lillignode file, or does not take
    /// this one for its own: nothing was started beside it. Its process id.
    Other(u32),
    /// Nothing usable answered and no host could be started.
    Failed(String),
}

/// The host is told at once that this window has gone, whatever else of it
/// still holds the connection.
impl Drop for RemoteAgents {
    fn drop(&mut self) {
        self.conn.close();
    }
}

impl RemoteAgents {
    /// Attaches to the host for this state folder, starting one if none
    /// answers. `events` gets each agent's output and its end.
    pub fn attach<E: From<AgentEvent> + Send + 'static>(
        state: &Path,
        events: Sender<E>,
    ) -> Result<Self, NotAttached> {
        crate::door::know_this_file().map_err(NotAttached::Failed)?;
        // A host file is used only while the process it names still runs
        // and has this program's name: otherwise its host has ended.
        if let Some(a) = Address::read(state).filter(|a| crate::host::is_running_host(a.pid)) {
            match Self::connect(&a, events.clone()) {
                Ok(me) => return Ok(me),
                Err(Refusal::Final(why)) => return Err(NotAttached::Busy(why)),
                Err(Refusal::Other) => return Err(NotAttached::Other(a.pid)),
                Err(Refusal::NoAnswer(_)) => {}
            }
        }
        let (address, left_job) = crate::host::spawn(state).map_err(NotAttached::Failed)?;
        let mut me = Self::connect(&address, events).map_err(|r| match r {
            Refusal::Final(why) => NotAttached::Busy(why),
            Refusal::Other => NotAttached::Other(address.pid),
            Refusal::NoAnswer(why) => NotAttached::Failed(why),
        })?;
        if !left_job {
            me.warning = Some(
                "Agents keep running after you quit, unless you turn them off there (the menu key, then q). This \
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
        if address.door.is_empty() {
            return Err(Refusal::Other);
        }
        let mut conn =
            Conn::connect(&address.door).map_err(|e| Refusal::NoAnswer(format!("nothing answered ({e})")))?;
        // Before the key is sent: a program waiting in the host's place gets nothing.
        if !matches!(conn.other_end(), Runs::ThisFile | Runs::Locked) {
            return Err(Refusal::Other);
        }
        // A host that refuses this window's file may have closed already.
        let hello = json!({ "hello": VERSION, "key": address.key });
        let _ = conn.write_all(format!("{hello}\n").as_bytes());
        let mut lines = BufReader::new(conn.clone());
        conn.read_until(Some(Instant::now() + Duration::from_secs(5)));
        let mut first = String::new();
        let read = lines.read_line(&mut first);
        conn.read_until(None);
        // This program's own host, still there and silent: at work for another
        // window that does not take what it is sent.
        if read.is_err() && crate::host::is_running_host(address.pid) {
            return Err(Refusal::Final("the background host did not answer within 5 seconds".into()));
        }
        let welcome: Value = serde_json::from_str(first.trim()).unwrap_or_default();
        if let Some(busy) = welcome["busy"].as_str() {
            return Err(Refusal::Final(format!("the background host is in use: {busy}")));
        }
        if welcome["welcome"] != VERSION {
            // Closed without a word: the host is ending, or it did not take
            // this window's file or key.
            let end = Instant::now() + Duration::from_secs(2);
            while crate::host::is_running_host(address.pid) {
                if Instant::now() >= end {
                    return Err(Refusal::Other);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            return Err(Refusal::NoAnswer("the background host did not answer as expected".into()));
        }
        let running_at_attach = welcome["running"].as_u64().unwrap_or(0) as usize;
        let ties = match welcome["ties"].as_u64() {
            Some(1) => Ok(()),
            Some(_) => {
                Err(Some(welcome["ties_why"].as_str().unwrap_or("its key pipe did not open").to_string()))
            }
            None => Err(None),
        };
        let key_asks = Arc::new(Mutex::new(Vec::new()));
        let asks_seen = key_asks.clone();
        let (reply_tx, replies) = mpsc::channel();
        let gone = Arc::new(Mutex::new(HashSet::new()));
        let gone_seen = gone.clone();
        let live = Arc::new(Mutex::new(HashSet::<AgentId>::new()));
        let live_seen = live.clone();
        let room: Arc<Room> = Arc::default();
        let reader_room = room.clone();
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
                        reader_room.take(bytes.len(), &AtomicU64::new(0));
                        if events.send(AgentEvent::Output(id, bytes).into()).is_err() {
                            break;
                        }
                    }
                } else if let Some(id) = id("exited") {
                    gone_seen.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
                    let code = v["code"].as_u64().and_then(|c| u32::try_from(c).ok()).unwrap_or(u32::MAX);
                    let _ = events.send(AgentEvent::Exited(id, Exit { code }).into());
                } else if let Some((seat, refused)) = v["refused_key"]
                    .as_str()
                    .map(|s| (s, true))
                    .or_else(|| v["asked_key"].as_str().map(|s| (s, false)))
                {
                    asks_seen.lock().unwrap_or_else(|p| p.into_inner()).push((seat.to_string(), refused));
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
            conn,
            next_request: 1,
            replies,
            back: HashMap::new(),
            gone,
            live,
            running_at_attach,
            warning: None,
            host_gone: false,
            ties,
            sets_env: welcome["env"] == 1,
            seat_next: None,
            untied_back: HashSet::new(),
            key_asks,
            room,
        })
    }

    /// One line to the host, in one write.
    fn say(&mut self, v: Value) -> std::io::Result<()> {
        let _busy = self.room.while_busy();
        self.conn.write_all(format!("{v}\n").as_bytes())
    }

    /// Sends a request named `field` and waits for the host's reply to it:
    /// the first line whose `reply` is this request's number. None if the
    /// host does not answer in time or has ended.
    fn ask(&mut self, field: &str, reply: &str, mut v: Value) -> Option<Value> {
        if self.host_gone {
            return None;
        }
        let _busy = self.room.while_busy();
        let request = self.next_request;
        self.next_request += 1;
        v[field] = json!(request);
        self.say(v).ok()?;
        loop {
            let v = self.replies.recv_timeout(START_WITHIN).ok()?;
            if v["host_gone"] == true {
                self.host_gone = true;
                return None;
            }
            if v[reply].as_u64() == Some(request) {
                return Some(v);
            }
        }
    }
}

/// Turns off the background host for this state folder, and every agent in
/// it, when no window is open: how many agents it held, or None when no host
/// runs. Why not, when one runs and was not stopped.
pub fn turn_off(state: &Path) -> Result<Option<usize>, String> {
    crate::door::know_this_file()?;
    let Some(a) = Address::read(state).filter(|a| crate::host::is_running_host(a.pid)) else {
        return Ok(None);
    };
    let (events, _unread) = mpsc::channel::<AgentEvent>();
    let mut host = RemoteAgents::connect(&a, events).map_err(|r| match r {
        Refusal::Final(why) => {
            format!(
                "{why}. If Lillignode is open in a terminal, turn it off there: the menu key, then Shift+Q"
            )
        }
        Refusal::Other => format!(
            "the background Lillignode (process {}) runs from another file. Run that one with --off",
            a.pid
        ),
        Refusal::NoAnswer(why) => why,
    })?;
    let held = host.running_at_attach;
    host.turn_off();
    let end = Instant::now() + END_WITHIN;
    while crate::host::is_running_host(a.pid) {
        if Instant::now() >= end {
            return Err(format!(
                "the background Lillignode (process {}) was told to stop and has not ended",
                a.pid
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(Some(held))
}

enum Refusal {
    /// Nothing usable answered: a host may be started.
    NoAnswer(String),
    /// The host answered and said no: no second host is started.
    Final(String),
    /// A host from another file, or one that does not take this window's.
    Other,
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
        // What such an agent is given matters: OpenCode's has it ask before it deletes.
        if !spec.env.is_empty() && !self.sets_env {
            return Err(StartError::Refused(
                "The background agents were started by an older Lillignode, which cannot start this one \
                 with what it needs. Quit and stop the background agents (Shift+Q), then start it again"
                    .into(),
            ));
        }
        let _busy = self.room.while_busy();
        let request = self.next_request;
        self.next_request += 1;
        let seat = self.seat_next.take();
        let mut asked = json!({
            "start": request, "command": spec.command, "args": spec.args,
            "folder": spec.folder, "env": spec.env, "rows": size.rows, "cols": size.cols,
        });
        if let Some(seat) = &seat {
            asked["seat"] = json!(seat);
        }
        self.say(asked)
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
                    self.back.insert(id, serde_json::from_value(v["args"].clone()).unwrap_or_default());
                    if seat.is_some() && v["mark"].is_null() {
                        self.untied_back.insert(id);
                    }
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

    fn turn_off(&mut self) {
        let _ = self.say(json!({ "stop": "all" }));
    }

    fn took(&mut self, bytes: usize) {
        self.room.give_back(bytes);
    }

    /// A window that went before the host had ended them all would leave the
    /// rest running: the host stops hearing a window it cannot write to.
    fn not_ended(&mut self, closed: &[AgentId]) -> Vec<AgentId> {
        let _busy = self.room.while_busy();
        let mut left = closed.to_vec();
        let mut until = Instant::now() + END_WITHIN;
        loop {
            let before = left.len();
            {
                let gone = self.gone.lock().unwrap_or_else(|p| p.into_inner());
                left.retain(|id| !gone.contains(id));
            }
            if left.len() < before {
                until = Instant::now() + END_WITHIN;
            }
            if left.is_empty() || Instant::now() >= until {
                return left;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn was_running(&self, id: AgentId) -> bool {
        self.back.contains_key(&id)
    }

    fn back_options(&self, id: AgentId) -> Option<&[String]> {
        self.back.get(&id).map(Vec::as_slice)
    }

    fn keeps_running(&self) -> bool {
        true
    }

    fn ticket(&mut self, seat: &str, command: &str, folder: &Path) -> HostTicket {
        self.seat_next = None;
        if let Err(why) = &self.ties {
            return HostTicket::NoTies(why.clone());
        }
        let asked = json!({ "seat": seat, "command": command, "folder": folder });
        let Some(v) = self.ask("ticket", "ticket", asked) else {
            return HostTicket::NoTies(Some("the background host did not answer".into()));
        };
        if v["running"] == true {
            return HostTicket::StillRunning;
        }
        match (v["pipe"].as_str(), v["is"].as_str(), v["mark"].as_str()) {
            (Some(pipe), Some(ticket), Some(mark)) => {
                self.seat_next = Some(seat.to_string());
                HostTicket::Given {
                    pipe: pipe.into(),
                    ticket: ticket.into(),
                    mark: mark.into(),
                    asks: v["asks"] == true,
                }
            }
            _ => HostTicket::NoTies(Some(
                v["no"].as_str().unwrap_or("the background host gave no ticket").into(),
            )),
        }
    }

    fn renamed(&mut self, old: &str, new: &str) {
        let _ = self.say(json!({ "renamed": old, "to": new }));
    }

    fn prove(&mut self, seat: &str, id: &str, text: &str, proof: &str) -> Proven {
        if self.ties.is_err() {
            return Proven::No;
        }
        let asked = json!({ "seat": seat, "id": id, "text": text, "proof": proof });
        match self.ask("prove", "proven", asked) {
            Some(v) if v["why"] == "seen" => Proven::Seen,
            Some(v) => v["mark"].as_str().map_or(Proven::No, |m| Proven::Mark(m.into())),
            None => Proven::No,
        }
    }

    fn back_untied(&self, id: AgentId) -> bool {
        self.untied_back.contains(&id)
    }

    fn key_asks(&mut self) -> Vec<(String, bool)> {
        std::mem::take(&mut *self.key_asks.lock().unwrap_or_else(|p| p.into_inner()))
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
    fn turn_off(&mut self) {
        match self {
            Agents::Here(a) => a.turn_off(),
            Agents::Host(a) => a.turn_off(),
        }
    }
    fn took(&mut self, bytes: usize) {
        match self {
            Agents::Here(a) => a.took(bytes),
            Agents::Host(a) => a.took(bytes),
        }
    }
    fn not_ended(&mut self, closed: &[AgentId]) -> Vec<AgentId> {
        match self {
            Agents::Here(a) => a.not_ended(closed),
            Agents::Host(a) => a.not_ended(closed),
        }
    }
    fn was_running(&self, id: AgentId) -> bool {
        match self {
            Agents::Here(a) => a.was_running(id),
            Agents::Host(a) => a.was_running(id),
        }
    }
    fn back_options(&self, id: AgentId) -> Option<&[String]> {
        match self {
            Agents::Here(a) => a.back_options(id),
            Agents::Host(a) => a.back_options(id),
        }
    }
    fn keeps_running(&self) -> bool {
        match self {
            Agents::Here(a) => a.keeps_running(),
            Agents::Host(a) => a.keeps_running(),
        }
    }
    fn ticket(&mut self, seat: &str, command: &str, folder: &Path) -> HostTicket {
        match self {
            Agents::Here(a) => a.ticket(seat, command, folder),
            Agents::Host(a) => a.ticket(seat, command, folder),
        }
    }
    fn renamed(&mut self, old: &str, new: &str) {
        if let Agents::Host(a) = self {
            a.renamed(old, new)
        }
    }
    fn prove(&mut self, seat: &str, id: &str, text: &str, proof: &str) -> Proven {
        match self {
            Agents::Here(a) => a.prove(seat, id, text, proof),
            Agents::Host(a) => a.prove(seat, id, text, proof),
        }
    }
    fn back_untied(&self, id: AgentId) -> bool {
        match self {
            Agents::Here(a) => a.back_untied(id),
            Agents::Host(a) => a.back_untied(id),
        }
    }
    fn key_asks(&mut self) -> Vec<(String, bool)> {
        match self {
            Agents::Here(a) => a.key_asks(),
            Agents::Host(a) => a.key_asks(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door::tests::{beside, copy_into, put, run, stop, wait_for};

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
            env: vec![],
        };
        #[cfg(unix)]
        let spec = AgentSpec {
            command: "sleep".into(),
            args: vec!["5".into()],
            folder: std::env::temp_dir(),
            env: vec![],
        };
        let id = agents.start(&spec, Size { rows: 24, cols: 80 }).unwrap();
        assert!(agents.pid(id).is_some_and(|p| p != std::process::id()));
        agents.close(id);
    }

    /// The agent's part, run by the host as a real agent: it reads its pipe
    /// and ticket from the file the test wrote, asks for its key, and writes
    /// a proof of two proposals ("p1", "p2") for the test to read. Then it
    /// stays running, as an agent does.
    #[test]
    fn agent_helper() {
        let Ok(dir) = std::env::var("LG_TEST_AGENT_DIR") else { return };
        let dir = PathBuf::from(dir);
        assert_eq!(
            std::env::var("LG_TEST_SET").as_deref(),
            Ok("yes"),
            "set for this agent, through the host"
        );
        let given = std::fs::read_to_string(dir.join("ticket")).unwrap();
        let (pipe, ticket) = given.split_once('\n').unwrap();
        let said = match crate::seat_key::fetch(pipe, ticket.trim()) {
            Ok(key) => ["p1", "p2"]
                .iter()
                .map(|id| format!("{id} {}\n", crate::seat_key::proof(&key, &format!("{id}\u{0}words"))))
                .collect(),
            Err(why) => format!("refused {why}\n"),
        };
        std::fs::write(dir.join("proofs.tmp"), said).unwrap();
        std::fs::rename(dir.join("proofs.tmp"), dir.join("proofs")).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    /// A real background host in a thread of this test, and a window
    /// attached to it.
    fn host_and_window(dir: &Path) -> (std::thread::JoinHandle<()>, Address) {
        let state = dir.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let given = vec![("LG_TEST_AGENT_DIR".to_string(), dir.display().to_string())];
        let s = state.clone();
        let host = std::thread::spawn(move || {
            let _ = crate::host::serve(&s, Vec::new(), given);
        });
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(a) = Address::read(&state) {
                return (host, a);
            }
            assert!(Instant::now() < until, "the host did not write its file");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A window attached to the host. It answers its agents' terminal
    /// questions as a window's terminal does: on Windows the pseudo-terminal
    /// lets an agent start only once its cursor question is answered.
    fn window(a: &Address) -> Result<RemoteAgents, Refusal> {
        let (tx, rx) = mpsc::channel::<AgentEvent>();
        let w = RemoteAgents::connect(a, tx)?;
        let mut answer = w.conn.clone();
        std::thread::spawn(move || {
            let mut screens = std::collections::HashMap::<AgentId, crate::terminal::Terminal>::new();
            for event in rx {
                if let AgentEvent::Output(id, bytes) = event {
                    let replies = screens
                        .entry(id)
                        .or_insert_with(|| crate::terminal::Terminal::new(SIZE.rows, SIZE.cols))
                        .feed(&bytes);
                    if !replies.is_empty() {
                        let line = format!(
                            "{}
",
                            json!({ "send": id.0, "b": b64_encode(&replies) })
                        );
                        let _ = answer.write_all(line.as_bytes());
                    }
                }
            }
        });
        Ok(w)
    }

    /// This test binary, as an agent: run through a shell, so the one that
    /// asks for the key is the agent's child.
    fn helper_spec(dir: &Path) -> AgentSpec {
        let me = std::env::current_exe().unwrap().display().to_string();
        #[cfg(windows)]
        let (command, args) = (
            "cmd".to_string(),
            vec!["/d".into(), "/c".into(), me, "remote::tests::agent_helper".into(), "--exact".into()],
        );
        #[cfg(unix)]
        let (command, args) =
            ("sh".to_string(), vec!["-c".into(), "\"$0\" remote::tests::agent_helper --exact; :".into(), me]);
        AgentSpec {
            command,
            args,
            folder: dir.to_path_buf(),
            env: vec![("LG_TEST_SET".into(), "yes".into())],
        }
    }

    /// The ticket's pipe and ticket, where the helper reads them.
    fn hand_over(dir: &Path, t: &HostTicket) -> String {
        let HostTicket::Given { pipe, ticket, mark, .. } = t else { panic!("no ticket was given: {t:?}") };
        std::fs::write(dir.join("ticket"), format!("{pipe}\n{ticket}")).unwrap();
        mark.clone()
    }

    fn proofs(dir: &Path) -> Vec<(String, String)> {
        let until = Instant::now() + Duration::from_secs(20);
        while !dir.join("proofs").exists() {
            assert!(Instant::now() < until, "the agent wrote no proofs");
            std::thread::sleep(Duration::from_millis(50));
        }
        let text = std::fs::read_to_string(dir.join("proofs")).unwrap();
        assert!(!text.starts_with("refused"), "the host's desk did not give the agent its key: {text}");
        text.lines().filter_map(|l| l.split_once(' ')).map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    fn scratch(name: &str) -> crate::Scratch {
        crate::Scratch::new(&format!("lg-tie-{name}"))
    }

    fn words(why: &Refusal) -> &str {
        match why {
            Refusal::Final(w) | Refusal::NoAnswer(w) => w,
            Refusal::Other => "another Lillignode file",
        }
    }

    const SEAT: &str = "helper (here)";
    const SIZE: Size = Size { rows: 24, cols: 80 };

    /// The host holds the key: its desk answers the agent it started, a proof
    /// is checked there, and a second window gets the same ticket and mark
    /// back, so the agent kept running stays tied. A proposal proven once is
    /// refused after the window is gone, and a running seat held by a window
    /// gets no second ticket.
    #[test]
    fn a_seat_kept_running_stays_tied_across_windows() {
        let dir = scratch("across");
        let (host, a) = host_and_window(&dir);
        let spec = helper_spec(&dir);

        let mut first = window(&a).ok().expect("the window attaches");
        let t1 = first.ticket(SEAT, &spec.command, &spec.folder);
        let mark = hand_over(&dir, &t1);
        let id = first.start(&spec, SIZE).unwrap();
        let p = proofs(&dir);
        assert_eq!(first.prove(SEAT, "p1", "p1\u{0}words", &p[0].1), Proven::Mark(mark.clone()));
        assert_eq!(first.prove(SEAT, "p9", "p9\u{0}words", &p[0].1), Proven::No, "a proof of other words");
        assert_eq!(first.prove("other (here)", "p2", "p2\u{0}words", &p[1].1), Proven::No, "another seat");
        // The window goes while a thread of this test still holds its connection.
        drop(first);
        let until = Instant::now() + Duration::from_secs(5);
        let mut second = loop {
            match window(&a) {
                Ok(w) => break w,
                Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
                Err(why) => panic!("a second window could not attach: {}", words(&why)),
            }
        };
        // Its own ticket and mark, and nothing to wait on: its connector asked for its key when it
        // started, under the first window, and that ask is not told again.
        let given_back = match t1.clone() {
            HostTicket::Given { pipe, ticket, mark, asks: true } => {
                HostTicket::Given { pipe, ticket, mark, asks: false }
            }
            other => panic!("the first window's ticket tells asks: {other:?}"),
        };
        assert_eq!(
            second.ticket(SEAT, &spec.command, &spec.folder),
            given_back,
            "the running seat's own ticket and mark, its key ask not waited on"
        );
        let back = second.start(&spec, SIZE).unwrap();
        assert_eq!(back, id, "the same agent given back");
        assert!(second.was_running(back) && !second.back_untied(back));
        assert_eq!(second.back_options(back), Some(&spec.args[..]), "with what it was started with");
        assert_eq!(
            second.prove(SEAT, "p1", "p1\u{0}words", &p[0].1),
            Proven::Seen,
            "a copy of a proposal taken in"
        );
        assert_eq!(second.prove(SEAT, "p2", "p2\u{0}words", &p[1].1), Proven::Mark(mark));
        assert_eq!(second.ticket(SEAT, &spec.command, &spec.folder), HostTicket::StillRunning);

        let _ = second.say(json!({ "stop": "all" }));
        host.join().unwrap();
    }

    /// The agent of the test below: it prints without end, with a moment
    /// between bursts so a slow machine keeps up.
    #[test]
    fn chatty_helper() {
        if std::env::var("LG_TEST_AGENT_DIR").is_err() {
            return;
        }
        loop {
            (0..20).for_each(|_| println!("chatting"));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn chatty(dir: &Path) -> AgentSpec {
        AgentSpec {
            command: std::env::current_exe().unwrap().display().to_string(),
            args: vec!["remote::tests::chatty_helper".into(), "--exact".into(), "--nocapture".into()],
            folder: dir.to_path_buf(),
            env: vec![],
        }
    }

    /// A window in a process of its own, with an agent that keeps printing,
    /// for the test below to kill.
    #[test]
    fn window_helper() {
        let Ok(dir) = std::env::var("LG_TEST_WINDOW_DIR") else { return };
        let dir = PathBuf::from(dir);
        let a = Address::read(&dir.join("state")).unwrap();
        let mut w = window(&a).ok().expect("the helper's window attaches");
        w.start(&chatty(&dir), SIZE).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        std::fs::write(dir.join("attached"), "").unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    /// A window whose process is killed while its agent prints is noticed:
    /// the next window attaches and is given that agent back.
    #[test]
    fn a_window_killed_outright_gives_its_agents_to_the_next() {
        let dir = scratch("killed");
        let (host, a) = host_and_window(&dir);
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["remote::tests::window_helper", "--exact"])
            .env("LG_TEST_WINDOW_DIR", &dir)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        while !dir.join("attached").exists() {
            assert!(Instant::now() < until, "the helper's window did not attach");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(matches!(window(&a), Err(Refusal::Final(_))), "one window at a time");
        child.kill().unwrap();
        child.wait().unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let mut next = loop {
            match window(&a) {
                Ok(w) => break w,
                Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
                Err(why) => panic!("the next window could not attach: {}", words(&why)),
            }
        };
        let id = next.start(&chatty(&dir), SIZE).unwrap();
        let back = next.was_running(id);
        let _ = next.say(json!({ "stop": "all" }));
        host.join().unwrap();
        assert!(back, "the agent was started a second time, not given back");
    }

    /// A window that closes its agents and goes at once, as on quitting and
    /// stopping them: the host still ends every one, though it can no longer
    /// write to that window.
    #[test]
    fn every_agent_closed_on_quitting_is_ended() {
        let dir = scratch("quit-stop");
        let (host, a) = host_and_window(&dir);
        let mut first = window(&a).ok().expect("the window attaches");
        let ids: Vec<AgentId> = (0..4).map(|_| first.start(&chatty(&dir), SIZE).unwrap()).collect();
        std::thread::sleep(Duration::from_millis(500));
        for id in &ids {
            first.close(*id);
        }
        assert_eq!(first.not_ended(&ids), Vec::new(), "each end is heard of");
        drop(first);
        let until = Instant::now() + Duration::from_secs(30);
        let mut next = loop {
            match window(&a) {
                Ok(w) => break w,
                Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
                Err(why) => panic!("the next window could not attach: {}", words(&why)),
            }
        };
        let left = next.running_at_attach;
        let _ = next.say(json!({ "stop": "all" }));
        host.join().unwrap();
        assert_eq!(left, 0, "agents still running after all were closed");
    }

    /// Another program with what `host.json` says: first by hand, then as a
    /// window would. It writes what it was sent, and why it was refused.
    #[test]
    fn other_file_helper() {
        let Ok(dir) = std::env::var("LG_TEST_HELPER_DIR") else { return };
        let dir = PathBuf::from(dir);
        let a = Address::read(&dir.join("state")).unwrap();
        let mut conn = Conn::connect(&a.door).unwrap();
        let hello = json!({ "hello": VERSION, "key": a.key });
        let _ = conn.write_all(format!("{hello}\n").as_bytes());
        conn.read_until(Some(Instant::now() + Duration::from_secs(3)));
        let mut sent = String::new();
        let _ = BufReader::new(conn).read_line(&mut sent);
        let refused = match window(&a) {
            Ok(_) => "attached".into(),
            Err(why) => words(&why).to_string(),
        };
        put(&dir.join("told"), &format!("[{sent}] {refused}"));
    }

    /// A program that has read `host.json`, with the key in it, is sent
    /// nothing, and a window from this file still attaches after it.
    #[test]
    fn another_program_with_the_key_is_sent_nothing() {
        let dir = beside("other");
        let (host, a) = host_and_window(&dir);
        let other = run(&copy_into(&dir), "remote::tests::other_file_helper", &dir);
        let told = wait_for(&dir.join("told"));
        stop(other);
        let mut w = window(&a).ok().expect("this file's own window attaches");
        let _ = w.say(json!({ "stop": "all" }));
        host.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(told, "[] another Lillignode file");
    }

    /// Another program in the host's place, writing down what it is sent.
    #[test]
    fn false_host_helper() {
        let Ok(dir) = std::env::var("LG_TEST_HELPER_DIR") else { return };
        let dir = PathBuf::from(dir);
        let door = crate::door::Door::open(&dir).unwrap();
        let heard = dir.join("heard");
        door.answer(move |mut conn| {
            let mut buf = [0u8; 256];
            conn.read_until(Some(Instant::now() + Duration::from_secs(5)));
            let n = std::io::Read::read(&mut conn, &mut buf).unwrap_or(0);
            put(&heard, &String::from_utf8_lossy(&buf[..n]));
        })
        .unwrap();
        put(&dir.join("door"), door.name());
        std::thread::sleep(Duration::from_secs(60));
    }

    /// A window does not send the key to a program waiting in the host's place.
    #[test]
    fn a_false_host_is_not_sent_the_key() {
        let dir = beside("false");
        let other = run(&copy_into(&dir), "remote::tests::false_host_helper", &dir);
        let a = Address { door: wait_for(&dir.join("door")), key: "the key".into(), pid: other.id() };
        let refused = window(&a).err().map(|why| words(&why).to_string());
        let heard = wait_for(&dir.join("heard"));
        stop(other);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((refused.as_deref(), heard.as_str()), (Some("another Lillignode file"), ""));
    }

    /// A connector that asks with its seat's ticket from outside its agent is
    /// refused, and the window is told which seat.
    #[test]
    fn a_refused_connector_is_told_to_the_window() {
        let dir = scratch("refused");
        let (host, a) = host_and_window(&dir);
        let spec = helper_spec(&dir);
        let mut w = window(&a).ok().expect("the window attaches");
        let t = w.ticket(SEAT, &spec.command, &spec.folder);
        hand_over(&dir, &t);
        w.start(&spec, SIZE).unwrap();
        proofs(&dir);
        let HostTicket::Given { pipe, ticket, asks, .. } = t else { unreachable!() };
        assert!(asks, "this host tells the window each connector that asks");
        assert!(crate::seat_key::fetch(&pipe, &ticket).is_err(), "this test is not inside the agent");
        let until = Instant::now() + Duration::from_secs(5);
        let mut said = Vec::new();
        while said.len() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
            said.extend(w.key_asks());
        }
        // Its helper's own connector asked and was given; this test's ask was refused.
        assert_eq!(said, [(SEAT.to_string(), false), (SEAT.to_string(), true)]);
        let _ = w.say(json!({ "stop": "all" }));
        host.join().unwrap();
    }

    /// A host that takes the window in and says nothing is not taken for
    /// another file's, and no second host is started beside it.
    #[test]
    fn a_silent_host_is_said_to_be_busy() {
        let dir = scratch("silent");
        let door = crate::door::Door::open(&dir).unwrap();
        door.answer(|_conn| std::thread::sleep(Duration::from_secs(20))).unwrap();
        let a = Address { door: door.name().into(), key: "k".into(), pid: std::process::id() };
        let why = window(&a).err().expect("refused");
        assert!(matches!(&why, Refusal::Final(w) if w.contains("did not answer")), "{}", words(&why));
    }

    /// A host from before ties answers no ticket: the window starts the seat
    /// untied and says why.
    #[test]
    fn an_older_host_gives_no_ticket() {
        let dir = scratch("older");
        let door = crate::door::Door::open(&dir).unwrap();
        door.answer(|mut conn| {
            let mut hello = String::new();
            BufReader::new(conn.clone()).read_line(&mut hello).unwrap();
            conn.write_all(b"{\"welcome\":1,\"running\":0}\n").unwrap();
            std::thread::sleep(Duration::from_secs(5));
        })
        .unwrap();
        let a = Address { door: door.name().into(), key: "k".into(), pid: 0 };
        let mut w = window(&a).ok().expect("the window attaches");
        assert_eq!(w.ticket(SEAT, "x", Path::new(".")), HostTicket::NoTies(None));
        // Nor does it set variables: an agent that needs one is not started without it.
        let needs = AgentSpec { env: vec![("A".into(), "b".into())], ..chatty(&dir) };
        let why = w.start(&needs, Size { rows: 24, cols: 80 }).unwrap_err();
        assert!(matches!(&why, StartError::Refused(w) if w.contains("Shift+Q")), "{why}");
    }
}
