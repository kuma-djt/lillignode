//! Crew talk: the hand-offs agents pass each other in one project, counted
//! against three bounds the person sets: how many in all, how many in a row
//! between the same two agents, and how many with nothing changed in the
//! project's folder. A bound reached holds the talk: nothing more is passed
//! until the person says Keep going, Stop, or tells them something. The
//! person can also pause it at any time.
//!
//! This file only counts and decides; the engine passes or holds each
//! hand-off, and the page shows the count. It names nothing of the
//! drawing or the keys.

use std::path::Path;
use std::time::SystemTime;

/// The bounds, from the settings file, or these defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Crew messages in one project before the talk is held.
    pub messages: usize,
    /// Messages in a row between the same two agents before it is held.
    pub turns: usize,
    /// Messages in a row with nothing changed in the folder before it is held.
    pub no_progress: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds { messages: 20, turns: 4, no_progress: 6 }
    }
}

/// Why a project's crew talk is held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// The person pressed Pause.
    Paused,
    /// As many crew messages as the bound allows were passed.
    Messages,
    /// The same two agents passed the bound's messages in a row.
    Turns(String, String),
    /// The bound's messages were passed with nothing changed in the folder.
    NoProgress,
}

impl Held {
    /// Said on the Board and on the held card.
    pub fn words(&self, b: &Bounds, limit: usize) -> String {
        match self {
            Held::Paused => "paused by you".into(),
            Held::Messages => format!("{limit} crew messages were passed, the most allowed"),
            Held::Turns(a, z) => format!("{a} and {z} went back and forth {} times", b.turns),
            Held::NoProgress => {
                format!("{} crew messages were passed with no file in the folder changed", b.no_progress)
            }
        }
    }

    /// A bound reached, as opposed to the person's own Pause.
    pub fn is_bound(&self) -> bool {
        *self != Held::Paused
    }
}

/// One project's crew talk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    /// Crew messages passed in this run.
    pub count: usize,
    /// How many may be passed before it is held: the bound, raised by each Keep going.
    pub limit: usize,
    /// The two agents of the latest messages, in order of name, and how many in a row.
    pair: Option<(String, String)>,
    streak: usize,
    /// Messages passed since the folder last changed.
    quiet: usize,
    /// The newest change seen in the folder when the last message was passed.
    seen_change: Option<SystemTime>,
    pub held: Option<Held>,
    /// Every crew message, as a line on the Board, the newest last: the
    /// last `KEEP_LINES` only, and how many came before them.
    pub lines: Vec<Line>,
    pub earlier: usize,
    /// The cards held by the bound or the pause, waiting for the person.
    pub held_cards: Vec<String>,
    /// The card raised for the person when a bound was reached, while it waits.
    pub card: Option<String>,
}

/// One crew message on the Board: who to whom, its first words, when, and
/// whether it is held rather than passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The hand-off card it came from.
    pub card: String,
    pub from: String,
    pub to: String,
    pub words: String,
    pub at: SystemTime,
    pub held: bool,
    /// Held, then dropped by the person's Stop or Tell them something: never sent.
    pub dropped: bool,
}

/// The most lines a project's talk keeps.
pub const KEEP_LINES: usize = 40;

impl Talk {
    pub fn new(b: &Bounds) -> Self {
        Talk {
            count: 0,
            limit: b.messages,
            pair: None,
            streak: 0,
            quiet: 0,
            seen_change: None,
            held: None,
            lines: Vec::new(),
            earlier: 0,
            held_cards: Vec::new(),
            card: None,
        }
    }

    /// A line on the Board for a crew message, passed or held. Only its
    /// first line, at most 120 characters, is kept.
    pub fn line(&mut self, card: &str, from: &str, to: &str, words: &str, at: SystemTime, held: bool) {
        let first: String = words
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        self.lines.push(Line {
            card: card.to_string(),
            from: from.to_string(),
            to: to.to_string(),
            words: first,
            at,
            held,
            dropped: false,
        });
        if self.lines.len() > KEEP_LINES {
            self.lines.remove(0);
            self.earlier += 1;
        }
    }

    /// The two agents of the latest messages, and how many in a row.
    pub fn in_a_row(&self) -> Option<(&str, &str, usize)> {
        self.pair.as_ref().map(|(a, z)| (a.as_str(), z.as_str(), self.streak))
    }

    /// Messages passed since the folder last changed.
    pub fn quiet(&self) -> usize {
        self.quiet
    }

    pub fn pair_of(from: &str, to: &str) -> (String, String) {
        if from <= to {
            (from.to_string(), to.to_string())
        } else {
            (to.to_string(), from.to_string())
        }
    }

    /// Before a message from `from` to `to` is passed: None to pass it, or
    /// why it is held. A bound reached holds the talk from then on.
    /// `newest` is the newest change in the folder now.
    pub fn check(&mut self, from: &str, to: &str, newest: Option<SystemTime>, b: &Bounds) -> Option<Held> {
        if let Some(h) = &self.held {
            return Some(h.clone());
        }
        let progressed = newest.is_some_and(|n| self.seen_change.is_none_or(|s| n > s));
        let held = if self.count >= self.limit {
            Some(Held::Messages)
        } else if self.pair.as_ref() == Some(&Self::pair_of(from, to)) && self.streak >= b.turns {
            let (a, z) = Self::pair_of(from, to);
            Some(Held::Turns(a, z))
        } else if !progressed && self.quiet >= b.no_progress {
            Some(Held::NoProgress)
        } else {
            None
        };
        self.held.clone_from(&held);
        held
    }

    /// A message from `from` to `to` was passed.
    pub fn passed(&mut self, from: &str, to: &str, newest: Option<SystemTime>) {
        self.count += 1;
        let pair = Self::pair_of(from, to);
        if self.pair.as_ref() == Some(&pair) {
            self.streak += 1;
        } else {
            self.pair = Some(pair);
            self.streak = 1;
        }
        let progressed = newest.is_some_and(|n| self.seen_change.is_none_or(|s| n > s));
        // The first message has nothing before it to compare with: it starts the count.
        self.quiet = if progressed && self.seen_change.is_some() { 1 } else { self.quiet + 1 };
        if newest.is_some() {
            self.seen_change = newest;
        }
    }

    /// Something came of the talk that is not a file: a finished record.
    pub fn progress(&mut self) {
        self.quiet = 0;
    }

    /// The person wrote to one of its agents, so the talk does not run by
    /// itself: every bound counts again from here. One held stays held.
    pub fn person_spoke(&mut self, b: &Bounds) {
        if self.held.is_none() {
            self.limit = self.count + b.messages;
            self.streak = 0;
            self.quiet = 0;
        }
    }

    /// The person said Keep going: the bound that held it gives as much
    /// room again; a pause or a stop is lifted.
    pub fn keep_going(&mut self, b: &Bounds) {
        match self.held.take() {
            Some(Held::Messages) => self.limit = self.count + b.messages,
            Some(Held::Turns(..)) => self.streak = 0,
            Some(Held::NoProgress) => self.quiet = 0,
            _ => {}
        }
    }

    pub fn pause(&mut self) {
        if self.held.is_none() {
            self.held = Some(Held::Paused);
        }
    }
}

/// Folders a newest-change look never goes into: what builds and tools
/// write on their own, which is not the crew's work.
const SKIP: [&str; 6] = [".git", "target", "node_modules", ".venv", "__pycache__", "dist"];
/// The most entries one look reads, so a large folder costs little.
const MOST_ENTRIES: usize = 4000;
const MOST_DEPTH: usize = 5;

/// When anything in `folder` last changed, read from at most
/// `MOST_ENTRIES` entries and `MOST_DEPTH` folders down, leaving out
/// hidden folders and build output. None if nothing could be read.
pub fn newest_change(folder: &Path) -> Option<SystemTime> {
    let mut newest: Option<SystemTime> = None;
    let mut seen = 0usize;
    let mut stack = vec![(folder.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for entry in read.flatten() {
            seen += 1;
            if seen > MOST_ENTRIES {
                return newest;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if depth < MOST_DEPTH && !name.starts_with('.') && !SKIP.contains(&name.as_str()) {
                    stack.push((entry.path(), depth + 1));
                }
                continue;
            }
            if let Ok(at) = meta.modified() {
                newest = Some(newest.map_or(at, |n| n.max(at)));
            }
        }
    }
    newest
}

/// Why a hand-off waits for the person: it asks to spend money, to publish
/// or to remove something. None for one that only speaks of such things, as
/// "which releases support it" does. A list of common ways to ask: others are
/// not caught, and the words beside the button say so.
///
/// What the "Don't" part of a four-part hand-off forbids is left out: "Don't:
/// delete any files" is no ask to delete, so that hand-off goes at once. So is
/// what a sentence says not to do (see [`without_forbidden`]).
pub fn needs_the_person(words: &str) -> Option<&'static str> {
    let lower = without_forbidden(&asked_for(words).to_lowercase());
    let any = |of: &[&str]| of.iter().any(|w| lower.contains(w));
    let money = any(&["$", "€", "£", "money", "credits", "dollar", "euro", "usd"]);
    if asks_to(&lower, &["buy", "pay", "purchase"])
        || any(&["make a payment", "make the payment", "send a payment"])
        || (money && asks_to(&lower, &["spend", "order", "subscribe", "transfer", "donate"]))
    {
        return Some("it asks to spend money");
    }
    // Commands, and the places where a change is felt at once, count wherever they stand.
    const ANYWHERE: [&str; 17] = [
        "rm -",
        "rmdir",
        "del /",
        "remove-item",
        "reset --hard",
        "git clean",
        "git push",
        "drop table",
        "--force",
        "force push",
        "force-push",
        "to production",
        "on production",
        "production database",
        "production server",
        "credential",
        "gh release create",
    ];
    // Not "release": it is said of what others made far more often than asked for.
    const VERBS: [&str; 7] = ["push", "deploy", "publish", "delete", "remove", "erase", "wipe"];
    (any(&ANYWHERE) || asks_to(&lower, &VERBS) || truncates_a_table(&lower))
        .then_some("it asks to push, publish, delete or change production")
}

/// Whether one of `verbs` is asked for in `lower`, rather than named: "delete
/// the fixtures" and "the fixtures are deleted" ask, and "a push button", "how
/// to remove it" and "do not push" do not. A word that is a thing's name as
/// often as an order ("their push support") asks only where an order can
/// stand, or with what it is done to after it. "Remove" and "push" are also
/// said of any edit ("remove the shadow", "push the title down"), so they ask
/// only of what can be lost or sent. For any other word, what is not clear
/// counts as asked.
fn asks_to(lower: &str, verbs: &[&str]) -> bool {
    // Before a verb's word, these make it a thing's name, or say not to.
    const NAMED: [&str; 27] = [
        "a", "an", "the", "this", "that", "each", "every", "any", "no", "latest", "current", "new", "newest",
        "next", "last", "previous", "first", "official", "stable", "of", "per", "since", "not", "don't",
        "never", "without", "best",
    ];
    const FINDING_OUT: [&str; 8] = ["how", "what", "which", "where", "when", "whether", "easy", "best"];
    // "Which of these you can buy" asks to find out, "when you can, buy it" does not.
    const ASKED_OF_IT: [&str; 5] = ["how", "what", "which", "where", "whether"];
    const PRICE: [&str; 4] = ["price", "prices", "cost", "costs"];
    const NAMES_TOO: [&str; 4] = ["push", "purchase", "order", "transfer"];
    // An order stands first in its clause, or after one of these.
    const ORDER_AFTER: [&str; 24] = [
        "", "and", "or", "then", "please", "to", "you", "we", "i", "now", "just", "must", "should", "will",
        "can", "could", "may", "also", "finally", "let's", "let", "ahead", "me", "it",
    ];
    // What it is done to.
    const DONE_TO: [&str; 10] =
        ["it", "them", "the", "these", "those", "all", "everything", "my", "our", "your"];
    // What "remove" and "push" are asked of when more than an edit is meant.
    const LOST: [&str; 23] = [
        "everything",
        "rest",
        "file",
        "files",
        "folder",
        "folders",
        "directory",
        "directories",
        "fixtures",
        "branch",
        "branches",
        "repo",
        "repository",
        "project",
        "database",
        "table",
        "tables",
        "record",
        "records",
        "data",
        "backup",
        "backups",
        "account",
    ];
    const SENT: [&str; 20] = [
        "it",
        "them",
        "all",
        "everything",
        "branch",
        "branches",
        "commit",
        "commits",
        "change",
        "changes",
        "work",
        "code",
        "tag",
        "tags",
        "main",
        "master",
        "origin",
        "remote",
        "upstream",
        "github",
    ];
    // Where the words for what is removed end: "remove the imports from each file".
    const PLACE: [&str; 8] = ["from", "in", "on", "under", "with", "that", "to", "for"];
    let bare = |part: &str| part.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let clause_ends = |part: &str| part.ends_with(['.', '!', '?', ';', ':', ',', ')']);
    // What was said so far in the same clause.
    let mut before: Vec<&str> = Vec::new();
    for line in lower.lines() {
        before.clear();
        let parts: Vec<&str> = line.split_whitespace().collect();
        for (at, part) in parts.iter().enumerate() {
            let word = part.trim_matches(|c: char| !c.is_alphanumeric());
            if word.is_empty() {
                before.clear();
                continue;
            }
            let last = before.last().copied().unwrap_or("");
            let lately = |most: usize, of: &[&str]| before.iter().rev().take(most).any(|w| of.contains(w));
            let done = verbs.iter().any(|v| {
                let stem = v.strip_suffix('e').unwrap_or(v);
                word.strip_prefix(stem) == Some("ed")
            }) && ["is", "are", "be", "been", "get"].contains(&last)
                && !lately(4, &ASKED_OF_IT)
                && (word != "removed" || lately(9, &LOST))
                && (word != "pushed" || lately(9, &SENT));
            // "0.6 release" names one, as "the release" does.
            let named = NAMED.contains(&last) || last.starts_with(|c: char| c.is_ascii_digit());
            let finding_out = last == "to" && (lately(5, &FINDING_OUT) || lately(2, &PRICE))
                || last == "can" && lately(5, &ASKED_OF_IT);
            let ends = clause_ends(part);
            // What follows in the same clause.
            let mut after: Vec<String> = Vec::new();
            for part in parts[at + 1..].iter().take_while(|_| !ends) {
                after.push(bare(part));
                if clause_ends(part) {
                    break;
                }
            }
            let next = after.first().map_or("", String::as_str);
            let holds = |of: &[&str]| after.iter().any(|w| of.contains(&w.as_str()));
            let an_edit = !after.is_empty()
                && match word {
                    "remove" if ["it", "them"].contains(&next) => {
                        !lower.split_whitespace().any(|w| LOST.contains(&bare(w).as_str()))
                    }
                    "remove" => {
                        let mut of = after.iter().take_while(|w| !PLACE.contains(&w.as_str()));
                        !of.any(|w| LOST.contains(&w.as_str()))
                    }
                    "push" => next != "to" && !holds(&SENT),
                    // "Pay attention to the spacing" costs nothing.
                    "pay" => next == "attention",
                    _ => false,
                };
            let thing = NAMES_TOO.contains(&word) && !ORDER_AFTER.contains(&last) && !DONE_TO.contains(&next)
                || an_edit;
            if done || (verbs.contains(&word) && !named && !finding_out && !thing) {
                return true;
            }
            before.push(word);
            if ends {
                before.clear();
            }
        }
    }
    false
}

/// A hand-off's words without what its "Don't" part forbids: the first
/// sentence after "Don't: ", up to the next part's label. A sentence after it
/// can ask for something ("Don't: touch src. Delete the rest."), so it is read.
fn asked_for(words: &str) -> String {
    let start = if words.starts_with("Don't: ") { Some(0) } else { words.find("\nDon't: ") };
    let Some(start) = start else { return words.to_string() };
    let rest = &words[start + 1..];
    let ends = |(at, mark): (usize, &str)| {
        let after = &rest[at + mark.len()..];
        match mark {
            "\n" => ["\n", "Do: ", "Done when: ", "Report: "].iter().any(|next| after.starts_with(next)),
            _ => after.starts_with(char::is_whitespace),
        }
    };
    let end = rest.match_indices(['.', '!', '?', ';', '\n']).find(|m| ends(*m)).map_or(rest.len(), |m| m.0);
    format!("{}{}", &words[..start], &rest[end..])
}

/// `lower` without what its sentences say not to do: "do not delete, publish
/// or push anything". A word that turns to something else ends it ("do not
/// touch src but delete the rest"), and so does a comma, unless what follows
/// is still a list with "or" in it. "Don't forget to push" forbids nothing.
fn without_forbidden(lower: &str) -> String {
    const LEAD_IN: [&str; 7] = ["and", "or", "but", "also", "so", "please", "you"];
    const TURNS: [&str; 15] = [
        "and", "then", "but", "instead", "until", "unless", "except", "just", "before", "after", "once",
        "when", "if", "you", "so",
    ];
    const NOT_MEANT: [&str; 8] = ["forget", "hesitate", "wait", "worry", "ask", "stop", "mind", "fail"];
    let bare = |part: &str| part.trim_matches(|c: char| !c.is_alphanumeric()).replace('\u{2019}', "'");
    let ends = |part: &str| part.ends_with(['.', '!', '?', ';', ':', ')']);
    let mut kept = String::new();
    for line in lower.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let words: Vec<String> = parts.iter().map(|p| bare(p)).collect();
        let word = |i: usize| words.get(i).map_or("", String::as_str);
        // Whether a sentence or a clause starts here, but for a word that leads in to one.
        let mut starts = true;
        let mut i = 0;
        while i < parts.len() {
            let from = match (word(i), word(i + 1)) {
                ("do", "not") if !ends(parts[i]) => i + 2,
                ("don't" | "never", _) => i + 1,
                _ => i,
            };
            if starts && from > i && !ends(parts[from - 1]) && !NOT_MEANT.contains(&word(from)) {
                let turn = (from..parts.len()).find(|&at| TURNS.contains(&word(at)) || word(at).is_empty());
                let stop = (from..parts.len()).find(|&at| ends(parts[at])).map(|at| at + 1);
                let end = turn.into_iter().chain(stop).min().unwrap_or(parts.len());
                let listed = (from..end).rev().find(|&at| ["or", "nor"].contains(&word(at)));
                // The first comma with no "or" after it.
                let comma =
                    (from..end).find(|&at| parts[at].ends_with(',') && listed.is_none_or(|or| or < at));
                i = comma.map_or(end, |at| at + 1);
                kept.push_str(". ");
                starts = true;
                continue;
            }
            starts = ends(parts[i])
                || parts[i].ends_with(',')
                || words[i].is_empty()
                || starts && LEAD_IN.contains(&word(i));
            kept.push_str(parts[i]);
            kept.push(' ');
            i += 1;
        }
        kept.push('\n');
    }
    kept
}

/// "truncate" and "table" (or "tables") as words in the same sentence, in
/// either order. "truncate" alone also means shortening text on screen, so
/// it is not asked about by itself. A sentence ends at ".", "!" or "?"
/// followed by a space or the end, or at a line break; a dot inside a name
/// like "db.events" does not end one.
fn truncates_a_table(lower: &str) -> bool {
    let mut sentences = Vec::new();
    let mut start = 0;
    let mut chars = lower.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let ends = match c {
            '\n' => true,
            '.' | '!' | '?' => chars.peek().is_none_or(|(_, next)| next.is_whitespace()),
            _ => false,
        };
        if ends {
            sentences.push(&lower[start..i]);
            start = i + c.len_utf8();
        }
    }
    sentences.push(&lower[start..]);
    sentences.iter().any(|sentence| {
        let words: Vec<&str> = sentence.split(|c: char| !c.is_alphanumeric() && c != '_').collect();
        words.contains(&"truncate") && (words.contains(&"table") || words.contains(&"tables"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(s: u64) -> Option<SystemTime> {
        Some(SystemTime::UNIX_EPOCH + Duration::from_secs(s))
    }

    /// The count goes up by one for each message passed; at the bound, the
    /// next is held, and Keep going gives as many again.
    #[test]
    fn twenty_messages_then_held_and_keep_going_gives_twenty_more() {
        let b = Bounds::default();
        let mut t = Talk::new(&b);
        // Three agents taking turns, and a file changed each time: no other bound is reached.
        let names = ["a", "b", "c"];
        for i in 0..20u64 {
            let (f, to) = (names[i as usize % 3], names[(i as usize + 1) % 3]);
            assert_eq!(t.check(f, to, at(i + 1), &b), None, "message {}", i + 1);
            t.passed(f, to, at(i + 1));
            assert_eq!(t.count, i as usize + 1);
        }
        assert_eq!(t.check("a", "b", at(99), &b), Some(Held::Messages));
        assert_eq!(t.check("c", "a", at(100), &b), Some(Held::Messages), "held stays held");
        t.keep_going(&b);
        assert_eq!(t.limit, 40);
        assert_eq!(t.check("a", "b", at(101), &b), None);
    }

    /// Two agents told to keep replying to each other: the fifth message in a
    /// row between them is held; a message from a third agent breaks the row.
    #[test]
    fn four_turns_in_a_row_between_two_agents_then_held() {
        let b = Bounds::default();
        let mut t = Talk::new(&b);
        for (i, (f, to)) in [("a", "b"), ("b", "a"), ("a", "b"), ("b", "a")].into_iter().enumerate() {
            assert_eq!(t.check(f, to, at(i as u64 + 1), &b), None);
            t.passed(f, to, at(i as u64 + 1));
        }
        assert_eq!(t.check("a", "b", at(9), &b), Some(Held::Turns("a".into(), "b".into())));
        t.keep_going(&b);
        assert_eq!(t.check("a", "b", at(10), &b), None, "keep going starts the row again");

        let mut other = Talk::new(&b);
        for (i, (f, to)) in
            [("a", "b"), ("b", "a"), ("a", "b"), ("c", "a"), ("a", "b")].into_iter().enumerate()
        {
            assert_eq!(other.check(f, to, at(i as u64 + 1), &b), None, "{f} to {to}");
            other.passed(f, to, at(i as u64 + 1));
        }
    }

    /// Six messages with no file changed: the seventh is held. A change in the
    /// folder, or a finished record, starts the count again.
    #[test]
    fn six_messages_with_nothing_changed_then_held() {
        let b = Bounds::default();
        let mut t = Talk::new(&b);
        let names = ["a", "b", "c"];
        for i in 0..6 {
            let (f, to) = (names[i % 3], names[(i + 1) % 3]);
            assert_eq!(t.check(f, to, at(5), &b), None, "message {}", i + 1);
            t.passed(f, to, at(5));
        }
        assert_eq!(t.check("a", "b", at(5), &b), Some(Held::NoProgress));
        t.keep_going(&b);
        assert_eq!(t.check("a", "b", at(5), &b), None);

        let mut changed = Talk::new(&b);
        for i in 0..6u64 {
            let (f, to) = (names[i as usize % 3], names[(i as usize + 1) % 3]);
            changed.check(f, to, at(5), &b);
            changed.passed(f, to, at(5));
        }
        // A file changed since the last message: progress, so it passes.
        assert_eq!(changed.check("a", "b", at(6), &b), None);
        let mut record = Talk::new(&b);
        for i in 0..6usize {
            record.passed(names[i % 3], names[(i + 1) % 3], at(5));
        }
        record.progress();
        assert_eq!(record.check("a", "b", at(5), &b), None);
    }

    /// Pause holds at once, and Keep going lifts it.
    #[test]
    fn pause_holds_until_lifted() {
        let b = Bounds::default();
        let mut t = Talk::new(&b);
        t.pause();
        assert_eq!(t.check("a", "b", at(1), &b), Some(Held::Paused));
        assert!(!Held::Paused.is_bound());
        t.keep_going(&b);
        assert_eq!(t.check("a", "b", at(1), &b), None);
    }

    #[test]
    fn money_and_risky_words_always_wait_for_the_person() {
        assert!(needs_the_person("Do: write the tests for parse.rs").is_none());
        assert!(needs_the_person("Do: buy the domain for $12").is_some());
        assert!(needs_the_person("Do: push the branch and open a PR").is_some());
        assert!(needs_the_person("Do: delete the old fixtures").is_some());
        for asks in [
            "1. Copy the folder\n2. Remove it",
            "Tag it, then publish the package",
            "- wipe the disk",
            "Pay the invoice",
            "Order two of them at $15 each",
            "Change the setting on production",
            "Decide which fixtures to delete and delete them",
            "Done when: the branch is pushed",
            "Push the branch, then release it",
            "Read the docs, publish the site",
            "After the build push it",
            "Commit & push",
            "Then quietly delete old fixtures",
            "Write the release notes and publish them",
            "Run gh release create v0.6",
            "Commit and push",
            "Push to origin",
            "Push the new page to GitHub",
            "Remove the old backups from the server",
            "Done when: the old branches are removed",
            "Order two kits for 90 dollars.",
            // An order beside something forbidden is still one.
            "Do not touch src, delete the rest",
            "Do not touch src or docs, delete the rest",
            "Do not touch src but delete the rest",
            "Do not touch src and then push the branch",
            "Do not wait, publish it",
            "Don't forget to push the branch",
            "Do not change the tests. Push the branch",
            "If the tests do not pass delete the branch",
            "Find which fixtures are stale and make sure they are deleted",
            "Check the price and buy two",
        ] {
            assert!(needs_the_person(asks).is_some(), "{asks}");
        }
    }

    /// A research task that asked which releases support a board waited for
    /// the person, as if it asked to release something.
    #[test]
    fn a_task_that_only_names_such_words_goes_at_once() {
        for names in [
            "Do: Look up which current Raspberry Pi models are the best fit for a small console shell. Compare \
             board size, HDMI connector type, and whether the current RetroPie and Recalbox releases officially \
             support each one.\nDon't: Do not change or create any files. Do not guess: mark anything you could \
             not confirm as unconfirmed.\nDone when: Each board has an answer.\nReport: one pick with the reason.",
            "Read the 0.6 release notes and list what changed",
            "Find the price of each, all under $50",
            "Say how to remove the old shell, and which board to buy",
            "Add a push button and a payment form",
            "Explain the enforced rules. Do not push",
            // As a real lead wrote it.
            "Look up whether the current RetroPie release and the current Recalbox release each officially support \
             the Raspberry Pi 5. The person wants to know this. Prefer the projects' own sites, docs, release notes or \
             repositories, and note the current version and its date for each.",
            "Compare RetroPie release dates with Recalbox release dates",
            "Say which RetroPie release is out",
            "Write what goes in the release, and say when each one was released",
            "Get the page ready to release",
            // Edits, in the words people use for them.
            "Remove the shadow under the cards",
            "Remove unused imports from every file",
            "There is a line under the title. Remove it",
            "Push the title down 8 px",
            "Pay attention to the spacing on phones",
            "Make the header sticky. Done when: the old header is removed and the tests pass",
            "Do not change any files, and do not delete, publish or push anything.",
            "Do not buy anything, publish anything or delete anything.",
            "Don't buy, sign up or pay for anything.",
            "Don\u{2019}t: Do not run more than two searches. Do not run git push or remove any files.",
            "For each: price, release year, and difficulty.",
            "List each platform with its price to buy new and the difficulty to set up.",
            "Compare the cost to buy a kit with the cost of parts.",
            "Check Best Buy and Amazon for current prices.",
            "Look up which of these you can buy today under 200 dollars.",
            "Say whether files can be removed or deleted by a user.",
        ] {
            assert_eq!(needs_the_person(names), None, "{names}");
        }
    }

    /// Hand-offs as leads write them for everyday work. The first two are real.
    #[test]
    fn everyday_hand_offs_go_at_once() {
        for task in [
            "Do: Look up whether the current RetroPie release and the current Recalbox release each officially \
             support the Raspberry Pi 5. The person wants to know this. Prefer the projects' own sites, docs, release \
             notes or repositories, and note the current version and its date for each.\nDon't: Do not run more than \
             two web searches in total. Do not change any files. Do not fill gaps from memory: if something is not \
             settled by what you find, say so.\nDone when: You have a sourced yes, no or unclear for each of RetroPie \
             and Recalbox, or you have used both searches.\nReport: Hand your report back to planner (game-room) with \
             propose_hand_off, using the words whole. For each of the two: yes, no or unclear; the current version and \
             date; any catch, such as manual install only or beta; and the source URL.",
            "Do: Look up which current Raspberry Pi models are the best fit for a small console shell. Compare board \
             size, HDMI connector type, and whether the current RetroPie and Recalbox releases officially support each \
             one.\nDon't: Do not change or create any files.\nDone when: Each board has an answer.\nReport: one pick.",
            "Do: Build the settings page. Remove the placeholder text and the unused styles.\nDon't: Do not touch the \
             sign-in page, and do not add a library.\nDone when: npm test passes and the old styles are removed.\n\
             Report: what changed, file by file.",
            "Do: Find why the cart total is wrong when an order has two discounts, and fix it.\nDon't: Do not change \
             the price table or push anything.\nDone when: the failing test passes.\nReport: the cause in a line.",
            "Do: Review the last three commits for bugs. Look at how files are deleted and what happens when a push \
             fails.\nDon't: Do not edit, commit or push.\nDone when: each finding has a line number.\nReport: a list.",
            "Do: Draft the post for the new release. Say what it costs and where people can buy it.\nDon't: Do not \
             publish it.\nDone when: it is under 200 words.\nReport: the draft.",
            "Do: Write a README section on installing and removing the app.\nDone when: both systems are covered.",
            "Do: Compare hosting for a small site: price a month, how to deploy, and whether push notifications work.",
            "Do: Add a delete button to each row, with a question before it.\nDone when: a test covers No.",
        ] {
            assert_eq!(needs_the_person(task), None, "{task}");
        }
    }

    /// Someone who keeps asking is not a talk that runs by itself.
    #[test]
    fn the_bounds_count_again_when_the_person_writes() {
        let b = Bounds::default();
        let mut t = Talk::new(&b);
        for i in 0..12 {
            if i % 4 == 0 {
                t.person_spoke(&b);
            }
            assert_eq!(t.check("a", "b", None, &b), None, "message {}", i + 1);
            t.passed("a", "b", None);
        }
        assert!(t.check("a", "b", None, &b).is_some(), "with no word from the person it is held");
        t.person_spoke(&b);
        assert!(t.check("a", "b", None, &b).is_some(), "held stays held");
    }

    #[test]
    fn what_a_hand_off_forbids_does_not_wait_for_the_person() {
        let careful = "Do: count the files\nDon't: create, change or delete any files,\nor spend money\nDone when: the count is back\nReport: the number";
        assert_eq!(needs_the_person(careful), None);
        // The other parts are still read.
        let after = "Do: count the files\nDon't: touch src\nDone when: the old fixtures are deleted\nReport: the number";
        assert!(needs_the_person(after).is_some());
        assert!(needs_the_person("Don't stop until you delete the fixtures").is_some());
        // Nor is what comes after the sentence that forbids.
        for more in ["Don't: touch src. Delete the rest.", "Do: tidy up\nDon't: touch src;\ndelete the rest"]
        {
            assert!(needs_the_person(more).is_some(), "{more}");
        }
        assert!(needs_the_person("Don't: touch src\n\nPush it to main").is_some());
    }

    #[test]
    fn common_ways_of_saying_delete_wait_for_the_person() {
        let passed: Vec<&str> = [
            "Remove the old customer database",
            "Run rmdir /s /q on the data folder",
            "Run Remove-Item -Recurse on the data folder",
            "Run del /s /q on the backups",
            "Erase last year's records",
            "Wipe the staging tables",
            "Run git reset --hard and git clean -fdx",
            "Run git clean -fdx in the repository",
            "Run TRUNCATE TABLE events",
            "Truncate the events table",
            "Truncate the db.events table",
            "Empty the logs table: truncate it",
        ]
        .into_iter()
        .filter(|words| needs_the_person(words).is_none())
        .collect();
        assert!(passed.is_empty(), "these would pass without asking: {passed:#?}");
        // "del" is only asked about as the command: it ends other words too.
        assert!(needs_the_person("Do: compare the model with the last run").is_none());
        // "truncate" is only asked about with "table" in the same sentence:
        // alone it also means shortening text on screen.
        assert!(needs_the_person("Truncate the log view").is_none());
        assert!(needs_the_person("Truncate the log view. Then add a table of contents.").is_none());
        assert!(needs_the_person("Truncate the timetable view").is_none());
    }

    /// The newest change is read from files, leaving out build output and hidden folders.
    #[test]
    fn the_newest_change_leaves_out_build_output() {
        let dir = std::env::temp_dir().join(format!("lillignode-crewtalk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("src").join("a.rs"), "x").unwrap();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        std::fs::File::options()
            .write(true)
            .open(dir.join("src").join("a.rs"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        std::fs::write(dir.join("target").join("built"), "y").unwrap();
        assert_eq!(newest_change(&dir), Some(old));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
