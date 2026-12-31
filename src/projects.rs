//! Projects: the folders Lillignode has started agents in. A folder is a
//! project because this record says so, not because of anything put in
//! the folder itself. Lillignode writes one thing into it: a copy of a
//! file the person adds on the page ([`add_file`]), never over another.
//!
//! The record is `projects.json` in Lillignode's own state folder: each
//! folder once, with when an agent was last started there, and the name and
//! the instructions the person gave it. A record that cannot be read is
//! treated as empty and is replaced on the next write.

use crate::rules::Rules;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The record's file, in the state folder.
pub const FILE: &str = "projects.json";

/// At most this many folders are kept, the most recently used.
const KEEP: usize = 200;

/// The longest name and instructions a project may have, in characters.
pub const NAME_MAX: usize = 64;
pub const INSTRUCTIONS_MAX: usize = 4000;
/// The longest goal a project may have, in characters.
pub const GOAL_MAX: usize = 600;

/// The team sizes the person can choose, the lead counted.
pub const TEAM_SIZES: std::ops::RangeInclusive<usize> = 2..=12;

/// At most this many of a project's files are listed.
const LISTED: usize = 200;

/// How much care a project's jobs are done with: how strong the picked
/// models are, and which jobs get a second look. It loosens nothing else: what
/// needs the person's yes needs it on Light too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Care {
    Light,
    #[default]
    Normal,
    Thorough,
}

impl Care {
    pub const ALL: [(&'static str, Care); 3] =
        [("light", Care::Light), ("normal", Care::Normal), ("thorough", Care::Thorough)];

    pub fn slug(self) -> &'static str {
        Self::ALL.iter().find(|(_, c)| *c == self).map_or("normal", |(slug, _)| slug)
    }

    pub fn is_normal(&self) -> bool {
        *self == Care::Normal
    }

    /// What the project's lead is told to go by.
    pub fn told(self) -> &'static str {
        match self {
            Care::Light => "This project is on Light: pick the lightest model that can do each step. A job gets a second look only when the person asks for one. An agent or model the person chose stands, and what needs their yes still needs it.",
            Care::Normal => "This project is on Normal: you judge how strong a model each step needs. A big job gets a second look.",
            Care::Thorough => "This project is on Thorough: pick the strongest model here for each hard step. Every job gets a second look. An agent or model the person chose stands.",
        }
    }
}

/// One project in the record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    /// The folder, in full, as the agents were started in it.
    pub folder: PathBuf,
    /// When an agent was last started there, in milliseconds since 1970.
    pub used_at: u64,
    /// The project's goal: what the person wrote on its page or, until then,
    /// their first words to it while crew talk is on (see `set_goal`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// What the person calls it, where that is not its folder's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What each agent there is told first in a new conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// How many agents may run there at once before its lead has to ask the
    /// person for one more. None: it asks each time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_size: Option<usize>,
    #[serde(default, skip_serializing_if = "Care::is_normal")]
    pub care: Care,
    /// The person's rules for its agents, and their last answers.
    #[serde(default, skip_serializing_if = "Rules::is_empty")]
    pub rules: Rules,
}

impl Known {
    fn new(folder: &Path, used_at: u64) -> Self {
        Self {
            folder: folder.to_path_buf(),
            used_at,
            goal: None,
            name: None,
            instructions: None,
            team_size: None,
            care: Care::Normal,
            rules: Rules::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Record {
    #[serde(default)]
    projects: Vec<Known>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Held from reading the record to writing it: the page changes it on a
/// thread of its own.
fn changing() -> MutexGuard<'static, ()> {
    static CHANGING: Mutex<()> = Mutex::new(());
    CHANGING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Two ways of writing one folder are the same project.
pub fn same(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        let s = p.display().to_string().replace('/', "\\");
        let s = s.trim_end_matches('\\').to_string();
        if cfg!(windows) {
            s.to_lowercase()
        } else {
            s
        }
    };
    key(a) == key(b)
}

/// The projects in the record, the most recently used first. Nothing when
/// there is no state folder or no readable record.
pub fn read(state: Option<&Path>) -> Vec<Known> {
    let Some(dir) = state else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return Vec::new() };
    let mut list = serde_json::from_str::<Record>(&text).map(|r| r.projects).unwrap_or_default();
    list.sort_by_key(|a| std::cmp::Reverse(a.used_at));
    list
}

/// Notes that agents were started in `folder` now. A failure to write is
/// said back; nothing else depends on it.
pub fn note(state: Option<&Path>, folder: &Path) -> Result<(), String> {
    note_at(state, folder, now_ms())
}

fn note_at(state: Option<&Path>, folder: &Path, at: u64) -> Result<(), String> {
    change(state, folder, |k| {
        k.folder = folder.to_path_buf();
        k.used_at = at;
    })
}

/// Changes one project in the record, which is added if it is not there.
fn change(state: Option<&Path>, folder: &Path, with: impl FnOnce(&mut Known)) -> Result<(), String> {
    let Some(dir) = state else { return Ok(()) };
    let _alone = changing();
    // One that cannot be read is about to be written over: it is kept beside it.
    let path = dir.join(FILE);
    if std::fs::read(&path).is_ok_and(|text| serde_json::from_slice::<Record>(&text).is_err()) {
        let aside = dir.join(format!("{FILE}.unreadable"));
        std::fs::copy(&path, &aside)
            .map_err(|e| format!("{} could not be written ({e})", aside.display()))?;
    }
    let mut list = read(Some(dir));
    let at = list.iter().position(|k| same(&k.folder, folder)).unwrap_or_else(|| {
        list.push(Known::new(folder, now_ms()));
        list.len() - 1
    });
    with(&mut list[at]);
    list.sort_by_key(|k| std::cmp::Reverse(k.used_at));
    write(dir, list)
}

/// A project's goal, as the record keeps it.
pub fn goal(state: Option<&Path>, folder: &Path) -> Option<String> {
    read(state).into_iter().find(|k| same(&k.folder, folder)).and_then(|k| k.goal)
}

/// Keeps the person's first words to a project as its goal. A goal already
/// kept is not changed: that is for its page (`describe`).
pub fn set_goal(state: Option<&Path>, folder: &Path, goal: &str) -> Result<(), String> {
    change(state, folder, |k| {
        k.goal.get_or_insert_with(|| goal.to_string());
    })
}

/// What the person told every agent in a project, as the record keeps it.
pub fn instructions(state: Option<&Path>, folder: &Path) -> Option<String> {
    read(state).into_iter().find(|k| same(&k.folder, folder)).and_then(|k| k.instructions)
}

/// Keeps a project's name, its instructions and, where one is given, its
/// goal. An empty one is taken away: the project goes by its folder's name,
/// its agents are told nothing, or the person's next words become the goal.
pub fn describe(
    state: &Path,
    folder: &Path,
    name: &str,
    instructions: &str,
    goal: Option<&str>,
) -> Result<(), String> {
    let plain = |s: &str, lines: bool| {
        let s = s.replace("\r\n", "\n");
        let s: String = s.chars().filter(|c| !c.is_control() || (lines && "\n\t".contains(*c))).collect();
        Some(s.trim().to_string()).filter(|s| !s.is_empty())
    };
    let (name, instructions) = (plain(name, false), plain(instructions, true));
    let goal = goal.map(|g| plain(g, true));
    let long = |s: &Option<String>, most: usize| s.as_ref().is_some_and(|s| s.chars().count() > most);
    if long(&name, NAME_MAX) {
        return Err(format!("A project's name is {NAME_MAX} characters at most."));
    }
    if long(&instructions, INSTRUCTIONS_MAX) {
        return Err(format!("A project's instructions are {INSTRUCTIONS_MAX} characters at most."));
    }
    if goal.as_ref().is_some_and(|g| long(g, GOAL_MAX)) {
        return Err(format!("A project's goal is {GOAL_MAX} characters at most."));
    }
    change(Some(state), folder, |k| {
        if let Some(goal) = goal {
            k.goal = goal;
        }
        k.name = name;
        k.instructions = instructions;
    })
}

/// How many agents a project's lead may have running with no asking.
pub fn team_size(state: Option<&Path>, folder: &Path) -> Option<usize> {
    read(state).into_iter().find(|k| same(&k.folder, folder)).and_then(|k| k.team_size)
}

/// Keeps a project's team size. None: its lead asks for each agent.
pub fn set_team_size(state: &Path, folder: &Path, size: Option<usize>) -> Result<(), String> {
    if size.is_some_and(|n| !TEAM_SIZES.contains(&n)) {
        return Err(format!("A team is {} to {} agents.", TEAM_SIZES.start(), TEAM_SIZES.end()));
    }
    change(Some(state), folder, |k| k.team_size = size)
}

/// How much care a project's jobs are done with. Normal until the person says.
pub fn care(state: Option<&Path>, folder: &Path) -> Care {
    read(state).into_iter().find(|k| same(&k.folder, folder)).map(|k| k.care).unwrap_or_default()
}

/// Keeps how much care a project's jobs are done with.
pub fn set_care(state: &Path, folder: &Path, slug: &str) -> Result<(), String> {
    let known = Care::ALL.iter().find(|(s, _)| *s == slug);
    let (_, care) = known.ok_or("A project is on light, normal or thorough.")?;
    change(Some(state), folder, |k| k.care = *care)
}

/// A project's rules, as the record keeps them.
pub fn rules(state: Option<&Path>, folder: &Path) -> Rules {
    read(state).into_iter().find(|k| same(&k.folder, folder)).map(|k| k.rules).unwrap_or_default()
}

/// Changes a project's rules, and says what that came to.
pub fn change_rules<T>(
    state: &Path,
    folder: &Path,
    with: impl FnOnce(&mut Rules) -> Result<T, String>,
) -> Result<T, String> {
    let mut out = None;
    change(Some(state), folder, |k| out = Some(with(&mut k.rules)))?;
    out.unwrap_or_else(|| Err("the project's rules were not changed".into()))
}

/// What is in a project's folder, one level deep: its folders first, then
/// its files, each by name. With them, how many more there are.
pub fn files(folder: &Path) -> Result<(Vec<(String, bool)>, usize), String> {
    let read = std::fs::read_dir(folder).map_err(|e| format!("Its folder could not be read ({e})."))?;
    let mut list: Vec<(String, bool)> =
        read.flatten().map(|f| (f.file_name().to_string_lossy().into_owned(), f.path().is_dir())).collect();
    list.sort_by_key(|(name, dir)| (!dir, name.to_lowercase()));
    let more = list.len().saturating_sub(LISTED);
    list.truncate(LISTED);
    Ok((list, more))
}

/// A folder to look in for one to work in: itself, the one it is in, and the
/// folders in it by name, with how many more there are.
#[derive(Debug)]
pub struct Inside {
    pub folder: PathBuf,
    pub up: Option<PathBuf>,
    pub folders: Vec<String>,
    pub more: usize,
}

/// Looks in `from`, or the nearest folder above it that is there; in the home
/// folder when it names none. Hidden folders are left out.
pub fn inside(from: &str) -> Result<Inside, String> {
    let home = std::env::home_dir().unwrap_or_default();
    let named = match from.trim().strip_prefix('~') {
        Some(rest) => home.join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(from.trim()),
    };
    let named = if named.is_absolute() { named } else { home };
    let folder = named.ancestors().find(|f| f.is_dir()).unwrap_or(&named).to_path_buf();
    let read =
        std::fs::read_dir(&folder).map_err(|e| format!("{} could not be read ({e}).", folder.display()))?;
    let mut folders: Vec<String> = read
        .flatten()
        .filter(|f| f.path().is_dir())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with(['.', '$']))
        .collect();
    folders.sort_by_key(|name| name.to_lowercase());
    let more = folders.len().saturating_sub(LISTED);
    folders.truncate(LISTED);
    Ok(Inside { up: folder.parent().map(Path::to_path_buf), folder, folders, more })
}

/// Puts a copy of a file in a project's folder. One that is there already
/// is left as it is.
pub fn add_file(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let shown: String = name.chars().take(60).collect();
    if name.is_empty()
        || name.len() > 255
        || not_in_a_name(name)
        || name.ends_with(['.', ' '])
        || reserved(name)
    {
        return Err(format!(
            "\"{shown}\" cannot be a file's name on every computer. Rename it and add it again."
        ));
    }
    let at = folder.join(name);
    let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&at) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(format!("There is a {shown} in the project already. It was left as it is."))
        }
        Err(e) => return Err(format!("{shown} could not be put in the project ({e}).")),
    };
    file.write_all(bytes).map_err(|e| {
        drop(file);
        let _ = std::fs::remove_file(&at);
        format!("{shown} could not be put in the project ({e}).")
    })
}

fn write(dir: &Path, mut list: Vec<Known>) -> Result<(), String> {
    list.truncate(KEEP);
    let text = serde_json::to_string_pretty(&Record { projects: list }).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{} could not be made ({e})", dir.display()))?;
    let path = dir.join(FILE);
    let part = dir.join(format!("{FILE}.part"));
    std::fs::write(&part, text).map_err(|e| format!("{} could not be written ({e})", part.display()))?;
    std::fs::rename(&part, &path).map_err(|e| format!("{} could not be written ({e})", path.display()))
}

/// Whether a name has a character no file or folder can have on Windows.
fn not_in_a_name(name: &str) -> bool {
    name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
}

/// Whether Windows keeps a name for itself, with any ending.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

/// Why a project's name cannot be a folder's name, if it cannot.
pub fn name_problem(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("Give the project a name.".to_string());
    }
    if name.chars().count() > NAME_MAX {
        return Some(format!("A project's name is {NAME_MAX} characters at most."));
    }
    if not_in_a_name(name) {
        let shown: String = name.chars().take(40).collect();
        return Some(format!(
            "\"{shown}\" has a character a folder's name cannot have (\\ / : * ? \" < > |)."
        ));
    }
    if name.ends_with('.') || name.starts_with('.') {
        return Some("A project's name cannot start or end with a dot.".to_string());
    }
    reserved(name)
        .then(|| format!("\"{name}\" is a name Windows keeps for itself; give the project another."))
}

/// What starting a new project of this name in `home` would do: the folder
/// it makes, and why it cannot, if it cannot. Nothing is made or written.
#[derive(Debug, PartialEq)]
pub struct Check {
    pub folder: PathBuf,
    /// The folder is there already (a project, or a folder of the person's).
    pub exists: bool,
    pub problem: Option<String>,
}

/// Checks a new project's name against `home`, the projects folder.
/// `shown` words a path the way the page shows paths.
pub fn check_new(home: &Path, name: &str, shown: &dyn Fn(&Path) -> String) -> Check {
    let folder = home.join(name.trim());
    if let Some(why) = name_problem(name) {
        return Check { folder, exists: false, problem: Some(why) };
    }
    if std::fs::symlink_metadata(&folder).is_ok() {
        let problem = format!("There is already a folder {} in {}.", name.trim(), shown(home));
        return Check { folder, exists: true, problem: Some(problem) };
    }
    Check { problem: cannot_make_in(home, shown), folder, exists: false }
}

/// Why a folder could not be made inside `home`, as far as can be told
/// without making anything: the nearest folder that is there must be a
/// folder, and one this user may write to.
pub fn cannot_make_in(home: &Path, shown: &dyn Fn(&Path) -> String) -> Option<String> {
    let mut at = Some(home);
    while let Some(dir) = at {
        match std::fs::metadata(dir) {
            Ok(meta) if !meta.is_dir() => {
                return Some(format!(
                    "{} is a file, not a folder, so no project can be made in it.",
                    shown(dir)
                ))
            }
            Ok(meta) if meta.permissions().readonly() => {
                return Some(format!("{} cannot be written to, so no project can be made in it.", shown(dir)))
            }
            Ok(_) => return None,
            Err(_) => at = dir.parent(),
        }
    }
    Some(format!("{} is not on a drive that is there.", shown(home)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lg-projects-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_record_that_cannot_be_read_is_kept_beside_the_new_one() {
        let dir = tmp("unreadable");
        let old = r#"{ "projects": [{ "folder": 5 }] }"#;
        std::fs::write(dir.join(FILE), old).unwrap();
        set_goal(Some(&dir), Path::new("shop"), "Sell shoes").unwrap();
        assert_eq!(goal(Some(&dir), Path::new("shop")).as_deref(), Some("Sell shoes"));
        assert_eq!(std::fs::read_to_string(dir.join(format!("{FILE}.unreadable"))).unwrap(), old);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_is_looked_in_from_the_nearest_one_that_is_there() {
        let dir = tmp("inside");
        for name in ["b", "A", ".hidden", "$bin"] {
            std::fs::create_dir(dir.join(name)).unwrap();
        }
        std::fs::write(dir.join("a file"), "").unwrap();
        let found = inside(&dir.join("not").join("there").display().to_string()).unwrap();
        assert_eq!(
            (found.folder.as_path(), found.folders, found.more),
            (dir.as_path(), vec!["A".into(), "b".into()], 0)
        );
        assert_eq!(found.up.as_deref(), dir.parent());
        let home = std::env::home_dir().unwrap_or_default();
        for none in ["", "~", "src"] {
            assert_eq!(inside(none).unwrap().folder, home, "{none:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_record_keeps_each_folder_once_most_recent_first() {
        let dir = tmp("rec");
        assert!(read(Some(&dir)).is_empty());
        note_at(Some(&dir), Path::new("C:\\work\\shop"), 10).unwrap();
        note_at(Some(&dir), Path::new("C:\\work\\blog"), 20).unwrap();
        note_at(Some(&dir), Path::new("C:\\work\\shop\\"), 30).unwrap();
        let list = read(Some(&dir));
        assert_eq!(list.len(), 2, "{list:?}");
        assert_eq!(list[0].used_at, 30);
        assert_eq!(list[1].folder, PathBuf::from("C:\\work\\blog"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_record_reads_as_empty_and_is_replaced() {
        let dir = tmp("bad");
        std::fs::write(dir.join(FILE), "not json").unwrap();
        assert!(read(Some(&dir)).is_empty());
        note_at(Some(&dir), Path::new("/w/a"), 1).unwrap();
        assert_eq!(read(Some(&dir)).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_state_folder_writes_nothing() {
        assert!(note(None, Path::new("/w/a")).is_ok());
        assert!(read(None).is_empty());
    }

    #[test]
    fn a_projects_name_and_instructions_stay_when_agents_start_there_again() {
        let (dir, shop) = (tmp("words"), Path::new("/w/shop"));
        describe(&dir, shop, " The shop ", "Use British spelling.\r\nKeep it short.\x07", None).unwrap();
        set_goal(Some(&dir), shop, "Sell tea").unwrap();
        note_at(Some(&dir), shop, 9).unwrap();
        let one = read(Some(&dir)).remove(0);
        assert_eq!((one.name.as_deref(), one.goal.as_deref()), (Some("The shop"), Some("Sell tea")));
        assert_eq!(instructions(Some(&dir), shop).unwrap(), "Use British spelling.\nKeep it short.");
        assert!(describe(&dir, shop, &"x".repeat(NAME_MAX + 1), "", None).is_err());
        assert!(describe(&dir, shop, "", &"x".repeat(INSTRUCTIONS_MAX + 1), None).is_err());
        assert!(instructions(Some(&dir), shop).is_some(), "refused, and nothing was changed");
        assert!(describe(&dir, shop, "", "", Some(&"x".repeat(GOAL_MAX + 1))).is_err());
        describe(&dir, shop, "", "  ", None).unwrap();
        let one = read(Some(&dir)).remove(0);
        assert_eq!((one.name, one.instructions, one.goal.as_deref()), (None, None, Some("Sell tea")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_is_added_beside_what_is_there_and_never_over_it_or_outside() {
        let shop = tmp("files");
        std::fs::create_dir(shop.join("src")).unwrap();
        std::fs::write(shop.join("notes.md"), "mine").unwrap();
        add_file(&shop, "A plan (2).md", b"\x00\xffplan").unwrap();
        assert_eq!(std::fs::read(shop.join("A plan (2).md")).unwrap(), b"\x00\xffplan");
        assert!(add_file(&shop, "notes.md", b"other").unwrap_err().contains("already"));
        assert!(add_file(&shop, "src", b"other").is_err());
        assert_eq!(std::fs::read(shop.join("notes.md")).unwrap(), b"mine");
        for name in ["", "../up.md", "..\\up.md", "a/b", "C:x", "con.txt", "end.", ".."] {
            assert!(add_file(&shop, name, b"x").is_err(), "{name}");
        }
        assert!(!shop.parent().unwrap().join("up.md").exists());
        let listed = |n: &str, dir| (n.to_string(), dir);
        let all = vec![listed("src", true), listed("A plan (2).md", false), listed("notes.md", false)];
        assert_eq!(files(&shop).unwrap(), (all, 0));
        assert!(files(&shop.join("gone")).is_err());
        let _ = std::fs::remove_dir_all(&shop);
    }

    #[test]
    fn a_new_name_is_checked_before_anything_is_made() {
        let home = tmp("home");
        let shown = |p: &Path| p.display().to_string();
        let ok = check_new(&home, "shop", &shown);
        assert_eq!(ok.problem, None);
        assert!(!ok.exists);
        assert!(!home.join("shop").exists(), "checking makes nothing");
        std::fs::create_dir(home.join("shop")).unwrap();
        let there = check_new(&home, "shop", &shown);
        assert!(there.exists);
        assert!(there.problem.unwrap().starts_with("There is already a folder shop in "));
        assert!(check_new(&home, "a/b", &shown).problem.unwrap().contains("cannot have"));
        assert!(check_new(&home, "", &shown).problem.is_some());
        assert!(check_new(&home, "con", &shown).problem.unwrap().contains("Windows keeps"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_projects_folder_under_a_file_cannot_take_projects() {
        let home = tmp("file");
        std::fs::write(home.join("plain"), "x").unwrap();
        let shown = |p: &Path| p.display().to_string();
        let why = cannot_make_in(&home.join("plain").join("inside"), &shown).unwrap();
        assert!(why.contains("is a file, not a folder"), "{why}");
        // A projects folder not made yet, under one that is there: fine.
        assert_eq!(cannot_make_in(&home.join("later").join("deeper"), &shown), None);
        let _ = std::fs::remove_dir_all(&home);
    }
}
