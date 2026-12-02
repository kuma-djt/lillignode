//! The background host: one process that keeps agents running after the
//! window that started them has closed. Off unless `"keep_running": true`.
//!
//! `lillignode --host` runs the same `LocalAgents` the window runs, in a
//! process of its own, and lets one window at a time drive them over
//! 127.0.0.1. Its port and a random key are in `host.json` in the state
//! folder, readable by this user alone. A window must give the key on its
//! first line, or it is sent nothing.
//!
//! Each agent's screen is kept in memory, in a terminal of the host's own,
//! with its last status reports, and drawn again for a window that takes
//! the agent back: its screen as it is, never the program's old questions
//! to its terminal, which the window would otherwise answer again into the
//! agent. While no window holds an agent, the host's terminal answers it.
//! Nothing of it is written to disk.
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
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Size, StartError};
use crate::local::LocalAgents;

/// The file in the state folder that says where the host listens.
pub const FILE: &str = "host.json";

/// The version of the lines above.
pub const VERSION: u64 = 1;

/// How many of an agent's latest status reports are kept, to send again.
const REPORTS: usize = 16;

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
        let text =
            json!({ "version": VERSION, "port": self.port, "key": self.key, "pid": self.pid }).to_string();
        crate::private::write_whole(state, FILE, &text)
    }
}

/// A random key: 32 hex digits from the operating system's own randomness
/// (a version 4 UUID's 122 random bits, as conversation ids are made).
pub fn new_key() -> String {
    uuid::Uuid::new_v4().simple().to_string()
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
    /// Its screen, as the host's own terminal draws it.
    term: crate::terminal::Terminal,
    /// Its latest status reports, everything after `7501;`, oldest first.
    reports: VecDeque<Vec<u8>>,
    /// Whether the window now attached holds it.
    claimed: bool,
}

/// What reaches the host's loop. Each window's connection has a number,
/// so what a connection that is not the attached one says or does is
/// never taken for the attached window's.
enum Inbox {
    Agent(AgentEvent),
    Window(u64, Value),
    Attached(u64, TcpStream),
    Gone(u64),
}

/// At most this many connections may be waiting to give the key at once.
const MOST_WAITING: usize = 8;

/// Compares two keys in a time that does not depend on where they differ.
fn same_key(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Runs the host until it ends itself. `state` is the folder Lillignode
/// saves in; `withheld` are the variables no agent is given.
pub fn serve(state: &Path, withheld: Vec<String>, given: Vec<(String, String)>) -> Result<(), String> {
    // On Windows no other program may listen on the same port and take a
    // window's connection; elsewhere the system already refuses one.
    let listener = crate::page::listen_alone(0).map_err(|e| format!("could not listen ({e})"))?;
    let address = Address {
        port: listener.local_addr().map_err(|e| e.to_string())?.port(),
        key: new_key(),
        pid: std::process::id(),
    };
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
    let mut agents = LocalAgents::new(agent_tx).withholding(withheld).giving(given);
    let mut held: HashMap<AgentId, Held> = HashMap::new();
    let mut order: Vec<AgentId> = Vec::new();
    let mut window: Option<TcpStream> = None;
    let mut window_number = 0u64;
    let mut alone_since = Some(Instant::now());
    let result = loop {
        let msg = rx.recv_timeout(Duration::from_millis(500));
        match msg {
            Ok(Inbox::Attached(number, mut stream)) => {
                if window.is_some() {
                    let _ = writeln!(stream, "{}", json!({ "busy": "another window is attached" }));
                    // Its reader ends with the connection: nothing more of it.
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    continue;
                }
                let running = held.len();
                if writeln!(stream, "{}", json!({ "welcome": VERSION, "running": running })).is_ok() {
                    window = Some(stream);
                    window_number = number;
                    alone_since = None;
                }
            }
            Ok(Inbox::Gone(number)) => {
                if window.is_some() && number == window_number {
                    window = None;
                    for h in held.values_mut() {
                        h.claimed = false;
                    }
                    alone_since = Some(Instant::now());
                }
            }
            Ok(Inbox::Agent(AgentEvent::Output(id, bytes))) => {
                if let Some(h) = held.get_mut(&id) {
                    let replies = h.term.feed(&bytes);
                    for message in h.term.take_status() {
                        if let crate::terminal::StatusMessage::Report(r) = message {
                            h.reports.push_back(r);
                            if h.reports.len() > REPORTS {
                                h.reports.pop_front();
                            }
                        }
                    }
                    if h.claimed {
                        say(&mut window, json!({ "out": id.0, "b": b64_encode(&bytes) }));
                    } else if !replies.is_empty() {
                        // No window: the host's terminal answers it.
                        let _ = agents.send(id, &replies);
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
            // Only the attached window is heard.
            Ok(Inbox::Window(number, _)) if window.is_none() || number != window_number => {}
            Ok(Inbox::Window(_, v)) => {
                if v["stop"] == "all" {
                    break Ok(());
                }
                handle(&v, &mut agents, &mut held, &mut order, &mut window);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break Err("the host's own channel ended".into()),
        }
        if time_to_end(window.as_ref(), held.is_empty(), &mut alone_since, IDLE) {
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

/// Whether the host ends now: no window, nothing held, and alone for `idle`.
fn time_to_end(
    window: Option<&TcpStream>,
    nothing_held: bool,
    alone_since: &mut Option<Instant>,
    idle: Duration,
) -> bool {
    // A window can be lost without its reader's word (a write to it failed first, and the word
    // is then ignored): with no window, being alone starts now if it had not, so the host ends.
    if window.is_none() && alone_since.is_none() {
        *alone_since = Some(Instant::now());
    }
    window.is_none() && nothing_held && alone_since.is_some_and(|t| t.elapsed() >= idle)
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
            args: v["args"]
                .as_array()
                .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default(),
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
        // Any arguments only when exactly one such agent is free: with two
        // in the same folder, one could be handed back for the other.
        let loose = || {
            let mut free_ones = order.iter().filter(|id| {
                let h = &held[*id];
                !h.claimed && h.spec.command == spec.command && h.spec.folder == spec.folder
            });
            match (free_ones.next(), free_ones.next()) {
                (Some(&one), None) => Some(one),
                _ => None,
            }
        };
        if let Some(id) = free(true).or_else(loose) {
            let h = held.get_mut(&id).expect("held");
            h.claimed = true;
            let at = size(v);
            h.term.resize(at.rows, at.cols);
            // Its screen as it is now, then its latest reports: no question
            // of the program's to its terminal is sent again.
            let mut drawn = h.term.screen().state_formatted().into_bytes();
            for r in &h.reports {
                drawn.extend_from_slice(b"]7501;");
                drawn.extend_from_slice(r);
                drawn.push(0x07);
            }
            say(window, json!({ "started": req, "id": id.0, "back": true }));
            say(window, json!({ "out": id.0, "b": b64_encode(&drawn) }));
            agents.resize(id, at);
            return;
        }
        match agents.start(&spec, size(v)) {
            Ok(id) => {
                let at = size(v);
                let term = crate::terminal::Terminal::new(at.rows, at.cols);
                held.insert(id, Held { spec, term, reports: VecDeque::new(), claimed: true });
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
        if let Some(h) = held.get_mut(&id).filter(|h| h.claimed) {
            let at = size(v);
            h.term.resize(at.rows, at.cols);
            agents.resize(id, at);
        }
    } else if let Some(id) = id_of(v, "close") {
        if held.get(&id).is_some_and(|h| h.claimed) {
            agents.close(id);
            // Closed is gone, whether or not its end is heard: a program that
            // ignores the hang-up must not keep the host from ending itself.
            held.remove(&id);
            order.retain(|o| *o != id);
            say(window, json!({ "exited": id.0, "code": u32::MAX }));
        }
    }
}

fn accept(listener: TcpListener, key: String, tx: Sender<Inbox>) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let waiting = Arc::new(AtomicUsize::new(0));
    let mut numbers = 0u64;
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let _ = stream.set_nodelay(true);
        // Only this machine's own address is answered; the listener is on
        // 127.0.0.1 alone, and this is said again here.
        if !stream.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
            continue;
        }
        // A connection that has not given the key holds a place; past
        // `MOST_WAITING` a new one is closed at once.
        if waiting.load(Ordering::SeqCst) >= MOST_WAITING {
            continue;
        }
        waiting.fetch_add(1, Ordering::SeqCst);
        numbers += 1;
        let number = numbers;
        let key = key.clone();
        let tx = tx.clone();
        let place = waiting.clone();
        let started = std::thread::Builder::new().spawn(move || {
            let given = (|| {
                let reader = stream.try_clone().ok()?;
                let mut lines = BufReader::new(reader);
                // The whole first line within 5 seconds, not 5 seconds a byte.
                let end = Instant::now() + Duration::from_secs(5);
                let mut first = Vec::new();
                while !first.ends_with(b"\n") && first.len() < 4096 {
                    let left = end.checked_duration_since(Instant::now())?;
                    let _ = stream.set_read_timeout(Some(left.max(Duration::from_millis(1))));
                    let mut byte = [0u8; 1];
                    match lines.read(&mut byte) {
                        Ok(1) => first.push(byte[0]),
                        _ => return None,
                    }
                }
                let hello: Value = serde_json::from_slice(&first).ok()?;
                let good =
                    hello["hello"] == VERSION && hello["key"].as_str().is_some_and(|k| same_key(k, &key));
                good.then_some(lines)
            })();
            place.fetch_sub(1, Ordering::SeqCst);
            let Some(mut lines) = given else { return };
            let _ = stream.set_read_timeout(None);
            let Ok(window) = stream.try_clone() else { return };
            if tx.send(Inbox::Attached(number, window)).is_err() {
                return;
            }
            let mut line = String::new();
            loop {
                line.clear();
                match (&mut lines).take(LINE_MAX as u64).read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if !line.ends_with('\n') => break,
                    Ok(_) => {
                        if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                            if tx.send(Inbox::Window(number, v)).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            let _ = tx.send(Inbox::Gone(number));
        });
        if started.is_err() {
            waiting.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Whether the process `pid` is running and is this same program: a
/// host file left by a host that has ended names a port anything may now
/// listen on, and a window must not send that anything its agents' keys.
pub fn is_running_host(pid: u32) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let mine = me.file_name().map(|n| n.to_string_lossy().to_lowercase());
    match image_of(pid) {
        Some(path) => Path::new(&path).file_name().map(|n| n.to_string_lossy().to_lowercase()) == mine,
        None => false,
    }
}

#[cfg(windows)]
fn image_of(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: a handle opened here is closed here; the buffer outlives the call.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        // A process that has ended but whose handle is still held answers
        // the name too: its exit code says whether it still runs.
        let mut code = 0u32;
        let running =
            windows_sys::Win32::System::Threading::GetExitCodeProcess(handle, &mut code) != 0 && code == 259; // STILL_ACTIVE
        CloseHandle(handle);
        (ok != 0 && running).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

#[cfg(target_os = "linux")]
fn image_of(pid: u32) -> Option<String> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok().map(|p| p.display().to_string())
}

#[cfg(target_os = "macos")]
fn image_of(pid: u32) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as long as the length given.
    let len = unsafe { libc::proc_pidpath(pid as libc::c_int, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (len > 0).then(|| String::from_utf8_lossy(&buf[..len as usize]).to_string())
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn image_of(_pid: u32) -> Option<String> {
    // No way to ask its name here: never trusted, a new host is started.
    None
}

/// Starts a host for this state folder, detached from this window, and
/// waits up to 5 seconds for it to say where it listens. Also whether it
/// could be started outside the window's job: where it could not, closing
/// the window's terminal may end it too.
pub fn spawn(state: &Path) -> Result<(Address, bool), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let before = Address::read(state);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--host")
        .env("LILLIGNODE_STATE_DIR", state)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    detached(&mut cmd, true);
    let mut left_job = true;
    if cmd.spawn().is_err() {
        // A job that does not let its processes leave it refuses the first
        // way; the host then stays in the job, and may end with it.
        left_job = false;
        detached(&mut cmd, false);
        cmd.spawn().map_err(|e| e.to_string())?;
    }
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if let Some(a) = Address::read(state).filter(|a| Some(a) != before.as_ref()) {
            return Ok((a, left_job || cfg!(not(windows))));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("it did not say where it listens within 5 seconds".into())
}

#[cfg(windows)]
fn detached(cmd: &mut std::process::Command, leave_job: bool) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let job = if leave_job { CREATE_BREAKAWAY_FROM_JOB } else { 0 };
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | job);
}

#[cfg(unix)]
fn detached(cmd: &mut std::process::Command, _leave_job: bool) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window can be lost on a failed write before its reader says it is
    /// gone; the reader's word is then ignored. The host must still end.
    #[test]
    fn a_window_lost_on_a_failed_write_still_lets_the_host_end() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        drop(peer);
        let mut window = Some(stream);
        let mut alone_since = None; // attached: not alone
                                    // Writes to the closed window fail within a moment, and the window is let go.
        for _ in 0..200 {
            say(&mut window, json!({ "out": 1, "b": "x".repeat(4096) }));
            if window.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(window.is_none(), "the failed write let the window go");
        // Its reader's "gone" then finds no window, as in the loop, and changes nothing.
        let first = time_to_end(window.as_ref(), true, &mut alone_since, Duration::ZERO);
        let second = time_to_end(window.as_ref(), true, &mut alone_since, Duration::ZERO);
        assert!(first || second, "with no window and nothing held, the host ends");
    }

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
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
