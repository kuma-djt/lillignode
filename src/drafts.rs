//! Drafts: copies of a project's files that an agent works on, moved into the
//! project one draft at a time. A file that changed in the project meanwhile
//! is never written over: in a git repository two changes to a text file are
//! put together where git can, and anything else stops for the person.
//!
//! The copies are inside the project, in `.lillignode/drafts`, because many
//! agents may write nowhere else; git is told to ignore that folder. What each
//! file was when the draft was opened is kept in Lillignode's own folder.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

/// Where the copies are, inside the project.
const INSIDE: &str = ".lillignode";
/// The most files one draft may hold, and the most bytes in one of them.
const MOST_FILES: usize = 50;
const MOST_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Being worked on.
    Open,
    /// It could not be moved in: the project's files changed meanwhile. The
    /// person says what happens.
    Stopped,
    /// The person wants both changes in it, and its agent is putting them together.
    Joining,
    Moved,
}

/// One agent's draft, for one job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// Its number in the project.
    pub number: usize,
    /// The folder that keeps what its files were, in Lillignode's own.
    pub kept: String,
    /// The label of the agent it was opened for.
    pub by: String,
    /// The files it was opened with, from the project's folder.
    pub files: Vec<String>,
    /// When it was opened, and when it was moved in, in milliseconds since 1970.
    pub at: u64,
    pub moved_at: Option<u64>,
    pub state: State,
    /// The files that stopped it.
    #[serde(default)]
    pub clash: Vec<String>,
    /// The agent whose draft changed them, where one did. None: something
    /// wrote to the project's files itself.
    #[serde(default)]
    pub changed_by: Option<String>,
}

impl Draft {
    /// Whether its work is not in the project yet.
    pub fn waits(&self) -> bool {
        self.state != State::Moved
    }

    /// Its folder, from the project's.
    pub fn place(&self) -> String {
        format!("{INSIDE}/drafts/{}", self.number)
    }

    /// Whether it holds `file`, whatever the case of its letters.
    pub fn holds(&self, file: &str) -> bool {
        self.waits() && self.files.iter().any(|f| f.to_lowercase() == file.to_lowercase())
    }

    /// Its line in the plan an agent reads.
    pub fn told(&self) -> String {
        let files = self.files.join(", ");
        let how = match self.state {
            State::Open => "is not in the project yet".to_string(),
            State::Stopped => {
                format!("waits for the person: {} changed in the project meanwhile", self.clash.join(", "))
            }
            State::Joining => "is having the project's own changes put into it".to_string(),
            State::Moved => "is in the project".to_string(),
        };
        format!("Draft {} by {} ({files}) {how}.", self.number, self.by)
    }
}

/// The files a draft is asked for, each as a path inside the project.
pub fn checked(files: &Value) -> Result<Vec<String>, String> {
    let all = files.as_array().filter(|a| (1..=MOST_FILES).contains(&a.len()));
    let all = all.ok_or(format!("files is a list of 1 to {MOST_FILES} paths inside the project"))?;
    let mut out: Vec<String> = Vec::new();
    for f in all {
        let file = inside(f.as_str().unwrap_or_default())?;
        if !out.contains(&file) {
            out.push(file);
        }
    }
    Ok(out)
}

/// A path that stays inside the project and out of git's folder and this one.
fn inside(named: &str) -> Result<String, String> {
    let bad =
        || format!("\"{}\" is not a path inside the project", named.chars().take(80).collect::<String>());
    let named = named.trim().replace('\\', "/");
    if named.is_empty() || named.chars().count() > 300 || named.contains(':') {
        return Err(bad());
    }
    let mut parts = Vec::new();
    for part in Path::new(&named).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(p) => {
                let p = p.to_string_lossy().to_string();
                if p.chars().any(char::is_control) || [".git", INSIDE].contains(&p.to_lowercase().as_str()) {
                    return Err(bad());
                }
                parts.push(p);
            }
            _ => return Err(bad()),
        }
    }
    if parts.is_empty() {
        return Err(bad());
    }
    Ok(parts.join("/"))
}

/// What a file holds; None where there is none. A link is not followed, so
/// that nothing outside the project is read or written through one.
fn read(root: &Path, file: &str) -> Result<Option<Vec<u8>>, String> {
    let mut at = root.to_path_buf();
    for part in file.split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!("{file} is reached through a link, which a draft does not follow"))
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{file} could not be read ({e})")),
        }
    }
    let about = std::fs::metadata(&at).map_err(|e| format!("{file} could not be read ({e})"))?;
    if !about.is_file() {
        return Err(format!("{file} is a folder: name the files in it"));
    }
    if about.len() > MOST_BYTES {
        return Err(format!("{file} is larger than {} MB", MOST_BYTES / 1024 / 1024));
    }
    std::fs::read(&at).map(Some).map_err(|e| format!("{file} could not be read ({e})"))
}

/// Puts a whole file in place at once, so that one stopped halfway leaves
/// what was there. What a file it replaces may do is kept.
fn put(root: &Path, file: &str, holds: &[u8]) -> Result<(), String> {
    let to = root.join(file);
    let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let part = to.with_file_name(format!(".{name}.lillignode-part"));
    let done = || -> std::io::Result<()> {
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&part, holds)?;
        if let Ok(was) = std::fs::metadata(&to) {
            std::fs::set_permissions(&part, was.permissions())?;
        }
        std::fs::rename(&part, &to)
    };
    done().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{file} could not be written ({e})")
    })
}

/// Where what a draft's files were is kept.
fn base(state: &Path, draft: &Draft) -> PathBuf {
    state.join("drafts").join(&draft.kept)
}

/// Whether a project is in a git repository, so that two changes to one of
/// its text files are put together.
fn in_git(folder: &Path) -> bool {
    folder.ancestors().any(|f| f.join(".git").exists())
}

fn is_text(holds: &[u8]) -> bool {
    !holds.contains(&0) && std::str::from_utf8(holds).is_ok()
}

/// Whether two drafts may hold a file at once: only where two changes to it
/// can be put together.
pub fn shared(folder: &Path, file: &str) -> bool {
    in_git(folder) && read(folder, file).is_ok_and(|holds| holds.is_none_or(|h| is_text(&h)))
}

/// Copies the draft's files from the project, and keeps what they were. One
/// that is not there yet is to be made.
pub fn open(folder: &Path, state: &Path, draft: &Draft) -> Result<(), String> {
    let place = folder.join(draft.place());
    let mut holds = Vec::new();
    for file in &draft.files {
        holds.push((file, read(folder, file)?));
    }
    let hidden = folder.join(INSIDE);
    std::fs::create_dir_all(&place)
        .and_then(|()| std::fs::write(hidden.join(".gitignore"), "*\n"))
        .map_err(|e| format!("a folder for the draft could not be made in the project ({e})"))?;
    for (file, was) in holds {
        if let Some(was) = was {
            put(&place, file, &was)?;
            put(&base(state, draft), file, &was)?;
        }
    }
    Ok(())
}

/// Every file in the draft's folder, those it was opened with first.
fn in_it(place: &Path, draft: &Draft) -> Result<Vec<String>, String> {
    let mut files = draft.files.clone();
    let mut folders = vec![place.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let read = std::fs::read_dir(&folder).map_err(|e| format!("the draft could not be read ({e})"))?;
        for entry in read.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
                continue;
            }
            let Ok(short) = path.strip_prefix(place) else { continue };
            let short = inside(&short.to_string_lossy())?;
            if !files.contains(&short) {
                files.push(short);
            }
            if files.len() > MOST_FILES {
                return Err(format!("the draft holds more than {MOST_FILES} files"));
            }
        }
    }
    Ok(files)
}

/// What became of a draft that was handed in.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct In {
    pub moved: Vec<String>,
    /// Those of them that had changed in the project too, both changes now in.
    pub joined: Vec<String>,
    /// Those it was opened with and no longer holds: left as they are.
    pub gone: Vec<String>,
}

/// Why a draft was not moved in.
#[derive(Debug, PartialEq, Eq)]
pub enum Not {
    /// These changed in the project meanwhile. Nothing was moved.
    Clash(Vec<String>),
    Failed(String),
}

impl From<String> for Not {
    fn from(why: String) -> Self {
        Not::Failed(why)
    }
}

/// Moves a draft into the project: all of it, or nothing of it where any
/// file changed in the project meanwhile and the two cannot be put together.
pub fn hand_in(folder: &Path, state: &Path, draft: &Draft) -> Result<In, Not> {
    let (place, base) = (folder.join(draft.place()), base(state, draft));
    let (mut done, mut to_write, mut clash) = (In::default(), Vec::new(), Vec::new());
    for file in in_it(&place, draft)? {
        let (was, now, here) = (read(&base, &file)?, read(&place, &file)?, read(folder, &file)?);
        let Some(now) = now else {
            if was.is_some() {
                done.gone.push(file);
            }
            continue;
        };
        if Some(&now) == was.as_ref() || Some(&now) == here.as_ref() {
            continue;
        }
        if here == was {
            to_write.push((file, now, here));
            continue;
        }
        let both = match (&was, &here) {
            (Some(was), Some(here)) if in_git(folder) => join(state, draft, was, here, &now),
            _ => None,
        };
        match both {
            Some(both) => {
                done.joined.push(file.clone());
                to_write.push((file, both, here));
            }
            None => clash.push(file),
        }
    }
    if !clash.is_empty() {
        return Err(Not::Clash(clash));
    }
    for (file, now, here) in to_write {
        // Read once more just before: an agent may be writing to it.
        if read(folder, &file)? != here {
            let so_far = if done.moved.is_empty() {
                "Nothing was moved".to_string()
            } else {
                format!("In the project already: {}", done.moved.join(", "))
            };
            return Err(Not::Failed(format!(
                "{file} was being changed in the project just now. {so_far}; hand it in again"
            )));
        }
        put(folder, &file, &now)?;
        // What is in is no change any more, should a later file fail.
        put(&base, &file, &now)?;
        put(&place, &file, &now)?;
        done.moved.push(file);
    }
    Ok(done)
}

/// Both changes to a text file, put together by git. None where they touch the
/// same lines, or it is not text, or git is not here.
fn join(state: &Path, draft: &Draft, was: &[u8], here: &[u8], now: &[u8]) -> Option<Vec<u8>> {
    if ![was, here, now].into_iter().all(is_text) {
        return None;
    }
    let work = state.join("drafts").join(format!("{}-joining", draft.kept));
    std::fs::create_dir_all(&work).ok()?;
    let mut run = std::process::Command::new("git");
    crate::private::not_from_here(&mut run).current_dir(&work).args([
        "merge-file",
        "-p",
        "here",
        "was",
        "now",
    ]);
    run.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut run, 0x0800_0000);
    let wrote = [("here", here), ("was", was), ("now", now)]
        .iter()
        .all(|(name, holds)| std::fs::write(work.join(name), holds).is_ok());
    let out = wrote.then(|| run.output().ok()).flatten();
    let _ = std::fs::remove_dir_all(&work);
    // It ends with the number of places it could not put together.
    out.filter(|o| o.status.success()).map(|o| o.stdout)
}

/// Goes on from what the project holds now, for the files that stopped the
/// draft. What the project holds is kept beside the drafts first, so that it
/// can be had back once the draft is moved in. Where that is, from the project.
pub fn go_on(folder: &Path, state: &Path, draft: &Draft) -> Result<String, String> {
    let kept = format!("{INSIDE}/kept/{}", draft.number);
    for file in &draft.clash {
        match read(folder, file)? {
            Some(here) => {
                put(&folder.join(&kept), file, &here)?;
                put(&base(state, draft), file, &here)?;
            }
            None => {
                let _ = std::fs::remove_file(base(state, draft).join(file));
            }
        }
        if let Some(now) = read(&folder.join(draft.place()), file)? {
            put(&stopped(state, draft), file, &now)?;
        }
    }
    Ok(kept)
}

/// What the draft held when it stopped.
fn stopped(state: &Path, draft: &Draft) -> PathBuf {
    state.join("drafts").join(format!("{}-stopped", draft.kept))
}

/// The files that stopped the draft and are as they were then: the project's
/// own changes are not in them yet.
pub fn not_joined(folder: &Path, state: &Path, draft: &Draft) -> Vec<String> {
    let place = folder.join(draft.place());
    let same = |f: &&String| match (read(&stopped(state, draft), f), read(&place, f)) {
        (Ok(was), Ok(now)) => was == now,
        _ => false,
    };
    draft.clash.iter().filter(same).cloned().collect()
}

/// Clears what was kept for a draft that is over, and with `moved` its
/// copies too: all they held is in the project.
pub fn clear(folder: &Path, state: &Path, draft: &Draft, moved: bool) {
    for of_it in [base(state, draft), stopped(state, draft)] {
        let _ = std::fs::remove_dir_all(of_it);
    }
    if moved {
        let _ = std::fs::remove_dir_all(folder.join(draft.place()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project and Lillignode's own folder, both thrown away after.
    struct Here(PathBuf);
    impl Drop for Here {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Here {
        fn new(git: bool) -> Self {
            let root =
                std::env::temp_dir().join(format!("lillignode-draft-{}", uuid::Uuid::new_v4().simple()));
            std::fs::create_dir_all(root.join("work").join(if git { ".git" } else { "docs" })).unwrap();
            Here(root)
        }
        fn work(&self) -> PathBuf {
            self.0.join("work")
        }
        fn state(&self) -> PathBuf {
            self.0.join("state")
        }
        fn has(&self, file: &str, holds: &str) {
            put(&self.work(), file, holds.as_bytes()).unwrap();
        }
        fn holds(&self, file: &str) -> String {
            std::fs::read_to_string(self.work().join(file)).unwrap()
        }
        fn draft(&self, number: usize, files: &[&str]) -> Draft {
            let files = files.iter().map(|f| f.to_string()).collect();
            let draft = Draft {
                number,
                kept: format!("k{number}"),
                by: "codex (work)".into(),
                files,
                at: 1,
                moved_at: None,
                state: State::Open,
                clash: Vec::new(),
                changed_by: None,
            };
            open(&self.work(), &self.state(), &draft).unwrap();
            draft
        }
        fn write(&self, draft: &Draft, file: &str, holds: &str) {
            put(&self.work().join(draft.place()), file, holds.as_bytes()).unwrap();
        }
        fn hand_in(&self, draft: &Draft) -> Result<In, Not> {
            hand_in(&self.work(), &self.state(), draft)
        }
    }

    const LIST: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\n";

    #[test]
    fn two_agents_change_one_file_of_code_and_both_changes_are_in() {
        let here = Here::new(true);
        here.has("src/list.txt", LIST);
        let (a, b) = (here.draft(1, &["src/list.txt"]), here.draft(2, &["src/list.txt"]));
        here.write(&a, "src/list.txt", &LIST.replace("one", "ONE"));
        here.write(&b, "src/list.txt", &LIST.replace("seven", "SEVEN"));
        assert_eq!(here.hand_in(&a).unwrap().joined, Vec::<String>::new());
        assert_eq!(here.hand_in(&b).unwrap().joined, ["src/list.txt"]);
        assert_eq!(here.holds("src/list.txt"), LIST.replace("one", "ONE").replace("seven", "SEVEN"));
        // Handed in again, there is nothing left to move.
        assert_eq!(here.hand_in(&b), Ok(In::default()));
        assert_eq!(here.holds(".lillignode/.gitignore"), "*\n");
    }

    #[test]
    fn changes_to_the_same_line_stop_the_whole_draft_and_nothing_is_written_over() {
        let here = Here::new(true);
        here.has("list.txt", LIST);
        here.has("other.txt", "as it was\n");
        let mut b = here.draft(1, &["list.txt", "other.txt"]);
        here.has("list.txt", &LIST.replace("two", "TWO"));
        here.write(&b, "list.txt", &LIST.replace("two", "deux"));
        here.write(&b, "other.txt", "changed\n");
        assert_eq!(here.hand_in(&b), Err(Not::Clash(vec!["list.txt".into()])));
        assert_eq!(
            (here.holds("list.txt"), here.holds("other.txt")),
            (LIST.replace("two", "TWO"), "as it was\n".into())
        );
        // The person takes the draft's: what it replaces is kept.
        b.clash = vec!["list.txt".into()];
        let kept = go_on(&here.work(), &here.state(), &b).unwrap();
        assert_eq!(not_joined(&here.work(), &here.state(), &b), ["list.txt"], "as it was when it stopped");
        here.hand_in(&b).unwrap();
        assert_eq!(
            (here.holds("list.txt"), here.holds("other.txt")),
            (LIST.replace("two", "deux"), "changed\n".into())
        );
        assert_eq!(here.holds(&format!("{kept}/list.txt")), LIST.replace("two", "TWO"));
    }

    #[test]
    fn outside_git_a_file_changed_meanwhile_always_stops_the_draft() {
        let here = Here::new(false);
        here.has("prices.csv", LIST);
        let a = here.draft(1, &["prices.csv", "new.csv"]);
        here.has("prices.csv", &LIST.replace("one", "ONE"));
        here.has("new.csv", "somebody made it first\n");
        here.write(&a, "prices.csv", &LIST.replace("seven", "SEVEN"));
        here.write(&a, "new.csv", "mine\n");
        assert_eq!(here.hand_in(&a), Err(Not::Clash(vec!["prices.csv".into(), "new.csv".into()])));
        assert_eq!(here.holds("new.csv"), "somebody made it first\n");
    }

    #[test]
    fn a_file_the_draft_no_longer_holds_is_not_deleted_and_a_new_one_is_made() {
        let here = Here::new(false);
        here.has("a.txt", "a\n");
        let a = here.draft(1, &["a.txt"]);
        std::fs::remove_file(here.work().join(a.place()).join("a.txt")).unwrap();
        here.write(&a, "docs/b.txt", "b\n");
        let done = here.hand_in(&a).unwrap();
        assert_eq!((done.moved, done.gone), (vec!["docs/b.txt".to_string()], vec!["a.txt".to_string()]));
        assert_eq!((here.holds("a.txt"), here.holds("docs/b.txt")), ("a\n".into(), "b\n".into()));
    }

    #[test]
    fn a_draft_reaches_no_file_outside_the_project_nor_gits_own() {
        for bad in
            ["../x", "/etc/passwd", "C:\\x", "a/../../x", ".git/config", "A/.GIT/x", ".lillignode/x", "", "."]
        {
            assert!(checked(&serde_json::json!([bad])).is_err(), "{bad}");
        }
        assert_eq!(checked(&serde_json::json!(["./a\\b.txt", "a/b.txt"])).unwrap(), ["a/b.txt"]);
        #[cfg(unix)]
        {
            let here = Here::new(false);
            std::fs::write(here.0.join("secret"), "s").unwrap();
            std::os::unix::fs::symlink(&here.0, here.work().join("out")).unwrap();
            assert!(read(&here.work(), "out/secret").unwrap_err().contains("a link"));
        }
    }
}
