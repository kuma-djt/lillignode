//! Pages an agent saved in a project, for a mod to show in a closed box.
//!
//! A mod may ask to show one folder of a project (`"shows": "previews"`).
//! While it is on, the files there can be read at an address of their own,
//! under a word that gives nothing else. They are taken for a stranger's:
//! what one may do in the browser is `POLICY` and `stage-first.js`, which
//! runs before anything in a page does. Nothing here writes.
//!
//! What it may read is one plain folder in the project. A name that starts
//! with a dot, a link, and any way out of the folder are refused.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde_json::{json, Value};

/// The most of one file that is given.
const MOST_BYTES: u64 = 32 * 1024 * 1024;
/// The most files listed, how deep they are looked for, and the most names looked at.
const MOST_FILES: usize = 200;
const MOST_DEEP: usize = 3;
const MOST_SEEN: usize = 2000;

/// What the browser may do with a page: run it, with files from its own
/// folder (`HERE`), and reach nothing else. `sandbox` makes it a stranger to
/// the page around it. The first script is the only one that can say which
/// text may be run as a page of its own (`trusted-types`).
const POLICY: &str = "default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval' HERE; \
                      style-src 'unsafe-inline' HERE; img-src HERE data: blob:; media-src HERE data: blob:; \
                      font-src HERE data:; connect-src HERE; worker-src blob:; frame-src 'none'; \
                      base-uri 'none'; form-action 'none'; frame-ancestors 'self'; \
                      require-trusted-types-for 'script'; trusted-types default; sandbox allow-scripts allow-pointer-lock";
/// A file that is not a page runs nothing when it is opened as one: a picture
/// can hold scripts too, and none of them would come after the first script.
const POLICY_FILE: &str =
    "default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'self'; sandbox";

const FIRST_JS: &str = include_str!("stage-first.js");

const PAGE: &str = "text/html; charset=utf-8";
const TYPES: &[(&str, &str)] = &[
    ("html", PAGE),
    ("htm", PAGE),
    ("css", "text/css; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("json", "application/json"),
    ("wasm", "application/wasm"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("ico", "image/x-icon"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
    ("mp3", "audio/mpeg"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("m4a", "audio/mp4"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("txt", "text/plain; charset=utf-8"),
    ("md", "text/plain; charset=utf-8"),
];

fn kind_of(name: &str) -> &'static str {
    let end = name.rsplit_once('.').map(|(_, end)| end.to_ascii_lowercase()).unwrap_or_default();
    TYPES.iter().find(|(known, _)| *known == end).map_or("application/octet-stream", |(_, kind)| kind)
}

/// Whether `name` is one plain name on every system: no way up, nothing
/// hidden, no drive or stream, and none of the names Windows keeps for devices.
pub fn is_plain(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_lowercase();
    let port = |of: &str| stem.strip_prefix(of).is_some_and(|n| n.chars().count() == 1);
    let device = ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&stem.as_str());
    !name.starts_with('.')
        && !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
        && !device
        && !port("com")
        && !port("lpt")
}

/// The names in the path of an address, or None where it is not one that may be read.
fn names_in(path: &str) -> Option<Vec<String>> {
    path.split('/').map(|part| decoded(part).filter(|name| is_plain(name))).collect()
}

/// `%20` and the like as what they stand for. Decoded once, before it is checked.
fn decoded(part: &str) -> Option<String> {
    let (mut out, mut bytes) = (Vec::new(), part.bytes());
    while let Some(byte) = bytes.next() {
        out.push(if byte == b'%' {
            let two = [bytes.next()?, bytes.next()?];
            let text = std::str::from_utf8(&two).ok().filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit()))?;
            u8::from_str_radix(text, 16).ok()?
        } else {
            byte
        });
    }
    String::from_utf8(out).ok()
}

/// The folder `name` in a project, where it is one and not a link to one.
pub fn own_folder(project: &Path, name: &str) -> Option<PathBuf> {
    let project = project.canonicalize().ok()?;
    let folder = project.join(name);
    if !std::fs::symlink_metadata(&folder).ok()?.is_dir() {
        return None;
    }
    let folder = folder.canonicalize().ok()?;
    (folder.parent() == Some(&project)).then_some(folder)
}

/// The plain file at `names` in `folder`, with no link on the way to it.
fn own_file(folder: &Path, names: &[String]) -> Option<PathBuf> {
    let mut at = folder.to_path_buf();
    for (i, name) in names.iter().enumerate() {
        at.push(name);
        let about = std::fs::symlink_metadata(&at).ok()?;
        if !(if i + 1 == names.len() { about.is_file() } else { about.is_dir() }) {
            return None;
        }
    }
    // Where it really is, by its real names: Windows has short ones for some.
    let at = at.canonicalize().ok()?;
    let real = at.strip_prefix(folder).ok()?;
    let plain = real.components().all(|part| part.as_os_str().to_str().is_some_and(is_plain));
    (plain && real.components().count() == names.len()).then_some(at)
}

/// What is in `folder`, as the list a mod is given and why it is not all.
fn listed(folder: &Path) -> (Vec<Value>, Option<String>) {
    let (mut found, mut seen, mut left_out) = (Vec::new(), 0, false);
    let mut to_read = vec![(folder.to_path_buf(), String::new(), 1)];
    while let Some((at, before, deep)) = to_read.pop() {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            seen += 1;
            if seen > MOST_SEEN {
                left_out = true;
                break;
            }
            let Some(name) = entry.file_name().to_str().filter(|name| is_plain(name)).map(str::to_string)
            else {
                continue;
            };
            // Of the entry itself: a link is neither, and is left out.
            let Ok(about) = entry.metadata() else { continue };
            let path = format!("{before}{name}");
            if about.is_dir() && deep < MOST_DEEP {
                to_read.push((entry.path(), format!("{path}/"), deep + 1));
            } else if about.is_file() {
                let changed = about.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok());
                found.push((kind_of(&name) != PAGE, path, about.len(), changed));
            }
        }
    }
    // Pages first, so that what a mod shows is not what is left out.
    found.sort();
    left_out |= found.len() > MOST_FILES;
    found.truncate(MOST_FILES);
    let files = found.into_iter().map(|(_, path, size, changed)| {
        json!({ "path": path, "size": size, "changed": changed.map(|at| at.as_millis() as u64) })
    });
    (files.collect(), left_out.then(|| format!("There are too many files, so only {MOST_FILES} are listed.")))
}

/// A page as the box gets it: after the first script, in the one form of
/// document that needs nothing before it. A frame made from text would be a
/// page the first script never ran in, so what makes one is spelt so that the
/// browser does not know it.
fn boxed(text: &str) -> String {
    const FRAME_TEXT: &str = "srcdoc";
    let small = text.to_ascii_lowercase();
    let (mut out, mut from) = (String::with_capacity(text.len() + FIRST_JS.len() + 100), 0);
    let before = FIRST_JS.lines().count();
    out += &format!("<!doctype html><script data-before=\"{before}\">{FIRST_JS}</script>");
    for (at, _) in small.match_indices(FRAME_TEXT) {
        out += &text[from..at];
        out += "not-shown";
        from = at + FRAME_TEXT.len();
    }
    out + &text[from..]
}

/// One file, ready to be sent.
#[derive(Debug)]
pub struct Shown {
    pub kind: &'static str,
    pub policy: String,
    pub body: Vec<u8>,
}

/// The places pages are read from: one for each project and folder name.
pub struct Stages {
    /// Each with the word its files are read under.
    places: Mutex<BTreeMap<(PathBuf, String), String>>,
    new_word: fn() -> String,
}

impl Stages {
    pub fn new(new_word: fn() -> String) -> Self {
        Stages { places: Mutex::default(), new_word }
    }

    /// The files of each of `projects` in the folders named in `shows`, by
    /// project and name. From now on these can be read, and no others.
    pub fn open(&self, projects: &[PathBuf], shows: &[String]) -> Value {
        let mut places = self.places.lock().unwrap_or_else(|p| p.into_inner());
        places.retain(|(project, name), _| projects.contains(project) && shows.contains(name));
        let mut all = serde_json::Map::new();
        for project in projects {
            let of_project = shows.iter().map(|name| {
                let key = (project.clone(), name.clone());
                let word = places.entry(key).or_insert_with(self.new_word).clone();
                let (files, problem) = own_folder(project, name).map_or((vec![], None), |f| listed(&f));
                (name.clone(), json!({ "at": word, "files": files, "problem": problem }))
            });
            all.insert(project.display().to_string(), Value::Object(of_project.collect()));
        }
        Value::Object(all)
    }

    /// Whether pages of `project` may be shown now.
    pub fn is_open(&self, project: &Path) -> bool {
        let places = self.places.lock().unwrap_or_else(|p| p.into_inner());
        places.keys().any(|(open, _)| open == project)
    }

    /// The project and the folder's name read under `word`, if there is one.
    pub fn place(&self, word: &str) -> Option<(PathBuf, String)> {
        let places = self.places.lock().unwrap_or_else(|p| p.into_inner());
        // Each is compared in full: how long it takes says nothing of how much of it was right.
        let same = |held: &str| {
            held.len() == word.len() && held.bytes().zip(word.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0
        };
        places.iter().find(|(_, held)| same(held)).map(|(place, _)| place.clone())
    }
}

/// The file at `path` in the folder `name` of `project`. `here` is the
/// address of that folder. None where there is none that may be read.
pub fn shown(project: &Path, name: &str, path: &str, here: &str) -> Option<Shown> {
    let names = names_in(path)?;
    let at = own_file(&own_folder(project, name)?, &names)?;
    let mut body = Vec::new();
    std::fs::File::open(at).ok()?.take(MOST_BYTES + 1).read_to_end(&mut body).ok()?;
    if body.len() as u64 > MOST_BYTES {
        return None;
    }
    let kind = kind_of(names.last()?);
    Some(if kind == PAGE {
        let body = boxed(&String::from_utf8_lossy(&body)).into_bytes();
        Shown { kind, policy: POLICY.replace("HERE", here), body }
    } else {
        Shown { kind, policy: POLICY_FILE.to_string(), body }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!("lillignode-stage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        for folder in ["previews/one/.git", "previews/a/b/c/d", "other"] {
            std::fs::create_dir_all(at.join(folder)).unwrap();
        }
        for file in [
            "secret.txt",
            "other/x.html",
            "previews/one/a.html",
            "previews/one/two words.css",
            "previews/one/.env",
            "previews/one/.git/config",
            "previews/a/b/c/d/deep.html",
        ] {
            std::fs::write(at.join(file), "made up").unwrap();
        }
        at
    }

    fn paths(all: &Value, project: &Path) -> Vec<String> {
        let files = all[project.display().to_string()]["previews"]["files"].as_array().unwrap().clone();
        files.iter().map(|f| f["path"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_page_is_read_from_its_own_folder_and_from_nowhere_else() {
        let at = project("way-out");
        let get = |path: &str| shown(&at, "previews", path, "http://127.0.0.1:1/w/");
        assert!(get("one/a.html").is_some());
        assert_eq!(get("one/two%20words.css").unwrap().kind, "text/css; charset=utf-8");
        for path in [
            "",
            "/",
            "one",
            "one/",
            "one/none.html",
            "../secret.txt",
            "one/../../secret.txt",
            "%2e%2e/secret.txt",
            "%2E%2E%2Fsecret.txt",
            "%252e%252e/secret.txt",
            "..%5csecret.txt",
            "one\\a.html",
            "one//a.html",
            "./one/a.html",
            "one/.env",
            "one/%2eenv",
            "one/.git/config",
            "one/a.html%00.css",
            "one/a.html::$DATA",
            "one/a.html.",
            "one/a.html%20",
            "one/con",
            "one/NUL.html",
            "one/com1.css",
            "C:/secret.txt",
            "%2fetc/passwd",
            "one/a.html%",
            "one/a.html%+1",
            "one/%ff",
        ] {
            assert!(get(path).is_none(), "{path}");
        }
        // The folder itself is one plain name in the project.
        assert!(shown(&at, "none", "a.html", "").is_none());
        assert!(shown(&at.join("previews"), "one", "a.html", "").is_some());
        std::fs::remove_dir_all(at).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_leads_nowhere() {
        use std::os::unix::fs::symlink;
        let at = project("links");
        symlink(at.join("secret.txt"), at.join("previews/one/link.txt")).unwrap();
        symlink(at.join("other"), at.join("previews/away")).unwrap();
        symlink(at.join("previews/one"), at.join("previews/near")).unwrap();
        symlink(at.join("other"), at.join("shown")).unwrap();
        for path in ["one/link.txt", "away/x.html", "near/a.html"] {
            assert!(shown(&at, "previews", path, "").is_none(), "{path}");
        }
        assert!(shown(&at, "shown", "x.html", "").is_none(), "the folder is a link");
        let stages = Stages::new(|| "word".into());
        let all = stages.open(std::slice::from_ref(&at), &["previews".into(), "shown".into()]);
        assert_eq!(paths(&all, &at), ["one/a.html", "one/two words.css"]);
        assert_eq!(all[at.display().to_string()]["shown"]["files"], json!([]));
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn only_the_places_asked_for_last_are_open() {
        let (one, two) = (project("one"), project("two"));
        let stages = Stages::new(|| uuid::Uuid::new_v4().to_string());
        let shows = ["previews".to_string()];
        let all = stages.open(&[one.clone(), two.clone()], &shows);
        assert_eq!(paths(&all, &one), ["one/a.html", "one/two words.css"], "nothing hidden, nothing deep");
        let word = |all: &Value, of: &Path| {
            all[of.display().to_string()]["previews"]["at"].as_str().unwrap_or("").to_string()
        };
        let (first, second) = (word(&all, &one), word(&all, &two));
        assert_ne!(first, second);
        assert_eq!(stages.place(&second), Some((two.clone(), "previews".into())));
        assert!(stages.place("").is_none() && stages.place(&first[1..]).is_none());
        // The same word as long as it stays open, and none once it is not.
        assert_eq!(word(&stages.open(std::slice::from_ref(&one), &shows), &one), first);
        assert!(stages.place(&second).is_none());
        assert!(stages.is_open(&one) && !stages.is_open(&two));
        stages.open(std::slice::from_ref(&one), &[]);
        assert!(stages.place(&first).is_none());
        for at in [one, two] {
            std::fs::remove_dir_all(at).unwrap();
        }
    }

    #[test]
    fn nothing_in_a_page_comes_before_the_first_script_or_gets_round_it() {
        let at = project("first");
        let page = "<!--><script>1</script>--><!DOCTYPE html><iframe SrcDoc=\"x\"></iframe>\u{130} srcdoc";
        std::fs::write(at.join("previews/one/a.html"), page).unwrap();
        std::fs::write(at.join("previews/one/x.SVG"), "<svg/>").unwrap();
        let get = |path: &str| shown(&at, "previews", path, "http://127.0.0.1:1/w/").unwrap();
        let shown = get("one/a.html");
        let text = String::from_utf8(shown.body).unwrap();
        assert!(text.starts_with("<!doctype html><script data-before="));
        assert!(text.ends_with("<!DOCTYPE html><iframe not-shown=\"x\"></iframe>\u{130} not-shown"));
        // The first script does not end early, whatever is written in it.
        assert_eq!(FIRST_JS.matches("</").count() + FIRST_JS.matches("<!--").count(), 0);
        assert!(
            shown.policy.contains("connect-src http://127.0.0.1:1/w/;") && !shown.policy.contains("HERE")
        );
        // A picture opened as a page runs nothing.
        let picture = get("one/x.SVG");
        assert_eq!(picture.kind, "image/svg+xml");
        assert!(!picture.policy.contains("script") && picture.policy.ends_with("sandbox"));
        std::fs::remove_dir_all(at).unwrap();
    }
}
