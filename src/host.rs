//! The background host: one process that keeps agents running after the
//! window that started them has closed. Off unless `"keep_running": true`.
//!
//! `lillignode --host` runs the same `LocalAgents` the window runs, in a
//! process of its own, and lets one window at a time drive them over
//! 127.0.0.1. Its port and a random key are in `host.json` in the state
//! folder, readable by this user alone. A window must give the key on its
//! first line, or it is sent nothing.
//!
//! What each agent printed is kept in memory, up to `KEEP` bytes each, and
//! sent again when a window takes the agent back, so the window's own
//! terminal draws it as it was. Nothing of it is written to disk.
//!
//! When a window asks to start an agent, a running one with the same
//! program and folder that no window holds is given back instead (the
//! same arguments first, then any), in the order they were started. So a
//! window that restores its saved workspace gets its running agents back
//! and starts only what is not running.
//!
//! The host ends itself when no agent is running and no window has been
//! attached for `IDLE`.
//!
//! One line of JSON each way per message:
//!
//!   window: {"hello":1,"key":"..."}
//!           {"start":7,"command":"codex","args":[],"folder":"C:/w","rows":40,"cols":120}
//!           {"send":3,"b":"<base64>"}   {"resize":3,"rows":40,"cols":120}   {"close":3}
//!           {"stop":"all"}
//!   host:   {"welcome":1,"running":2}
//!           {"started":7,"id":3,"back":true}   {"refused":7,"kind":"folder","why":"..."}
//!           {"out":3,"b":"<base64>"}   {"exited":3,"code":0}
//!           {"busy":"another window is attached"}

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Size, StartError};
use crate::local::LocalAgents;

/// The file in the state folder that says where the host listens.
pub const FILE: &str = "host.json";

/// The version of the lines above.
pub const VERSION: u64 = 1;

/// What is kept of each agent's output, to draw it again for a window.
pub const KEEP: usize = 1024 * 1024;

/// How long the host waits, with nothing running and no window, before it
/// ends itself.
pub const IDLE: Duration = Duration::from_secs(10);

/// A line from a window longer than this ends the connection.
const LINE_MAX: usize = 4 * 1024 * 1024;

/// Where the host listens and the key it asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub port: u16,
    pub key: String,
    pub pid: u32,
}

impl Address {
    pub fn read(state: &Path) -> Option<Address> {
        let text = std::fs::read_to_string(state.join(FILE)).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        Some(Address {
            port: u16::try_from(v["port"].as_u64()?).ok()?,
            key: v["key"].as_str()?.to_string(),
            pid: u32::try_from(v["pid"].as_u64()?).ok()?,
        })
    }

    fn write(&self, state: &Path) -> std::io::Result<()> {
        let text = json!({ "version": VERSION, "port": self.port, "key": self.key, "pid": self.pid }).to_string();
        crate::private::write_private(&state.join(FILE), text.as_bytes())
    }
}

/// A random key, 32 letters and digits, from the operating system's own
/// randomness by way of the standard library's hasher seeds.
pub fn new_key() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut out = String::new();
    while out.len() < 32 {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        let mut n = h.finish();
        for _ in 0..8 {
            out.push(ALPHABET[(n % ALPHABET.len() as u64) as usize] as char);
            n /= ALPHABET.len() as u64;
        }
    }
    out.truncate(32);
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in text.bytes() {
        let v = B64.iter().position(|&b| b == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// What the host's agents send it, by way of `LocalAgents`.
struct Event(AgentEvent);

impl From<AgentEvent> for Event {
    fn from(e: AgentEvent) -> Self {
        Event(e)
    }
}

/// One agent the host holds.
struct Held {
    spec: AgentSpec,
    /// Its output, the newest `KEEP` bytes of it.
    kept: VecDeque<u8>,
    /// Whether the window now attached holds it.
    claimed: bool,
}

enum Inbox {
    Agent(AgentEvent),
    Window(Value),
    Attached(TcpStream),
    Gone,
}

/// Runs the host until it ends itself. `state` is the folder Lillignode
/// saves in; `withheld` are the variables no agent is given.
pub fn serve(state: &Path, withheld: Vec<String>) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("could not listen ({e})"))?;
    let address = Address { port: listener.local_addr().map_err(|e| e.to_string())?.port(), key: new_key(), pid: std::process::id() };
    address.write(state).map_err(|e| format!("could not write {} ({e})", state.join(FILE).display()))?;

    let (tx, rx) = mpsc::channel::<Inbox>();
    // Agents' events come in on a channel of their own and are passed on.
    let (agent_tx, agent_rx) = mpsc::channel::<Event>();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for Event(e) in agent_rx {
                if tx.send(Inbox::Agent(e)).is_err() {
                    break;
                }
            }
        });
    }
    let key = address.key.clone();
    {
        let tx = tx.clone();
        std::thread::spawn(move || accept(listener, key, tx));
    }
    let mut agents = LocalAgents::new(agent_tx).withholding(withheld);
    let mut held: HashMap<AgentId, Held> = HashMap::new();
    let mut order: Vec<AgentId> = Vec::new();
    let mut window: Option<TcpStream> = None;
    let mut alone_since = Some(Instant::now());
    let result = loop {
        let msg = rx.recv_timeout(Duration::from_millis(500));
        match msg {
            Ok(Inbox::Attached(mut stream)) => {
                if window.is_some() {
                    let _ = writeln!(stream, "{}", json!({ "busy": "another window is attached" }));
                    continue;
                }
                let running = held.len();
                if writeln!(stream, "{}", json!({ "welcome": VERSION, "running": running })).is_ok() {
                    window = Some(stream);
                    alone_since = None;
                }
            }
            Ok(Inbox::Gone) => {
                window = None;
                for h in held.values_mut() {
                    h.claimed = false;
                }
                alone_since = Some(Instant::now());
            }
            Ok(Inbox::Agent(AgentEvent::Output(id, bytes))) => {
                if let Some(h) = held.get_mut(&id) {
                    h.kept.extend(&bytes);
                    let over = h.kept.len().saturating_sub(KEEP);
                    h.kept.drain(..over);
                    if h.claimed {
                        say(&mut window, json!({ "out": id.0, "b": b64_encode(&bytes) }));
                    }
                }
            }
            Ok(Inbox::Agent(AgentEvent::Exited(id, exit))) => {
                if let Some(h) = held.remove(&id) {
                    order.retain(|o| *o != id);
                    agents.close(id);
                    if h.claimed {
                        say(&mut window, json!({ "exited": id.0, "code": exit.code }));
                    }
                }
            }
            Ok(Inbox::Window(v)) => {
                if v["stop"] == "all" {
                    break Ok(());
                }
                handle(&v, &mut agents, &mut held, &mut order, &mut window);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break Err("the host's own channel ended".into()),
        }
        if window.is_none() && held.is_empty() && alone_since.is_some_and(|t| t.elapsed() >= IDLE) {
            break Ok(());
        }
    };
    // Only this host's own file is removed: another may have replaced it.
    if Address::read(state).is_some_and(|a| a.pid == address.pid) {
        let _ = std::fs::remove_file(state.join(FILE));
    }
    drop(agents);
    result
}

fn say(window: &mut Option<TcpStream>, v: Value) {
    if let Some(w) = window {
        if writeln!(w, "{v}").is_err() {
            *window = None;
        }
    }
}

fn handle(
    v: &Value,
    agents: &mut LocalAgents<Event>,
    held: &mut HashMap<AgentId, Held>,
    order: &mut Vec<AgentId>,
    window: &mut Option<TcpStream>,
) {
    let size = |v: &Value| Size {
        rows: v["rows"].as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(24),
        cols: v["cols"].as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(80),
    };
    let id_of = |v: &Value, name: &str| v[name].as_u64().and_then(|n| u32::try_from(n).ok()).map(AgentId);
    if let Some(req) = v["start"].as_u64() {
        let spec = AgentSpec {
            command: v["command"].as_str().unwrap_or_default().to_string(),
            args: v["args"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default(),
            folder: PathBuf::from(v["folder"].as_str().unwrap_or_default()),
        };
        // A running one no window holds: the same arguments first, then any
        // with the same program and folder, oldest first.
        let free = |same_args: bool| {
            order.iter().copied().find(|id| {
                let h = &held[id];
                !h.claimed
                    && h.spec.command == spec.command
                    && h.spec.folder == spec.folder
                    && (!same_args || h.spec.args == spec.args)
            })
        };
        if let Some(id) = free(true).or_else(|| free(false)) {
            let h = held.get_mut(&id).expect("held");
            h.claimed = true;
            let kept: Vec<u8> = h.kept.iter().copied().collect();
            say(window, json!({ "started": req, "id": id.0, "back": true }));
            if !kept.is_empty() {
                say(window, json!({ "out": id.0, "b": b64_encode(&kept) }));
            }
            agents.resize(id, size(v));
            return;
        }
        match agents.start(&spec, size(v)) {
            Ok(id) => {
                held.insert(id, Held { spec, kept: VecDeque::new(), claimed: true });
                order.push(id);
                say(window, json!({ "started": req, "id": id.0, "back": false }));
            }
            Err(e) => {
                let (kind, why) = match &e {
                    StartError::FolderMissing(p) => ("folder", p.display().to_string()),
                    StartError::CommandNotFound(c) => ("not-found", c.clone()),
                    StartError::Failed(w) => ("failed", w.clone()),
                    StartError::Refused(w) => ("refused", w.clone()),
                };
                say(window, json!({ "refused": req, "kind": kind, "why": why }));
            }
        }
    } else if let Some(id) = id_of(v, "send") {
        if held.get(&id).is_some_and(|h| h.claimed) {
            if let Some(bytes) = v["b"].as_str().and_then(b64_decode) {
                let _ = agents.send(id, &bytes);
            }
        }
    } else if let Some(id) = id_of(v, "resize") {
        if held.get(&id).is_some_and(|h| h.claimed) {
            agents.resize(id, size(v));
        }
    } else if let Some(id) = id_of(v, "close") {
        if held.get(&id).is_some_and(|h| h.claimed) {
            agents.close(id);
        }
    }
}

fn accept(listener: TcpListener, key: String, tx: Sender<Inbox>) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let _ = stream.set_nodelay(true);
        // Only this machine's own address is answered; the listener is on
        // 127.0.0.1 alone, and this is said again here.
        if !stream.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
            continue;
        }
        let key = key.clone();
        let tx = tx.clone();
        std::thread::spawn(move || {
            let Ok(reader) = stream.try_clone() else { return };
            let mut lines = BufReader::new(reader);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut first = String::new();
            if lines.by_ref().take(4096).read_line(&mut first).is_err() {
                return;
            }
            let hello: Value = serde_json::from_str(first.trim()).unwrap_or_default();
            if hello["hello"] != VERSION || hello["key"].as_str() != Some(key.as_str()) {
                return;
            }
            let _ = stream.set_read_timeout(None);
            let Ok(window) = stream.try_clone() else { return };
            if tx.send(Inbox::Attached(window)).is_err() {
                return;
            }
            let mut line = String::new();
            loop {
                line.clear();
                match lines.by_ref().take(LINE_MAX as u64).read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if !line.ends_with('\n') => break,
                    Ok(_) => {
                        if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                            if tx.send(Inbox::Window(v)).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            let _ = tx.send(Inbox::Gone);
        });
    }
}

/// Starts a host for this state folder, detached from this window, and
/// waits up to 5 seconds for it to say where it listens.
pub fn spawn(state: &Path) -> Result<Address, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let before = Address::read(state);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--host")
        .env("LILLIGNODE_STATE_DIR", state)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    detached(&mut cmd);
    cmd.spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if let Some(a) = Address::read(state).filter(|a| Some(a) != before.as_ref()) {
            return Ok(a);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("it did not say where it listens within 5 seconds".into())
}

#[cfg(windows)]
fn detached(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB);
}

#[cfg(unix)]
fn detached(cmd: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_goes_there_and_back_for_every_length() {
        for len in 0..40 {
            let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(b64_decode(&b64_encode(&bytes)).unwrap(), bytes, "{len}");
        }
        assert_eq!(b64_encode(b"Man"), "TWFu");
        assert_eq!(b64_encode(b"Ma"), "TWE=");
        assert_eq!(b64_decode("not base64!"), None);
    }

    #[test]
    fn a_key_is_32_letters_and_digits_and_new_each_time() {
        let (a, b) = (new_key(), new_key());
        assert_eq!(a.len(), 32);
        assert!(a.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
        assert_ne!(a, b);
    }
}
