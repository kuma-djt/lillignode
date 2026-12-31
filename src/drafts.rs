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

    /// Its copy of `file`, from the project's folder.
    fn copy(&self, file: &str) -> String {
        format!("{}/{file}", self.place())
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
        if !out.iter().any(|f| same(f, &file)) {
            out.push(file);
        }
    }
    Ok(out)
}

/// Folders and files that say what an agent may run or reach. An agent asks
/// before it changes these itself, so a draft does not carry them.
const SETTINGS: [&str; 14] = [
    ".claude",
    ".codex",
    ".grok",
    ".gemini",
    ".agents",
    ".qwen",
    ".kimi",
    ".pi",
    ".opencode",
    ".copilot",
    ".cursor",
    ".vscode",
    ".mcp.json",
    "opencode.json",
];

/// A path that stays inside the project and out of git's folder and this one,
/// whatever system reads it: Windows takes `.git.` and `GIT~1` for `.git`.
fn inside(named: &str) -> Result<String, String> {
    let shown = || named.chars().filter(|c| !c.is_control()).take(80).collect::<String>();
    let bad = || format!("\"{}\" is not a path inside the project that a draft can hold", shown());
    let path = named.trim().replace('\\', "/");
    if path.is_empty() || path.chars().count() > 300 || path.contains(':') {
        return Err(bad());
    }
    let mut parts = Vec::new();
    for part in Path::new(&path).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(p) => {
                let p = p.to_string_lossy().to_string();
                let low = p.to_lowercase();
                let odd = |c: char| c.is_control() || crate::handoff::hidden(c);
                if p.chars().any(odd) || p.ends_with(['.', ' ']) || is_alias(&low) {
                    return Err(bad());
                }
                if [".git", INSIDE].contains(&low.as_str()) {
                    return Err(bad());
                }
                if SETTINGS.contains(&low.as_str()) {
                    return Err(format!(
                        "\"{}\" holds an agent's settings, which a draft does not carry: change it in the project itself",
                        shown()
                    ));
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

/// Whether Windows takes a name for something else: a short name such as
/// `git~1`, or a device such as `nul`.
fn is_alias(low: &str) -> bool {
    let stem = low.split('.').next().unwrap_or_default().trim_end();
    let short =
        stem.rsplit_once('~').is_some_and(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    let port = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n != "0");
    short || ["con", "prn", "aux", "nul"].contains(&stem) || port("com") || port("lpt")
}

/// Whether two paths are one file here.
fn same(a: &str, b: &str) -> bool {
    a == b || (cfg!(any(windows, target_os = "macos")) && a.to_lowercase() == b.to_lowercase())
}

/// Where a file is, from a folder that no agent chose. A link on the way, or
/// in its place, is refused, so that nothing outside is read or written.
fn way(root: &Path, file: &str) -> Result<PathBuf, String> {
    let mut at = root.to_path_buf();
    for part in file.split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!("{file} is reached through a link, which a draft does not follow"))
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(root.join(file)),
            Err(e) => return Err(format!("{file} could not be read ({e})")),
        }
    }
    Ok(at)
}

/// A file as it is: what it holds, and whether it may be run.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Whole {
    holds: Vec<u8>,
    runs: bool,
}

#[cfg(unix)]
fn may_run(about: &std::fs::Metadata) -> bool {
    std::os::unix::fs::PermissionsExt::mode(&about.permissions()) & 0o100 != 0
}
#[cfg(not(unix))]
fn may_run(_: &std::fs::Metadata) -> bool {
    false
}

/// A file; None where there is none.
fn read(root: &Path, file: &str) -> Result<Option<Whole>, String> {
    let at = way(root, file)?;
    let about = match std::fs::metadata(&at) {
        Ok(about) => about,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{file} could not be read ({e})")),
    };
    if !about.is_file() {
        return Err(format!("{file} is a folder: name the files in it"));
    }
    if about.len() > MOST_BYTES {
        return Err(format!("{file} is larger than {} MB", MOST_BYTES / 1024 / 1024));
    }
    let holds = std::fs::read(&at).map_err(|e| format!("{file} could not be read ({e})"))?;
    Ok(Some(Whole { holds, runs: may_run(&about) }))
}

/// A whole file written beside the place it goes to, and not there yet. It is
/// thrown away unless it is put in place.
struct Beside {
    at: PathBuf,
    to: PathBuf,
}

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.at);
    }
}

/// Writes `whole` beside where it goes. Who may read it is as for the file at
/// `like`.
fn beside(root: &Path, file: &str, whole: &Whole, like: Option<&Path>) -> Result<Beside, String> {
    let to = way(root, file)?;
    // A name nobody can have made first, and never one that is there.
    let at = to.with_file_name(format!(".lillignode-{}", uuid::Uuid::new_v4().simple()));
    let failed = |e: std::io::Error| format!("{file} could not be written ({e})");
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    let mut made = how.open(&at).map_err(failed)?;
    let part = Beside { at, to };
    std::io::Write::write_all(&mut made, &whole.holds).and_then(|()| made.sync_all()).map_err(failed)?;
    drop(made);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = like.and_then(|l| std::fs::metadata(l).ok()).map_or(0o644, |m| m.permissions().mode());
        let mode = if whole.runs { mode | ((mode & 0o444) >> 2) } else { mode & !0o111 };
        std::fs::set_permissions(&part.at, std::fs::Permissions::from_mode(mode | 0o200)).map_err(failed)?;
    }
    #[cfg(not(unix))]
    let _ = like;
    Ok(part)
}

impl Beside {
    /// Puts it in place at once, so that what was there is whole until then.
    fn put(&self, root: &Path, file: &str) -> Result<(), String> {
        way(root, file)?;
        std::fs::rename(&self.at, &self.to).map_err(|e| format!("{file} could not be written ({e})"))
    }
}

/// Puts a whole file in place.
fn put(root: &Path, file: &str, whole: &Whole, like: Option<&Path>) -> Result<(), String> {
    beside(root, file, whole, like)?.put(root, file)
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
    in_git(folder) && read(folder, file).is_ok_and(|holds| holds.is_none_or(|h| is_text(&h.holds)))
}

/// Copies the draft's files from the project, and keeps what they were. One
/// that is not there yet is to be made.
pub fn open(folder: &Path, state: &Path, draft: &Draft) -> Result<(), String> {
    let mut holds = Vec::new();
    for file in &draft.files {
        holds.push((file, read(folder, file)?));
    }
    let ignore = Whole { holds: b"*\n".to_vec(), runs: false };
    put(folder, &format!("{INSIDE}/.gitignore"), &ignore, None)?;
    let place = way(folder, &draft.place())?;
    std::fs::create_dir_all(&place)
        .map_err(|e| format!("a folder for the draft could not be made in the project ({e})"))?;
    for (file, was) in holds {
        if let Some(was) = was {
            let like = folder.join(file);
            put(folder, &draft.copy(file), &was, Some(&like))?;
            put(&base(state, draft), file, &was, Some(&like))?;
        }
    }
    Ok(())
}

/// Every file in the draft's folder, those it was opened with first.
fn in_it(folder: &Path, draft: &Draft) -> Result<Vec<String>, String> {
    let place = way(folder, &draft.place())?;
    let failed = |e: std::io::Error| format!("the draft could not be read ({e})");
    let mut files = draft.files.clone();
    let mut folders = vec![place.clone()];
    let mut seen = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            seen += 1;
            if files.len() > MOST_FILES || seen > MOST_FILES * 20 {
                return Err(format!("the draft holds more than {MOST_FILES} files"));
            }
            let path = entry.path();
            if entry.file_type().map_err(failed)?.is_dir() {
                folders.push(path);
                continue;
            }
            // Its own words, so that no file is left behind under a name read as another.
            let named = path.strip_prefix(&place).unwrap_or(&path).to_string_lossy().to_string();
            let named = if cfg!(windows) { named.replace('\\', "/") } else { named };
            let short = inside(&named)?;
            if short != named {
                return Err(format!(
                    "\"{named}\" in the draft has a name that cannot be moved: give it another"
                ));
            }
            if !files.iter().any(|f| same(f, &short)) {
                files.push(short);
            }
        }
    }
    if files.len() > MOST_FILES {
        return Err(format!("the draft holds more than {MOST_FILES} files"));
    }
    Ok(files)
}

/// What became of a draft that was handed in.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct In {
    pub moved: Vec<String>,
    /// Those of them that had changed in the project too, both changes now in.
    pub joined: Vec<String>,
    /// Those the draft holds as they were, which have changed in the project.
    pub elsewhere: Vec<String>,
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

/// A file to be moved in: what goes in, and what the project holds now.
struct Change {
    file: String,
    now: Whole,
    here: Option<Whole>,
}

/// Moves a draft into the project: all of it, or nothing of it where any
/// file changed in the project meanwhile and the two cannot be put together,
/// or where one of them cannot be written.
pub fn hand_in(folder: &Path, state: &Path, draft: &Draft) -> Result<In, Not> {
    let base = base(state, draft);
    let (mut done, mut changes, mut clash) = (In::default(), Vec::new(), Vec::new());
    for file in in_it(folder, draft)? {
        let (was, now, here) = (read(&base, &file)?, read(folder, &draft.copy(&file))?, read(folder, &file)?);
        let Some(now) = now else {
            if was.is_some() {
                done.gone.push(file);
            }
            continue;
        };
        if Some(&now) == was.as_ref() {
            if here != was {
                done.elsewhere.push(file);
            }
            continue;
        }
        if Some(&now) == here.as_ref() {
            continue;
        }
        if here == was {
            changes.push(Change { file, now, here });
            continue;
        }
        let both = match (&was, &here) {
            (Some(was), Some(here)) if in_git(folder) => join(state, draft, was, here, &now),
            _ => None,
        };
        match both {
            // Moved in before, by one that was stopped before it could say so.
            Some(both) if here.as_ref() == Some(&both) => {}
            Some(both) => {
                done.joined.push(file.clone());
                changes.push(Change { file, now: both, here });
            }
            None => clash.push(file),
        }
    }
    if !clash.is_empty() {
        return Err(Not::Clash(clash));
    }
    move_all(folder, draft, &changes)?;
    done.moved = changes.into_iter().map(|c| c.file).collect();
    Ok(done)
}

/// Puts every change in place, or leaves the project as it was. All of them
/// are written beside their places first, where most of what can fail does.
fn move_all(folder: &Path, draft: &Draft, changes: &[Change]) -> Result<(), String> {
    let mut parts = Vec::new();
    for c in changes {
        let (there, copy) = (folder.join(&c.file), folder.join(draft.copy(&c.file)));
        let like = if c.here.is_some() { &there } else { &copy };
        parts.push(
            beside(folder, &c.file, &c.now, Some(like)).map_err(|why| format!("{why}. Nothing was moved"))?,
        );
    }
    for (n, (c, part)) in changes.iter().zip(&parts).enumerate() {
        // Read once more just before: an agent may be writing to it.
        let went = match read(folder, &c.file) {
            Ok(here) if here == c.here => part.put(folder, &c.file),
            Ok(_) => Err(format!("{} was being changed in the project just now", c.file)),
            Err(why) => Err(why),
        };
        let Err(why) = went else { continue };
        let left: Vec<&str> =
            changes[..n].iter().filter(|c| take_back(folder, c).is_err()).map(|c| c.file.as_str()).collect();
        return Err(match left.is_empty() {
            true => format!("{why}. Nothing was moved; hand it in again"),
            false => format!("{why}. In the project already: {}. Hand it in again", left.join(", ")),
        });
    }
    Ok(())
}

/// Has a file be what it was before it was moved in, unless somebody has
/// written to it since.
fn take_back(folder: &Path, c: &Change) -> Result<(), String> {
    if read(folder, &c.file)?.as_ref() != Some(&c.now) {
        return Err(format!("{} was changed since", c.file));
    }
    let at = folder.join(&c.file);
    match &c.here {
        Some(here) => put(folder, &c.file, here, Some(&at)),
        None => std::fs::remove_file(&at).map_err(|e| e.to_string()),
    }
}

/// Both changes to a text file, put together by git. None where they touch the
/// same lines, or it is not text, or git is not here.
fn join(state: &Path, draft: &Draft, was: &Whole, here: &Whole, now: &Whole) -> Option<Whole> {
    if ![was, here, now].into_iter().all(|w| is_text(&w.holds)) {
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
        .all(|(name, holds)| std::fs::write(work.join(name), &holds.holds).is_ok());
    let out = wrote.then(|| run.output().ok()).flatten();
    let _ = std::fs::remove_dir_all(&work);
    // It ends with the number of places it could not put together.
    let runs = if now.runs == was.runs { here.runs } else { now.runs };
    out.filter(|o| o.status.success()).map(|o| Whole { holds: o.stdout, runs })
}

/// Goes on from what the project holds now, for the files that stopped the
/// draft. What the project holds is kept beside the drafts first, so that it
/// can be had back once the draft is moved in. Where that is, from the project.
pub fn go_on(folder: &Path, state: &Path, draft: &Draft) -> Result<String, String> {
    let kept = format!("{INSIDE}/kept/{}", draft.number);
    for file in &draft.clash {
        match read(folder, file)? {
            Some(here) => {
                let like = folder.join(file);
                put(folder, &format!("{kept}/{file}"), &here, Some(&like))?;
                put(&base(state, draft), file, &here, Some(&like))?;
            }
            None => {
                let _ = std::fs::remove_file(base(state, draft).join(file));
            }
        }
        if let Some(now) = read(folder, &draft.copy(file))? {
            put(&stopped(state, draft), file, &now, Some(&folder.join(draft.copy(file))))?;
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
    let same = |f: &&String| match (read(&stopped(state, draft), f), read(folder, &draft.copy(f))) {
        (Ok(was), Ok(now)) => was == now,
        _ => false,
    };
    draft.clash.iter().filter(same).cloned().collect()
}

/// The first number from `from` on that no draft's files, nor any kept for
/// one, are under: those stay where they are.
pub fn free_number(folder: &Path, from: usize) -> usize {
    let used = |n: &usize| {
        ["drafts", "kept"].iter().any(|k| folder.join(INSIDE).join(k).join(n.to_string()).exists())
    };
    (from..).find(|n| !used(n)).unwrap_or(from)
}

/// Clears what was kept for a draft that is over, and with `moved` its
/// copies too: all they held is in the project.
pub fn clear(folder: &Path, state: &Path, draft: &Draft, moved: bool) {
    for of_it in [base(state, draft), stopped(state, draft)] {
        let _ = std::fs::remove_dir_all(of_it);
    }
    if moved {
        if let Ok(place) = way(folder, &draft.place()) {
            let _ = std::fs::remove_dir_all(place);
        }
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
            put(&self.work(), file, &text(holds), None).unwrap();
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
            put(&self.work(), &draft.copy(file), &text(holds), None).unwrap();
        }
        fn hand_in(&self, draft: &Draft) -> Result<In, Not> {
            hand_in(&self.work(), &self.state(), draft)
        }
    }

    fn text(holds: &str) -> Whole {
        Whole { holds: holds.as_bytes().to_vec(), runs: false }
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
    fn a_file_the_draft_left_alone_that_changed_in_the_project_is_named() {
        let here = Here::new(false);
        here.has("sums.txt", "as it was\n");
        here.has("rates.txt", "3\n");
        let a = here.draft(1, &["sums.txt", "rates.txt"]);
        here.write(&a, "sums.txt", "changed\n");
        here.has("rates.txt", "4\n");
        let done = here.hand_in(&a).unwrap();
        assert_eq!(
            (done.moved, done.elsewhere),
            (vec!["sums.txt".to_string()], vec!["rates.txt".to_string()])
        );
        assert_eq!(here.holds("rates.txt"), "4\n");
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
        for bad in [
            "../x",
            "/etc/passwd",
            "C:\\x",
            "a/../../x",
            ".git/config",
            "A/.GIT/x",
            ".lillignode/x",
            "",
            ".",
            ".git./config",
            ".git /hooks/x",
            "GIT~1/config",
            "LILLIG~1/x",
            "a/nul.txt",
            "com1",
            ".g\u{200c}it/config",
            ".claude/settings.json",
            ".mcp.json",
        ] {
            assert!(checked(&serde_json::json!([bad])).is_err(), "{bad}");
        }
        assert_eq!(checked(&serde_json::json!(["./a\\b.txt", "a/b.txt"])).unwrap(), ["a/b.txt"]);
        assert!(checked(&serde_json::json!(["console.log", "a~b.txt", "notes.~1~", ".github/x.yml"])).is_ok());
        #[cfg(unix)]
        {
            let here = Here::new(false);
            std::fs::write(here.0.join("secret"), "s").unwrap();
            std::os::unix::fs::symlink(&here.0, here.work().join("out")).unwrap();
            assert!(read(&here.work(), "out/secret").unwrap_err().contains("a link"));
        }
    }

    #[test]
    fn a_draft_that_cannot_be_moved_whole_leaves_the_project_as_it_was() {
        let here = Here::new(false);
        here.has("a.txt", "a\n");
        here.has("b", "b\n");
        let a = here.draft(1, &["a.txt"]);
        here.write(&a, "a.txt", "A\n");
        here.write(&a, "new.txt", "n\n");
        // A file where the project would need a folder: it cannot be written.
        here.write(&a, "b/c.txt", "c\n");
        assert!(matches!(here.hand_in(&a), Err(Not::Failed(_))));
        assert_eq!(here.holds("a.txt"), "a\n");
        // One that fails after others are in: those are taken back.
        let change = |file: &str, now: &str, was: Option<&str>| Change {
            file: file.into(),
            now: text(now),
            here: was.map(text),
        };
        let changes = [
            change("a.txt", "A\n", Some("a\n")),
            change("new.txt", "n\n", None),
            change("b", "B\n", Some("old\n")),
        ];
        let why = move_all(&here.work(), &a, &changes).unwrap_err();
        assert!(why.contains("Nothing was moved"), "{why}");
        assert_eq!((here.holds("a.txt"), here.holds("b")), ("a\n".into(), "b\n".into()));
        assert!(!here.work().join("new.txt").exists());
        let left = std::fs::read_dir(here.work()).unwrap().flatten().map(|e| e.file_name());
        assert!(!left.into_iter().any(|n| n.to_string_lossy().starts_with(".lillignode-")));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_whose_name_cannot_be_moved_stops_the_draft_and_stays_in_it() {
        for name in ["report ", "x\\y"] {
            let here = Here::new(false);
            here.has("a.txt", "a\n");
            let a = here.draft(1, &["a.txt"]);
            let odd = here.work().join(a.place()).join(name);
            std::fs::write(&odd, "work").unwrap();
            assert!(matches!(here.hand_in(&a), Err(Not::Failed(_))), "{name}");
            assert!(odd.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_drafts_own_folders_reaches_nothing_outside() {
        use std::os::unix::fs::symlink;
        let out = |here: &Here| {
            std::fs::create_dir_all(here.0.join("home/1")).unwrap();
            std::fs::write(here.0.join("home/.profile"), "mine").unwrap();
            here.0.join("home")
        };
        let untouched = |here: &Here| {
            assert_eq!(std::fs::read_to_string(here.0.join("home/.profile")).unwrap(), "mine");
            assert_eq!(std::fs::read_dir(here.0.join("home")).unwrap().count(), 2);
        };
        let of = |number| Draft {
            number,
            kept: "k".into(),
            by: "codex (work)".into(),
            files: vec![".profile".into()],
            at: 1,
            moved_at: None,
            state: State::Open,
            clash: vec![".profile".into()],
            changed_by: None,
        };
        // The folder itself, the drafts in it, and the file git reads.
        for (link, to) in
            [(".lillignode", ""), (".lillignode/drafts", ""), (".lillignode/.gitignore", ".profile")]
        {
            let here = Here::new(false);
            let home = out(&here);
            here.has(".profile", "p");
            if link != ".lillignode" {
                std::fs::create_dir_all(here.work().join(".lillignode")).unwrap();
            }
            symlink(home.join(to), here.work().join(link)).unwrap();
            assert!(open(&here.work(), &here.state(), &of(1)).is_err(), "{link}");
            clear(&here.work(), &here.state(), &of(1), true);
            untouched(&here);
        }
        // A draft swapped for a link, and the folder of what was replaced.
        let here = Here::new(false);
        let home = out(&here);
        here.has(".profile", "p");
        let a = here.draft(1, &[".profile"]);
        std::fs::create_dir_all(here.work().join(".lillignode/kept")).unwrap();
        symlink(&home, here.work().join(".lillignode/kept/1")).unwrap();
        assert!(go_on(&here.work(), &here.state(), &of(1)).is_err());
        std::fs::remove_dir_all(here.work().join(a.place())).unwrap();
        symlink(&home, here.work().join(a.place())).unwrap();
        assert!(matches!(here.hand_in(&a), Err(Not::Failed(_))));
        assert_eq!(here.holds(".profile"), "p");
        untouched(&here);
        // A link waiting where the file is written first, under its old name.
        let b = here.draft(2, &["list.txt"]);
        symlink(home.join(".profile"), here.work().join(".list.txt.lillignode-part")).unwrap();
        here.write(&b, "list.txt", "x");
        here.hand_in(&b).unwrap();
        untouched(&here);
    }

    #[cfg(unix)]
    #[test]
    fn who_may_read_a_file_and_whether_it_runs_go_with_it() {
        use std::os::unix::fs::PermissionsExt;
        let here = Here::new(true);
        let mode =
            |file: &str| std::fs::metadata(here.work().join(file)).unwrap().permissions().mode() & 0o777;
        let set = |file: &str, to| {
            std::fs::set_permissions(here.work().join(file), std::fs::Permissions::from_mode(to)).unwrap()
        };
        here.has("keys.txt", "k");
        here.has("go.sh", "g");
        set("keys.txt", 0o600);
        let a = here.draft(1, &["keys.txt", "go.sh"]);
        assert_eq!(mode(&a.copy("keys.txt")), 0o600);
        here.write(&a, "keys.txt", "K");
        here.write(&a, "new.sh", "n");
        set(&a.copy("go.sh"), 0o755);
        set(&a.copy("new.sh"), 0o755);
        assert_eq!(here.hand_in(&a).unwrap().moved.len(), 3);
        assert_eq!((mode("keys.txt"), mode("go.sh"), mode("new.sh")), (0o600, 0o755, 0o755));
    }
}
