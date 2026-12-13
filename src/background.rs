//! Claude Code's own background sessions, as Claude Code reports them.
//!
//! Off unless the settings say `"claude_background": true`. When on, a
//! thread runs `claude agents --json --all` every few seconds and keeps
//! what it said. Nothing is written to Claude Code and nothing of its files
//! is read: only what that command prints.
//!
//! What is shown is only what the list says: each background session's
//! `state` and, while it is `blocked`, the `waitingFor` it gives as the
//! reason. Nothing is worked out from a screen or a guess. When the list
//! cannot be read, or is not the shape this reader knows, every session
//! seen before stays on the list marked Unknown, with why; a session whose
//! own `state` is a word this reader does not know is Unknown on its own.
//!
//! Claude Code calls this a research preview. The shape it reads is the
//! one documented on 2026-11-28, for Claude Code 2.1.332: an array of
//! objects, each with `kind`, and for `"background"` ones `id`, `state`,
//! and `name`, `cwd`, `waitingFor` when there are any.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

/// How often the list is asked for.
pub const EVERY: Duration = Duration::from_secs(3);

/// A list that takes longer than this is no answer.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10);

/// A list older than this is not shown as known.
pub const STALE: Duration = Duration::from_secs(EVERY.as_secs() + ANSWER_WITHIN.as_secs() + 2);

/// After a list that did not answer in time, the next is asked for only
/// after this, so a program that hangs each time is not started again
/// every few seconds.
pub const AFTER_NO_ANSWER: Duration = Duration::from_secs(30);

/// More output than this is not read as a list.
const MOST_BYTES: usize = 1024 * 1024;

/// What one background session is doing, as its own list entry says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BgState {
    Working,
    /// Waiting on the person. The reason in a word or two, when the list
    /// gives one this reader knows.
    NeedsYou(Option<&'static str>),
    Done,
    Failed,
    Stopped,
    /// Not known, and why, in words a person reads.
    Unknown(String),
}

impl BgState {
    /// The words on its row.
    pub fn words(&self) -> String {
        match self {
            BgState::Working => "Working".into(),
            BgState::NeedsYou(Some(why)) => format!("Needs you: {why}"),
            BgState::NeedsYou(None) => "Needs you".into(),
            BgState::Done => "Done".into(),
            BgState::Failed => "Failed".into(),
            BgState::Stopped => "Stopped".into(),
            BgState::Unknown(_) => "Unknown".into(),
        }
    }

    /// A fixed word for the page.
    pub fn slug(&self) -> &'static str {
        match self {
            BgState::Working => "working",
            BgState::NeedsYou(_) => "needs-you",
            BgState::Done => "done",
            BgState::Failed => "failed",
            BgState::Stopped => "stopped",
            BgState::Unknown(_) => "unknown",
        }
    }

    pub fn needs_you(&self) -> bool {
        matches!(self, BgState::NeedsYou(_))
    }
}

/// One background session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgSession {
    /// Claude Code's short id: what `claude attach` takes.
    pub id: String,
    /// The name it was given, if one.
    pub name: Option<String>,
    /// The folder it works in, if the list says.
    pub folder: Option<PathBuf>,
    pub state: BgState,
}

impl BgSession {
    /// Its name, or its id when it has none.
    pub fn title(&self) -> &str {
        self.name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or(&self.id)
    }

    /// Its folder's own name, if the list says.
    pub fn folder_name(&self) -> Option<String> {
        self.folder.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().to_string())
    }
}

/// What one reading of the list gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Sessions(Vec<BgSession>),
    /// Not a list this reader knows, and why.
    Unknown(String),
}

/// The reason words for each `waitingFor` the docs list.
fn reason(waiting_for: &str) -> Option<&'static str> {
    Some(match waiting_for {
        "permission prompt" => "permission",
        "input needed" => "input",
        "sandbox request" => "sandbox",
        "worker request" => "worker",
        "dialog open" => "dialog",
        _ => return None,
    })
}

/// Reads what `claude agents --json --all` printed. Only background
/// sessions are kept; interactive ones are not Claude Code's background
/// sessions and are passed over.
pub fn read(out: &[u8]) -> Reading {
    let Ok(text) = std::str::from_utf8(out) else {
        return Reading::Unknown("Claude Code's list could not be read".into());
    };
    let Ok(value) = serde_json::from_str::<Value>(text.trim()) else {
        return Reading::Unknown("Claude Code's list could not be read".into());
    };
    let Some(items) = value.as_array() else {
        return Reading::Unknown("Claude Code's list could not be read".into());
    };
    let mut sessions = Vec::new();
    for item in items {
        let Some(kind) = item.get("kind").and_then(Value::as_str) else {
            return Reading::Unknown("Claude Code's list is not in a form this version reads".into());
        };
        if kind != "background" {
            continue;
        }
        let Some(id) = item.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()) else {
            return Reading::Unknown("Claude Code's list is not in a form this version reads".into());
        };
        let text = |name: &str| item.get(name).and_then(Value::as_str).map(str::to_string);
        let state = match item.get("state").and_then(Value::as_str) {
            Some("working") => BgState::Working,
            Some("blocked") => {
                BgState::NeedsYou(item.get("waitingFor").and_then(Value::as_str).and_then(reason))
            }
            Some("done") => BgState::Done,
            Some("failed") => BgState::Failed,
            Some("stopped") => BgState::Stopped,
            Some(other) => BgState::Unknown(format!(
                "Claude Code said \"{}\"",
                other.chars().take(24).collect::<String>()
            )),
            None if item.get("state").is_some() => {
                BgState::Unknown("Claude Code's state was not a word".into())
            }
            None => BgState::Unknown("Claude Code gave no state".into()),
        };
        sessions.push(BgSession {
            id: id.to_string(),
            name: text("name"),
            folder: text("cwd").map(PathBuf::from),
            state,
        });
    }
    Reading::Sessions(sessions)
}

/// The list as it stands: what to show, and when it was last read.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BgList {
    pub sessions: Vec<BgSession>,
    /// When the list was last asked for and answered, well or not.
    pub read_at: Option<SystemTime>,
    /// Why the last reading could not be used, if it could not.
    pub unknown: Option<String>,
}

impl BgList {
    /// Takes in one reading. A list that could not be read keeps every
    /// session seen before, each marked Unknown with why: never the last
    /// state as if it were still known.
    pub fn take(&mut self, reading: Reading, at: SystemTime) {
        self.read_at = Some(at);
        match reading {
            Reading::Sessions(sessions) => {
                self.sessions = sessions;
                self.unknown = None;
            }
            Reading::Unknown(why) => {
                for s in &mut self.sessions {
                    s.state = BgState::Unknown(why.clone());
                }
                self.unknown = Some(why);
            }
        }
    }

    /// The list as it stands at `now`. One not read for longer than
    /// `STALE` (a reader that has stopped, or a machine that slept) is said
    /// to be unknown, every session in it with it: what it last said is not
    /// shown as if it were still so.
    pub fn as_of(&self, now: SystemTime) -> BgList {
        let mut list = self.clone();
        let late = list.read_at.and_then(|at| now.duration_since(at).ok()).is_some_and(|age| age > STALE);
        // One already Unknown keeps its own reason.
        if late && list.unknown.is_none() {
            let why = "Claude Code's list has not been read for a while".to_string();
            for s in &mut list.sessions {
                s.state = BgState::Unknown(why.clone());
            }
            list.unknown = Some(why);
        }
        list
    }

    pub fn needing_you(&self) -> usize {
        self.sessions.iter().filter(|s| s.state.needs_you()).count()
    }
}

const NO_ANSWER: &str = "Claude Code did not answer in time";
const NOT_FINISHED: &str = "Claude Code's list did not finish";

/// Runs the list command once, with a time limit, and reads what it said.
/// It is run without the variables named in `withheld`.
pub fn ask(program: &Path, withheld: &[String]) -> Reading {
    let mut cmd = Command::new(program);
    for name in withheld {
        cmd.env_remove(name);
    }
    cmd.args(["agents", "--json", "--all"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    no_window(crate::private::not_from_here(&mut cmd));
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => return Reading::Unknown(format!("{} could not be run ({e})", program.display())),
    };
    let mut stdout = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = (&mut stdout).take(MOST_BYTES as u64 + 1).read_to_end(&mut out);
        out
    });
    let end = Instant::now() + ANSWER_WITHIN;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    // A program that did not answer is not waited for again: on Windows a
    // launcher killed on time can leave its own child holding the pipe, and
    // joining the reader would then wait for ever. That reader ends when
    // the pipe does.
    let Some(status) = status else {
        return Reading::Unknown(NO_ANSWER.into());
    };
    // Ended: what is left in the pipe comes within a moment, unless a
    // child it left behind still holds it.
    let end = Instant::now() + Duration::from_secs(2);
    while !reader.is_finished() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    if !reader.is_finished() {
        return Reading::Unknown(NOT_FINISHED.into());
    }
    let out = reader.join().unwrap_or_default();
    if !status.success() {
        Reading::Unknown("Claude Code's list ended with an error".into())
    } else if out.len() > MOST_BYTES {
        Reading::Unknown("Claude Code's list was too long to read".into())
    } else {
        read(&out)
    }
}

#[cfg(windows)]
fn no_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_window(_: &mut Command) {}

/// Asks for the list on a thread of its own, every `EVERY`, and keeps it.
#[derive(Clone)]
pub struct Watcher {
    list: Arc<Mutex<BgList>>,
}

impl Watcher {
    /// Starts asking, without the variables named in `withheld`. The thread
    /// ends with the program.
    pub fn start(program: PathBuf, withheld: Vec<String>) -> Watcher {
        let watcher = Watcher { list: Arc::new(Mutex::new(BgList::default())) };
        let w = watcher.clone();
        std::thread::Builder::new()
            .name("claude-background".into())
            .spawn(move || loop {
                let reading = ask(&program, &withheld);
                let slow =
                    matches!(&reading, Reading::Unknown(why) if why == NO_ANSWER || why == NOT_FINISHED);
                w.list.lock().unwrap_or_else(|p| p.into_inner()).take(reading, SystemTime::now());
                std::thread::sleep(if slow { AFTER_NO_ANSWER } else { EVERY });
            })
            .expect("a thread for the background list");
        watcher
    }

    /// A watcher that never asks, for tests: they hand it readings.
    pub fn detached() -> Watcher {
        Watcher { list: Arc::new(Mutex::new(BgList::default())) }
    }

    pub fn take(&self, reading: Reading, at: SystemTime) {
        self.list.lock().unwrap_or_else(|p| p.into_inner()).take(reading, at);
    }

    /// The list as it stands now; see `BgList::as_of`.
    pub fn list(&self) -> BgList {
        self.list.lock().unwrap_or_else(|p| p.into_inner()).as_of(SystemTime::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Claude Code 2.1.332 printed on 2026-11-28, with the folders
    /// renamed, and one interactive session beside them.
    const SEEN: &str = r#"[{"cwd":"/w/site","id":"67c8f026","kind":"background","name":"probe-done","pid":57652,"sessionId":"67c8f026-58b2-41f8-a3b2-7a91edfc9077","startedAt":1795903184177,"state":"done","status":"idle"},{"cwd":"/w/site","id":"b431a6e9","kind":"background","name":"probe-ask","pid":63744,"sessionId":"b431a6e9-c8d2-49b1-ab39-7f988442fc42","startedAt":1795903184999,"state":"blocked","status":"waiting","waitingFor":"permission prompt"},{"pid":49568,"cwd":"/w/other","kind":"interactive","startedAt":1795903313548,"sessionId":"505b1195-a9e7-437c-ab8c-f87b813759d0","name":"try-95","status":"waiting","waitingFor":"permission prompt"}]"#;

    fn sessions(r: Reading) -> Vec<BgSession> {
        match r {
            Reading::Sessions(s) => s,
            Reading::Unknown(why) => panic!("unknown: {why}"),
        }
    }

    #[test]
    fn the_list_claude_code_printed_reads_as_its_two_background_sessions() {
        let s = sessions(read(SEEN.as_bytes()));
        assert_eq!(s.len(), 2, "the interactive session is passed over");
        assert_eq!(s[0].id, "67c8f026");
        assert_eq!(s[0].title(), "probe-done");
        assert_eq!(s[0].state, BgState::Done);
        assert_eq!(s[0].folder_name().as_deref(), Some("site"));
        assert_eq!(s[1].state, BgState::NeedsYou(Some("permission")));
        assert_eq!(s[1].state.words(), "Needs you: permission");
    }

    #[test]
    fn every_state_and_reason_the_docs_list_is_read() {
        for (state, want) in [
            ("working", BgState::Working),
            ("done", BgState::Done),
            ("failed", BgState::Failed),
            ("stopped", BgState::Stopped),
            ("blocked", BgState::NeedsYou(None)),
        ] {
            let one = format!(r#"[{{"kind":"background","id":"a","state":"{state}"}}]"#);
            assert_eq!(sessions(read(one.as_bytes()))[0].state, want, "{state}");
        }
        for (waiting, why) in [
            ("permission prompt", "permission"),
            ("input needed", "input"),
            ("sandbox request", "sandbox"),
            ("worker request", "worker"),
            ("dialog open", "dialog"),
        ] {
            let one =
                format!(r#"[{{"kind":"background","id":"a","state":"blocked","waitingFor":"{waiting}"}}]"#);
            assert_eq!(sessions(read(one.as_bytes()))[0].state, BgState::NeedsYou(Some(why)));
        }
    }

    #[test]
    fn a_reason_this_reader_does_not_know_still_needs_you_but_names_no_reason() {
        let one = r#"[{"kind":"background","id":"a","state":"blocked","waitingFor":"something new"}]"#;
        assert_eq!(sessions(read(one.as_bytes()))[0].state, BgState::NeedsYou(None));
    }

    #[test]
    fn a_state_this_reader_does_not_know_is_unknown_for_that_session_only() {
        let two = r#"[{"kind":"background","id":"a","state":"pondering"},{"kind":"background","id":"b","state":"done"}]"#;
        let s = sessions(read(two.as_bytes()));
        assert!(matches!(&s[0].state, BgState::Unknown(why) if why.contains("pondering")));
        assert_eq!(s[1].state, BgState::Done);
        let none = r#"[{"kind":"background","id":"a"}]"#;
        assert!(matches!(sessions(read(none.as_bytes()))[0].state, BgState::Unknown(_)));
    }

    #[test]
    fn a_list_of_another_shape_is_unknown_as_a_whole() {
        for bad in [
            "",
            "not json",
            "{\"sessions\":[]}",
            "[{\"id\":\"a\",\"state\":\"done\"}]",
            "[{\"kind\":\"background\",\"state\":\"done\"}]",
            "[{\"kind\":\"background\",\"id\":\"\",\"state\":\"done\"}]",
        ] {
            assert!(matches!(read(bad.as_bytes()), Reading::Unknown(_)), "{bad:?}");
        }
        assert!(matches!(read(&[0xff, 0xfe]), Reading::Unknown(_)));
        assert_eq!(read(b"[]"), Reading::Sessions(vec![]));
    }

    #[test]
    fn a_list_that_cannot_be_read_marks_every_session_seen_before_unknown_never_its_last_state() {
        let mut list = BgList::default();
        list.take(read(SEEN.as_bytes()), SystemTime::UNIX_EPOCH);
        assert_eq!(list.needing_you(), 1);
        list.take(Reading::Unknown("Claude Code's list could not be read".into()), SystemTime::UNIX_EPOCH);
        assert_eq!(list.sessions.len(), 2, "kept");
        assert!(list
            .sessions
            .iter()
            .all(|s| s.state == BgState::Unknown("Claude Code's list could not be read".into())));
        assert_eq!(list.needing_you(), 0, "not still said to need you");
        assert_eq!(list.unknown.as_deref(), Some("Claude Code's list could not be read"));
        list.take(read(SEEN.as_bytes()), SystemTime::UNIX_EPOCH);
        assert_eq!(list.unknown, None);
        assert_eq!(list.needing_you(), 1);
    }

    #[test]
    fn a_list_not_read_for_a_while_is_unknown_never_its_last_state() {
        let mut list = BgList::default();
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        list.take(read(SEEN.as_bytes()), at);
        assert_eq!(list.as_of(at + EVERY).needing_you(), 1, "fresh");
        let late = list.as_of(at + STALE + Duration::from_secs(1));
        assert_eq!(late.needing_you(), 0);
        assert!(late.sessions.iter().all(|s| matches!(s.state, BgState::Unknown(_))));
        assert_eq!(late.unknown.as_deref(), Some("Claude Code's list has not been read for a while"));
    }

    #[test]
    fn a_program_that_is_not_there_is_unknown_with_why() {
        let r = ask(Path::new("this-program-is-not-there-anywhere"), &[]);
        assert!(matches!(&r, Reading::Unknown(why) if why.contains("could not be run")), "{r:?}");
    }

    #[test]
    fn a_name_that_is_blank_gives_way_to_the_id() {
        let one = r#"[{"kind":"background","id":"a1","name":"  ","state":"done"}]"#;
        assert_eq!(sessions(read(one.as_bytes()))[0].title(), "a1");
    }
}
