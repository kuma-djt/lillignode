//! Projects: the folders Lillignode has started agents in. A folder is a
//! project because this record says so, not because of anything put in
//! the folder itself: nothing is ever written into the person's folders.
//!
//! The record is `projects.json` in Lillignode's own state folder: each
//! folder once, with when an agent was last started there. A record that
//! cannot be read is treated as empty and is replaced on the next write;
//! the folders themselves are never touched.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The record's file, in the state folder.
pub const FILE: &str = "projects.json";

/// At most this many folders are kept, the most recently used.
const KEEP: usize = 200;

/// One project in the record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    /// The folder, in full, as the agents were started in it.
    pub folder: PathBuf,
    /// When an agent was last started there, in milliseconds since 1970.
    pub used_at: u64,
    /// The project's goal: the person's first words to it, kept only while
    /// crew talk is on (see `set_goal`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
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

/// Two ways of writing one folder are the same project.
fn same(a: &Path, b: &Path) -> bool {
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
    let Some(dir) = state else { return Ok(()) };
    let mut list = read(Some(dir));
    // Its goal stays with it.
    let goal = list.iter().find(|k| same(&k.folder, folder)).and_then(|k| k.goal.clone());
    list.retain(|k| !same(&k.folder, folder));
    list.insert(0, Known { folder: folder.to_path_buf(), used_at: at, goal });
    write(dir, list)
}

/// A project's goal, as the record keeps it.
pub fn goal(state: Option<&Path>, folder: &Path) -> Option<String> {
    read(state).into_iter().find(|k| same(&k.folder, folder)).and_then(|k| k.goal)
}

/// Keeps a project's goal, once: a goal already kept is not changed.
pub fn set_goal(state: Option<&Path>, folder: &Path, goal: &str) -> Result<(), String> {
    let Some(dir) = state else { return Ok(()) };
    let mut list = read(Some(dir));
    match list.iter_mut().find(|k| same(&k.folder, folder)) {
        Some(k) if k.goal.is_some() => return Ok(()),
        Some(k) => k.goal = Some(goal.to_string()),
        None => {
            list.push(Known { folder: folder.to_path_buf(), used_at: now_ms(), goal: Some(goal.to_string()) })
        }
    }
    list.sort_by_key(|a| std::cmp::Reverse(a.used_at));
    write(dir, list)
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

/// Why a project's name cannot be a folder's name, if it cannot.
pub fn name_problem(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("Give the project a name.".to_string());
    }
    if name.chars().count() > 64 {
        return Some("A project's name is 64 characters at most.".to_string());
    }
    if name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) {
        let shown: String = name.chars().take(40).collect();
        return Some(format!(
            "\"{shown}\" has a character a folder's name cannot have (\\ / : * ? \" < > |)."
        ));
    }
    if name.ends_with('.') || name.starts_with('.') {
        return Some("A project's name cannot start or end with a dot.".to_string());
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    reserved.then(|| format!("\"{name}\" is a name Windows keeps for itself; give the project another."))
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
