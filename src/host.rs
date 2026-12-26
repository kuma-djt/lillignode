//! The background host: one process that keeps agents running after the
//! window that started them has closed. Off unless `"keep_running": true`.
//!
//! `lillignode --host` runs the same `LocalAgents` the window runs, in a
//! process of its own, and lets one window at a time drive them through a
//! door only this account can open (`door.rs`; not a network connection).
//! The door's name and a random key are in `host.json` in the state folder,
//! readable by this user alone. A window must run the same Lillignode file
//! as the host and give the key on its first line, or it is sent nothing.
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
//! Agents started with the connector are tied to their seats here, not in
//! the window, so a seat kept running stays tied when its window closes and
//! another attaches. The host opens the key desk (`seat_key`), holds each
//! seat's key, ticket and launch mark in memory only, binds the ticket to
//! the agent it starts, and checks each proposal's proof itself: a key never
//! crosses the connection. A window asks for a seat's ticket before starting
//! it; a seat running and free gets its own ticket and mark back, and its
//! start gives that agent back. Each proposal proven is taken once in the
//! host's life.
//!
//!   window: {"hello":1,"key":"..."}
//!           {"ticket":6,"seat":"cc (w)","command":"codex","folder":"C:/w"}
//!           {"start":7,"seat":"cc (w)","command":"codex","args":[],"folder":"C:/w","env":[["NAME","value"]],"rows":40,"cols":120}
//!           {"prove":8,"seat":"cc (w)","id":"...","text":"...","proof":"<hex>"}
//!           {"send":3,"b":"<base64>"}   {"resize":3,"rows":40,"cols":120}   {"close":3}
//!           {"stop":"all"}
//!   host:   {"welcome":1,"running":2,"env":1,"ties":1}   (env: a start may set variables;
//!               or "ties":0 and "ties_why")
//!           {"ticket":6,"pipe":"...","is":"<ticket>","mark":"<launch mark>","asks":true}   (asks: it tells
//!               the window when this seat's connector asks for its key; false for a seat given
//!               back running, whose connector asked when it started)
//!           {"ticket":6,"running":true}   {"ticket":6,"no":"why"}
//!           {"started":7,"id":3,"back":true,"mark":"<launch mark>","args":[]}   (mark null: not tied;
//!               args: what it was started with)
//!           {"refused":7,"kind":"folder","why":"..."}
//!           {"proven":8,"mark":"<launch mark>"}   {"proven":8,"mark":null,"why":"seen"}
//!           {"refused_key":"cc (w)"}   {"asked_key":"cc (w)"}   (its connector asked: its program started it)
//!           {"out":3,"b":"<base64>"}   {"exited":3,"code":0}
//!           {"busy":"another window is attached"}

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Size, StartError};
use crate::door::{Conn, Door, Runs};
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

/// How often the host looks whether its file is still there.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// A line from a window longer than this ends the connection.
const LINE_MAX: usize = 4 * 1024 * 1024;

/// The host's door and the key it asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// Empty for a host from before there was a door.
    pub door: String,
    pub key: String,
    pub pid: u32,
}

impl Address {
    pub fn read(state: &Path) -> Option<Address> {
        let text = std::fs::read_to_string(state.join(FILE)).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        Some(Address {
            door: v["door"].as_str().unwrap_or_default().to_string(),
            key: v["key"].as_str()?.to_string(),
            pid: u32::try_from(v["pid"].as_u64()?).ok()?,
        })
    }

    fn write(&self, state: &Path) -> std::io::Result<()> {
        let text =
            json!({ "version": VERSION, "door": self.door, "key": self.key, "pid": self.pid }).to_string();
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

/// One seat's launch, as the host holds it: never written anywhere.
struct SeatRow {
    key: String,
    ticket: String,
    /// Stands for this launch on a card, proving nothing on its own.
    mark: String,
    /// The agent, once started.
    id: Option<AgentId>,
}

/// The host's side of the seat key: its desk, each seat's launch, the
/// proposals proven, and refusals not yet told to a window.
struct Ties {
    desk: Result<crate::seat_key::KeyDesk, String>,
    seats: HashMap<String, SeatRow>,
    seen: std::collections::HashSet<String>,
    refused: Vec<String>,
    /// Each old name of a seat renamed since its start, with its name now:
    /// its connector signs with the name it was started under.
    renamed: HashMap<String, String>,
}

impl Ties {
    /// The seat that `id` is the launch of, forgotten: the agent has gone.
    fn gone(&mut self, id: AgentId) {
        let ended: Vec<String> =
            self.seats.iter().filter(|(_, r)| r.id == Some(id)).map(|(s, _)| s.clone()).collect();
        for seat in ended {
            self.drop_seat(&seat);
        }
    }

    fn rename(&mut self, old: &str, new: &str) {
        if let Some(row) = self.seats.remove(old) {
            self.drop_seat(new);
            self.renamed.values_mut().filter(|now| *now == old).for_each(|now| *now = new.to_string());
            self.renamed.insert(old.to_string(), new.to_string());
            self.seats.insert(new.to_string(), row);
        }
    }

    /// The mark of the launch whose key made `proof` over `text`, asked for
    /// by the seat's name now or one it had before.
    fn proven_by(&self, seat: &str, text: &str, proof: &str) -> Option<String> {
        let now = self.renamed.get(seat).map(String::as_str);
        [Some(seat), now]
            .into_iter()
            .flatten()
            .filter_map(|s| self.seats.get(s))
            .find(|row| crate::seat_key::proves(&row.key, text, proof))
            .map(|row| row.mark.clone())
    }

    fn drop_seat(&mut self, seat: &str) {
        self.renamed.retain(|_, now| now != seat);
        if let Some(row) = self.seats.remove(seat) {
            if let Ok(desk) = &self.desk {
                desk.forget(&row.ticket);
            }
        }
    }
}

/// What reaches the host's loop. Each window's connection has a number,
/// so what a connection that is not the attached one says or does is
/// never taken for the attached window's.
enum Inbox {
    Agent(AgentEvent),
    Window(u64, Value),
    /// A window at the door, and where to say whether it is let in.
    Attached(u64, Conn, Sender<bool>),
    Gone(u64),
}

/// Compares two keys in a time that does not depend on where they differ.
fn same_key(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Runs the host until it ends itself. `state` is the folder Lillignode
/// saves in; `withheld` are the variables no agent is given.
pub fn serve(state: &Path, withheld: Vec<String>, given: Vec<(String, String)>) -> Result<(), String> {
    crate::door::know_this_file()?;
    let door = Door::open(state)?;
    let address = Address { door: door.name().to_string(), key: new_key(), pid: std::process::id() };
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
        let numbers = AtomicU64::new(0);
        door.answer(move |conn| {
            let_in(conn, numbers.fetch_add(1, Ordering::SeqCst) + 1, &key, &tx);
        })?;
    }
    let mut agents = LocalAgents::new(agent_tx).withholding(withheld).giving(given);
    let mut ties = Ties {
        desk: crate::seat_key::KeyDesk::open(),
        seats: HashMap::new(),
        seen: std::collections::HashSet::new(),
        refused: Vec::new(),
        renamed: HashMap::new(),
    };
    let mut held: HashMap<AgentId, Held> = HashMap::new();
    let mut order: Vec<AgentId> = Vec::new();
    let mut window: Option<Conn> = None;
    let mut window_number = 0u64;
    let mut alone_since = Some(Instant::now());
    let mut looked = Instant::now();
    let result = loop {
        let msg = rx.recv_timeout(Duration::from_millis(500));
        match msg {
            Ok(Inbox::Attached(number, conn, let_in)) => {
                let _ = let_in.send(window.is_none());
                if window.is_some() {
                    continue;
                }
                let running = held.len();
                let welcome = match &ties.desk {
                    Ok(_) => json!({ "welcome": VERSION, "running": running, "env": 1, "ties": 1 }),
                    Err(why) => {
                        json!({ "welcome": VERSION, "running": running, "env": 1, "ties": 0, "ties_why": why })
                    }
                };
                window = Some(conn);
                window_number = number;
                alone_since = None;
                say(&mut window, welcome);
                if window.is_some() {
                    // Connectors refused while no window was attached, said now.
                    for seat in std::mem::take(&mut ties.refused) {
                        say(&mut window, json!({ "refused_key": seat }));
                    }
                }
            }
            Ok(Inbox::Gone(number)) => {
                if number == window_number {
                    window = None;
                }
            }
            Ok(Inbox::Agent(AgentEvent::Output(id, bytes))) => {
                agents.took(bytes.len());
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
                    ties.gone(id);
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
                handle(&v, &mut agents, &mut held, &mut order, &mut window, &mut ties);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break Err("the host's own channel ended".into()),
        }
        // However the window was lost (its reader's word, or a write to it that failed first),
        // its agents are free for the next one.
        if window.is_none() {
            held.values_mut().for_each(|h| h.claimed = false);
        }
        // A connector that asked for its key is told to the window. One refused
        // is kept for the next window when none is attached; one given is not:
        // a later window finds its agent given back running, and its ticket
        // (`asks: false`) says to wait on nothing.
        if let Ok(desk) = &ties.desk {
            for (seat, refused) in desk.take_asks() {
                if window.is_some() {
                    let said = if refused { "refused_key" } else { "asked_key" };
                    say(&mut window, json!({ said: seat }));
                } else if refused && !ties.refused.contains(&seat) {
                    ties.refused.push(seat);
                    let over = ties.refused.len().saturating_sub(REPORTS);
                    ties.refused.drain(..over);
                }
            }
        }
        if time_to_end(window.as_ref(), held.is_empty(), &mut alone_since, IDLE) {
            break Ok(());
        }
        // Without its file no window finds it, to join it or to turn it off:
        // one that was removed is written again.
        if looked.elapsed() >= LOOK_EVERY {
            looked = Instant::now();
            if state.is_dir() && !state.join(FILE).exists() {
                let _ = address.write(state);
            }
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
    window: Option<&Conn>,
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

/// One line to the window, in one write. A window it cannot reach is let go.
fn say(window: &mut Option<Conn>, v: Value) {
    if let Some(w) = window {
        if w.write_all(format!("{v}\n").as_bytes()).is_err() {
            w.close();
            *window = None;
        }
    }
}

fn handle(
    v: &Value,
    agents: &mut LocalAgents<Event>,
    held: &mut HashMap<AgentId, Held>,
    order: &mut Vec<AgentId>,
    window: &mut Option<Conn>,
    ties: &mut Ties,
) {
    let size = |v: &Value| Size {
        rows: v["rows"].as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(24),
        cols: v["cols"].as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(80),
    };
    let id_of = |v: &Value, name: &str| v[name].as_u64().and_then(|n| u32::try_from(n).ok()).map(AgentId);
    let text = |name: &str| v[name].as_str().unwrap_or_default().to_string();
    if let Some(req) = v["ticket"].as_u64() {
        let (seat, command, folder) = (text("seat"), text("command"), PathBuf::from(text("folder")));
        let desk = match &ties.desk {
            Ok(desk) => desk,
            Err(why) => return say(window, json!({ "ticket": req, "no": why })),
        };
        if let Some(row) = ties.seats.get(&seat) {
            match row.id.and_then(|id| held.get(&id)) {
                // Running, free, the same program in the same folder: its own ticket, so its start
                // gives it back with arguments the same as its connector's. Its connector asked for
                // its key once, when it started, and that ask is not told again: the window is told
                // not to wait on it.
                Some(h) if !h.claimed && h.spec.command == command && h.spec.folder == folder => {
                    return say(
                        window,
                        json!({ "ticket": req, "pipe": desk.name(), "is": row.ticket, "mark": row.mark, "asks": false }),
                    );
                }
                // A seat still running gets no second key: claiming it means closing it first.
                Some(_) => return say(window, json!({ "ticket": req, "running": true })),
                None => {}
            }
        }
        ties.drop_seat(&seat);
        let Ok(desk) = &ties.desk else { return };
        let key = new_key();
        let row = SeatRow { ticket: desk.issue(&seat, &key), key, mark: new_key(), id: None };
        say(
            window,
            json!({ "ticket": req, "pipe": desk.name(), "is": row.ticket, "mark": row.mark, "asks": true }),
        );
        ties.seats.insert(seat, row);
        return;
    }
    if v["renamed"].is_string() {
        ties.rename(&text("renamed"), &text("to"));
        return;
    }
    if let Some(req) = v["prove"].as_u64() {
        let (seat, id) = (text("seat"), text("id"));
        if ties.seen.contains(&id) {
            return say(window, json!({ "proven": req, "mark": null, "why": "seen" }));
        }
        let mark = ties.proven_by(&seat, &text("text"), &text("proof"));
        if mark.is_some() {
            ties.seen.insert(id);
        }
        return say(window, json!({ "proven": req, "mark": mark }));
    }
    if let Some(req) = v["start"].as_u64() {
        let seat = v["seat"].as_str().map(String::from);
        let spec = AgentSpec {
            command: v["command"].as_str().unwrap_or_default().to_string(),
            args: v["args"]
                .as_array()
                .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            folder: PathBuf::from(v["folder"].as_str().unwrap_or_default()),
            env: serde_json::from_value(v["env"].clone()).unwrap_or_default(),
        };
        let row = seat.as_ref().and_then(|s| ties.seats.get(s));
        // For a seat, an agent that is another seat's launch is never given back.
        let others = |id: &AgentId| {
            seat.is_some() && ties.seats.iter().any(|(s, r)| r.id == Some(*id) && Some(s) != seat.as_ref())
        };
        let fits = |id: &AgentId| {
            let h = &held[id];
            !h.claimed && h.spec.command == spec.command && h.spec.folder == spec.folder && !others(id)
        };
        // The seat's own launch, running and free, first.
        let by_seat = row.and_then(|r| r.id).filter(|id| held.contains_key(id) && fits(id));
        // Then a running one no window holds: the same arguments first, then any
        // with the same program and folder, oldest first.
        let free = || order.iter().copied().find(|id| fits(id) && held[id].spec.args == spec.args);
        // Any arguments only when exactly one such agent is free: with two
        // in the same folder, one could be handed back for the other.
        let loose = || {
            let mut free_ones = order.iter().filter(|id| fits(id));
            match (free_ones.next(), free_ones.next()) {
                (Some(&one), None) => Some(one),
                _ => None,
            }
        };
        let back = by_seat.or_else(free).or_else(loose);
        // Tied only when given back as the seat's own launch; an agent given
        // back otherwise holds no key the new ticket stands for.
        let mark = match (back, row) {
            (Some(_), Some(r)) if by_seat.is_some() => Some(r.mark.clone()),
            (None, Some(r)) if r.id.is_none() => Some(r.mark.clone()),
            _ => None,
        };
        if back.is_some() && by_seat.is_none() {
            if let Some(s) = &seat {
                if ties.seats.get(s).is_some_and(|r| r.id.is_none()) {
                    ties.drop_seat(s);
                }
            }
        }
        if let Some(id) = back {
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
            let args = &h.spec.args;
            say(window, json!({ "started": req, "id": id.0, "back": true, "mark": mark, "args": args }));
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
                // The seat's ticket answers this agent and what it starts, and no one else.
                if let (Some(s), Some(_)) = (&seat, &mark) {
                    if let (Some(row), Ok(desk)) = (ties.seats.get_mut(s), &ties.desk) {
                        row.id = Some(id);
                        match agents.pid(id) {
                            Some(pid) => desk.bind(&row.ticket, pid),
                            None => desk.forget(&row.ticket),
                        }
                    }
                }
                say(window, json!({ "started": req, "id": id.0, "back": false, "mark": mark }));
            }
            Err(e) => {
                let (kind, why) = match &e {
                    StartError::FolderMissing(p) => ("folder", p.display().to_string()),
                    StartError::CommandNotFound(c) => ("not-found", c.clone()),
                    StartError::Failed(w) => ("failed", w.clone()),
                    StartError::Refused(w) => ("refused", w.clone()),
                };
                if let Some(s) = seat.as_ref().filter(|s| ties.seats.get(*s).is_some_and(|r| r.id.is_none()))
                {
                    ties.drop_seat(s);
                }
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
            ties.gone(id);
            order.retain(|o| *o != id);
            say(window, json!({ "exited": id.0, "code": u32::MAX }));
        }
    }
}

/// One connection, from the door to its end. Only a window of this same
/// Lillignode file that gives the key is read past its first line.
fn let_in(mut conn: Conn, number: u64, key: &str, tx: &Sender<Inbox>) {
    if conn.other_end() != Runs::ThisFile {
        return;
    }
    let mut lines = BufReader::new(conn.clone());
    // The whole first line within 5 seconds, not 5 seconds a byte.
    conn.read_until(Some(Instant::now() + Duration::from_secs(5)));
    let mut first = String::new();
    if (&mut lines).take(4096).read_line(&mut first).is_err() {
        return;
    }
    let hello: Value = serde_json::from_str(first.trim()).unwrap_or_default();
    if hello["hello"] != VERSION || !hello["key"].as_str().is_some_and(|k| same_key(k, key)) {
        return;
    }
    conn.read_until(None);
    let (say, said) = mpsc::channel();
    if tx.send(Inbox::Attached(number, conn.clone(), say)).is_err() {
        return;
    }
    if said.recv() != Ok(true) {
        // Turned away. What it sends is not heard; it has a moment to read why.
        conn.read_until(Some(Instant::now() + Duration::from_secs(2)));
        let busy = json!({ "busy": "another window is attached" });
        let _ = conn.write_all(format!("{busy}\n").as_bytes());
        let _ = std::io::copy(&mut lines.take(4096), &mut std::io::sink());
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
}

/// Whether the process `pid` is running and has this program's name: if not,
/// the host file was left by a host that has ended. Whether it runs this very
/// file is asked at the door (`Conn::other_end`).
#[cfg(target_os = "linux")]
pub fn is_running_host(pid: u32) -> bool {
    // A locked host keeps its file's path from being read, not its name.
    let name = |of: &str| std::fs::read_to_string(format!("/proc/{of}/comm")).ok();
    name(&pid.to_string()).is_some_and(|n| Some(n) == name("self"))
}

#[cfg(not(target_os = "linux"))]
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

#[cfg(target_os = "macos")]
pub(crate) fn image_of(pid: u32) -> Option<String> {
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
    crate::private::not_from_here(&mut cmd)
        .arg("--host")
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
        let state = crate::Scratch::new("lg-lost");
        let door = Door::open(&state).unwrap();
        let (tx, came) = mpsc::channel();
        door.answer(move |conn| {
            let _ = tx.send(conn);
            std::thread::sleep(Duration::from_secs(60));
        })
        .unwrap();
        let peer = Conn::connect(door.name()).unwrap();
        let mut window = Some(came.recv().unwrap());
        drop(peer);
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

    /// A renamed seat's connector still signs with the name it was started under: its launch is found
    /// by either, until the seat goes.
    #[test]
    fn a_renamed_seat_is_still_proven_under_its_old_name() {
        let mut ties = Ties {
            desk: Err("none here".into()),
            seats: HashMap::new(),
            seen: std::collections::HashSet::new(),
            refused: Vec::new(),
            renamed: HashMap::new(),
        };
        let row = SeatRow { key: "k".into(), ticket: "t".into(), mark: "m".into(), id: Some(AgentId(1)) };
        ties.seats.insert("a (w)".into(), row);
        ties.rename("a (w)", "b (w)");
        ties.rename("b (w)", "c (w)");
        let mark =
            |ties: &Ties, seat: &str| ties.proven_by(seat, "text", &crate::seat_key::proof("k", "text"));
        for seat in ["a (w)", "b (w)", "c (w)"] {
            assert_eq!(mark(&ties, seat).as_deref(), Some("m"), "{seat}");
        }
        assert_eq!(ties.proven_by("a (w)", "text", "wrong"), None);
        ties.gone(AgentId(1));
        assert!(ties.renamed.is_empty() && mark(&ties, "a (w)").is_none());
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
