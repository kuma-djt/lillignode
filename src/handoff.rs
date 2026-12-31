//! Hand-offs: passing work from one agent to another, on the person's yes.
//! Off unless `"handoffs": true`.
//!
//! A hand-off is a card: who it says it is from, who it is to, and the
//! exact words that will be typed into the receiving agent. Nothing is
//! typed until the person approves the card on the page; then Lillignode
//! types the words at once, as the page's message box does, or, where the
//! person has an unfinished line in that agent, once that line is done. An agent proposes one by running `lillignode handoff`, which
//! writes one file into `handoffs/` beside the workspace and ends;
//! Lillignode reads that folder and takes each file in as a card.
//!
//! Lillignode vouches for what it sends, never for who proposed it: any
//! program running as this user can write into the folder, and every agent
//! runs as this user. So the card says who it *says* it is from.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

/// What every agent is given while hand-offs are on, so `lillignode
/// handoff` works from inside it without being on PATH: where the program
/// is, and the folder its workspace is in.
pub fn agents_env(state: &Path) -> Vec<(String, String)> {
    let mut given = vec![("LILLIGNODE_STATE_DIR".to_string(), state.display().to_string())];
    if let Ok(exe) = std::env::current_exe() {
        given.push(("LILLIGNODE_EXE".to_string(), exe.display().to_string()));
        // Its folder last on PATH, so `lillignode handoff` is found by name
        // and nothing beside it stands in for a program found earlier.
        if let Some(dir) = exe.parent() {
            let mut paths: Vec<PathBuf> =
                std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
            paths.push(dir.to_path_buf());
            if let Ok(joined) = std::env::join_paths(paths) {
                given.push(("PATH".to_string(), joined.to_string_lossy().to_string()));
            }
        }
    }
    given
}

/// The folder beside the workspace that proposals are written into.
pub const FOLDER: &str = "handoffs";

/// The most a hand-off's words may hold, in characters.
pub const MOST_WORDS: usize = 4000;

/// The most cards that may wait for the person at once.
pub const MOST_WAITING: usize = 20;
/// How old a half-written proposal is when the window clears it.
const PART_LEFT_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// A proposal file larger than this is refused unread: room for the most
/// words in any script, and the rest of the file.
const MOST_FILE: u64 = 4 * MOST_WORDS as u64 + 2048;

/// No more proposal files than this are read at one look.
const MOST_AT_ONCE: usize = 25;

/// At most this many cards raised for the person wait at once.
pub const MOST_FOR_YOU: usize = 5;

/// How many cards that are finished with are kept, to say what became of
/// them.
const KEEP_DONE: usize = 20;

/// What became of a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardState {
    /// Waiting for the person.
    Waiting,
    /// Approved: typed at the next look into the agent whose key it was
    /// when the person approved, not looked up again by name. It stays held,
    /// and can be undone, while the person has an unfinished line there.
    Held { agent: u64 },
    /// Its words are in the receiving agent; its Enter waits until the
    /// agent has taken them in.
    Sending { to_label: String },
    /// Typed into the receiving agent at this time.
    Sent { at: SystemTime, to_label: String },
    /// Approved, and not typed: why.
    NotSent(String),
    /// Thrown away by the person.
    Dismissed,
}

impl CardState {
    /// Still for the person to act on: waiting, held, or not sent.
    pub fn open(&self) -> bool {
        matches!(self, CardState::Waiting | CardState::Held { .. } | CardState::NotSent(_))
    }

    pub fn slug(&self) -> &'static str {
        match self {
            CardState::Waiting => "waiting",
            CardState::Held { .. } => "held",
            CardState::Sending { .. } => "sending",
            CardState::Sent { .. } => "sent",
            CardState::NotSent(_) => "not-sent",
            CardState::Dismissed => "dismissed",
        }
    }
}

/// One hand-off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    /// Who the proposal says it is from. Not checked: it cannot be.
    pub from: Option<String>,
    /// The agent it is for, as named in the proposal: a name, a name and
    /// folder, or `lead`.
    pub to: String,
    /// Exactly what will be typed.
    pub words: String,
    pub made_at: SystemTime,
    pub state: CardState,
    /// Lillignode's own key for the sender's seat, for this launch, once the
    /// proposal's proof was found made with it. Kept in memory only, never
    /// shown. Ties the card to its sender.
    pub seat_key: Option<String>,
    /// The proof a proposal came with, and the text it is a proof of: made
    /// by the connector with its seat's key (see `seat_key::proof`). The
    /// key itself is never in a proposal.
    pub seat_proof: Option<(String, String)>,
    /// What a card raised for the person carries besides its words, checked
    /// when it is read (see `checked_extra`): a finished-work record,
    /// options with one recommended, or agents to start. Shown on the page.
    pub extra: Option<Value>,
    /// The proposal's own id (its file's name), where an answer for a
    /// sender that waits is left (see `answer_file`).
    pub proposal: Option<String>,
    /// What the person answered on it, once they did ("accept",
    /// "send-back", "choose" and the rest of `Engine::card_reply`): kept
    /// with the card and shown, so a finished record says it in any browser.
    pub answer: Option<String>,
}

impl Card {
    /// A short check of the words, so an approval is bound to the words the
    /// page showed.
    pub fn check(&self) -> String {
        check(&format!("{}\u{0}{}\u{0}{}", self.id, self.to, self.words))
    }
}

/// FNV-1a, 64 bits, as hex: enough to tell the words the page showed from
/// any other words for the same card.
pub fn check(words: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in words.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Why these words cannot be a hand-off, or None. Line breaks are allowed;
/// no other control character is, since one could move the receiving
/// agent's cursor or answer its questions.
pub fn bad_words(words: &str) -> Option<String> {
    if words.trim().is_empty() {
        return Some("there are no words to hand off".into());
    }
    let count = words.chars().count();
    if count > MOST_WORDS {
        return Some(format!("the words are {count} characters long; at most {MOST_WORDS} are taken"));
    }
    if let Some(c) = words.chars().find(|c| c.is_control() && *c != '\n') {
        return Some(format!(
            "the words hold a control character (U+{:04X}), which is never typed into an agent",
            c as u32
        ));
    }
    if let Some(c) = words.chars().find(|c| hidden(*c)) {
        return Some(format!(
            "the words hold a character that does not show (U+{:04X}); only words that can all be read are typed \
             into an agent",
            c as u32
        ));
    }
    None
}

/// A character that shows nothing, or changes how what is around it shows:
/// with one, the words the person reads are not the words typed.
pub fn hidden(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F
        | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB | 0xE0000..=0xE0FFF | 0xF0000..=0x10FFFF)
}

/// The folder proposals go into, beside the workspace.
pub fn folder(state: &Path) -> PathBuf {
    state.join(FOLDER)
}

/// Writes one proposal into the folder, as `lillignode handoff` does. It
/// sends nothing to any agent.
pub fn propose(
    state: &Path,
    to: &str,
    from: Option<&str>,
    seat_key: Option<&str>,
    words: &str,
) -> Result<PathBuf, String> {
    propose_with(state, to, from, seat_key, words, None)
}

/// As `propose`, with what a card for the person carries besides its words
/// (see `checked_extra`). Returns the proposal's file.
pub fn propose_with(
    state: &Path,
    to: &str,
    from: Option<&str>,
    seat_key: Option<&str>,
    words: &str,
    extra: Option<&Value>,
) -> Result<PathBuf, String> {
    if let Some(extra) = extra {
        checked_extra(extra)?;
    }
    if let Some(why) = bad_words(words) {
        return Err(why);
    }
    if to.trim().is_empty() {
        return Err("say who it is for, with --to".into());
    }
    let dir = folder(state);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{} could not be made ({e})", dir.display()))?;
    // Only whole proposals wait to be read; a half-written one does not count.
    let waiting = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "json")).count()
        })
        .unwrap_or(0);
    if waiting >= MOST_WAITING {
        return Err(format!("{waiting} hand-offs are already waiting to be read; none was added"));
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let mut v = json!({ "version": 1, "to": to, "from": from, "words": words, "extra": extra });
    // A proof made with the seat's key, never the key: one read from this
    // file proves this proposal only, which Lillignode takes in once.
    if let Some(key) = seat_key {
        v["seat_proof"] = json!(crate::seat_key::proof(key, &format!("{id}\u{0}{}", signed(&v))));
    }
    let text = v.to_string();
    if text.len() as u64 > MOST_FILE {
        return Err("the hand-off is too long to keep; make the words shorter".into());
    }
    // Written whole under another name, then named as one to read: the
    // window never reads half of it.
    let part = dir.join(format!("{id}.part"));
    let path = dir.join(format!("{id}.json"));
    let written = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        std::io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&part, &path)
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{} could not be written ({e})", path.display()));
    }
    Ok(path)
}

/// Takes in every proposal waiting in the folder: each is read, removed,
/// and becomes a card, or a reason it was refused. Nothing in the folder is
/// followed or run.
pub fn take_in(state: &Path, now: SystemTime) -> Vec<Result<Card, String>> {
    take_in_named(state, now).into_iter().map(|(_, c)| c).collect()
}

/// As `take_in`, with each proposal's own id (its file's name).
pub fn take_in_named(state: &Path, now: SystemTime) -> Vec<(String, Result<Card, String>)> {
    let dir = folder(state);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let files: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file() && !t.is_symlink()))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(now), e.path()))
        .collect();
    let (mut found, parts): (Vec<_>, Vec<_>) =
        files.into_iter().partition(|(_, p)| p.extension().is_some_and(|x| x == "json"));
    // A half-written proposal is renamed to .json within moments. One older
    // than that was left by a connector stopped mid-write, and is cleared.
    for (at, path) in parts {
        let stale = now.duration_since(at).is_ok_and(|age| age >= PART_LEFT_AFTER);
        if stale && path.extension().is_some_and(|x| x == "part") {
            let _ = std::fs::remove_file(&path);
        }
    }
    found.sort();
    found.truncate(MOST_AT_ONCE);
    let mut out = Vec::new();
    for (_, path) in found {
        // Looked at without following a link, and read only if still a
        // plain file of a size that can be a hand-off.
        let plain =
            std::fs::symlink_metadata(&path).ok().filter(|m| m.file_type().is_file() && m.len() <= MOST_FILE);
        let read = plain.and_then(|_| {
            let file = std::fs::File::open(&path).ok()?;
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::Read::take(file, MOST_FILE), &mut text).ok()?;
            Some(text)
        });
        let _ = std::fs::remove_file(&path);
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let card = match read {
            None => Err("a hand-off that was too large, or could not be read, was refused".into()),
            Some(text) => card_from(&text, now).map(|mut c| {
                c.proposal =
                    (stem.len() == 32 && stem.chars().all(|c| c.is_ascii_hexdigit())).then(|| stem.clone());
                // The proof covers the proposal's id, its file's name.
                c.seat_proof = c
                    .seat_proof
                    .take()
                    .filter(|_| c.proposal.is_some())
                    .map(|(p, t)| (p, format!("{stem}\u{0}{t}")));
                c
            }),
        };
        out.push((stem, card));
    }
    out
}

/// What a proposal's proof covers besides its id: whom it is for, whom
/// from, its words and what else it carries, as the file has them.
fn signed(v: &Value) -> String {
    format!("{}\u{0}{}\u{0}{}\u{0}{}", v["to"], v["from"], v["words"], v["extra"])
}

fn card_from(text: &str, now: SystemTime) -> Result<Card, String> {
    let v: Value =
        serde_json::from_str(text).map_err(|_| "a hand-off that was not readable was refused".to_string())?;
    let to = v["to"].as_str().filter(|t| !t.trim().is_empty()).ok_or("a hand-off for no one was refused")?;
    let words = v["words"].as_str().ok_or("a hand-off with no words was refused")?;
    if let Some(why) = bad_words(words) {
        return Err(format!("a hand-off for {} was refused: {why}", clip(to)));
    }
    // The window's own id, never one from the file.
    let id = uuid::Uuid::new_v4().simple().to_string();
    Ok(Card {
        id,
        from: v["from"].as_str().filter(|f| !f.trim().is_empty()).map(clip),
        to: clip(to),
        words: words.to_string(),
        made_at: now,
        state: CardState::Waiting,
        seat_key: None,
        seat_proof: v["seat_proof"].as_str().filter(|p| p.len() == 64).map(|p| (p.to_string(), signed(&v))),
        extra: match &v["extra"] {
            Value::Null => None,
            // Between agents, only which of the lead's steps it is for.
            extra if !to.trim().eq_ignore_ascii_case("you") && extra["step"].is_null() => {
                return Err(format!(
                    "a hand-off for {} was refused: only a card for the person carries more than words",
                    clip(to)
                ))
            }
            extra => Some(
                checked_extra(extra).map_err(|why| format!("a card for {} was refused: {why}", clip(to)))?,
            ),
        },
        proposal: None,
        answer: None,
    })
}

/// The agent kinds a card may ask to start: the ones Lillignode knows.
pub fn start_kinds() -> Vec<&'static str> {
    crate::abilities::KINDS.iter().map(|k| k.name).collect()
}
/// The most agents one card may ask to start.
pub const MOST_TO_START: usize = 6;

/// What a card for the person may carry besides its words, rebuilt from
/// only the fields Lillignode knows, each checked; anything else refused:
/// `finished` (asked, why, changed, before, after, checked: text; path:
/// a path; waits: whether it waits on the person), `options` (2 to 4, at
/// most one `recommended`; `wait`: the sender waits for the choice), or
/// `start` (1 to 6 agents, each a known kind and a model name or none).
/// `steps` is no card but the lead's list for a job, with the job's number
/// and title (see `steps`), and `note` none but a note for the project (see
/// `notes`). A hand-off between agents may carry `step` and its `job`, and
/// finished work too: which of the lead's steps it is for. Finished work may
/// also carry `lines`, checks of its job's lines, and `rules`, the numbers
/// of the person's rules it went by.
pub fn checked_extra(extra: &Value) -> Result<Value, String> {
    if !extra["steps"].is_null() {
        crate::steps::checked_lines(&extra["known_by"])?;
        let steps = crate::steps::checked(&extra["steps"])?;
        crate::picks::checked(&extra["picks"], steps.len())?;
        return Ok(json!({
            "steps": steps,
            "picks": extra["picks"].as_array().map(|_| extra["picks"].clone()),
            "job": crate::steps::checked_job(&extra["job"])?,
            "title": crate::steps::checked_title(&extra["title"])?,
            "known_by": extra["known_by"].as_array().map(|_| extra["known_by"].clone()),
            "goes_out": extra["goes_out"] == true,
        }));
    }
    if !extra["draft"].is_null() {
        let d = &extra["draft"];
        return Ok(json!({ "draft": match &d["draft"] {
            Value::Null => json!({ "files": crate::drafts::checked(&d["files"])?, "job": crate::steps::checked_job(&d["job"])? }),
            n => json!({ "draft": n.as_u64().ok_or("draft is a draft's number, as open_draft gave it")? }),
        } }));
    }
    if !extra["look"].is_null() {
        let l = &extra["look"];
        let found = crate::second_look::checked(&l["faults"], &l["remarks"])?;
        crate::steps::checked_checks(&l["lines"])?;
        return Ok(json!({ "look": {
            "job": crate::steps::checked_job(&l["job"])?.ok_or("say which job you looked at, as job")?,
            "faults": found.faults,
            "remarks": found.remarks,
            "lines": l["lines"],
        } }));
    }
    if !extra["step"].is_null() {
        return Ok(json!({
            "step": crate::steps::checked_number(&extra["step"])?,
            "job": crate::steps::checked_job(&extra["job"])?,
        }));
    }
    if !extra["note"].is_null() {
        return Ok(json!({ "note": crate::notes::checked(extra["note"].as_str().unwrap_or_default())? }));
    }
    let text = |v: &Value, most: usize, what: &str| -> Result<Option<String>, String> {
        match v {
            Value::Null => Ok(None),
            Value::String(s) if s.chars().count() <= most && bad_words(s).is_none() => {
                Ok(Some(s.trim().to_string()))
            }
            _ => Err(format!("{what} must be text of at most {most} characters, with no control characters")),
        }
    };
    if !extra["finished"].is_null() {
        let f = &extra["finished"];
        let mut out = serde_json::Map::new();
        for k in ["asked", "why", "changed", "before", "after", "checked"] {
            if let Some(t) = text(&f[k], 600, k)? {
                out.insert(k.into(), Value::String(t));
            }
        }
        if let Some(p) = text(&f["path"], 300, "path")? {
            out.insert("path".into(), Value::String(p));
        }
        if !f["step"].is_null() {
            out.insert("step".into(), json!(crate::steps::checked_number(&f["step"])?));
        }
        let checks = crate::steps::checked_checks(&f["lines"])?;
        if !checks.is_empty() {
            let checks =
                checks.iter().map(|(n, how, seen)| json!({ "line": n, "how": how.words(), "seen": seen }));
            out.insert("lines".into(), checks.collect());
        }
        if out.contains_key("step") || out.contains_key("lines") {
            out.insert("job".into(), json!(crate::steps::checked_job(&f["job"])?));
        }
        let rules: Vec<u64> = f["rules"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
        if !rules.is_empty() {
            out.insert("rules".into(), json!(rules.into_iter().take(crate::rules::MOST).collect::<Vec<_>>()));
        }
        out.insert("waits".into(), Value::Bool(f["waits"].as_bool().unwrap_or(true)));
        return Ok(json!({ "finished": out }));
    }
    if !extra["options"].is_null() {
        let Some(all) = extra["options"].as_array().filter(|a| (2..=4).contains(&a.len())) else {
            return Err("give 2 to 4 options".into());
        };
        let mut options = Vec::new();
        for o in all {
            let t = text(o, 120, "an option")?.filter(|t| !t.is_empty()).ok_or("an option is empty")?;
            if t.contains('\n') {
                return Err("an option is one line".into());
            }
            options.push(t);
        }
        let recommended = match &extra["recommended"] {
            Value::Null => None,
            v => Some(
                v.as_u64()
                    .filter(|i| (*i as usize) < options.len())
                    .ok_or("recommended must be the number of one option, from 0")?,
            ),
        };
        return Ok(
            json!({ "options": options, "recommended": recommended, "wait": extra["wait"].as_bool().unwrap_or(false) }),
        );
    }
    if !extra["start"].is_null() {
        let Some(all) = extra["start"].as_array().filter(|a| (1..=MOST_TO_START).contains(&a.len())) else {
            return Err(format!("ask to start 1 to {MOST_TO_START} agents"));
        };
        let mut start = Vec::new();
        for a in all {
            let kinds = start_kinds();
            let kind = a["kind"]
                .as_str()
                .and_then(|k| kinds.iter().find(|n| n.eq_ignore_ascii_case(k.trim())))
                .ok_or_else(|| format!("each agent's kind must be one of: {}", kinds.join(", ")))?;
            let model = match &a["model"] {
                Value::Null => None,
                // Grok Build is started with no options, so a model for it could not be kept.
                // OpenCode's screen takes none at its start.
                Value::String(_) if matches!(*kind, "Grok Build" | "OpenCode") => {
                    return Err(format!("{kind}'s model cannot be set from a card; leave it out"))
                }
                Value::String(m)
                    if m.len() <= 40
                        && m.starts_with(|c: char| c.is_ascii_alphanumeric())
                        && m.chars().all(|c| c.is_ascii_alphanumeric() || "._-:/".contains(c)) =>
                {
                    Some(m.clone())
                }
                _ => return Err("a model is a name of at most 40 letters, digits, . _ - : or /, starting with a letter or digit".into()),
            };
            start.push(json!({ "kind": kind, "model": model }));
        }
        return Ok(json!({ "start": start }));
    }
    Err("a card carries finished work, options, or agents to start".into())
}

/// Where the answer to a proposal whose sender waits is left: the state
/// folder's `handoff-answers`, by the proposal's id. Read by the
/// connector, never by anyone else.
pub fn answer_file(state: &Path, proposal: &str) -> PathBuf {
    state.join("handoff-answers").join(format!("{proposal}.json"))
}

/// Leaves the answer to a proposal, for the connector that waits for it.
pub fn leave_answer(state: &Path, proposal: &str, answer: &Value) -> Result<(), String> {
    let file = answer_file(state, proposal);
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else { return Ok(()) };
    std::fs::create_dir_all(folder)
        .and_then(|()| crate::private::write_whole(folder, &name.to_string_lossy(), answer.to_string()))
        .map_err(|e| format!("the answer could not be kept ({e})"))
}

/// Clears the answers no connector read: it had stopped waiting.
pub fn clear_answers(state: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(state.join("handoff-answers")) else { return };
    for e in entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())) {
        let at = e.metadata().and_then(|m| m.modified()).unwrap_or(now);
        if now.duration_since(at).is_ok_and(|age| age >= ANSWER_LEFT_AFTER) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// How old an answer is when nobody can be waiting for it any more.
const ANSWER_LEFT_AFTER: std::time::Duration = std::time::Duration::from_secs(3600);

/// Names are shown, never long: at most 80 characters, no control ones.
fn clip(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// The file in the state folder where cards are kept across a quit and a
/// start: those still for the person, and finished-work records.
pub const KEPT: &str = "cards.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct KeptCard {
    id: String,
    from: Option<String>,
    to: String,
    words: String,
    /// Milliseconds since 1970.
    made_at: u64,
    /// "waiting", "not-sent" or "dismissed".
    state: String,
    #[serde(default)]
    why: Option<String>,
    /// It came through its sender's own connector when it was kept.
    #[serde(default)]
    tied: bool,
    #[serde(default)]
    extra: Option<Value>,
    #[serde(default)]
    answer: Option<String>,
}

/// Whether a card is kept: still for the person to act on, or a finished
/// record. One approved and still held is kept as waiting. One caught
/// between its words and its Enter is kept as not sent, with why: the
/// agent it was for has gone with the quit, and the Enter never came.
fn kept_state(card: &Card) -> Option<(&'static str, Option<String>)> {
    match &card.state {
        CardState::Waiting | CardState::Held { .. } => Some(("waiting", None)),
        CardState::NotSent(why) => Some(("not-sent", Some(why.clone()))),
        CardState::Sending { to_label } => Some((
            "not-sent",
            Some(format!("Lillignode closed after typing it to {to_label} and before pressing Enter")),
        )),
        CardState::Dismissed if card.extra.as_ref().is_some_and(|x| x["finished"].is_object()) => {
            Some(("dismissed", None))
        }
        _ => None,
    }
}

/// The cards to keep, as the file holds them. `tied` says whether a card came
/// through its sender's own connector.
pub fn kept_text(cards: &Cards, tied: &dyn Fn(&Card) -> bool) -> String {
    let millis = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let kept: Vec<KeptCard> = cards
        .cards
        .iter()
        .filter_map(|c| {
            let (state, why) = kept_state(c)?;
            Some(KeptCard {
                id: c.id.clone(),
                from: c.from.clone(),
                to: c.to.clone(),
                words: c.words.clone(),
                made_at: millis(c.made_at),
                state: state.to_string(),
                why,
                tied: tied(c),
                extra: c.extra.clone(),
                answer: c.answer.clone(),
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "version": 1, "cards": kept })).unwrap_or_default()
}

/// The cards kept at the last quit, and for each whether it came through its
/// sender's own connector. Each is checked as a new one is: words, what it
/// carries. A sender that waited for its answer has gone with the quit, so an
/// answer now goes to it as a line. Nothing, if there is no such file; why
/// not, if it could not be read.
pub fn read_kept(state: &Path) -> Result<Vec<(Card, bool)>, String> {
    let text = match std::fs::read_to_string(state.join(KEPT)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("the cards kept at the last quit could not be read ({e})")),
    };
    #[derive(serde::Deserialize)]
    struct File {
        cards: Vec<KeptCard>,
    }
    let file: File = serde_json::from_str(&text)
        .map_err(|_| "the cards kept at the last quit were not readable".to_string())?;
    let mut cards = Vec::new();
    for k in file.cards.into_iter().take(MOST_WAITING + MOST_FOR_YOU + KEEP_DONE) {
        if bad_words(&k.words).is_some() || k.id.is_empty() || k.id.len() > 64 {
            continue;
        }
        let for_you = k.to.trim().eq_ignore_ascii_case("you");
        let extra = match k.extra.filter(|_| for_you).map(|x| checked_extra(&x)) {
            Some(Ok(mut x)) => {
                if x["wait"].as_bool() == Some(true) {
                    x["wait"] = Value::Bool(false);
                }
                Some(x)
            }
            Some(Err(_)) => continue,
            None => None,
        };
        let state = match (k.state.as_str(), k.why) {
            ("waiting", _) => CardState::Waiting,
            ("not-sent", Some(why)) => CardState::NotSent(why),
            ("dismissed", _) if extra.as_ref().is_some_and(|x| x["finished"].is_object()) => {
                CardState::Dismissed
            }
            _ => continue,
        };
        let clip = |t: String| t.chars().filter(|c| !c.is_control()).take(80).collect::<String>();
        cards.push((
            Card {
                id: k.id,
                from: k.from.map(clip),
                to: clip(k.to),
                words: k.words,
                made_at: SystemTime::UNIX_EPOCH + Duration::from_millis(k.made_at),
                state,
                seat_key: None,
                seat_proof: None,
                extra,
                proposal: None,
                answer: k.answer.map(clip),
            },
            k.tied,
        ));
    }
    Ok(cards)
}

/// The cards, oldest first, with what became of each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cards {
    pub cards: Vec<Card>,
}

impl Cards {
    pub fn add(&mut self, card: Card) -> Result<(), String> {
        // Cards raised for the person have a small limit of their own, so no
        // agent can fill the Board and keep hand-offs out. One that waits
        // for nobody takes no place, such as a question a rule has answered.
        let for_you = |c: &Card| c.to.trim().eq_ignore_ascii_case("you");
        let waits = card.state.open();
        if waits
            && for_you(&card)
            && self.cards.iter().filter(|c| for_you(c) && c.state.open()).count() >= MOST_FOR_YOU
        {
            return Err(format!("{MOST_FOR_YOU} cards for you are already waiting; this one was not added"));
        }
        if waits && self.waiting() >= MOST_WAITING {
            return Err(format!("{MOST_WAITING} hand-offs are already waiting; this one was not added"));
        }
        self.cards.push(card);
        self.forget_old();
        Ok(())
    }

    pub fn waiting(&self) -> usize {
        self.cards.iter().filter(|c| c.state.open()).count()
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Card> {
        self.cards.iter_mut().find(|c| c.id == id)
    }

    /// Only the newest finished cards are kept.
    fn forget_old(&mut self) {
        // A card still sending is not finished: its Enter will say what became of it.
        let done: Vec<usize> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.state.open() && !matches!(c.state, CardState::Sending { .. }))
            .map(|(i, _)| i)
            .collect();
        if done.len() > KEEP_DONE {
            let drop: Vec<usize> = done[..done.len() - KEEP_DONE].to_vec();
            let mut i = 0;
            self.cards.retain(|_| {
                let keep = !drop.contains(&i);
                i += 1;
                keep
            });
        }
    }

    pub fn finished(&mut self) {
        self.forget_old();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cards an agent raised are kept across a quit and a start: those still waiting, those not
    /// sent, and finished records. One on its way to an agent is not. Each is checked again.
    #[test]
    fn cards_for_the_person_and_finished_records_are_kept_across_a_quit() {
        let dir = std::env::temp_dir().join(format!("lillignode-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let card = |id: &str, to: &str, state: CardState, extra: Option<Value>| Card {
            id: id.into(),
            from: Some("b (w2)".into()),
            to: to.into(),
            words: format!("Words of {id}"),
            made_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            state,
            seat_key: Some("this-launch".into()),
            seat_proof: None,
            extra,
            proposal: Some("p1".into()),
            answer: None,
        };
        let choice =
            checked_extra(&json!({ "options": ["Keep", "Drop"], "recommended": 0, "wait": true })).unwrap();
        let record =
            checked_extra(&json!({ "finished": { "asked": "a", "path": "src/x.rs", "waits": false } }))
                .unwrap();
        let cards = Cards {
            cards: vec![
                card("waits", "you", CardState::Waiting, Some(choice)),
                Card {
                    answer: Some("accept".into()),
                    ..card("record", "you", CardState::Dismissed, Some(record))
                },
                card("handoff", "c", CardState::NotSent("c had stopped".into()), None),
                card("gone", "c", CardState::Sent { at: SystemTime::now(), to_label: "c".into() }, None),
                card("thrown", "c", CardState::Dismissed, None),
            ],
        };
        let text = kept_text(&cards, &|c| c.id != "handoff");
        assert!(!text.contains("this-launch"), "a launch's own key is never kept");
        std::fs::write(dir.join(KEPT), text).unwrap();
        let back = read_kept(&dir).unwrap();
        let ids: Vec<(&str, &str, bool)> =
            back.iter().map(|(c, t)| (c.id.as_str(), c.state.slug(), *t)).collect();
        assert_eq!(
            ids,
            [("waits", "waiting", true), ("record", "dismissed", true), ("handoff", "not-sent", false)]
        );
        let (waits, _) = &back[0];
        assert_eq!(waits.words, "Words of waits");
        assert_eq!(waits.made_at, SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        assert_eq!(waits.extra.as_ref().unwrap()["wait"], false, "its sender's wait ended with the quit");
        assert_eq!(waits.seat_key, None);
        assert_eq!(back[1].0.extra.as_ref().unwrap()["finished"]["path"], "src/x.rs");
        assert_eq!(back[1].0.answer.as_deref(), Some("accept"), "which answer a record got is kept");
        assert_eq!(back[0].0.answer, None);
        // A file someone changed is checked as a new card is.
        std::fs::write(dir.join(KEPT), r#"{"cards":[{"id":"x","to":"you","words":"ok","made_at":1,"state":"waiting","extra":{"evil":1}},{"id":"y","to":"c","words":"fine","made_at":1,"state":"held"}]}"#).unwrap();
        assert!(read_kept(&dir)
            .unwrap()
            .iter()
            .all(|(c, _)| c.extra.as_ref().is_none_or(|x| x.get("evil").is_none())));
        assert!(!read_kept(&dir).unwrap().iter().any(|(c, _)| c.id == "y"), "only the states kept");
        std::fs::write(dir.join(KEPT), "not json").unwrap();
        assert!(read_kept(&dir).is_err());
        std::fs::remove_file(dir.join(KEPT)).unwrap();
        assert!(read_kept(&dir).unwrap().is_empty(), "none kept: none");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_card_carries_is_rebuilt_from_known_fields_and_checked() {
        let f = checked_extra(
            &json!({ "finished": { "asked": "a", "path": "C:\\w\\x", "waits": false, "evil": "y" } }),
        )
        .unwrap();
        assert_eq!(
            f,
            json!({ "finished": { "asked": "a", "path": "C:\\w\\x", "waits": false } }),
            "unknown fields are dropped"
        );
        assert!(checked_extra(&json!({ "finished": { "why": "x".repeat(601) } })).is_err());
        assert!(
            checked_extra(&json!({ "finished": { "why": "a\u{1b}[2J" } })).is_err(),
            "no control characters"
        );
        let o = checked_extra(&json!({ "options": ["Keep it", "Drop it"], "recommended": 1, "wait": true }))
            .unwrap();
        assert_eq!(o["recommended"], 1);
        assert!(checked_extra(&json!({ "options": ["only one"] })).is_err());
        assert!(checked_extra(&json!({ "options": ["a", "b"], "recommended": 2 })).is_err());
        let st = checked_extra(
            &json!({ "start": [{ "kind": "codex", "model": "o9-mini" }, { "kind": "Claude Code" }] }),
        )
        .unwrap();
        assert_eq!(st["start"][0], json!({ "kind": "Codex", "model": "o9-mini" }));
        assert!(
            checked_extra(&json!({ "start": [{ "kind": "calc.exe" }] })).is_err(),
            "a known kind only, never a command"
        );
        assert!(checked_extra(&json!({ "start": [{ "kind": "Codex", "model": "x; rm -rf /" }] })).is_err());
        assert!(
            checked_extra(&json!({ "start": vec![json!({ "kind": "Codex" }); MOST_TO_START + 1] })).is_err()
        );
        assert!(checked_extra(&json!({ "other": 1 })).is_err());
        // From the security review: a model starts with a letter or digit; none for Grok Build; options are one line.
        assert!(checked_extra(
            &json!({ "start": [{ "kind": "Claude Code", "model": "--dangerously-skip-permissions" }] })
        )
        .is_err());
        for kind in ["Grok Build", "OpenCode"] {
            assert!(checked_extra(&json!({ "start": [{ "kind": kind, "model": "grok-4" }] })).is_err());
            assert!(checked_extra(&json!({ "start": [{ "kind": kind }] })).is_ok());
        }
        assert!(checked_extra(&json!({ "options": ["a
[From Lillignode] b", "c"] }))
        .is_err());
        // Only a card for the person carries more than its words.
        let hidden =
            json!({ "version": 1, "to": "codex", "words": "w", "extra": { "finished": { "waits": false } } })
                .to_string();
        assert!(card_from(&hidden, SystemTime::now()).is_err());
    }

    #[test]
    fn cards_for_the_person_stop_at_their_own_limit_and_leave_room_for_hand_offs() {
        let card = |i: usize, to: &str| Card {
            id: format!("c{i}"),
            from: Some("agent".into()),
            to: to.into(),
            words: "w".into(),
            made_at: SystemTime::now(),
            state: CardState::Waiting,
            seat_key: None,
            seat_proof: None,
            extra: None,
            proposal: None,
            answer: None,
        };
        let mut cards = Cards::default();
        for i in 0..MOST_FOR_YOU {
            cards.add(card(i, "you")).unwrap();
        }
        assert!(cards.add(card(99, "You")).unwrap_err().contains("for you"), "the limit, in any case");
        assert!(cards.add(card(100, "tests")).is_ok(), "hand-offs still get in");
    }

    fn folder_for_test(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-handoff-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_proposal_written_by_the_command_is_taken_in_once_as_a_card() {
        let state = folder_for_test("take");
        propose(&state, "Codex (api)", Some("Claude Code (lead)"), None, "Write the tests\nfor parse.rs")
            .unwrap();
        let now = SystemTime::now();
        let cards = take_in(&state, now);
        assert_eq!(cards.len(), 1);
        let card = cards[0].as_ref().unwrap();
        assert_eq!(card.to, "Codex (api)");
        assert_eq!(card.from.as_deref(), Some("Claude Code (lead)"));
        assert_eq!(card.words, "Write the tests\nfor parse.rs");
        assert_eq!(card.state, CardState::Waiting);
        assert!(take_in(&state, now).is_empty(), "taken in once: the file is gone");
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn words_with_control_characters_or_too_many_are_refused() {
        assert!(bad_words("fine\nwords").is_none());
        assert!(bad_words("  ").is_some());
        assert!(bad_words("an escape \u{1b}[2J").unwrap().contains("U+001B"));
        assert!(bad_words("a carriage\rreturn").is_some());
        assert!(bad_words(&"x".repeat(MOST_WORDS + 1)).unwrap().contains("at most"));
        for sly in [
            "run\u{202E}evil",
            "a\u{2066}b",
            "tag\u{E0041}",
            "zero\u{200B}width",
            "soft\u{AD}hy",
            "vs\u{FE0F}",
        ] {
            assert!(bad_words(sly).unwrap().contains("does not show"), "{sly:?}");
        }
        assert!(bad_words("日本語のテスト, émigré, naïve").is_none());
        let state_cjk = folder_for_test("cjk");
        assert!(
            propose(&state_cjk, "a", None, None, &"語".repeat(MOST_WORDS)).is_ok(),
            "the most words in any script fit"
        );
        assert_eq!(take_in(&state_cjk, SystemTime::now()).len(), 1);
        assert!(take_in(&state_cjk, SystemTime::now()).is_empty());
        let _ = std::fs::remove_dir_all(&state_cjk);
        let state = folder_for_test("bad");
        assert!(propose(&state, "a", None, None, "\u{7}").is_err());
        // Written by something else, past the command: refused on the way in.
        std::fs::create_dir_all(folder(&state)).unwrap();
        std::fs::write(folder(&state).join("x.json"), r#"{"to":"a","words":"ring \u0007"}"#).unwrap();
        std::fs::write(folder(&state).join("y.json"), "not json").unwrap();
        std::fs::write(folder(&state).join("z.json"), "x".repeat(9000)).unwrap();
        let cards = take_in(&state, SystemTime::now());
        assert_eq!(cards.len(), 3);
        assert!(cards.iter().all(Result::is_err), "{cards:?}");
        assert!(std::fs::read_dir(folder(&state)).unwrap().next().is_none(), "each file removed");
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn the_check_tells_other_words_apart() {
        assert_eq!(check("a"), check("a"));
        assert_ne!(check("a"), check("b"));
        assert_eq!(check("").len(), 16);
    }

    #[test]
    fn no_more_than_twenty_wait_and_only_twenty_finished_are_kept() {
        let mut cards = Cards::default();
        let card = |i: usize| Card {
            id: format!("{i:032x}"),
            from: None,
            to: "a".into(),
            words: "w".into(),
            made_at: SystemTime::UNIX_EPOCH,
            state: CardState::Waiting,
            seat_key: None,
            seat_proof: None,
            extra: None,
            proposal: None,
            answer: None,
        };
        for i in 0..MOST_WAITING {
            cards.add(card(i)).unwrap();
        }
        assert!(cards.add(card(99)).is_err());
        for c in &mut cards.cards {
            c.state = CardState::Dismissed;
        }
        for i in 100..110 {
            cards.add(card(i)).unwrap();
        }
        let done = cards.cards.iter().filter(|c| c.state == CardState::Dismissed).count();
        assert_eq!(done, 20.min(KEEP_DONE));
        assert_eq!(cards.waiting(), 10);
    }
}
