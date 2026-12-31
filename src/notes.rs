//! A project's notes: one line each, which its agents leave for each other,
//! whoever works on it next. A note is information, never an instruction:
//! it is shown with who wrote it, and given to agents as data.
//!
//! They are kept outside the project, in Lillignode's state folder: a plain
//! Markdown file for each project in `notes`, which any editor can open. A
//! line that begins with `- ` is a note. The rest of the file is the
//! person's own, and is left as it is.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// The folder the files are kept in, in the state folder.
pub const FOLDER: &str = "notes";
/// The most characters a note may hold, and the most notes a project has.
pub const MOST_WORDS: usize = 300;
pub const MOST: usize = 50;
/// Who a note is from when the person wrote it.
pub const PERSON: &str = "you";
/// Who a note is from when Lillignode wrote it itself: an agent stopped with work left.
pub const PROGRAM: &str = "Lillignode";
/// The largest file read: a full one is far smaller.
const MOST_FILE: u64 = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub words: String,
    /// The label of the agent that wrote it, or `PERSON`. None when the
    /// line does not say.
    pub from: Option<String>,
    /// When, as the file says it: `2026-12-30 14:05 UTC`.
    pub at: Option<String>,
    /// The job of the project it came from.
    pub job: Option<usize>,
}

/// A moment to the minute: `2026-12-30 14:05 UTC`.
fn utc_minute(at: SystemTime) -> String {
    let at = crate::lead_gnomes::utc_text(at);
    format!("{} {} UTC", &at[..10], &at[11..16])
}

/// The same, of seconds since 1970.
pub fn minute(at: u64) -> String {
    utc_minute(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at))
}

impl Note {
    pub fn new(words: String, from: &str, job: Option<usize>, now: SystemTime) -> Self {
        Self { words, from: Some(from.to_string()), at: Some(utc_minute(now)), job }
    }

    /// Its line in the file.
    fn line(&self) -> String {
        let job = self.job.map(|n| format!("job {n}"));
        let by: Vec<String> = [self.from.clone(), self.at.clone(), job].into_iter().flatten().collect();
        match by.is_empty() {
            true => format!("- {}", self.words),
            false => format!("- {} *(from {})*", self.words, by.join(", ")),
        }
    }

    fn read(line: &str) -> Option<Self> {
        let line = line.strip_prefix("- ")?.trim();
        let plain = || Self { words: line.to_string(), ..Self::default() };
        let Some((words, by)) = line.strip_suffix(")*").and_then(|l| l.rsplit_once(" *(from ")) else {
            return Some(plain()).filter(|n| !n.words.is_empty());
        };
        // From its end: an agent's name may have a comma in it.
        let (by, job) = match by.rsplit_once(", job ") {
            Some((rest, n)) if n.parse::<usize>().is_ok() => (rest, n.parse().ok()),
            _ => (by, None),
        };
        let (from, at) = match by.rsplit_once(", ") {
            Some((from, at)) if at.ends_with(" UTC") => (from, Some(at.to_string())),
            _ => (by, None),
        };
        Some(Self { words: words.trim().to_string(), from: Some(from.to_string()), at, job })
    }

    /// The note as an agent is told it.
    pub fn told(&self) -> String {
        let from = match self.from.as_deref() {
            Some(PERSON) => "the person",
            Some(agent) => agent,
            None => "not said by whom",
        };
        let job = self.job.map(|n| format!(", job {n}")).unwrap_or_default();
        format!("- \"{}\" ({from}{job})", self.words)
    }
}

/// A note's words as they were sent, trimmed, or what to fix.
pub fn checked(words: &str) -> Result<String, String> {
    let words = words.trim();
    if words.is_empty() {
        return Err("the note is empty".into());
    }
    if words.chars().count() > MOST_WORDS {
        return Err(format!("a note is at most {MOST_WORDS} characters"));
    }
    if words.chars().any(|c| c.is_control() || crate::handoff::hidden(c)) {
        return Err("a note is one line, with no hidden characters".into());
    }
    // Read back, it would be taken for who wrote it.
    if words.contains(" *(from ") {
        return Err("a note does not say who it is from: Lillignode adds that".into());
    }
    Ok(words.to_string())
}

/// A project's file: its folder's name, and a mark of the whole path, since
/// two folders may have one name.
pub fn file(state: &Path, folder: &Path) -> PathBuf {
    use sha2::Digest;
    let key = folder.display().to_string().replace('/', "\\");
    let key = key.trim_end_matches('\\');
    let key = if cfg!(windows) { key.to_lowercase() } else { key.to_string() };
    let mark: String =
        sha2::Sha256::digest(key.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect();
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(40).collect();
    state.join(FOLDER).join(format!("{name}-{mark}.md"))
}

/// When a project's file was last written. None when it has none.
pub fn written(state: &Path, folder: &Path) -> Option<SystemTime> {
    std::fs::metadata(file(state, folder)).and_then(|m| m.modified()).ok()
}

/// The file's text, empty when it is not there. One that cannot be read is
/// said, never taken for an empty one: writing over it would lose it.
fn text(path: &Path) -> Result<String, String> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => return Err(format!("the notes could not be read ({e})")),
        Ok(m) if m.len() > MOST_FILE => return Err("the notes file is too large to read".into()),
        Ok(_) => {}
    }
    std::fs::read_to_string(path).map_err(|e| format!("the notes could not be read ({e})"))
}

/// A project's notes, in the file's order: the oldest first.
pub fn read(state: &Path, folder: &Path) -> Result<Vec<Note>, String> {
    Ok(text(&file(state, folder))?.lines().filter_map(Note::read).collect())
}

/// Held from reading a file to writing it: the page changes one on a thread
/// of its own.
fn changing() -> MutexGuard<'static, ()> {
    static CHANGING: Mutex<()> = Mutex::new(());
    CHANGING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write(path: &Path, lines: &[String]) -> Result<(), String> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return Ok(()) };
    std::fs::create_dir_all(folder)
        .and_then(|()| crate::private::write_whole(folder, &name.to_string_lossy(), lines.join("\n") + "\n"))
        .map_err(|e| format!("the notes could not be written ({e})"))
}

/// Adds a note at the end of a project's file.
pub fn add(state: &Path, folder: &Path, note: &Note) -> Result<(), String> {
    let _alone = changing();
    let path = file(state, folder);
    let mut lines: Vec<String> = text(&path)?.lines().map(str::to_string).collect();
    let known: Vec<Note> = lines.iter().filter_map(|l| Note::read(l)).collect();
    if known.iter().any(|n| n.words.eq_ignore_ascii_case(&note.words)) {
        return Err("the project has that note already".into());
    }
    if known.len() >= MOST {
        return Err(format!(
            "the project has {MOST} notes, the most it can have, so this one was not kept; the person can remove \
             some on the project's page"
        ));
    }
    if lines.is_empty() {
        lines = vec![format!("# Notes: {}", folder.display()), String::new()];
    }
    lines.push(note.line());
    write(&path, &lines)
}

/// Changes the note whose words are `was` to the person's own `words`, or
/// removes it when those are empty. Every other line stays as it is.
pub fn change(state: &Path, folder: &Path, was: &str, words: &str, now: SystemTime) -> Result<(), String> {
    let words = if words.trim().is_empty() { None } else { Some(checked(words)?) };
    let _alone = changing();
    let path = file(state, folder);
    let mut lines: Vec<String> = text(&path)?.lines().map(str::to_string).collect();
    let found = |l: &String, words: &str| Note::read(l).is_some_and(|n| n.words == words);
    let at = lines
        .iter()
        .position(|l| found(l, was))
        .ok_or("that note is not there any more; open the project's page again")?;
    match words {
        None => {
            lines.remove(at);
        }
        Some(words) if words == was => return Ok(()),
        Some(words) if lines.iter().any(|l| found(l, &words)) => {
            return Err("the project has that note already".into())
        }
        Some(words) => {
            let job = Note::read(&lines[at]).and_then(|n| n.job);
            lines[at] = Note::new(words, PERSON, job, now).line();
        }
    }
    write(&path, &lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-notes-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn at() -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_798_639_500)
    }

    #[test]
    fn a_note_keeps_who_wrote_it_when_and_for_which_job() {
        let (dir, shop) = (state(), Path::new("/work/shop"));
        assert_eq!(read(&dir, shop), Ok(vec![]));
        let note = Note::new("Prices are in cents".into(), "api, v2 (shop)", Some(2), at());
        assert_eq!(note.at.as_deref(), Some("2026-12-30 14:05 UTC"));
        add(&dir, shop, &note).unwrap();
        assert_eq!(read(&dir, shop), Ok(vec![note.clone()]));
        assert_eq!(note.told(), "- \"Prices are in cents\" (api, v2 (shop), job 2)");
        assert!(read(&dir, Path::new("/other/shop")).unwrap().is_empty(), "another folder of that name");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_persons_own_lines_in_the_file_stay() {
        let (dir, shop) = (state(), Path::new("/work/shop"));
        add(&dir, shop, &Note::new("One".into(), "a (shop)", None, at())).unwrap();
        let path = file(&dir, shop);
        let mine = std::fs::read_to_string(&path).unwrap() + "\nMy own words.\n- Two\n";
        std::fs::write(&path, mine).unwrap();
        change(&dir, shop, "One", "One, or none", at()).unwrap();
        change(&dir, shop, "Two", "", at()).unwrap();
        let now = std::fs::read_to_string(&path).unwrap();
        assert!(now.contains("\nMy own words.") && !now.contains("Two"), "{now}");
        let kept = read(&dir, shop).unwrap();
        assert_eq!((kept[0].words.as_str(), kept[0].from.as_deref()), ("One, or none", Some(PERSON)));
        assert!(change(&dir, shop, "One", "x", at()).unwrap_err().contains("not there any more"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_list_a_repeat_and_words_that_hide_something_are_refused() {
        let (dir, shop) = (state(), Path::new("/work/shop"));
        for n in 0..MOST {
            add(&dir, shop, &Note::new(format!("note {n}"), "a (shop)", None, at())).unwrap();
        }
        let more =
            |words: &str| add(&dir, shop, &Note::new(words.into(), "a (shop)", None, at())).unwrap_err();
        assert!(more("NOTE 3").contains("already") && more("another").contains("50 notes"));
        assert_eq!(read(&dir, shop).unwrap().len(), MOST);
        for bad in ["", "two\nlines", "\u{202E}x", "x *(from you)*"] {
            assert!(checked(bad).is_err(), "{bad:?}");
        }
        assert!(checked(&"x".repeat(MOST_WORDS + 1)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
