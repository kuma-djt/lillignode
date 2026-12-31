//! The person's own Obsidian, on a project's folder.
//!
//! Obsidian is a program of the person's that reads a folder of Markdown
//! files, which it calls a vault. A mod may ask to have it opened on a
//! project, or on one note there (`"asks": ["obsidian"]`), and to be told
//! which Markdown files a project has (`"reads": ["documents"]`).
//!
//! Obsidian opens only a folder that the person added to it by hand. Which
//! those are is in a file of its own, `obsidian.json`. That is read here to
//! say whether a project is among them, and never written. Nothing but
//! Obsidian's own two addresses is ever made here: one that opens a path,
//! and one that shows its list of vaults.

use std::ffi::OsStr;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{json, Value};

/// The address at which Obsidian shows its list of vaults, where one is added.
const VAULTS: &str = "obsidian://choose-vault";
/// The file in which Obsidian keeps that list.
const LIST: &str = "obsidian.json";
/// The most of it that is read.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// The most notes told of, how deep they are looked for, and the most names looked at.
const MOST_NOTES: usize = 300;
const MOST_DEEP: usize = 6;
const MOST_SEEN: usize = 5000;
/// Folders that programs fill, where a Markdown file is nobody's note.
const NOT_NOTES: &[&str] = &["node_modules", "target", "vendor", "venv", "__pycache__", "site-packages"];

/// Whether Obsidian opens a project's folder.
#[derive(Debug, PartialEq, Eq)]
enum Knows {
    /// It does, at this path: the folder's, as Obsidian has it.
    Yes(String),
    /// The person has not added it.
    NotYet,
    /// Obsidian was never opened on this computer.
    NoObsidian,
    /// Its list could not be read.
    Unsure,
}

/// Where Obsidian keeps its list on this system, by how it was installed.
fn lists(os: &str, var: impl Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    let folders = match os {
        "windows" => vec![var("APPDATA").map(|at| at.join("obsidian"))],
        "macos" => vec![var("HOME").map(|at| at.join("Library/Application Support/obsidian"))],
        _ => vec![
            var("XDG_CONFIG_HOME")
                .or_else(|| Some(var("HOME")?.join(".config")))
                .map(|at| at.join("obsidian")),
            var("HOME").map(|at| at.join(".var/app/md.obsidian.Obsidian/config/obsidian")),
            var("HOME").map(|at| at.join("snap/obsidian/current/.config/obsidian")),
        ],
    };
    folders.into_iter().flatten().map(|at| at.join(LIST)).collect()
}

/// A folder's path as text, the ordinary way: with no `\\?\` before it and no slash after it.
fn plain(path: &Path) -> String {
    let text = path.display().to_string();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    let short = text.trim_end_matches(['/', '\\']);
    if short.is_empty() {
        text
    } else {
        short.to_string()
    }
}

/// Whether the folder `inner` is `outer` or in it. By name alone: a vault may
/// be on a drive that is not there, and asking for that can take a minute.
fn is_in(inner: &str, outer: &str, windows: bool) -> bool {
    let same = |text: &str| if windows { text.replace('/', "\\").to_lowercase() } else { text.to_string() };
    let (inner, outer) = (same(inner), same(outer));
    let outer = outer.trim_end_matches(['/', '\\']);
    inner.strip_prefix(outer).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '\\']))
}

/// The folders in Obsidian's list, or None where that is not what `text` is.
fn vaults(text: &str) -> Option<Vec<String>> {
    let list: Value = serde_json::from_str(text).ok()?;
    let Some(vaults) = list.get("vaults") else { return list.is_object().then(Vec::new) };
    Some(vaults.as_object()?.values().filter_map(|v| v["path"].as_str()).map(str::to_string).collect())
}

/// `path` as part of an address: whatever could mean something there is spelt out.
fn spelt(path: &str) -> String {
    let mut out = String::with_capacity(path.len() * 2);
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out += &format!("%{byte:02X}");
        }
    }
    out
}

fn is_note(name: &str) -> bool {
    Path::new(name).extension().and_then(OsStr::to_str).is_some_and(|end| end.eq_ignore_ascii_case("md"))
}

/// The Markdown files of a project, the one changed last first, as
/// {files: [{path, changed}], problem}. Links and names that start with a dot are left out.
pub fn documents(project: &Path) -> Value {
    let (mut found, mut seen, mut left_out) = (Vec::new(), 0, false);
    // One depth after the other, so that what is left out is what is furthest in.
    let mut level = vec![(project.to_path_buf(), String::new())];
    for deep in 0..MOST_DEEP {
        let mut next = Vec::new();
        for entry in level.iter().flat_map(|(at, before)| {
            std::fs::read_dir(at).into_iter().flatten().flatten().map(move |entry| (entry, before))
        }) {
            let (entry, before) = entry;
            seen += 1;
            if seen > MOST_SEEN {
                left_out = true;
                break;
            }
            let Some(name) =
                entry.file_name().to_str().filter(|n| crate::stage::is_plain(n)).map(str::to_string)
            else {
                continue;
            };
            // Of the entry itself: a link is neither, and is left out.
            let Ok(kind) = entry.file_type() else { continue };
            let path = format!("{before}{name}");
            if kind.is_dir() && !NOT_NOTES.contains(&name.as_str()) {
                next.push((entry.path(), format!("{path}/")));
            } else if kind.is_file() && is_note(&name) {
                let changed = entry.metadata().and_then(|about| about.modified()).ok();
                let changed = changed.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
                found.push((changed.map_or(0, |at| at.as_millis() as u64), path));
            }
        }
        left_out |= deep + 1 == MOST_DEEP && !next.is_empty();
        level = next;
        if level.is_empty() || seen > MOST_SEEN {
            break;
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    left_out |= found.len() > MOST_NOTES;
    found.truncate(MOST_NOTES);
    let files: Vec<Value> =
        found.into_iter().map(|(changed, path)| json!({ "path": path, "changed": changed })).collect();
    let problem = left_out
        .then_some("This folder has more in it than is looked through, so some notes may be missing here.");
    json!({ "files": files, "problem": problem })
}

/// Hands one of Obsidian's addresses on, or says why it could not.
type Open = Box<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// The person's Obsidian, and how one of its addresses is opened.
pub struct Obsidian {
    lists: Vec<PathBuf>,
    open: Open,
}

impl Obsidian {
    /// The one on this computer. `open` hands an address to the system.
    pub fn here(open: fn(&str) -> Result<(), String>) -> Self {
        // A folder may stand in for it: the checks have one. Then nothing is opened, only written down there.
        match std::env::var_os("LILLIGNODE_OBSIDIAN").map(PathBuf::from) {
            Some(folder) => Self::standing_in(folder),
            None => Obsidian {
                lists: lists(std::env::consts::OS, |name| {
                    std::env::var_os(name).map(PathBuf::from).filter(|at| at.is_absolute())
                }),
                open: Box::new(open),
            },
        }
    }

    /// A made-up one, with its list in `folder`. What it is asked to open is a line in `opened.txt` there.
    pub fn standing_in(folder: PathBuf) -> Self {
        let list = folder.join(LIST);
        let open = move |address: &str| {
            let mut to =
                std::fs::OpenOptions::new().create(true).append(true).open(folder.join("opened.txt"));
            to.as_mut()
                .map_err(|e| e.to_string())
                .and_then(|to| writeln!(to, "{address}").map_err(|e| e.to_string()))
        };
        Obsidian { lists: vec![list], open: Box::new(open) }
    }

    fn knows(&self, project: &Path) -> Knows {
        let mut answer = Knows::NoObsidian;
        // By both of its names, where a link leads to it: Obsidian has the one the person picked.
        let mut names = vec![plain(project)];
        names.extend(project.canonicalize().ok().map(|at| plain(&at)));
        for list in &self.lists {
            let read = std::fs::metadata(list).and_then(|about| match about.len() > MOST_BYTES {
                true => Err(std::io::Error::other("too large")),
                false => std::fs::read_to_string(list),
            });
            let vaults = match read {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => None,
                Ok(text) => vaults(&text),
            };
            let Some(vaults) = vaults else {
                answer = Knows::Unsure;
                continue;
            };
            let known = names.iter().find(|name| vaults.iter().any(|v| is_in(name, v, cfg!(windows))));
            if let Some(name) = known {
                return Knows::Yes(name.clone());
            }
            if answer == Knows::NoObsidian {
                answer = Knows::NotYet;
            }
        }
        answer
    }

    /// What a mod is told of a project: whether Obsidian `knows` it ("yes",
    /// "not-yet", "no-obsidian" or "unsure"), and whether the folder brings
    /// `plugins` for Obsidian, which are programs that an agent can write there.
    pub fn about(&self, project: &Path) -> Value {
        let knows = match self.knows(project) {
            Knows::Yes(_) => "yes",
            Knows::NotYet => "not-yet",
            Knows::NoObsidian => "no-obsidian",
            Knows::Unsure => "unsure",
        };
        let plugins =
            std::fs::read_dir(project.join(".obsidian/plugins")).is_ok_and(|mut all| all.next().is_some());
        json!({ "knows": knows, "plugins": plugins })
    }

    /// Opens the project, or the note at `file` in it. Where the person has
    /// something to do first, `needs` in the answer says what: "add" the
    /// folder, or "get" Obsidian. Then nothing was opened.
    pub fn open(&self, project: &Path, file: &str) -> Result<Value, String> {
        let (at, words) = match self.knows(project) {
            Knows::Yes(at) => (at, "Opened in Obsidian."),
            Knows::Unsure => (
                plain(project),
                "Asked Obsidian to open it. Its list of vaults could not be read, so if it finds no vault, add this folder there.",
            ),
            Knows::NotYet => return Ok(json!({ "words": "", "needs": "add", "folder": plain(project) })),
            Knows::NoObsidian => return Ok(json!({ "words": "", "needs": "get", "folder": plain(project) })),
        };
        let path = if file.is_empty() {
            at
        } else {
            let names: Vec<String> = file.split('/').map(str::to_string).collect();
            let real = project.canonicalize().ok();
            let is_one = names.iter().all(|n| crate::stage::is_plain(n)) && is_note(file);
            if !is_one || !real.is_some_and(|project| crate::stage::own_file(&project, &names).is_some()) {
                return Err("That note is not there any more. Nothing was opened.".into());
            }
            format!("{at}{}{}", std::path::MAIN_SEPARATOR, names.join(std::path::MAIN_SEPARATOR_STR))
        };
        (self.open)(&format!("obsidian://open?path={}", spelt(&path)))
            .map_err(|why| format!("Obsidian could not be opened: {why}."))?;
        Ok(json!({ "words": words }))
    }

    /// Shows Obsidian's own list of vaults, where the person adds a folder.
    pub fn show_vaults(&self) -> Result<Value, String> {
        (self.open)(VAULTS).map_err(|why| format!("Obsidian could not be opened: {why}."))?;
        Ok(json!({ "words": "" }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project with an Obsidian that stands in, beside it.
    fn made(test: &str) -> (PathBuf, PathBuf, Obsidian) {
        let at = std::env::temp_dir().join(format!("lillignode-vault-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(at.join("theirs")).unwrap();
        std::fs::create_dir_all(at.join("my shop")).unwrap();
        (at.join("my shop"), at.clone(), Obsidian::standing_in(at.join("theirs")))
    }
    fn has(at: &Path, vaults: &[&Path]) {
        let all: serde_json::Map<_, _> = vaults
            .iter()
            .enumerate()
            .map(|(i, v)| (format!("v{i}"), json!({ "path": plain(v), "ts": 1 })))
            .collect();
        std::fs::write(at.join("theirs").join(LIST), json!({ "vaults": all }).to_string()).unwrap();
    }
    fn opened(at: &Path) -> Vec<String> {
        let all = std::fs::read_to_string(at.join("theirs/opened.txt")).unwrap_or_default();
        all.lines().map(str::to_string).collect()
    }

    #[test]
    fn obsidian_opens_a_folder_only_once_the_person_added_it() {
        let (project, at, obsidian) = made("added");
        let knows = || obsidian.about(&project)["knows"].clone();
        assert_eq!(knows(), "no-obsidian");
        assert_eq!(obsidian.open(&project, "").unwrap()["needs"], "get");
        has(&at, &[&at.join("my shop 2"), &at.join("my")]);
        assert_eq!(knows(), "not-yet", "a name that only starts the same is another folder");
        let first = obsidian.open(&project, "").unwrap();
        assert_eq!((&first["needs"], &first["folder"]), (&json!("add"), &json!(plain(&project))));
        assert_eq!(opened(&at), Vec::<String>::new());
        obsidian.show_vaults().unwrap();
        has(&at, &[&project]);
        assert_eq!(knows(), "yes");
        assert_eq!(obsidian.open(&project, "").unwrap()["needs"], Value::Null);
        has(&at, &[&at]);
        assert_eq!(knows(), "yes", "in a folder that was added");
        std::fs::write(at.join("theirs").join(LIST), "{ half").unwrap();
        assert_eq!(knows(), "unsure", "never taken for a list without it");
        assert!(obsidian.open(&project, "").unwrap()["words"]
            .as_str()
            .unwrap()
            .contains("could not be read"));
        let path = spelt(&plain(&project));
        let open = format!("obsidian://open?path={path}");
        assert_eq!(opened(&at), [VAULTS.to_string(), open.clone(), open]);
        assert!(path.contains("my%20shop") && !path.contains(['/', '\\', ':', ' ']), "{path}");
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn only_a_note_of_the_project_is_opened() {
        let (project, at, obsidian) = made("notes");
        std::fs::create_dir(project.join("notes")).unwrap();
        std::fs::write(project.join("notes/A & B #1.md"), "x").unwrap();
        std::fs::write(project.join("run.sh"), "x").unwrap();
        std::fs::write(at.join("out.md"), "x").unwrap();
        has(&at, &[&project]);
        for file in [
            "../out.md",
            "notes/../../out.md",
            "/etc/x.md",
            "run.sh",
            "gone.md",
            "notes",
            "notes\\A.md",
            "a.md&x=1",
        ] {
            assert!(obsidian.open(&project, file).is_err(), "{file}");
        }
        assert_eq!(opened(&at), Vec::<String>::new());
        obsidian.open(&project, "notes/A & B #1.md").unwrap();
        assert!(
            opened(&at)[0].ends_with("notes%2FA%20%26%20B%20%231.md") || cfg!(windows),
            "{:?}",
            opened(&at)
        );
        assert!(opened(&at)[0].ends_with("A%20%26%20B%20%231.md"), "{:?}", opened(&at));
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn a_projects_notes_are_told_newest_first_and_what_programs_fill_is_left_out() {
        let (project, at, obsidian) = made("listed");
        for folder in ["notes", ".git", "node_modules/x", ".obsidian/plugins"] {
            std::fs::create_dir_all(project.join(folder)).unwrap();
        }
        for (file, seconds) in [
            ("README.md", 100),
            ("notes/Prices.MD", 300),
            ("notes/a.txt", 9),
            (".git/x.md", 9),
            ("node_modules/x/README.md", 9),
        ] {
            let made = std::fs::File::create(project.join(file)).unwrap();
            made.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds)).unwrap();
        }
        let files = [("notes/Prices.MD", 300_000), ("README.md", 100_000)];
        let files: Vec<Value> = files.iter().map(|(p, c)| json!({ "path": p, "changed": c })).collect();
        assert_eq!(documents(&project), json!({ "files": files, "problem": null }));
        assert_eq!(obsidian.about(&project)["plugins"], false);
        std::fs::create_dir(project.join(".obsidian/plugins/theirs")).unwrap();
        assert_eq!(obsidian.about(&project)["plugins"], true);
        for n in 0..MOST_NOTES {
            std::fs::write(project.join(format!("notes/{n}.md")), "").unwrap();
        }
        let all = documents(&project);
        assert_eq!(all["files"].as_array().unwrap().len(), MOST_NOTES);
        assert!(all["problem"].is_string(), "that some are left out is said");
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn obsidians_own_list_is_looked_for_where_each_system_has_it() {
        let var = |name: &str| Some(PathBuf::from(format!("/{name}")));
        assert_eq!(lists("windows", var), [PathBuf::from("/APPDATA/obsidian/obsidian.json")]);
        assert_eq!(
            lists("macos", var),
            [PathBuf::from("/HOME/Library/Application Support/obsidian/obsidian.json")]
        );
        assert_eq!(lists("linux", var).len(), 3);
        assert_eq!(lists("linux", var)[0], PathBuf::from("/XDG_CONFIG_HOME/obsidian/obsidian.json"));
        let home = |name: &str| (name == "HOME").then(|| PathBuf::from("/h"));
        assert_eq!(lists("linux", home)[0], PathBuf::from("/h/.config/obsidian/obsidian.json"));
        assert!(
            is_in(r"c:\Work\Shop", r"C:\work/shop\", true) && is_in(r"C:\work\shop\a", r"C:\work\shop", true)
        );
        assert!(!is_in(r"C:\work\shopping", r"C:\work\shop", true) && !is_in("/Work", "/work", false));
        assert_eq!(plain(Path::new(r"\\?\C:\work\")), r"C:\work");
    }
}
