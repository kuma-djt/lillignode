//! The agent hub's data: what is left on each vendor's plan, what each
//! project has cost, the model each agent runs, and each agent's
//! inventory (plugins, skills, hooks, scheduled tasks, tool servers).
//!
//! Read only. No sign-in token is held, read or sent, and no credential
//! file is opened. Each plan figure comes from where the agent itself has
//! already written it:
//!
//! - Claude Code: the status line Claude Code runs for a seat Lillignode
//!   started. Lillignode gives that seat, for that run only, a status-line
//!   command of its own (`lillignode status-line`), which keeps the plan's
//!   windows and the model from what Claude Code hands it and drops the rest.
//! - Codex: the `rate_limits` of the newest `token_count` line in its own
//!   session files.
//! - Grok Build: the newest `billing: fetched credits config` line in its own
//!   log. A log line, not an interface: read strictly, or not at all.
//!
//! Anything not read is Unknown with the reason, never zero.

use crate::state::SavedAgent;
use crate::status::AgentStatus;
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How much of the end of a file is read to find the newest line.
const TAIL: u64 = 512 * 1024;
/// How many of Codex's newest session files are looked in.
const CODEX_FILES: usize = 12;
/// The most read from a status line's input.
const MOST_INPUT: u64 = 256 * 1024;

/// One window of a plan, as the vendor reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// "5 hours", "7 days", "week".
    pub name: String,
    /// Used, 0 to 100, as the vendor said it.
    pub used_percent: f64,
    /// When the window resets (seconds since 1970), where it said.
    pub resets_at: Option<u64>,
}

/// What is left on one vendor's plan, or why it is not known.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Read {
        windows: Vec<Window>,
        /// When the vendor's figure was written (seconds since 1970).
        as_of: u64,
        /// Where it was read, said to the person.
        read_from: String,
        /// The plan's name, where the same line gave it ("SuperGrok", "plus").
        tier: Option<String>,
    },
    Unknown(String),
}

/// One vendor's plan, for the agents of one kind.
#[derive(Clone, Debug, PartialEq)]
pub struct VendorPlan {
    pub vendor: &'static str,
    pub kind_name: &'static str,
    pub plan: Plan,
}

/// What one agent of a project ran, in its own program's tokens.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentTokens {
    pub agent: u64,
    pub name: String,
    pub kind_name: &'static str,
    /// Its conversation's tokens as its program counts them, or why not known.
    pub tokens: Result<u64, String>,
    /// Where they were read, said to the person.
    pub read_from: Option<&'static str>,
    /// Its cost in dollars, only for a seat billed per use and only where known.
    pub dollars: Option<f64>,
}

/// One project's agents and the tokens each ran. Never summed: two
/// programs count tokens two ways.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectTokens {
    pub folder_shown: String,
    pub agents: Vec<AgentTokens>,
}

/// One thing an agent has, as the hub lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    /// "this project", "its own folder" …
    pub whose: String,
    /// What it is or does, in a few words; may be empty.
    pub what: String,
    /// "This project" or "Everywhere".
    pub tag: &'static str,
    /// How the page opens it, where the hub can: a skill's id.
    pub id: Option<String>,
    /// On disk, and its program runs it only once the person says so there.
    pub waits_for_trust: bool,
    /// Turned off, so its program does not read it.
    pub off: bool,
}

/// Where a thing lives, from where it was found: in this project, or in
/// a place every project uses. A word not known is taken as every
/// project's, the one that warns.
pub fn tag_of(whose: &str) -> &'static str {
    let w = whose.to_lowercase();
    if w.starts_with("this project") || matches!(w.as_str(), "project" | "this folder" | "local") {
        crate::skill_files::THIS_PROJECT
    } else {
        crate::skill_files::EVERYWHERE
    }
}

impl Item {
    fn new(name: String, whose: String, what: String) -> Self {
        Item { tag: tag_of(&whose), name, whose, what, id: None, waits_for_trust: false, off: false }
    }
}

/// One section of an agent's inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// "skills", "plugins", "hooks", "servers", "tasks": stable, for the page.
    pub id: &'static str,
    pub title: &'static str,
    pub items: Vec<Item>,
    /// Where it was read, said to the person.
    pub read_from: &'static str,
    /// Why it could not be read; then `items` is empty and the count is unknown.
    pub problem: Option<String>,
    /// Why the program has none of this kind of its own, where that is known.
    pub none_of_its_own: Option<&'static str>,
    /// Why some of what the program has here is kept where Lillignode cannot
    /// read it, beside the items that are read.
    pub kept_unread: Option<&'static str>,
}

impl Section {
    /// Which of the hub's states it is in: "can't read", "has none of its
    /// own", "none found", or read; a read section whose every thing waits
    /// for trust says "waits for trust". Each is worded apart on the page.
    pub fn state(&self) -> &'static str {
        if self.problem.is_some() {
            "cant_read"
        } else if self.items.is_empty() && self.none_of_its_own.is_some() {
            "none_of_its_own"
        } else if self.items.is_empty() {
            "none_found"
        } else if self.items.iter().all(|i| i.waits_for_trust) {
            "waits_for_trust"
        } else {
            "read"
        }
    }
}

/// An agent's inventory: every section, always in the same order.
pub type Inventory = Vec<Section>;

/// What the hub holds for one copy of state.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct HubCopy {
    pub plans: Vec<VendorPlan>,
    pub projects: Vec<ProjectTokens>,
    /// Each agent's inventory, by agent number.
    pub inventories: Vec<(u64, Inventory)>,
    /// When these were read (seconds since 1970).
    pub read_at: u64,
}

// Every figure kept is finite (see `percent`), so equality is whole.
impl Eq for HubCopy {}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The last `TAIL` bytes of a file, from its first whole line.
fn tail(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let from = len.saturating_sub(TAIL);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    f.take(TAIL).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(if from > 0 {
        text.split_once('\n').map_or(String::new(), |(_, rest)| rest.to_string())
    } else {
        text
    })
}

/// "2026-12-06T17:56:18.583+00:00" or "…Z" as seconds since 1970. Only
/// that shape; anything else is None.
pub fn rfc3339(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't') || b[13] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        rest = &frac[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        o if o.len() == 6 && (o.starts_with('+') || o.starts_with('-')) && &o[3..4] == ":" => {
            let v = o[1..3].parse::<i64>().ok()? * 3600 + o[4..6].parse::<i64>().ok()? * 60;
            if o.starts_with('-') {
                -v
            } else {
                v
            }
        }
        _ => return None,
    };
    // Days from 1970-01-01 to the date (Howard Hinnant's days_from_civil).
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + se - offset).ok()
}

/// A time as a vendor gives it: seconds, milliseconds, or an RFC 3339 text.
fn when(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => {
            let t = n.as_f64()?;
            (t > 0.0).then_some(if t > 1e12 { (t / 1000.0) as u64 } else { t as u64 })
        }
        Value::String(s) => rfc3339(s),
        _ => None,
    }
}

/// A used share, 0 to 100, or None.
fn percent(v: &Value) -> Option<f64> {
    v.as_f64().filter(|p| p.is_finite() && (0.0..=100.0).contains(p))
}

/// A window's length in minutes, in words.
fn span_name(minutes: u64) -> String {
    match minutes {
        m if m % 1440 == 0 => format!("{} days", m / 1440),
        m if m % 60 == 0 => format!("{} hours", m / 60),
        m => format!("{m} minutes"),
    }
}

// ---------- Claude Code: the seat's status line ----------

/// The file a seat's status line is kept in, in the kit folder.
pub fn status_line_file(kit: &Path, seat: &str) -> PathBuf {
    kit.join(format!("status-line-{}.json", crate::handoff::check(seat)))
}

/// The settings file Claude Code is given for one seat, for that run only
/// (`--settings`): a status line that runs `exe status-line --file <file>`.
/// Nothing is written to the person's own settings.
pub fn status_line_settings(exe: &Path, kit: &Path, seat: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(kit).map_err(|e| format!("the kit folder could not be made ({e})"))?;
    let record = status_line_file(kit, seat);
    // Forward slashes: Claude Code runs the command through a shell that may be bash.
    let slashes = |p: &Path| p.display().to_string().replace('\\', "/");
    let (exe, record) = (slashes(exe), slashes(&record));
    if exe.contains('"') || record.contains('"') {
        return Err("a path has a quote in it".into());
    }
    let command = format!("\"{exe}\" status-line --file \"{record}\"");
    let name = format!("claude-status-{}.json", crate::handoff::check(seat));
    let text = json!({ "statusLine": { "type": "command", "command": command, "padding": 0 } }).to_string();
    crate::private::write_whole(kit, &name, &text)
        .map_err(|e| format!("the kit file could not be written ({e})"))?;
    Ok(kit.join(name))
}

/// What a seat's status line kept: the model and the plan's windows.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusLine {
    pub at: u64,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub windows: Vec<Window>,
}

fn short(v: &Value) -> Option<String> {
    let s: String = v.as_str()?.chars().filter(|c| !c.is_control()).take(60).collect();
    (!s.trim().is_empty()).then(|| s.trim().to_string())
}

/// Reads what Claude Code hands a status line: only `model.id`,
/// `model.display_name` and `rate_limits.{five_hour,seven_day}`; the rest
/// (its folder, its conversation, its cost) is not kept.
pub fn read_status_input(input: &str, now: SystemTime) -> Option<StatusLine> {
    let v: Value = serde_json::from_str(input.trim()).ok()?;
    let mut windows = Vec::new();
    for (key, name) in [("five_hour", "5 hours"), ("seven_day", "7 days")] {
        let w = &v["rate_limits"][key];
        if let Some(used) = percent(&w["used_percentage"]) {
            windows.push(Window { name: name.into(), used_percent: used, resets_at: when(&w["resets_at"]) });
        }
    }
    Some(StatusLine {
        at: secs(now),
        model_id: short(&v["model"]["id"]),
        model_name: short(&v["model"]["display_name"]),
        windows,
    })
}

/// The line Claude Code shows under its prompt for that seat.
pub fn status_words(s: &StatusLine) -> String {
    let mut parts: Vec<String> = s.model_name.iter().cloned().collect();
    for w in &s.windows {
        parts.push(format!("{}: {:.0}% used", w.name, w.used_percent));
    }
    if s.windows.is_empty() {
        parts.push("plan use not reported yet".into());
    }
    parts.join(" \u{b7} ")
}

fn status_json(s: &StatusLine) -> Value {
    json!({
        "at": s.at,
        "model": { "id": s.model_id, "name": s.model_name },
        "windows": s.windows.iter().map(|w| json!({ "name": w.name, "used_percent": w.used_percent, "resets_at": w.resets_at })).collect::<Vec<_>>(),
    })
}

/// The `status-line` command: reads stdin, keeps the record, prints the line.
/// A window not given this time keeps its last figure and time.
pub fn status_line_command(file: &Path, input: &mut dyn Read, now: SystemTime) -> String {
    let mut text = String::new();
    let _ = input.take(MOST_INPUT).read_to_string(&mut text);
    let Some(mut read) = read_status_input(&text, now) else {
        return "Lillignode could not read this status".into();
    };
    if read.windows.is_empty() {
        if let Some(before) = read_status_file(file).filter(|b| !b.windows.is_empty()) {
            read.windows = before.windows;
            read.at = before.at;
        }
    }
    let words = status_words(&read);
    if let (Some(dir), Some(name)) = (file.parent(), file.file_name()) {
        let _ = std::fs::create_dir_all(dir);
        let _ = crate::private::write_whole(dir, &name.to_string_lossy(), status_json(&read).to_string());
    }
    words
}

/// A seat's kept status line, if it is there and whole.
pub fn read_status_file(file: &Path) -> Option<StatusLine> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    let windows = v["windows"]
        .as_array()?
        .iter()
        .filter_map(|w| {
            Some(Window {
                name: short(&w["name"])?,
                used_percent: percent(&w["used_percent"])?,
                resets_at: w["resets_at"].as_u64(),
            })
        })
        .collect();
    Some(StatusLine {
        at: v["at"].as_u64()?,
        model_id: short(&v["model"]["id"]),
        model_name: short(&v["model"]["name"]),
        windows,
    })
}

/// Claude Code's plan: the newest of its seats' status lines that has windows.
pub fn claude_plan(files: &[PathBuf]) -> Plan {
    let newest = files
        .iter()
        .filter_map(|f| read_status_file(f))
        .filter(|s| !s.windows.is_empty())
        .max_by_key(|s| s.at);
    match newest {
        Some(s) => Plan::Read {
            windows: s.windows,
            as_of: s.at,
            read_from: "Claude Code's status line, in a seat Lillignode started".into(),
            tier: None,
        },
        None if files.is_empty() => Plan::Unknown(
            "No Claude Code here was started by Lillignode with the hub on, so none has reported how much of its plan is used".into(),
        ),
        None => Plan::Unknown(
            "Claude Code has not reported how much of its plan is used yet: it does after its first answer in a seat Lillignode started"
                .into(),
        ),
    }
}

// ---------- Codex: its session files ----------

/// Codex's plan: the newest `token_count` line with `rate_limits` in its
/// newest session files under `<home>/sessions`.
pub fn codex_plan(home: &Path) -> Plan {
    let sessions = home.join("sessions");
    if !sessions.is_dir() {
        return Plan::Unknown("Codex has no session files here yet, so it has not reported its plan".into());
    }
    let mut best: Option<(u64, Vec<Window>, Option<String>)> = None;
    for f in &codex_files(&sessions) {
        let Some(text) = tail(f) else { continue };
        for line in
            text.lines().rev().filter(|l| l.contains("\"token_count\"") && l.contains("\"rate_limits\""))
        {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            let limits = &v["payload"]["rate_limits"];
            let (Some(at), true) = (when(&v["timestamp"]), v["payload"]["type"] == "token_count") else {
                continue;
            };
            let mut windows = Vec::new();
            for key in ["primary", "secondary"] {
                let w = &limits[key];
                if let (Some(used), Some(mins)) = (percent(&w["used_percent"]), w["window_minutes"].as_u64())
                {
                    windows.push(Window {
                        name: span_name(mins),
                        used_percent: used,
                        resets_at: when(&w["resets_at"]),
                    });
                }
            }
            if !windows.is_empty() && best.as_ref().is_none_or(|b| at > b.0) {
                best = Some((at, windows, short(&limits["plan_type"])));
            }
            break;
        }
    }
    match best {
        Some((as_of, windows, tier)) => {
            Plan::Read { windows, as_of, read_from: "Codex's own session files".into(), tier }
        }
        None => Plan::Unknown("Codex's session files here hold no plan figure yet".into()),
    }
}

/// Codex's newest session files (`sessions/YYYY/MM/DD/rollout-*.jsonl`),
/// newest first, at most [`CODEX_FILES`].
fn codex_files(sessions: &Path) -> Vec<PathBuf> {
    let sorted_dirs = |d: &Path| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d)
            .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
            .unwrap_or_default();
        v.sort();
        v.reverse();
        v
    };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    'out: for y in sorted_dirs(sessions) {
        for m in sorted_dirs(&y) {
            for d in sorted_dirs(&m) {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = e.path();
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if name.starts_with("rollout-") && name.ends_with(".jsonl") {
                        let t = e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
                        files.push((t, p));
                    }
                }
                if files.len() >= CODEX_FILES {
                    break 'out;
                }
            }
        }
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.into_iter().take(CODEX_FILES).map(|(_, p)| p).collect()
}

/// The model a Codex seat runs, and where it was read: the one its screen
/// names, which is there from its start and follows a change; else its
/// newest turn in its own session file, read only when it is `alone` in
/// its folder.
pub fn codex_model(
    home: &Path,
    seat: &SavedAgent,
    screen: &str,
    alone: bool,
) -> Option<(String, &'static str)> {
    if let Some(shown) = codex_screen_model(screen, &seat.folder) {
        return Some((shown, "its own screen"));
    }
    let (_, file) = alone.then(|| codex_session(home, seat).ok())??;
    tail(&file)?.lines().rev().filter(|l| l.contains("\"turn_context\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        (v["type"] == "turn_context")
            .then(|| short(&v["payload"]["model"]))?
            .map(|m| (m, "its own session file"))
    })
}

/// A folder as two writings of it compare: no case, no separator at its end.
fn folded(folder: &str) -> String {
    folder.trim().trim_end_matches(['\\', '/']).to_lowercase()
}

/// A Codex seat's own session file, with its session id: the one it was
/// asked to continue, or begun in its folder since it was started. The
/// first line of each names its folder, its id and when it began. With more
/// than one, or no start time kept, whose is whose is not known.
pub fn codex_session(home: &Path, seat: &SavedAgent) -> Result<(String, PathBuf), String> {
    let since = crate::workspace::started_at(seat);
    let folder = folded(&seat.folder.display().to_string());
    let mut own = codex_files(&home.join("sessions")).into_iter().filter_map(|f| {
        let mut first = String::new();
        let file = std::fs::File::open(&f).ok()?;
        std::io::BufRead::read_line(&mut std::io::BufReader::new(file.take(MOST_INPUT)), &mut first).ok()?;
        let v: Value = serde_json::from_str(first.trim()).ok()?;
        let p = &v["payload"];
        let id = short(&p["id"]).filter(|id| crate::workspace::is_conversation_id(id))?;
        let its_own = seat.conversation.as_ref() == Some(&id)
            || since.is_some_and(|since| when(&v["timestamp"]).is_some_and(|began| began >= since));
        (v["type"] == "session_meta" && p["cwd"].as_str().is_some_and(|cwd| folded(cwd) == folder) && its_own)
            .then_some((id, f))
    });
    match (own.next(), own.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err(
            "Codex has begun more than one conversation in this folder since this one started, so whose is whose is not known"
                .into(),
        ),
        (None, _) if since.is_none() => Err(
            "Lillignode did not keep when this Codex started, so which conversation is its own is not known".into(),
        ),
        (None, _) => Err(
            "Codex has no session file for this conversation yet: it writes one after its first answer".into(),
        ),
    }
}

/// Whether a Codex seat's newest turn has ended with a command that never started, by its own
/// session file: the turn's last command item has no process and exit code -1 (Codex 0.177's
/// record of a command its sandbox could not start: "Failed to create unified exec process").
/// A command that ran, even one that failed, has a process. The turn's id, and Codex's own words
/// for why, cut short.
pub fn codex_unstarted(text: &str) -> Option<(String, String)> {
    let lines: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let event = |v: &Value, t: &str| v["type"] == "event_msg" && v["payload"]["type"] == t;
    let began = lines.iter().rposition(|v| event(v, "task_started"))?;
    let turn = &lines[began..];
    let ended = turn.iter().find(|v| event(v, "task_complete"))?;
    let last = turn
        .iter()
        .filter(|v| event(v, "item_completed") && v["payload"]["item"]["type"] == "CommandExecution")
        .map(|v| &v["payload"]["item"])
        .next_back()?;
    let never_started = last["process_id"].is_null() && last["exit_code"].as_i64() == Some(-1);
    let id = ended["payload"]["turn_id"].as_str().unwrap_or_default().to_string();
    let said: String = last["aggregated_output"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(200)
        .collect();
    never_started.then(|| (id, said.trim().to_string()))
}

/// The same, read from a seat's own session file.
pub fn codex_seat_unstarted(home: &Path, seat: &SavedAgent) -> Option<(String, String)> {
    let (_, file) = codex_session(home, seat).ok()?;
    codex_unstarted(&tail(&file)?)
}

/// The tokens a Codex seat's conversation has run: the
/// `total_token_usage.total_tokens` of the newest `token_count` line of its
/// own session file.
pub fn codex_tokens(home: &Path, seat: &SavedAgent) -> Result<u64, String> {
    let (_, file) = codex_session(home, seat)?;
    let text = tail(&file).ok_or_else(|| "Codex's session file could not be read".to_string())?;
    text.lines()
        .rev()
        .filter(|l| l.contains("\"token_count\"") && l.contains("\"total_token_usage\""))
        .find_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            (v["payload"]["type"] == "token_count")
                .then(|| v["payload"]["info"]["total_token_usage"]["total_tokens"].as_u64())?
        })
        .ok_or_else(|| "Codex has not counted this conversation's tokens yet".to_string())
}

/// The tokens a Grok Build conversation has run. Grok Build 2 counts in its
/// daemon log (`grok2_turn`); Grok Build 1 in its own `usage.json`, in the
/// folder named by the conversation's id, as `session.totalTokens`.
pub fn grok_tokens(home: &Path, id: &str) -> Result<u64, String> {
    if !crate::workspace::is_conversation_id(id) {
        return Err(NO_GROK_ID.into());
    }
    if is_grok2(home) {
        return grok2_turn(home, id).map(|t| t.used);
    }
    let sessions = home.join("sessions");
    let found = std::fs::read_dir(&sessions)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join(id).join("usage.json"))
        .find(|f| f.is_file())
        .ok_or_else(|| "Grok Build has written no usage for this conversation yet".to_string())?;
    let v: Value = serde_json::from_str(&std::fs::read_to_string(found).map_err(|e| e.to_string())?)
        .map_err(|_| "Grok Build's usage file was not in the shape Lillignode reads".to_string())?;
    v["session"]["totalTokens"]
        .as_u64()
        .ok_or_else(|| "Grok Build's usage file was not in the shape Lillignode reads".to_string())
}

/// What a program's own file for one conversation says of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// The model it runs, as its program's `--model` takes it; None before the first.
    pub model: Option<String>,
    /// Every token it has run, those read from a cache among them.
    pub tokens: u64,
}

/// The longest session file read.
const SESSION_MOST: u64 = 64 * 1024 * 1024;

/// Reads the Pi conversation `id` from the file Pi keeps it in:
/// `sessions/<its folder>/<when>_<id>.jsonl`, one entry a line. Err says why
/// there is nothing to read.
pub fn pi_session(home: &Path, id: &str) -> Result<Session, String> {
    if !crate::workspace::is_conversation_id(id) {
        return Err("Lillignode gave this Pi no conversation id".into());
    }
    let ending = format!("_{id}.jsonl");
    let folders = std::fs::read_dir(home.join("sessions")).into_iter().flatten().flatten();
    let file = folders
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .find(|f| f.file_name().to_string_lossy().ends_with(&ending))
        .ok_or("Pi has written nothing for this conversation yet: it does after its first answer")?;
    if file.metadata().is_ok_and(|m| m.len() > SESSION_MOST) {
        return Err("Pi's session file for this conversation is too long to read every few seconds".into());
    }
    let text = std::fs::read_to_string(file.path()).map_err(|_| "Pi's session file could not be read")?;
    let mut read = Session::default();
    // Most of a session is words and pictures, passed over unread.
    let figures = text.lines().filter(|l| l.contains("\"totalTokens\"") || l.contains("\"model_change\""));
    for entry in figures.filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        // An answer keeps its figures inside its message; other entries hold them themselves.
        let said = if entry["type"] == "message" { &entry["message"] } else { &entry };
        let model = said["model"].as_str().or(said["modelId"].as_str());
        // A side job's model ("usage") is not the one the conversation runs on.
        if let (Some(from), Some(model), false) = (said["provider"].as_str(), model, entry["type"] == "usage")
        {
            read.model = Some(format!("{from}/{model}"));
        }
        read.tokens += said["usage"]["totalTokens"].as_u64().unwrap_or(0);
    }
    Ok(read)
}

/// Reads the Copilot CLI conversation `id` from the record Copilot CLI keeps of
/// it, one event a line. Err says why there is nothing to read.
pub fn copilot_session(home: &Path, id: &str) -> Result<Session, String> {
    if !crate::workspace::is_conversation_id(id) {
        return Err("Lillignode gave this Copilot CLI no conversation id".into());
    }
    let file = home.join("session-state").join(id).join("events.jsonl");
    if file.metadata().is_ok_and(|m| m.len() > SESSION_MOST) {
        return Err("Copilot CLI's record of this conversation is too long to read every few seconds".into());
    }
    let text = std::fs::read_to_string(file).map_err(|_| {
        "Copilot CLI has written nothing for this conversation yet: it does after its first message"
    })?;
    let mut read = Session::default();
    // Most of a record is words and what commands printed, passed over unread.
    let figures = ["\"session.start\"", "\"session.model_change\"", "\"session.usage_record\""];
    let lines = text.lines().filter(|l| figures.iter().any(|f| l.contains(f)));
    for event in lines.filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let data = &event["data"];
        let named = match event["type"].as_str() {
            Some("session.start") => &data["selectedModel"],
            Some("session.model_change") => &data["newModel"],
            Some("session.usage_record") => {
                // What it read from a cache is counted in its input.
                let count = |of: &str| data["usage"][of].as_u64().unwrap_or(0);
                read.tokens += count("inputTokens") + count("outputTokens");
                continue;
            }
            _ => continue,
        };
        read.model = named.as_str().map(String::from).or(read.model);
    }
    Ok(read)
}

/// Reads the Qwen Code conversation `id` from the file Qwen Code keeps it in:
/// `projects/<its folder>/chats/<id>.jsonl`, one entry a line. Err says why
/// there is nothing to read.
pub fn qwen_session(home: &Path, id: &str) -> Result<Session, String> {
    if !crate::workspace::is_conversation_id(id) {
        return Err("Lillignode gave this Qwen Code no conversation id".into());
    }
    let file = std::fs::read_dir(home.join("projects"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("chats").join(format!("{id}.jsonl")))
        .find(|f| f.is_file())
        .ok_or("Qwen Code has written nothing for this conversation yet: it does after its first message")?;
    if file.metadata().is_ok_and(|m| m.len() > SESSION_MOST) {
        return Err("Qwen Code's record of this conversation is too long to read every few seconds".into());
    }
    let text = std::fs::read_to_string(file).map_err(|_| "Qwen Code's record could not be read")?;
    let mut read = Session::default();
    // Most of a record is words and what commands printed, passed over unread.
    let answers = text.lines().filter(|l| l.contains("\"usageMetadata\""));
    for entry in answers.filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if entry["type"] == "assistant" {
            read.model = entry["model"].as_str().map(String::from).or(read.model);
            read.tokens += entry["usageMetadata"]["totalTokenCount"].as_u64().unwrap_or(0);
        }
    }
    Ok(read)
}

/// Reads what the add-on of an OpenCode seat keeps of its conversation
/// (`src/opencode-add-on.js`). Err says why there is nothing to read.
pub fn opencode_session(kit: &Path, seat: &SavedAgent) -> Result<Session, String> {
    let id = crate::abilities::opencode_id(seat.conversation.as_deref().unwrap_or_default());
    let file = crate::connector::opencode_figures(kit, &crate::workspace::seat_of(seat));
    let said = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    // The file may still be of an earlier conversation in the same seat.
    let said = said
        .filter(|s| s["conversation"] == id.as_str())
        .ok_or("nothing is known of this OpenCode's conversation yet: it is after its first answer")?;
    let (model, tokens) = (&said["model"], &said["tokens"]);
    let counted = [
        &tokens["input"],
        &tokens["output"],
        &tokens["reasoning"],
        &tokens["cache"]["read"],
        &tokens["cache"]["write"],
    ];
    Ok(Session {
        model: model["providerID"].as_str().zip(model["id"].as_str()).map(|(from, m)| format!("{from}/{m}")),
        tokens: counted.iter().filter_map(|n| n.as_u64()).sum(),
    })
}

/// The conversation an Antigravity or a Kimi Code seat is on. Neither can be
/// given an id: it is the one conversation in the seat's folder that something
/// was said in since the seat was started, or, where there is none, the one it
/// was asked to continue. With more than one, whose is whose is not known.
/// `shared`: another agent of its kind has the same folder.
pub fn found_conversation(
    home: &Path,
    kind_name: &str,
    seat: &SavedAgent,
    shared: bool,
) -> Result<String, String> {
    if shared {
        return Err(format!(
            "another {kind_name} works in this folder, so whose conversation is whose is not known"
        ));
    }
    let since = crate::workspace::started_at(seat).ok_or_else(|| {
        format!("Lillignode did not keep when this {kind_name} started, so which conversation is its own is not known")
    })?;
    let folder = folded(&seat.folder.display().to_string());
    let mut ids = match kind_name {
        "Kimi Code" => kimi_conversations(home, &folder, since),
        _ => antigravity_conversations(home, &folder, since),
    };
    ids.sort();
    ids.dedup();
    match (ids.pop(), ids.is_empty()) {
        (Some(id), true) => Ok(id),
        (Some(_), false) => Err(format!("this {kind_name} has had more than one conversation in this folder since it started, so which it is on is not known")),
        (None, _) => seat.conversation.clone().ok_or_else(|| format!("nothing has been said to this {kind_name} yet")),
    }
}

/// What the conversation of such a seat says of itself.
pub fn found_session(
    home: &Path,
    kind_name: &str,
    seat: &SavedAgent,
    shared: bool,
) -> Result<Session, String> {
    let id = found_conversation(home, kind_name, seat, shared)?;
    match kind_name {
        "Kimi Code" => kimi_session(home, &id),
        _ => antigravity_session(home, &id),
    }
}

/// Antigravity writes each message's conversation in its `history.jsonl`,
/// with the folder it was sent in.
fn antigravity_conversations(home: &Path, folder: &str, since: u64) -> Vec<String> {
    let history = tail(&home.join("antigravity-cli").join("history.jsonl")).unwrap_or_default();
    history
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| when(&v["timestamp"]).is_some_and(|at| at >= since))
        .filter(|v| v["workspace"].as_str().is_some_and(|at| folded(at) == folder))
        .filter_map(|v| v["conversationId"].as_str().map(String::from))
        .filter(|id| crate::workspace::is_conversation_id(id))
        .collect()
}

/// Kimi Code lists its conversations in `session_index.jsonl`, each with its
/// folder and where it is kept: (its id, its folder, where it is kept).
fn kimi_index(home: &Path) -> Vec<(String, String, PathBuf)> {
    let index = tail(&home.join("session_index.jsonl")).unwrap_or_default();
    let read = |l: &str| {
        let v: Value = serde_json::from_str(l).ok()?;
        let id = crate::abilities::from_kimi_id(v["sessionId"].as_str()?)?;
        Some((id, folded(v["workDir"].as_str()?), PathBuf::from(v["sessionDir"].as_str()?)))
    };
    index.lines().filter_map(read).collect()
}

/// A Kimi Code conversation's own `state.json` says when it last went on.
fn kimi_conversations(home: &Path, folder: &str, since: u64) -> Vec<String> {
    let went_on = |dir: &Path| {
        let state = std::fs::read_to_string(dir.join("state.json")).ok()?;
        when(&serde_json::from_str::<Value>(&state).ok()?["updatedAt"])
    };
    kimi_index(home)
        .into_iter()
        .filter(|(_, at, dir)| at == folder && went_on(dir).is_some_and(|at| at >= since))
        .map(|(id, ..)| id)
        .collect()
}

/// Reads the Kimi Code conversation `id` from its own record, one entry a
/// line. Err says why there is nothing to read.
pub fn kimi_session(home: &Path, id: &str) -> Result<Session, String> {
    let listed = kimi_index(home).into_iter().rev().find(|(listed, ..)| listed == id);
    let (.., dir) = listed.ok_or("Kimi Code's list of conversations does not have this one")?;
    let file = dir.join("agents").join("main").join("wire.jsonl");
    if file.metadata().is_ok_and(|m| m.len() > SESSION_MOST) {
        return Err("Kimi Code's record of this conversation is too long to read every few seconds".into());
    }
    let text = std::fs::read_to_string(file)
        .map_err(|_| "Kimi Code has written no record of this conversation yet")?;
    let mut read = Session::default();
    // The other entries are words, passed over unread.
    let answers = text.lines().filter(|l| l.contains("\"usage.record\"") || l.contains("\"turn.ended\""));
    for entry in answers.filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let model = match entry["type"].as_str() {
            Some("usage.record") => {
                let counted = ["inputOther", "output", "inputCacheRead", "inputCacheCreation"];
                read.tokens += counted.iter().filter_map(|k| entry["usage"][k].as_u64()).sum::<u64>();
                // The name it takes a model by. One set by its environment has none: "__kimi_env_model__".
                entry["model"].as_str().filter(|m| !m.starts_with("__"))
            }
            Some("turn.ended") if read.model.is_none() => entry["replyModel"]["model"].as_str(),
            _ => None,
        };
        read.model = model.map(String::from).or(read.model);
    }
    Ok(read)
}

/// Reads the Antigravity conversation `id` from its own transcript, one step a
/// line. Err says why there is nothing to read.
pub fn antigravity_session(home: &Path, id: &str) -> Result<Session, String> {
    let file = home.join("antigravity-cli/brain").join(id).join(".system_generated/logs/transcript.jsonl");
    if file.metadata().is_ok_and(|m| m.len() > SESSION_MOST) {
        return Err(
            "Antigravity's transcript of this conversation is too long to read every few seconds".into()
        );
    }
    let text = std::fs::read_to_string(file)
        .map_err(|_| "Antigravity has written no transcript of this conversation yet")?;
    let mut read = Session::default();
    // The other steps are words, passed over unread.
    let answers = text.lines().filter(|l| l.contains("\"output_tokens\""));
    for step in
        answers.filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|s| s["source"] == "MODEL")
    {
        read.model = step["model"].as_str().map(String::from).or(read.model);
        let counted = ["input_tokens", "cache_read_tokens", "output_tokens"];
        read.tokens += counted.iter().filter_map(|k| step[k].as_u64()).sum::<u64>();
    }
    Ok(read)
}

/// The model Grok Build 1 last said it runs: its log's newest
/// `model changed` line, which it writes when it starts and on a change.
/// A line from before `since`, when the seat started, is not its own.
pub fn grok_model(home: &Path, since: Option<u64>) -> Option<String> {
    if is_grok2(home) {
        return None;
    }
    tail(&home.join("logs").join("unified.jsonl"))?
        .lines()
        .rev()
        .filter(|l| l.contains("\"model changed\""))
        .find_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            (v["msg"] == "model changed" && when(&v["ts"])? >= since?).then(|| short(&v["ctx"]["model"]))?
        })
}

/// Why a Grok Build seat's files cannot be found.
pub const NO_GROK_ID: &str = "Lillignode gave this Grok Build no conversation id";

/// What Grok Build 2 last counted for one conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct GrokTurn {
    /// Its model, as it names it ("grok-4.7").
    pub model: String,
    /// The tokens its conversation holds now.
    pub used: u64,
    /// Its context window, in tokens.
    pub window: u64,
}

/// How many of Grok Build 2's newest daemon logs are looked in.
const GROK_LOGS: usize = 24;

/// The longest of them that is read: each is read whole or not at all.
const GROK_LOG_MOST: u64 = 16 * 1024 * 1024;

/// What Grok Build 2 writes before an id that is not a conversation's: a
/// request's, a turn's, or a tool call's and the file of what it answered.
const NOT_CONVERSATIONS: [&str; 8] =
    ["requestId", "RequestId", "reqId", "turnId", "generationUUID", "\"call", "nfc", "agent-tools"];

/// The conversations a Grok Build 2 daemon log may serve: every id in it,
/// however it is written, but those only ever named as something else.
fn named_conversations(text: &str) -> std::collections::BTreeSet<String> {
    text.match_indices('-')
        .filter_map(|(dash, _)| {
            let at = dash.checked_sub(8)?;
            let id = text.get(at..at + 36)?.to_lowercase();
            let before = text[..at].trim_end_matches(['"', ':', ' ', '=', '\\', '/', '-', '_']);
            (crate::workspace::is_conversation_id(&id)
                && !NOT_CONVERSATIONS.iter().any(|mark| before.ends_with(mark)))
            .then_some(id)
        })
        .collect()
}

/// Whether Grok Build 2 runs here: it keeps a folder of its own for its
/// daemon. Grok Build 1's files stay beside it after an upgrade, and none
/// of their figures is then current.
pub fn is_grok2(home: &Path) -> bool {
    home.join("agent-host").is_dir()
}

/// Grok Build 2's newest token line for conversation `id`: in the newest
/// of its daemon logs (`<home>/agent-host/daemon-logs`) that names that
/// conversation. Its token lines name none, so a log that may serve another
/// too, or is too long to read whole, gives nothing.
pub fn grok2_turn(home: &Path, id: &str) -> Result<GrokTurn, String> {
    if !crate::workspace::is_conversation_id(id) {
        return Err(NO_GROK_ID.into());
    }
    let dir = home.join("agent-host").join("daemon-logs");
    let mut logs: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), e.path()))
        .filter(|(_, p)| p.extension().is_some_and(|x| x == "log"))
        .collect();
    logs.sort_by_key(|l| std::cmp::Reverse(l.0));
    for (_, log) in logs.into_iter().take(GROK_LOGS) {
        if std::fs::metadata(&log).map_or(true, |m| m.len() > GROK_LOG_MOST) {
            return Err("Grok Build's newest log is too long to tell whose count is whose".into());
        }
        let Ok(bytes) = std::fs::read(&log) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        let named = named_conversations(&text);
        if !named.contains(id) {
            continue;
        }
        if named.len() > 1 {
            return Err(
                "Grok Build's log for this conversation may also serve another, so which figures are its own is not known"
                    .into(),
            );
        }
        let counted = || text.lines().rev().filter(|l| l.contains("Setting token details"));
        let turn = counted().find_map(|l| {
            let v: Value = serde_json::from_str(&l[l.find('{')?..]).ok()?;
            Some(GrokTurn {
                model: short(&v["modelName"])?,
                used: v["usedTokens"].as_u64()?,
                window: v["maxTokens"].as_u64()?,
            })
        });
        return turn.ok_or_else(|| {
            if counted().next().is_some() {
                return "Grok Build's log was not in the shape Lillignode reads".into();
            }
            "Grok Build has not counted this conversation's tokens yet: it does after its first answer".into()
        });
    }
    Err("Grok Build has written nothing for this conversation yet: it does after its first answer".into())
}

/// The newest part of Grok Build 2's own log, if it has been written to
/// since `seen`, with when that was. Every Grok Build 2 of this home writes
/// this one file.
pub fn grok2_log(home: &Path, seen: Option<SystemTime>) -> Option<(SystemTime, String)> {
    let log = home.join("logs").join("unified.jsonl");
    let at = std::fs::metadata(&log).and_then(|m| m.modified()).ok()?;
    if seen == Some(at) || !is_grok2(home) {
        return None;
    }
    Some((at, tail(&log)?))
}

/// What Grok Build 2 wrote of its turns: whether the program that opened
/// conversation `id` since `since` works now or has ended its turn, and when
/// it wrote that. Each turn has one line at its start and one at its end. A
/// conversation begun inside that same program is the same seat's. None when
/// it wrote of no turn.
pub fn grok2_status(log: &str, id: &str, since: u64) -> Option<(String, AgentStatus)> {
    const TURN: &str = "agent-host live turn ";
    let lines: Vec<Value> = log
        .lines()
        .filter(|l| l.contains(id) || l.contains(TURN))
        .filter_map(|l| serde_json::from_str(l).ok())
        .filter(|v: &Value| when(&v["ts"]).is_some_and(|at| at >= since))
        .collect();
    let program = lines.iter().rev().find(|v| v["sid"] == id)?["pid"].as_u64()?;
    let mut turns: Vec<(&str, &str, &Value)> = lines
        .iter()
        .filter(|v| v["pid"] == program)
        .filter_map(|v| Some((v["ts"].as_str()?, v["msg"].as_str()?.strip_prefix(TURN)?, v)))
        .filter(|(_, what, _)| matches!(*what, "started" | "settled"))
        .collect();
    // Its lines are not always written in the order of their times.
    turns.sort_by_key(|(at, ..)| *at);
    let mut working = std::collections::HashSet::new();
    for (_, what, v) in &turns {
        match *what {
            "started" => working.insert(v["sid"].as_str()),
            _ => working.remove(&v["sid"].as_str()),
        };
    }
    let (at, _, last) = turns.last()?;
    let status = match last["ctx"]["outcome"].as_str() {
        _ if !working.is_empty() => AgentStatus::Working,
        Some("Completed") => AgentStatus::Done,
        // Stopped or failed: it waits, and nothing was finished.
        _ => AgentStatus::Idle,
    };
    Some((at.to_string(), status))
}

/// The model Codex shows on its own last lines for `folder`:
/// "GPT-6.2-Sol default \u{b7} C:\\work", the words after the model (its
/// reasoning effort, a speed) dropped. The folder may be written from the
/// home folder (`~`) or shortened around "\u{2026}", and more may follow it.
/// With no such line, the newest "Model changed to gpt-6-luna medium" it
/// writes when the person picks another model in its own /model.
pub fn codex_screen_model(screen: &str, folder: &Path) -> Option<String> {
    let want = [folder.display().to_string(), crate::agent_settings::shown_path(folder)].map(|f| folded(&f));
    let is_folder = |shown: &str| {
        let shown = folded(shown);
        want.iter().any(|w| match shown.split_once('\u{2026}') {
            Some((head, tail)) => w.len() > shown.len() && w.starts_with(head) && w.ends_with(tail),
            None => *w == shown,
        })
    };
    let model = |w: &str| (w.len() <= 60).then(|| w.to_string());
    screen.lines().rev().find_map(|l| {
        let l = l.trim();
        // Codex's own notice is the model and its effort word, no more; a reply
        // of its that begins the same way says more, and is not read.
        if let Some(rest) = l.strip_prefix("\u{2022} Model changed to ") {
            return match rest.split_whitespace().collect::<Vec<_>>()[..] {
                [m] | [m, "minimal" | "low" | "medium" | "high" | "xhigh"] => model(m),
                _ => None,
            };
        }
        let mut parts = l.split(" \u{b7} ");
        let (left, right) = (parts.next()?, parts.next()?);
        // Its footer's left part is the model, its effort and its speed: at most three words.
        let words: Vec<&str> = left.split_whitespace().collect();
        words.first().filter(|_| words.len() <= 3 && is_folder(right)).and_then(|m| model(m))
    })
}

/// The model Grok Build shows on the bottom edge of its message box, from
/// its start on: "Grok 4.7" from
/// "\u{2570}\u{2500}\u{2500} Grok 4.7 (high) \u{b7} always-approve \u{2500}\u{256f}". The effort in
/// brackets and the mode after it are dropped. Its message box is the lowest
/// box on the screen, and the only one that opens with a prompt sign.
pub fn grok_screen_model(screen: &str) -> Option<String> {
    let mut up = screen.lines().rev().map(str::trim);
    let edge = up.find_map(|l| l.strip_prefix('\u{2570}')?.strip_suffix('\u{256f}'))?;
    let first = up.map_while(|l| l.strip_prefix('\u{2502}')).last()?.trim_start();
    if !first.starts_with(['>', '\u{276f}']) {
        return None;
    }
    let words = edge.trim_matches('\u{2500}').trim();
    let name = words.split(" \u{b7} ").next()?;
    let name = name.split_once(" (").map_or(name, |(n, _)| n).trim();
    (!name.is_empty() && name.len() <= 60 && !name.contains('\u{2500}')).then(|| name.to_string())
}

// ---------- Grok Build: its log ----------

/// Grok Build's plan: the newest `billing: fetched credits config` line in
/// `<home>/logs/unified.jsonl`. Only `creditUsagePercent` and
/// `currentPeriod` are read; any other shape is Unknown.
pub fn grok_plan(home: &Path) -> Plan {
    // Before any older line: Grok Build 2 writes no plan figure to a log.
    if is_grok2(home) {
        return Plan::Unknown(
            "Grok Build 2 does not write its plan's use where Lillignode can read it: /usage in its pane shows it"
                .into(),
        );
    }
    let log = home.join("logs").join("unified.jsonl");
    let Some(text) = tail(&log) else {
        return Plan::Unknown("Grok Build has no log here, so it has not reported its plan".into());
    };
    let found = text.lines().rev().filter(|l| l.contains("billing: fetched credits config")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        (v["msg"] == "billing: fetched credits config").then_some(v)
    });
    let Some(v) = found else {
        return Plan::Unknown(
            "Grok Build's log holds no plan figure yet: it writes one when it starts and after each turn"
                .into(),
        );
    };
    let config = &v["ctx"]["config"];
    let (Some(used), Some(as_of)) = (percent(&config["creditUsagePercent"]), when(&v["ts"])) else {
        return Plan::Unknown("Grok Build's log line was not in the shape Lillignode reads".into());
    };
    let period = &config["currentPeriod"];
    let name = match period["type"].as_str() {
        Some("USAGE_PERIOD_TYPE_WEEKLY") => "week",
        Some("USAGE_PERIOD_TYPE_MONTHLY") => "month",
        _ => "period",
    };
    Plan::Read {
        windows: vec![Window { name: name.into(), used_percent: used, resets_at: when(&period["end"]) }],
        as_of,
        read_from: "Grok Build's own log (a log line, which a new Grok Build may change)".into(),
        tier: short(&v["ctx"]["subscriptionTier"]),
    }
}

/// An agent program's own folder: `var`, else `~/<dir>`.
pub fn own_home(var: &str, dir: &str) -> PathBuf {
    std::env::var_os(var)
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::agent_settings::home().join(dir))
}

// ---------- The hub's tabs ----------

/// Where the order the person put the hub's tabs in is kept, in
/// Lillignode's own folder.
const TABS_FILE: &str = "hub-tabs.json";

/// The programs' names in the order the person put their tabs; empty when
/// they have not been moved, or the file does not say.
pub fn tab_order(folder: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(folder.join(TABS_FILE)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Keeps the order, or says why it was not kept.
pub fn keep_tab_order(folder: &Path, order: &[String]) -> Result<(), String> {
    if order.len() > 50
        || order.iter().any(|n| n.is_empty() || n.len() > 80 || n.chars().any(char::is_control))
    {
        return Err("Their order was not one the hub gives, so it was not kept.".into());
    }
    let text = serde_json::to_string(order).map_err(|e| e.to_string())?;
    crate::private::write_whole(folder, TABS_FILE, &text).map_err(|e| {
        format!("Their order could not be kept ({e}), so the next start has the order from before.")
    })
}

// ---------- Inventory ----------

/// Every section of an agent's inventory, in the same order for every
/// kind: those its row lists are read from its own files, the others say
/// Lillignode does not know where it keeps them.
/// `keeps` is Lillignode's own folder, where a skill turned off may be held.
pub fn inventory(row: &crate::abilities::Kind, folder: &Path, keeps: Option<&Path>) -> Inventory {
    inventory_in(row, folder, row.home(), keeps)
}

/// The same, with its own folder given: tests give a throwaway one.
fn inventory_in(
    row: &crate::abilities::Kind,
    folder: &Path,
    own: Option<PathBuf>,
    keeps: Option<&Path>,
) -> Inventory {
    use crate::agent_settings as s;
    let kind_name = row.name;
    let named = |list: Vec<s::Named>| {
        list.into_iter()
            .map(|n| Item {
                waits_for_trust: n.waits_for_trust,
                ..Item::new(n.name, n.whose.to_string(), n.what)
            })
            .collect()
    };
    let read = |id: &str| -> Result<Vec<Item>, Option<String>> {
        let not_known = || Some(format!("Lillignode does not know where {kind_name} keeps its {id}"));
        if !row.inventory.iter().any(|(i, _)| *i == id) {
            return Err(not_known());
        }
        match (id, own.as_deref()) {
            ("plugins", Some(own)) if kind_name == "Grok Build" => Ok(named(s::grok_plugins(folder, own))),
            ("plugins", Some(own)) if kind_name == "Pi" => Ok(named(s::pi_plugins(folder, own))),
            ("plugins", Some(own)) if kind_name == "Antigravity" => {
                Ok(named(s::antigravity_plugins(folder, own)))
            }
            ("plugins", Some(own)) if kind_name == "OpenCode" => Ok(named(s::opencode_plugins(folder, own))),
            ("plugins", Some(own)) if kind_name == "Copilot CLI" => Ok(named(s::copilot_plugins(own))),
            ("plugins", Some(own)) if kind_name == "Qwen Code" => Ok(named(s::qwen_extensions(folder, own))),
            ("plugins", Some(own)) if kind_name == "Kimi Code" => Ok(named(s::kimi_plugins(own))),
            ("plugins", Some(own)) => Ok(match kind_name {
                "Codex" => s::codex_plugins(own),
                _ => s::claude_plugins(own),
            }
            .into_iter()
            .map(|(name, state)| Item::new(name, "its own folder".into(), state.into()))
            .collect()),
            ("skills", own) => {
                Ok(crate::skill_files::list(crate::skill_files::Seat { kind: kind_name, folder, own, keeps })
                    .into_iter()
                    .map(|k| Item {
                        id: Some(k.id),
                        off: k.off,
                        ..Item::new(k.name, k.whose.into(), String::new())
                    })
                    .collect())
            }
            ("hooks", Some(own)) => Ok(named(s::hooks(kind_name, folder, own))),
            ("tasks", own) => Ok(named(s::tasks(kind_name, folder, own.unwrap_or(Path::new(""))))),
            ("servers", own) => match (kind_name, own) {
                // Read from the own folder given, as the other sections are.
                ("Grok Build", Some(own)) => s::grok(own, folder),
                ("Pi", Some(own)) => s::pi_servers(own, folder),
                ("Antigravity", Some(own)) => s::antigravity_servers(own, folder),
                ("OpenCode", Some(own)) => s::opencode_servers(own, folder),
                ("Copilot CLI", Some(own)) => s::copilot_servers(own, folder),
                ("Qwen Code", Some(own)) => s::qwen_servers(own, folder),
                ("Kimi Code", Some(own)) => s::kimi_servers(own, folder),
                _ => s::own_servers(kind_name, folder),
            }
            .map(|list| {
                list.into_iter()
                    .map(|v| Item {
                        waits_for_trust: v.state == "waits for your approval",
                        ..Item::new(v.name, v.scope, format!("{} \u{b7} {}", v.state, v.program))
                    })
                    .collect()
            })
            .map_err(Some),
            _ => Err(not_known()),
        }
    };
    crate::abilities::SECTIONS
        .iter()
        .map(|&(id, title, read_from)| {
            let none_of_its_own = crate::abilities::none_of_its_own(kind_name, id);
            let kept_unread = crate::abilities::kept_unread(kind_name, id);
            let (items, problem) = match read(id) {
                Ok(items) => (items, None),
                // A kind it has none of is not a gap in what Lillignode reads.
                Err(_) if none_of_its_own.is_some() => (Vec::new(), None),
                Err(problem) => (Vec::new(), problem),
            };
            Section { id, title, items, read_from, problem, none_of_its_own, kept_unread }
        })
        .collect()
}

// ---------- As the page reads it ----------

fn plan_json(p: &VendorPlan) -> Value {
    match &p.plan {
        Plan::Read { windows, as_of, read_from, tier } => json!({
            "vendor": p.vendor, "kind_name": p.kind_name, "known": true,
            "windows": windows.iter().map(|w| json!({
                "name": w.name,
                "used_percent": w.used_percent,
                "left_percent": (100.0 - w.used_percent).max(0.0),
                "resets_at": w.resets_at.map(|t| t.saturating_mul(1000)),
            })).collect::<Vec<_>>(),
            "as_of": as_of.saturating_mul(1000), "read_from": read_from, "tier": tier,
        }),
        Plan::Unknown(why) => json!({
            "vendor": p.vendor, "kind_name": p.kind_name, "known": false, "why": why,
        }),
    }
}

/// The hub as the page reads it. Times are milliseconds since 1970.
pub fn to_json(hub: &HubCopy) -> Value {
    json!({
        "read_at": hub.read_at.saturating_mul(1000),
        "plans": hub.plans.iter().map(plan_json).collect::<Vec<_>>(),
        "projects": hub.projects.iter().map(|p| json!({
            "folder": p.folder_shown,
            "agents": p.agents.iter().map(|a| json!({
                "agent": a.agent, "name": a.name, "kind_name": a.kind_name,
                "tokens": a.tokens.as_ref().ok(), "why": a.tokens.as_ref().err(),
                "read_from": a.read_from, "dollars": a.dollars,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "inventories": hub.inventories.iter().map(|(agent, inv)| json!({
            "agent": agent,
            "sections": inv.iter().map(|s| json!({
                "id": s.id, "title": s.title, "read_from": s.read_from, "problem": s.problem,
                "state": s.state(), "none_of_its_own": s.none_of_its_own, "kept_unread": s.kept_unread,
                "count": s.problem.is_none().then_some(s.items.len()),
                "items": s.items.iter().map(|i| json!({
                    "name": i.name, "whose": i.whose, "what": i.what, "tag": i.tag,
                    "id": i.id, "waits_for_trust": i.waits_for_trust, "off": i.off,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-hub-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn at(s: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(s)
    }

    #[test]
    fn times_in_rfc3339_are_read_and_others_are_not() {
        assert_eq!(rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(rfc3339("2026-12-06T17:56:18.583+00:00"), Some(1_796_579_778));
        assert_eq!(rfc3339("2026-12-06T18:56:18+01:00"), Some(1_796_579_778));
        assert_eq!(rfc3339("2026-12-06T21:46:54.221Z"), Some(1_796_593_614));
        for bad in [
            "",
            "2026-12-06",
            "2026-13-06T00:00:00Z",
            "2026-12-06 17:56:18Z",
            "2026-12-06T17:56:18",
            "yesterday",
        ] {
            assert_eq!(rfc3339(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_status_line_keeps_the_model_and_windows_and_drops_the_rest() {
        let input = r#"{"session_id":"s","cwd":"C:\\w","transcript_path":"t","cost":{"total_cost_usd":1.5},
            "model":{"id":"claude-haiku-5-5","display_name":"Haiku 5.5"},
            "rate_limits":{"five_hour":{"used_percentage":23,"resets_at":1796600000},
                           "seven_day":{"used_percentage":41.5,"resets_at":"2026-12-10T00:00:00Z"}}}"#;
        let s = read_status_input(input, at(100)).unwrap();
        assert_eq!(s.model_id.as_deref(), Some("claude-haiku-5-5"));
        assert_eq!(s.model_name.as_deref(), Some("Haiku 5.5"));
        assert_eq!(s.windows.len(), 2);
        assert_eq!(
            s.windows[0],
            Window { name: "5 hours".into(), used_percent: 23.0, resets_at: Some(1_796_600_000) }
        );
        assert_eq!(s.windows[1].resets_at, rfc3339("2026-12-10T00:00:00Z"));
        assert_eq!(status_words(&s), "Haiku 5.5 \u{b7} 5 hours: 23% used \u{b7} 7 days: 42% used");
        // A share out of range, or not a number, is not a window.
        let odd =
            r#"{"rate_limits":{"five_hour":{"used_percentage":140},"seven_day":{"used_percentage":"9"}}}"#;
        assert!(read_status_input(odd, at(1)).unwrap().windows.is_empty());
        assert!(read_status_input("not json", at(1)).is_none());
    }

    #[test]
    fn the_status_line_command_keeps_a_record_and_the_last_windows() {
        let dir = temp("line");
        let file = dir.join("status-line-x.json");
        let first = r#"{"model":{"id":"opus","display_name":"Opus 5.5"},"rate_limits":{"five_hour":{"used_percentage":10,"resets_at":500}}}"#;
        let words = status_line_command(&file, &mut first.as_bytes(), at(100));
        assert_eq!(words, "Opus 5.5 \u{b7} 5 hours: 10% used");
        // The model changed and no windows came this time: the model is new,
        // the windows and their time are the last ones given.
        let second = r#"{"model":{"id":"claude-haiku-5-5","display_name":"Haiku 5.5"}}"#;
        status_line_command(&file, &mut second.as_bytes(), at(200));
        let kept = read_status_file(&file).unwrap();
        assert_eq!(kept.model_id.as_deref(), Some("claude-haiku-5-5"));
        assert_eq!((kept.at, kept.windows.len()), (100, 1));
        assert_eq!(
            claude_plan(std::slice::from_ref(&file)),
            Plan::Read {
                windows: kept.windows.clone(),
                as_of: 100,
                read_from: "Claude Code's status line, in a seat Lillignode started".into(),
                tier: None
            }
        );
        assert!(matches!(claude_plan(&[]), Plan::Unknown(_)));
        assert!(matches!(claude_plan(&[dir.join("none.json")]), Plan::Unknown(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_settings_for_a_seat_name_the_command_and_its_file() {
        let dir = temp("settings");
        let file =
            status_line_settings(Path::new(r"C:\Program Files\L\lillignode.exe"), &dir, "cc (work)").unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let command = v["statusLine"]["command"].as_str().unwrap();
        assert!(
            command.starts_with("\"C:/Program Files/L/lillignode.exe\" status-line --file \""),
            "{command}"
        );
        assert!(command.ends_with(&format!(
            "{}\"",
            status_line_file(&dir, "cc (work)").display().to_string().replace('\\', "/")
        )));
        assert_eq!(v["statusLine"]["type"], "command");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The lines of a Codex turn as Codex 0.177 records them, with only what is read kept.
    fn codex_turn(commands: &[&str], ended: bool) -> String {
        let mut lines = vec![
            r#"{"type":"session_meta","payload":{"id":"01a2","cwd":"C:\\w"}}"#.to_string(),
            r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}"#.to_string(),
        ];
        for c in commands {
            lines.push(format!(r#"{{"type":"event_msg","payload":{{"type":"item_completed","turn_id":"t1","item":{{"type":"CommandExecution",{c}}}}}}}"#));
        }
        if ended {
            lines.push(r#"{"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"I could not run it."}}"#.into());
        }
        lines.join("\n") + "\n"
    }

    #[test]
    fn a_codex_turn_that_ended_with_a_command_that_never_started_is_found_in_its_record() {
        let never = r#""source":"unified_exec_startup","status":"failed","aggregated_output":"Failed to create unified exec process: orchestrator_helper_launch_canceled: ShellExecuteExW failed to launch setup helper: 1223","exit_code":-1"#;
        let ran = r#""process_id":"46627","source":"unified_exec_startup","status":"failed","aggregated_output":"Access is denied.","exit_code":1"#;
        let found = codex_unstarted(&codex_turn(&[never, never], true));
        assert_eq!(found.as_ref().map(|(id, _)| id.as_str()), Some("t1"));
        assert!(found.unwrap().1.starts_with("Failed to create unified exec process"));
        // Still working on it: not yet.
        assert_eq!(codex_unstarted(&codex_turn(&[never], false)), None);
        // A command that ran, though it failed, is not one that never started.
        assert_eq!(codex_unstarted(&codex_turn(&[ran], true)), None);
        // A later command that started: the turn could run commands after all.
        assert_eq!(codex_unstarted(&codex_turn(&[never, ran], true)), None);
        // A turn with no command at all.
        assert_eq!(codex_unstarted(&codex_turn(&[], true)), None);
        // A newer turn that ran its command: the older one no longer counts.
        let older = codex_turn(&[never], true);
        let newer = codex_turn(&[ran], true).replace("t1", "t2");
        assert_eq!(codex_unstarted(&(older + &newer)), None);
    }

    #[test]
    fn codex_is_read_from_its_newest_session_line() {
        let home = temp("codex");
        assert!(matches!(codex_plan(&home), Plan::Unknown(_)));
        let day = home.join("sessions").join("2026").join("12").join("06");
        std::fs::create_dir_all(&day).unwrap();
        let line = |ts: &str, used: f64| {
            format!(
                r#"{{"timestamp":"{ts}","type":"event_msg","payload":{{"type":"token_count","info":{{}},"rate_limits":{{"limit_id":"codex","primary":{{"used_percent":{used},"window_minutes":300,"resets_at":1796598568}},"secondary":{{"used_percent":1.0,"window_minutes":10080,"resets_at":1796963019}},"plan_type":"plus"}}}}}}"#
            )
        };
        let meta = r#"{"timestamp":"2026-12-06T21:46:46.477Z","type":"session_meta","payload":{"id":"x"}}"#;
        let text = format!(
            "{meta}\n{}\n{}\nnot json\n",
            line("2026-12-06T21:46:50.000Z", 1.0),
            line("2026-12-06T21:46:54.221Z", 2.0)
        );
        std::fs::write(day.join("rollout-2026-12-06T15-46-13-a.jsonl"), text).unwrap();
        match codex_plan(&home) {
            Plan::Read { windows, as_of, tier, .. } => {
                assert_eq!(as_of, 1_796_593_614);
                assert_eq!(tier.as_deref(), Some("plus"));
                assert_eq!(
                    windows[0],
                    Window { name: "5 hours".into(), used_percent: 2.0, resets_at: Some(1_796_598_568) }
                );
                assert_eq!(windows[1].name, "7 days");
            }
            other => panic!("{other:?}"),
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn grok_is_read_from_its_log_strictly() {
        let home = temp("grok");
        assert!(matches!(grok_plan(&home), Plan::Unknown(_)));
        std::fs::create_dir_all(home.join("logs")).unwrap();
        let good = r#"{"ts":"2026-12-05T18:43:56.332Z","msg":"billing: fetched credits config","ctx":{"config":{"creditUsagePercent":93.0,"currentPeriod":{"type":"USAGE_PERIOD_TYPE_WEEKLY","start":"2026-11-29T17:56:18.583+00:00","end":"2026-12-06T17:56:18.583+00:00"}},"subscriptionTier":"SuperGrok"}}"#;
        let other = r#"{"ts":"2026-12-05T18:44:00.000Z","msg":"turn.complete"}"#;
        std::fs::write(home.join("logs").join("unified.jsonl"), format!("{good}\n{other}\n")).unwrap();
        match grok_plan(&home) {
            Plan::Read { windows, as_of, tier, .. } => {
                assert_eq!(as_of, rfc3339("2026-12-05T18:43:56.332Z").unwrap());
                assert_eq!(tier.as_deref(), Some("SuperGrok"));
                assert_eq!(
                    windows,
                    vec![Window { name: "week".into(), used_percent: 93.0, resets_at: Some(1_796_579_778) }]
                );
            }
            other => panic!("{other:?}"),
        }
        // A newer line of another shape is Unknown, never the older figure, never zero.
        let odd = r#"{"ts":"2026-12-05T19:00:00.000Z","msg":"billing: fetched credits config","ctx":{"config":{"usage":93}}}"#;
        std::fs::write(home.join("logs").join("unified.jsonl"), format!("{good}\n{odd}\n")).unwrap();
        assert!(matches!(grok_plan(&home), Plan::Unknown(_)));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_codex_seats_model_and_tokens_are_its_own_session_files() {
        let home = temp("codex-own");
        let work = home.join("Work");
        let day = home.join("sessions").join("2026").join("12").join("08");
        std::fs::create_dir_all(&day).unwrap();
        let cwd = serde_json::to_string(&work.display().to_string()).unwrap();
        let session = |id: &str, began: &str, model: &str, tokens: u64| {
            let text = [
                format!(r#"{{"timestamp":"{began}","type":"session_meta","payload":{{"id":"{id}","cwd":{cwd}}}}}"#),
                r#"{"timestamp":"2026-12-08T09:00:00Z","type":"turn_context","payload":{"model":"gpt-first"}}"#.into(),
                format!(r#"{{"timestamp":"2026-12-08T09:00:00Z","type":"turn_context","payload":{{"model":"{model}"}}}}"#),
                r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":1}}}}"#.into(),
                format!(r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":1,"total_tokens":{tokens}}}}}}}}}"#),
            ];
            std::fs::write(day.join(format!("rollout-{id}.jsonl")), text.join("\n") + "\n").unwrap();
        };
        let (old, own, other) = (
            "01a25448-b4ad-7422-8cef-0611bdb0d1e5",
            "01a25448-b4ad-7422-8cef-0611bdb0d1e6",
            "01a25448-b4ad-7422-8cef-0611bdb0d1e7",
        );
        let seat = |folder: &Path, since: Option<&str>, conversation: Option<&str>| SavedAgent {
            name: "Codex".into(),
            command: "codex".into(),
            kind: Some("codex".into()),
            args: vec![],
            folder: folder.to_path_buf(),
            conversation: conversation.map(String::from),
            other: since
                .map(|t| (crate::workspace::STARTED_AT.to_string(), rfc3339(t).unwrap().into()))
                .into_iter()
                .collect(),
        };
        let since = Some("2026-12-08T08:00:00Z");
        let fresh = seat(&work, since, None);
        let model = |s: &SavedAgent| codex_model(&home, s, "", true).map(|(m, _)| m);
        assert!(codex_tokens(&home, &fresh).is_err(), "no session file: not known");

        // An earlier conversation in the same folder is not this seat's.
        session(old, "2026-12-08T07:59:59Z", "gpt-old", 999);
        assert_eq!(model(&fresh), None);
        assert!(codex_tokens(&home, &fresh).unwrap_err().contains("after its first answer"));
        let screen = format!("  gpt-new high \u{b7} {}\n", work.display());
        let shown = Some(("gpt-new".to_string(), "its own screen"));
        assert_eq!(codex_model(&home, &fresh, &screen, true), shown);
        // It is the seat's own once the seat was asked to continue it.
        let asked = seat(&work, since, Some(old));
        assert_eq!((model(&asked).as_deref(), codex_tokens(&home, &asked)), (Some("gpt-old"), Ok(999)));

        // Its own, begun since it was started: the newest turn and count.
        session(own, "2026-12-08T08:00:00Z", "gpt-6.2-sol", 16933);
        assert_eq!(model(&fresh).as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(codex_tokens(&home, &fresh), Ok(16933));
        assert_eq!(codex_session(&home, &fresh).map(|(id, _)| id).as_deref(), Ok(own));
        let other_case = PathBuf::from(work.display().to_string().to_uppercase());
        assert_eq!(codex_tokens(&home, &seat(&other_case, since, None)), Ok(16933), "written another way");
        assert!(codex_tokens(&home, &seat(&home.join("elsewhere"), since, None)).is_err());
        assert_eq!(codex_model(&home, &fresh, "", false), None, "another Codex works there");
        assert_eq!(codex_model(&home, &fresh, &screen, true), shown, "its screen is asked first");
        // Started before its start was kept.
        assert!(codex_tokens(&home, &seat(&work, None, None)).unwrap_err().contains("did not keep"));

        // Two begun since: whose is whose is not known.
        session(other, "2026-12-08T08:30:00Z", "gpt-other", 5);
        assert_eq!(model(&fresh), None);
        assert!(codex_tokens(&home, &fresh).unwrap_err().contains("more than one"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn grok_build_2_works_from_a_turns_start_to_its_end_by_its_own_log() {
        let id = "1f0c2b6e-2d7b-4c1a-9a43-5e3f7c9d2a10";
        let later = "2a1d3c7f-3e8c-4d2b-8b54-6f4a8d0e3b21";
        let since = rfc3339("2026-12-12T13:30:40.000Z").unwrap();
        let line = |at: &str, pid: u32, id: &str, msg: &str, ctx: &str| {
            format!("{{\"ts\":\"2026-12-12T13:{at}Z\",\"src\":\"grok-pager\",\"pid\":{pid},\"lvl\":\"info\",\"sid\":\"{id}\",\"msg\":\"{msg}\",\"ctx\":{ctx}}}\n")
        };
        let began = |at: &str, pid, id| line(at, pid, id, "agent-host live turn started", "{}");
        let ended = |at: &str, pid, id, how: &str| {
            line(at, pid, id, "agent-host live turn settled", &format!("{{\"outcome\":\"{how}\"}}"))
        };
        let read = |log: &str| grok2_status(log, id, since).map(|(_, s)| s);
        let opened = line("30:47.621", 5, id, "session.load.done", "{}");
        assert_eq!(read(""), None);
        assert_eq!(read(&opened), None, "no turn yet: nothing is said");
        // A turn from before the seat's program was started is not this one's.
        let old = began("20:00.000", 4, id);
        assert_eq!(read(&format!("{old}{opened}")), None);
        // Other lines are written out of the order of their times; a turn's own two are what counts.
        let log = format!("{old}{opened}{}", began("31:05.935", 5, id));
        assert_eq!(read(&log), Some(AgentStatus::Working));
        let log = format!("{log}{}", ended("31:08.436", 5, id, "Completed"));
        assert_eq!(read(&log), Some(AgentStatus::Done));
        assert_eq!(grok2_status(&log, id, since).unwrap().0, "2026-12-12T13:31:08.436Z");
        let stopped =
            format!("{opened}{}{}", began("31:05.935", 5, id), ended("31:06.000", 5, id, "Interrupted"));
        assert_eq!(read(&stopped), Some(AgentStatus::Idle), "stopped, not finished");
        // Another Grok Build on this machine writes the same file.
        let log = format!("{log}{}", began("32:00.000", 9, later));
        assert_eq!(read(&log), Some(AgentStatus::Done));
        // A new conversation begun inside this one's program is this seat's.
        let log = format!("{log}{}", began("33:00.000", 5, later));
        assert_eq!(read(&log), Some(AgentStatus::Working));
        // Two at once: it works until the last has ended.
        let log = format!("{log}{}{}", began("33:10.000", 5, id), ended("33:20.000", 5, later, "Completed"));
        assert_eq!(read(&log), Some(AgentStatus::Working));
        let log = format!("{log}{}not a line", ended("33:30.000", 5, id, "Completed"));
        assert_eq!(read(&log), Some(AgentStatus::Done));
    }

    #[test]
    fn grok_build_2s_model_and_tokens_are_its_own_daemon_log_for_that_conversation_alone() {
        let home = temp("grok2");
        let id = "1f0c2b6e-2d7b-4c1a-9a43-5e3f7c9d2a10";
        let other = "2a1d3c7f-3e8c-4d2b-8b54-6f4a8d0e3b21";
        assert!(grok2_turn(&home, id).is_err(), "no daemon logs: not known");
        let logs = home.join("agent-host").join("daemon-logs");
        std::fs::create_dir_all(&logs).unwrap();
        let tokens = |model: &str, used: u64| {
            format!(
                "debug @anysphere/agent: Setting token details for client token ring {{\"loop\":\"local_loop\",\"modelName\":\"{model}\",\"usedTokens\":{used},\"maxTokens\":256000,\"inputTokens\":1,\"outputTokens\":2}}\n"
            )
        };
        // As Grok Build 2.0.15 writes it: the session named, then a token line per turn.
        let mine = format!(
            "[hostStorage] seeded host-native storage for session {id} (0 piece(s) copied)\n{}agent-host:storage: Turn terminal blob reads {{\"sessionId\":\"{id}\",\"turnId\":\"x\"}}\n{}",
            tokens("grok-4.7", 30000),
            tokens("grok-4.7", 37822)
        );
        std::fs::write(logs.join("daemon-1-a.log"), &mine).unwrap();
        let t = grok2_turn(&home, id).unwrap();
        assert_eq!((t.model.as_str(), t.used, t.window), ("grok-4.7", 37822, 256000), "its newest turn");
        assert!(grok2_turn(&home, other).is_err(), "another conversation's log is not read for it");
        // Its count under another name: not read, and not said to be yet to come.
        std::fs::write(logs.join("daemon-1-a.log"), mine.replace("usedTokens", "used")).unwrap();
        assert!(grok2_turn(&home, id).unwrap_err().contains("not in the shape"));
        // A log naming two conversations: whose token line is whose is not known, so it is not read.
        std::fs::write(logs.join("daemon-1-a.log"), format!("{mine}[grok-host-server] session {other}: x\n"))
            .unwrap();
        assert!(grok2_turn(&home, id).is_err());
        let _ = std::fs::remove_dir_all(home);
    }

    /// A daemon log that may serve another conversation, however it writes that one's
    /// id and wherever in the log it names it, is no seat's own.
    #[test]
    fn a_grok_build_2_log_that_may_serve_another_conversation_is_not_read() {
        let home = temp("grok2-others");
        let (id, other) = ("1f0c2b6e-2d7b-4c1a-9a43-5e3f7c9d2a10", "2a1d3c7f-3e8c-4d2b-8b54-6f4a8d0e3b21");
        let logs = home.join("agent-host").join("daemon-logs");
        std::fs::create_dir_all(&logs).unwrap();
        let count =
            "Setting token details {\"modelName\":\"THEIRS\",\"usedTokens\":999,\"maxTokens\":256000}\n";
        let write = |text: String| std::fs::write(logs.join("d.log"), text).unwrap();
        for named in [
            format!("{{\"session_id\":\"{other}\"}}"),
            format!("{{\"sessionId\": \"{other}\"}}"),
            format!("Session {other}"),
            other.to_uppercase(),
            // Named once as a request's id and once as something else: it may be a conversation.
            format!("{{\"requestId\":\"{other}\"}} resumed {other}"),
        ] {
            write(format!("session {id}\nx {named}\n{count}"));
            assert!(grok2_turn(&home, id).is_err(), "{named}: {:?}", grok2_turn(&home, id));
        }
        // Named only far back, before the end a long log is usually read from.
        let filler = "a line that names nothing\n".repeat(TAIL as usize / 20);
        write(format!("session {other}\n{filler}session {id}\n{count}"));
        assert!(grok2_turn(&home, id).is_err(), "{:?}", grok2_turn(&home, id));
        // The ids Grok Build 2.0.15 gives its requests, turns and tool calls are not conversations.
        let own = [
            format!("{{\"turnId\":\"{other}\",\"generationUUID\":\"{other}\",\"reqId\":\"{other}\"}}"),
            format!("{{attemptRequestId: \"{other}\", \"originalRequestId\":\"{other}\",\"requestId\":\"{other}\"}}"),
            format!("{{\"rpcRequestId\":\"{other}\"}}"),
            format!("{{\"toolCallId\":\"call-{other}-23\\\\nfc_{other}_0\"}}"),
            format!("{{\"path\":\"C:\\\\work\\\\agent-tools\\\\{other}.txt\"}}"),
        ];
        for named in own {
            write(format!("session {id}\nx {named}\n{count}"));
            assert_eq!(grok2_turn(&home, id).map(|t| t.used), Ok(999), "{named}");
        }
        // Its newest log is shared: an older one of its own is not given as its count now.
        write(format!("session {id}\n{count}"));
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(logs.join("e.log"), format!("session {id}\nsession {other}\n{count}")).unwrap();
        assert!(grok2_turn(&home, id).is_err(), "{:?}", grok2_turn(&home, id));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Grok Build 1's log and usage files stay where they were after an upgrade: none is Grok Build 2's.
    #[test]
    fn grok_build_1s_figures_are_not_shown_for_grok_build_2() {
        let home = temp("grok-upgrade");
        let id = "1f0c2b6e-2d7b-4c1a-9a43-5e3f7c9d2a10";
        let session = home.join("sessions").join("C%3A%5Cwork").join(id);
        std::fs::create_dir_all(&session).unwrap();
        std::fs::write(session.join("usage.json"), r#"{"session":{"totalTokens":71084}}"#).unwrap();
        std::fs::create_dir_all(home.join("logs")).unwrap();
        std::fs::write(
            home.join("logs").join("unified.jsonl"),
            concat!(
                r#"{"ts":"2026-11-01T10:00:00Z","msg":"model changed","ctx":{"model":"grok-4.5"}}"#,
                "\n",
                r#"{"ts":"2026-11-01T10:00:00Z","msg":"billing: fetched credits config","ctx":{"config":{"creditUsagePercent":12.0,"currentPeriod":{"type":"USAGE_PERIOD_TYPE_WEEKLY","start":"2026-10-30T00:00:00Z","end":"2026-11-06T00:00:00Z"}}}}"#,
                "\n"
            ),
        )
        .unwrap();
        assert!(matches!(grok_plan(&home), Plan::Read { .. }), "Grok Build 1 alone: its own");
        assert_eq!(grok_model(&home, Some(1)).as_deref(), Some("grok-4.5"));
        assert_eq!(grok_tokens(&home, id), Ok(71084));
        std::fs::create_dir_all(home.join("agent-host")).unwrap();
        assert!(
            matches!(grok_plan(&home), Plan::Unknown(ref why) if why.starts_with("Grok Build 2 ")),
            "{:?}",
            grok_plan(&home)
        );
        assert_eq!(grok_model(&home, Some(1)), None);
        assert!(grok_tokens(&home, id).is_err());
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn codexs_model_is_read_from_its_own_last_line_for_its_folder() {
        let screen = "\u{203a} Ask Codex to do anything\n\n  GPT-6.2-Sol default \u{b7} C:\\work\\one\n  \u{2190} for agents \u{b7} ? for shortcuts\n";
        assert_eq!(codex_screen_model(screen, Path::new(r"C:\work\one")).as_deref(), Some("GPT-6.2-Sol"));
        assert_eq!(codex_screen_model(screen, Path::new(r"C:\work\two")), None, "another folder's line");
        let high = "  gpt-6.2-sol high \u{b7} C:\\work\\one\n";
        assert_eq!(codex_screen_model(high, Path::new(r"C:\work\one")).as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(
            codex_screen_model("Some text \u{b7} C:\\work\\one is here\n", Path::new(r"C:\work\one")),
            None
        );
        // Another effort, more after the folder, and a folder written from the home folder.
        let more = "  gpt-6.2-sol max \u{b7} C:\\work\\one \u{b7} 93% left\n";
        assert_eq!(codex_screen_model(more, Path::new(r"C:\work\one")).as_deref(), Some("gpt-6.2-sol"));
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap();
        let folder = Path::new(&home).join("one");
        let sep = std::path::MAIN_SEPARATOR;
        let short = format!("  gpt-6.2-sol high \u{b7} ~{sep}one\n");
        assert_eq!(codex_screen_model(&short, &folder).as_deref(), Some("gpt-6.2-sol"));
        // Words after the model besides its effort, and a folder shortened in the middle.
        let fast = "  gpt-5.6-luna medium fast \u{b7} C:\\code\\\u{2026}\\work\\test-run \u{b7} Reply ok\n";
        let deep = Path::new(r"C:\code\some-app\work\test-run");
        assert_eq!(codex_screen_model(fast, deep).as_deref(), Some("gpt-5.6-luna"));
        assert_eq!(codex_screen_model(fast, Path::new(r"C:\code\other\test-run")), None);
        // Codex 0.179.0's own screen after its /model, its last line covered by a menu: the line it wrote.
        let changed = "\u{2022} Model changed to gpt-6-luna medium\n\n  Skills\n  Choose an action\n";
        assert_eq!(codex_screen_model(changed, deep).as_deref(), Some("gpt-6-luna"));
        // A line of its answer that ends in the folder is not its footer.
        let answer = "  the tests in this folder passed \u{b7} C:\\code\\some-app\\work\\test-run\n";
        assert_eq!(codex_screen_model(answer, deep), None);
        // A reply of its that begins the same way is not its notice.
        let replied = "\u{2022} Model changed to the one you asked for, as planned.\n\n  Skills\n";
        assert_eq!(codex_screen_model(replied, deep), None);
    }

    #[test]
    fn grok_builds_model_is_read_off_the_edge_of_its_message_box() {
        let shown = |edge: &str| {
            grok_screen_model(&format!("  \u{2502} >  \u{2502}\n  {edge}  \n\n  Shift+Tab:mode\n"))
        };
        assert_eq!(
            shown("\u{2570}\u{2500}\u{2500}\u{2500} Grok 4.7 (high) \u{2500}\u{256f}").as_deref(),
            Some("Grok 4.7")
        );
        assert_eq!(
            shown("\u{2570}\u{2500}\u{2500} Grok 4.7 (high) \u{b7} always-approve \u{2500}\u{256f}")
                .as_deref(),
            Some("Grok 4.7")
        );
        assert_eq!(
            shown("\u{2570}\u{2500} Claude Opus 5.5 \u{2500}\u{256f}").as_deref(),
            Some("Claude Opus 5.5")
        );
        assert_eq!(shown("\u{2570}\u{2500}\u{2500}\u{2500}\u{2500}\u{256f}"), None, "an edge with no name");
        assert_eq!(
            grok_screen_model(
                "  \u{2502} src/main.rs  \u{2502}\n  \u{2570}\u{2500} 12 lines \u{2500}\u{256f}\n"
            ),
            None,
            "another box"
        );
        assert_eq!(grok_screen_model("It runs Grok 4.7 (high) now\n"), None, "words of its own reply");
    }

    #[test]
    fn a_pi_conversations_model_and_tokens_are_its_own_session_files() {
        let home = temp("pi-session");
        let id = "11111111-2222-4333-8444-555555555555";
        assert!(pi_session(&home, id).is_err(), "nothing yet is Unknown, never zero");
        let dir = home.join("sessions").join("--home-me-work--");
        std::fs::create_dir_all(&dir).unwrap();
        let file = |id: &str| dir.join(format!("2026-12-24T02-20-28-520Z_{id}.jsonl"));
        std::fs::write(
            file("22222222-2222-4333-8444-555555555555"),
            r#"{"type":"message","message":{"provider":"x","model":"y","usage":{"totalTokens":9}}}"#,
        )
        .unwrap();
        assert!(pi_session(&home, id).is_err(), "another conversation's is not read");
        // As Pi 1.11.0 writes them, shortened.
        let lines = [
            r#"{"type":"session","version":3,"id":"11111111-2222-4333-8444-555555555555"}"#,
            r#"{"type":"model_change","id":"1ef2503d","parentId":null,"provider":"deepseek","modelId":"v4"}"#,
            r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"\"totalTokens\" 7"}]}}"#,
            r#"{"type":"message","message":{"role":"assistant","provider":"deepseek","model":"v4","usage":{"input":10,"totalTokens":12}}}"#,
            r#"{"type":"model_change","id":"2","provider":"openrouter","modelId":"qwen/coder"}"#,
            r#"{"type":"message","message":{"role":"assistant","provider":"openrouter","model":"qwen/coder","usage":{"totalTokens":23}}}"#,
            r#"{"type":"usage","provider":"other","model":"small","usage":{"totalTokens":5}}"#,
        ];
        std::fs::write(file(id), lines.join("\n")).unwrap();
        let read = pi_session(&home, id).unwrap();
        assert_eq!((read.model.as_deref(), read.tokens), (Some("openrouter/qwen/coder"), 40));
        assert!(pi_session(&home, "../x").is_err(), "only an id Lillignode could have given");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_copilots_model_and_tokens_are_read_from_its_own_record() {
        let home = temp("copilot");
        let id = "11111111-2222-4333-8444-555555555555";
        assert!(copilot_session(&home, id).is_err(), "nothing written yet is Unknown, never zero");
        assert!(copilot_session(&home, "../x").is_err());
        let dir = home.join("session-state").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        // As Copilot CLI 1.0.129 writes them.
        let record = [
            r#"{"type":"session.start","data":{"sessionId":"x","selectedModel":"first"}}"#,
            r#"{"type":"session.model_change","data":{"newModel":"second","previousModel":"first"}}"#,
            r#"{"type":"user.message","data":{"content":"\"session.model_change\" {\"newModel\":\"no\"}"}}"#,
            r#"{"type":"session.usage_record","data":{"usage":{"model":"side","inputTokens":100,"outputTokens":10,"cacheReadTokens":30,"cacheWriteTokens":0}}}"#,
            r#"{"type":"session.usage_record","data":{"usage":{"model":"second","inputTokens":200,"outputTokens":5,"cacheReadTokens":0,"cacheWriteTokens":0}}}"#,
            r#"{"type":"session.usage_rec"#,
        ];
        std::fs::write(dir.join("events.jsonl"), record.join("\n")).unwrap();
        let read = copilot_session(&home, id).unwrap();
        assert_eq!((read.model.as_deref(), read.tokens), (Some("second"), 315));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_qwens_model_and_tokens_are_read_from_its_answers() {
        let home = temp("qwen");
        let id = "11111111-2222-4333-8444-555555555555";
        assert!(qwen_session(&home, id).is_err(), "nothing written yet is Unknown, never zero");
        assert!(qwen_session(&home, "../x").is_err());
        let dir = home.join("projects").join("-home-me-work").join("chats");
        std::fs::create_dir_all(&dir).unwrap();
        // As Qwen Code 0.31.0 writes them.
        let record = [
            r#"{"type":"assistant","model":"first","usageMetadata":{"promptTokenCount":100,"candidatesTokenCount":10,"totalTokenCount":110,"cachedContentTokenCount":30}}"#,
            r#"{"type":"user","model":"no","usageMetadata":{"totalTokenCount":9000}}"#,
            r#"{"type":"assistant","model":"second","usageMetadata":{"promptTokenCount":200,"candidatesTokenCount":5,"totalTokenCount":205}}"#,
            r#"{"type":"assistant","usageMetad"#,
        ];
        std::fs::write(dir.join(format!("{id}.jsonl")), record.join("\n")).unwrap();
        let read = qwen_session(&home, id).unwrap();
        assert_eq!((read.model.as_deref(), read.tokens), (Some("second"), 315));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_kimis_conversation_is_found_in_its_list_and_never_guessed() {
        let home = temp("kimi");
        let (a, b) = ("11111111-2222-4333-8444-555555555555", "22222222-2222-4333-8444-555555555555");
        let mut seat = SavedAgent {
            name: "Kimi Code".into(),
            command: "kimi".into(),
            kind: None,
            args: vec![],
            folder: "/home/me/work".into(),
            conversation: None,
            other: Default::default(),
        };
        seat.other.insert(crate::workspace::STARTED_AT.into(), 1_798_080_000_u64.into());
        let on = |seat: &SavedAgent, shared| found_conversation(&home, "Kimi Code", seat, shared);
        assert!(on(&seat, false).is_err(), "nothing said yet");
        // As Kimi Code 2.11.0 writes them.
        let listed = |all: &[(&str, &str, u64)]| {
            let line = |(id, folder, at): &(&str, &str, u64)| {
                let dir = home.join("sessions").join(id);
                std::fs::create_dir_all(dir.join("agents/main")).unwrap();
                std::fs::write(dir.join("state.json"), format!(r#"{{"updatedAt":{at}}}"#)).unwrap();
                serde_json::json!({ "sessionId": format!("session_{id}"), "sessionDir": dir, "workDir": folder }).to_string()
            };
            let lines: Vec<String> = all.iter().map(line).collect();
            std::fs::write(home.join("session_index.jsonl"), lines.join("\n")).unwrap();
        };
        let (before, after) = (1_798_079_999_000, 1_798_080_111_949);
        listed(&[(a, "/home/me/work", after), (b, "/home/me/work", before)]);
        assert_eq!(on(&seat, false).as_deref(), Ok(a));
        assert!(on(&seat, true).is_err(), "two in one folder: whose is not known");
        listed(&[(a, "/home/me/work", after), (b, "/home/me/other", after)]);
        assert_eq!(on(&seat, false).as_deref(), Ok(a));
        listed(&[(a, "/home/me/work", after), (b, "/home/me/work", after)]);
        assert!(on(&seat, false).is_err(), "a second one since it started: never a guess");
        // Asked to go on with one and nothing said since: that one.
        listed(&[(a, "/home/me/work", before), (b, "/home/me/work", before)]);
        seat.conversation = Some(b.into());
        assert_eq!(on(&seat, false).as_deref(), Ok(b));

        assert!(kimi_session(&home, a).is_err(), "nothing written yet is Unknown, never zero");
        let record = |lines: &[&str]| {
            std::fs::write(home.join("sessions").join(a).join("agents/main/wire.jsonl"), lines.join("\n"))
                .unwrap();
            let read = kimi_session(&home, a).unwrap();
            (read.model, read.tokens)
        };
        let used = r#"{"type":"usage.record","model":"kimi-code/k3","usage":{"inputOther":70,"output":10,"inputCacheRead":30,"inputCacheCreation":5}}"#;
        let ended = r#"{"type":"turn.ended","replyModel":{"provider":"managed:kimi-code","model":"k3"}}"#;
        let said = r#"{"type":"user","text":"\"usage.record\"","usage":{"output":9000}}"#;
        assert_eq!(
            record(&[used, ended, said, used, r#"{"type":"usage.record","us"#]),
            (Some("kimi-code/k3".into()), 230)
        );
        // A model its environment sets has no name of its own there.
        let named = used.replace("kimi-code/k3", "__kimi_env_model__");
        assert_eq!(record(&[&named, ended]), (Some("k3".into()), 115));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn an_opencodes_figures_are_those_its_add_on_kept_of_this_conversation() {
        let kit = temp("opencode");
        let mut seat = SavedAgent {
            name: "OpenCode".into(),
            command: "opencode".into(),
            kind: None,
            args: vec![],
            folder: "/home/me/work".into(),
            conversation: Some("11111111-2222-4333-8444-555555555555".into()),
            other: Default::default(),
        };
        assert!(opencode_session(&kit, &seat).is_err(), "nothing kept yet");
        // As the add-on wrote it with OpenCode 2.6.7.
        let kept = r#"{"conversation":"ses_11111111222243338444555555555555","model":{"id":"big","providerID":"some","variant":"default"},"tokens":{"input":140,"output":20,"reasoning":5,"cache":{"read":60,"write":7}}}"#;
        let file = crate::connector::opencode_figures(&kit, &crate::workspace::seat_of(&seat));
        std::fs::write(&file, kept).unwrap();
        let read = opencode_session(&kit, &seat).unwrap();
        assert_eq!((read.model.as_deref(), read.tokens), (Some("some/big"), 232));
        // The seat has begun another conversation: those figures are not its own.
        seat.conversation = Some("22222222-2222-4333-8444-555555555555".into());
        assert!(opencode_session(&kit, &seat).is_err());
        let _ = std::fs::remove_dir_all(kit);
    }

    #[test]
    fn an_antigravitys_conversation_is_the_one_named_in_its_folder_since_it_started() {
        let home = temp("antigravity");
        let (a, b) = ("11111111-2222-4333-8444-555555555555", "22222222-2222-4333-8444-555555555555");
        let mut seat = SavedAgent {
            name: "Antigravity".into(),
            command: "agy".into(),
            kind: None,
            args: vec![],
            folder: "/home/me/work".into(),
            conversation: None,
            other: Default::default(),
        };
        seat.other.insert(crate::workspace::STARTED_AT.into(), 1_798_080_000_u64.into());
        let on = |seat: &SavedAgent, shared| found_conversation(&home, "Antigravity", seat, shared);
        assert!(on(&seat, false).is_err(), "nothing said yet");
        std::fs::create_dir_all(home.join("antigravity-cli")).unwrap();
        let history = |lines: &[(u64, &str, Option<&str>)]| {
            let lines: Vec<String> = lines
                .iter()
                .map(|(at, folder, id)| {
                    let id = id.map(|id| format!(r#","conversationId":"{id}""#)).unwrap_or_default();
                    format!(r#"{{"display":"hello","timestamp":{at},"workspace":"{folder}"{id}}}"#)
                })
                .collect();
            std::fs::write(home.join("antigravity-cli/history.jsonl"), lines.join("\n")).unwrap();
        };
        // As Antigravity CLI 1.6.3 writes a first message: twice, and named the second time.
        let first =
            [(1_798_080_111_949, "/home/me/work", None), (1_798_080_111_949, "/home/me/work", Some(a))];
        let earlier = (1_798_079_999_000, "/home/me/work", Some(b));
        history(&[earlier, first[0], first[1], (1_798_080_200_000, "/home/me/other", Some(b))]);
        assert_eq!(on(&seat, false).as_deref(), Ok(a));
        assert!(on(&seat, true).is_err(), "two in one folder: whose is not known");
        // Asked to go on with one and nothing said since: that one.
        seat.conversation = Some(b.into());
        history(&[earlier]);
        assert_eq!(on(&seat, false).as_deref(), Ok(b));
        // A second conversation begun since it started: never a guess.
        history(&[first[1], (1_798_080_300_000, "/home/me/work", Some(b))]);
        assert!(on(&seat, false).is_err());

        assert!(antigravity_session(&home, a).is_err(), "nothing yet is Unknown, never zero");
        let logs = home.join("antigravity-cli/brain").join(a).join(".system_generated/logs");
        std::fs::create_dir_all(&logs).unwrap();
        let lines = [
            r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","content":"\"output_tokens\":9"}"#,
            r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","model":"gemini-4-neon-high","input_tokens":70,"cache_read_tokens":30,"output_tokens":10,"content":"Hello."}"#,
            r#"{"step_index":2,"source":"MODEL","type":"PLANNER_RESPONSE","model":"gemini-4-carbon-low","input_tokens":5,"cache_read_tokens":0,"output_tokens":1}"#,
        ];
        std::fs::write(logs.join("transcript.jsonl"), lines.join("\n")).unwrap();
        let read = antigravity_session(&home, a).unwrap();
        assert_eq!((read.model.as_deref(), read.tokens), (Some("gemini-4-carbon-low"), 116));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn grok_tokens_are_its_conversations_own_usage_file() {
        let home = temp("grok-tokens");
        let id = "1f0c2b6e-2d7b-4c1a-9a43-5e3f7c9d2a10";
        assert!(grok_tokens(&home, id).is_err());
        let dir = home.join("sessions").join("C%3A%5Cwork").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("usage.json"),
            r#"{"session":{"inputTokens":70594,"outputTokens":490,"totalTokens":71084}}"#,
        )
        .unwrap();
        assert_eq!(grok_tokens(&home, id), Ok(71084));
        assert!(grok_tokens(&home, "../x").is_err(), "only an id Lillignode could have given");
        std::fs::write(dir.join("usage.json"), r#"{"session":{"tokens":5}}"#).unwrap();
        assert!(grok_tokens(&home, id).is_err(), "another shape is Unknown, never zero");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn grok_builds_model_is_its_logs_newest_model_line() {
        let home = temp("grok-model");
        let began = rfc3339("2026-12-08T06:12:24Z").unwrap();
        assert_eq!(grok_model(&home, Some(began)), None);
        std::fs::create_dir_all(home.join("logs")).unwrap();
        let line = |m: &str| {
            format!(r#"{{"ts":"2026-12-08T06:12:24.582Z","msg":"model changed","ctx":{{"model":"{m}"}}}}"#)
        };
        let other = r#"{"ts":"2026-12-08T06:12:25.000Z","msg":"turn.complete","ctx":{"model":"not this"}}"#;
        std::fs::write(
            home.join("logs").join("unified.jsonl"),
            format!("{}\n{}\n{other}\n", line("grok-4.6"), line("grok-4.7")),
        )
        .unwrap();
        assert_eq!(grok_model(&home, Some(began)).as_deref(), Some("grok-4.7"));
        assert_eq!(grok_model(&home, Some(began + 1)), None, "written before this one started");
        assert_eq!(grok_model(&home, None), None, "when it started is not known");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_inventory_has_every_section_and_says_what_it_could_not_read() {
        let folder = temp("inventory");
        let own = Some(folder.join("not-its-real-own-folder"));
        let grok = inventory_in(&crate::abilities::GROK_BUILD, &folder, own.clone(), None);
        let ids: Vec<&str> = grok.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["skills", "plugins", "hooks", "servers", "tasks"]);
        // The states, each its own: none found, can't read.
        let states: Vec<&str> = grok.iter().map(Section::state).collect();
        // Its plugins and hooks are read from its own folder and the project's .grok folder: none there, none found.
        assert_eq!(states, ["none_found", "none_found", "none_found", "none_found", "none_found"]);
        // Codex's plugins are read from its own folder like Claude Code's: none there, none found.
        let codex = inventory_in(&crate::abilities::CODEX, &folder, own.clone(), None);
        assert_eq!(codex[1].state(), "none_found", "{:?}", codex[1].problem);
        // A program's own words for what it has none of, and for what it keeps where Lillignode cannot read.
        assert_eq!(codex[4].state(), "none_of_its_own");
        assert!(codex[4].none_of_its_own.unwrap().contains("ChatGPT app"));
        assert!(grok[4].kept_unread.unwrap().contains("Ctrl+G"), "said beside what is read");
        assert_eq!(grok[4].state(), "none_found", "its workflows are still read");
        std::fs::create_dir_all(folder.join(".github").join("workflows")).unwrap();
        std::fs::write(folder.join(".github").join("workflows").join("ci.yml"), "on: push").unwrap();
        std::fs::create_dir_all(folder.join(".grok").join("skills").join("ship")).unwrap();
        std::fs::write(folder.join(".grok").join("skills").join("ship").join("SKILL.md"), "Ship.").unwrap();
        let grok = inventory_in(&crate::abilities::GROK_BUILD, &folder, own, None);
        assert_eq!(
            grok[4].items,
            vec![Item::new("ci.yml".into(), "this project".into(), "a GitHub workflow".into())]
        );
        assert_eq!(grok[4].items[0].tag, "This project");
        // A skill carries the id the page opens it by.
        assert_eq!(
            grok[0].items[0].id.as_deref(),
            Some(crate::skill_files::id_of(&folder.join(".grok").join("skills").join("ship")).as_str())
        );
        // A section whose every thing waits for trust says so.
        let waiting = Section {
            items: vec![Item {
                waits_for_trust: true,
                ..Item::new("db".into(), "project".into(), String::new())
            }],
            ..grok[3].clone()
        };
        assert_eq!(Section { problem: None, ..waiting }.state(), "waits_for_trust");
        assert_eq!(
            (tag_of("user"), tag_of("this folder"), tag_of("its own folder")),
            ("Everywhere", "This project", "Everywhere")
        );
        let shown = to_json(&HubCopy { inventories: vec![(3, grok)], ..HubCopy::default() });
        let sections = &shown["inventories"][0]["sections"];
        assert_eq!(shown["inventories"][0]["agent"], 3);
        assert_eq!(sections[3]["count"], 0, "read, and none there");
        assert_eq!(sections[4]["count"], 1);
        assert_eq!(
            (sections[1]["state"].as_str(), sections[4]["items"][0]["tag"].as_str()),
            (Some("none_found"), Some("This project"))
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_tabs_order_is_kept_and_one_the_hub_does_not_give_is_not() {
        let folder = crate::Scratch::new("lillignode-hub-tabs");
        assert!(tab_order(&folder).is_empty(), "never moved");
        let order = vec!["Codex".to_string(), "Claude Code".to_string()];
        keep_tab_order(&folder, &order).unwrap();
        assert_eq!(tab_order(&folder), order, "read again, as after a restart");
        assert!(keep_tab_order(&folder, &["a\nb".to_string()]).is_err());
        assert!(keep_tab_order(&folder, &vec!["x".to_string(); 51]).is_err());
        assert_eq!(tab_order(&folder), order, "a refused order changes nothing");
        std::fs::write(folder.join(TABS_FILE), "not json").unwrap();
        assert!(tab_order(&folder).is_empty(), "a file that does not say is no order");
    }

    #[test]
    fn a_plan_as_the_page_reads_it_says_what_is_left() {
        let hub = HubCopy {
            plans: vec![
                VendorPlan {
                    vendor: "OpenAI",
                    kind_name: "Codex",
                    plan: Plan::Read {
                        windows: vec![Window {
                            name: "5 hours".into(),
                            used_percent: 30.0,
                            resets_at: Some(10),
                        }],
                        as_of: 5,
                        read_from: "here".into(),
                        tier: None,
                    },
                },
                VendorPlan { vendor: "xAI", kind_name: "Grok Build", plan: Plan::Unknown("why".into()) },
            ],
            ..HubCopy::default()
        };
        let v = to_json(&hub);
        assert_eq!(v["plans"][0]["windows"][0]["left_percent"], 70.0);
        assert_eq!(v["plans"][0]["windows"][0]["resets_at"], 10_000);
        assert_eq!(v["plans"][0]["as_of"], 5000);
        assert_eq!(v["plans"][1]["known"], false);
        assert_eq!(v["plans"][1]["why"], "why");
        assert!(v["plans"][1].get("windows").is_none(), "Unknown carries no figure");
    }
}
