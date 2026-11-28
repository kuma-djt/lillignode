//! Hand-offs: passing work from one agent to another, on the person's yes.
//! Off unless `"handoffs": true`.
//!
//! A hand-off is a card: who it says it is from, who it is to, and the
//! exact words that will be typed into the receiving agent. Nothing is
//! typed until the person approves the card on the page; then it waits
//! `UNDO_FOR`, and Lillignode types the words, as the page's message box
//! does. An agent proposes one by running `lillignode handoff`, which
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
        // Its folder first on PATH, so `lillignode handoff` is found by name.
        if let Some(dir) = exe.parent() {
            let mut paths = vec![dir.to_path_buf()];
            if let Some(path) = std::env::var_os("PATH") {
                paths.extend(std::env::split_paths(&path));
            }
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

/// A proposal file larger than this is refused unread.
const MOST_FILE: u64 = 8 * 1024;

/// How long an approved hand-off waits before it is typed, for an Undo.
pub const UNDO_FOR: Duration = Duration::from_secs(10);

/// How many cards that are finished with are kept, to say what became of
/// them.
const KEEP_DONE: usize = 20;

/// What became of a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardState {
    /// Waiting for the person.
    Waiting,
    /// Approved: typed at `due` into the agent whose key it was when the
    /// person approved, unless undone first. Not looked up again by name.
    Held { due: SystemTime, agent: u64 },
    /// Typed into the receiving agent at this time.
    Sent { at: SystemTime, to_label: String },
    /// Approved, and not typed: why.
    NotSent(String),
    /// Thrown away by the person.
    Dismissed,
}

impl CardState {
    pub fn slug(&self) -> &'static str {
        match self {
            CardState::Waiting => "waiting",
            CardState::Held { .. } => "held",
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
}

impl Card {
    /// A short check of the words, so an approval is bound to the words the
    /// page showed.
    pub fn check(&self) -> String {
        check(&format!("{}\u{0}{}", self.to, self.words))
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
    None
}

/// The folder proposals go into, beside the workspace.
pub fn folder(state: &Path) -> PathBuf {
    state.join(FOLDER)
}

/// Writes one proposal into the folder, as `lillignode handoff` does. It
/// sends nothing to any agent.
pub fn propose(state: &Path, to: &str, from: Option<&str>, words: &str) -> Result<PathBuf, String> {
    if let Some(why) = bad_words(words) {
        return Err(why);
    }
    if to.trim().is_empty() {
        return Err("say who it is for, with --to".into());
    }
    let dir = folder(state);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{} could not be made ({e})", dir.display()))?;
    let waiting = std::fs::read_dir(&dir).map(|d| d.filter_map(Result::ok).count()).unwrap_or(0);
    if waiting >= MOST_WAITING {
        return Err(format!("{waiting} hand-offs are already waiting to be read; none was added"));
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let path = dir.join(format!("{id}.json"));
    let text = json!({ "version": 1, "id": id, "to": to, "from": from, "words": words }).to_string();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("{} could not be written ({e})", path.display()))?;
    std::io::Write::write_all(&mut file, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Takes in every proposal waiting in the folder: each is read, removed,
/// and becomes a card, or a reason it was refused. Nothing in the folder is
/// followed or run.
pub fn take_in(state: &Path, now: SystemTime) -> Vec<Result<Card, String>> {
    let dir = folder(state);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut found: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(now), e.path()))
        .filter(|(_, p)| p.extension().is_some_and(|x| x == "json"))
        .collect();
    found.sort();
    let mut out = Vec::new();
    for (_, path) in found {
        let read = std::fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= MOST_FILE)
            .and_then(|_| std::fs::read_to_string(&path).ok());
        let _ = std::fs::remove_file(&path);
        out.push(match read {
            None => Err("a hand-off that was too large, or could not be read, was refused".into()),
            Some(text) => card_from(&text, now),
        });
    }
    out
}

fn card_from(text: &str, now: SystemTime) -> Result<Card, String> {
    let v: Value =
        serde_json::from_str(text).map_err(|_| "a hand-off that was not readable was refused".to_string())?;
    let to = v["to"].as_str().filter(|t| !t.trim().is_empty()).ok_or("a hand-off for no one was refused")?;
    let words = v["words"].as_str().ok_or("a hand-off with no words was refused")?;
    if let Some(why) = bad_words(words) {
        return Err(format!("a hand-off for {} was refused: {why}", clip(to)));
    }
    let id = v["id"]
        .as_str()
        .filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
    Ok(Card {
        id,
        from: v["from"].as_str().filter(|f| !f.trim().is_empty()).map(clip),
        to: clip(to),
        words: words.to_string(),
        made_at: now,
        state: CardState::Waiting,
    })
}

/// Names are shown, never long: at most 80 characters, no control ones.
fn clip(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// The cards, oldest first, with what became of each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cards {
    pub cards: Vec<Card>,
    /// What was refused on the way in, newest last, so it can be said.
    pub refused: Vec<String>,
}

impl Cards {
    pub fn add(&mut self, card: Card) -> Result<(), String> {
        if self.waiting() >= MOST_WAITING {
            return Err(format!("{MOST_WAITING} hand-offs are already waiting; this one was not added"));
        }
        self.cards.push(card);
        self.forget_old();
        Ok(())
    }

    pub fn waiting(&self) -> usize {
        self.cards.iter().filter(|c| matches!(c.state, CardState::Waiting | CardState::Held { .. })).count()
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Card> {
        self.cards.iter_mut().find(|c| c.id == id)
    }

    /// Only the newest finished cards are kept.
    fn forget_old(&mut self) {
        let done: Vec<usize> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| !matches!(c.state, CardState::Waiting | CardState::Held { .. }))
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

    fn folder_for_test(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-handoff-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_proposal_written_by_the_command_is_taken_in_once_as_a_card() {
        let state = folder_for_test("take");
        propose(&state, "Codex (api)", Some("Claude Code (lead)"), "Write the tests\nfor parse.rs").unwrap();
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
        let state = folder_for_test("bad");
        assert!(propose(&state, "a", None, "\u{7}").is_err());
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
