//! Mods: a person's own panes, looks and layouts for the React page.
//!
//! A mod is a folder of plain files under `mods` in the folder Lillignode
//! saves in: `mod.json` says what it is and what it wants, `mod.js` and
//! `mod.css` draw its pane, and `guide.md` tells the person about it. A draft, one still being written, is the same
//! under `mods/drafts`. `docs/mods.md` says how one is written.
//!
//! What keeps a mod to its word is not this file. Its code runs in a frame
//! of its own (`document`, under `POLICY`): it has no address of the page's,
//! can reach none, and has only what the page hands it. This file says
//! which mods there are, whether each one is on, and what the person agreed
//! to. One whose files changed, or that wants more than was agreed, is off
//! until the person has read what is new.
//!
//! Nothing here goes to the network but `shelf` and `get`, and only when the
//! person asks. Nothing is deleted: a mod taken out is moved to
//! `mods/removed`.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FOLDER: &str = "mods";
const DRAFTS: &str = "drafts";
const REMOVED: &str = "removed";
/// Which mods are on, and what the person agreed to for each.
const RECORD: &str = "mods.json";
/// What the person set out in a mod, one file for each.
const KEPT: &str = "mods-kept";
/// The files a mod is made of.
const FILES: [&str; 4] = ["mod.json", "mod.js", "mod.css", "guide.md"];
/// Where the page writes what is wrong with a draft, for the agent writing it.
const PROBLEM: &str = "problem.txt";

/// The most of one file that is read.
const MOST_BYTES: u64 = 512 * 1024;
/// The most one mod keeps for one project, and the most projects it keeps something for.
const MOST_KEPT: usize = 64 * 1024;
const MOST_PROJECTS: usize = 200;

/// Where the mods anyone may get are kept.
const SHELF: &str = "https://raw.githubusercontent.com/kuma-djt/lillignode-mods/main/";

/// Everything a mod may want, by the names `mod.json` uses.
const READS: &[&str] = &["agents", "cards", "plan", "documents"];
const ASKS: &[&str] =
    &["open", "draft", "send", "answer", "keep", "pane", "helper", "download", "bring", "obsidian"];

/// What the browser may do with a mod's frame: run what is written in it,
/// and nothing else. `sandbox` gives it no address of its own, so it is a
/// stranger to the page around it wherever it is opened. The last two take
/// text that a browser would run as a page of its own: a frame made from
/// text would have the peer connections `mod-box.js` takes away, which no
/// policy stops and which can carry words out.
pub const POLICY: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
                          img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'; \
                          sandbox allow-scripts; require-trusted-types-for 'script'; trusted-types 'none'";

const GUIDE: &str = include_str!("../docs/mods.md");
const BOX_JS: &str = include_str!("mod-box.js");
const BOX_CSS: &str = include_str!("mod-box.css");
const TOKENS_CSS: &str = include_str!("tokens.css");
const FIRST_JS: &str = include_str!("mod-first.js");

/// `mod.json`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Manifest {
    name: String,
    about: String,
    version: String,
    by: String,
    reads: Vec<String>,
    asks: Vec<String>,
    /// The feeds it shows, by name, or by how their names start: `desk-*`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    feeds: Vec<String>,
    /// The one folder of a project whose pages it shows, in a closed box.
    #[serde(skip_serializing_if = "String::is_empty")]
    shows: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    settings: Vec<Setting>,
    /// The services the person can connect for it, each with the steps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    connect: Vec<Service>,
    #[serde(skip_serializing_if = "Value::is_null")]
    look: Value,
    #[serde(skip_serializing_if = "Value::is_null")]
    layout: Value,
}

/// One thing the person chooses about a mod, in Settings. The first option
/// is the one it starts with.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    id: String,
    name: String,
    options: Vec<Choice>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    id: String,
    name: String,
    /// What choosing it means, shown under it.
    #[serde(default)]
    note: String,
}

/// A service a mod shows things from, and how the person connects an agent to
/// it. The page shows the steps. It opens, copies or writes what a step has
/// only when its button is pressed.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Service {
    id: String,
    name: String,
    #[serde(default)]
    note: String,
    /// What the agents' programs call its tool server, so that the page can say who has it.
    #[serde(default)]
    server: String,
    steps: Vec<Step>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Step {
    words: String,
    /// An `https` address to open.
    #[serde(default)]
    link: String,
    /// A line to run in a terminal, by the program it is for; `*` is for any
    /// other. One that is not the same in PowerShell is there under `line_windows` too.
    #[serde(default)]
    line: BTreeMap<String, String>,
    #[serde(default)]
    line_windows: BTreeMap<String, String>,
    /// Words for an agent's message box. The person sends them.
    #[serde(default)]
    ask: String,
}

impl Service {
    fn problem(&self) -> Option<String> {
        let named = |text: &str, most: usize| !text.trim().is_empty() && text.chars().count() <= most;
        if !is_a_name(&self.id) || !named(&self.name, 60) || !(1..=8).contains(&self.steps.len()) {
            return Some("each of \"connect\" needs an \"id\" of small letters, digits and hyphens, a \"name\" of 1 to 60 characters, and 1 to 8 \"steps\".".into());
        }
        let line = |l: &String| named(l, 1000) && !l.chars().any(char::is_control);
        let wrong = self.steps.iter().position(|s| {
            !named(&s.words, 400)
                || !(s.link.is_empty() || s.link.starts_with("https://"))
                || s.ask.chars().count() > 4000
                || !s.line.values().chain(s.line_windows.values()).all(line)
        });
        wrong.map(|n| format!("step {} of \"{}\" needs \"words\" of 1 to 400 characters, a \"link\" that starts with https:// and a \"line\" with no line break in it.", n + 1, self.id))
    }
}

impl Setting {
    fn problem(&self) -> Option<String> {
        let ids: Vec<&str> = self.options.iter().map(|o| o.id.as_str()).collect();
        let named =
            |id: &str, name: &str| is_a_name(id) && !name.trim().is_empty() && name.chars().count() <= 60;
        if !named(&self.id, &self.name) || !self.options.iter().all(|o| named(&o.id, &o.name)) {
            return Some("each of \"settings\", and each option, needs an \"id\" of small letters, digits and hyphens, and a \"name\" of 1 to 60 characters.".into());
        }
        if !(2..=6).contains(&ids.len()) || (1..ids.len()).any(|i| ids[..i].contains(&ids[i])) {
            return Some(format!(
                "the setting \"{}\" needs 2 to 6 options, each with its own \"id\".",
                self.id
            ));
        }
        None
    }
}

impl Manifest {
    /// Everything it wants, as one list of "read agents", "ask open", "feed desk-*", "show previews".
    fn wants(&self) -> Vec<String> {
        let named =
            |verb: &str, list: &[String]| list.iter().map(|w| format!("{verb} {w}")).collect::<Vec<_>>();
        let shows = if self.shows.is_empty() { vec![] } else { vec![self.shows.clone()] };
        [
            named("read", &self.reads),
            named("ask", &self.asks),
            named("feed", &self.feeds),
            named("show", &shows),
        ]
        .concat()
    }

    fn problem(&self) -> Option<String> {
        let unknown =
            |list: &[String], known: &[&str]| list.iter().find(|w| !known.contains(&w.as_str())).cloned();
        if self.name.trim().is_empty() || self.name.chars().count() > 40 {
            return Some("\"name\" must be 1 to 40 characters.".into());
        }
        if let Some(word) = unknown(&self.reads, READS) {
            return Some(format!("\"reads\" names \"{word}\". It takes {}.", READS.join(", ")));
        }
        if let Some(word) = unknown(&self.asks, ASKS) {
            return Some(format!("\"asks\" names \"{word}\". It takes {}.", ASKS.join(", ")));
        }
        if let Some(word) = self.feeds.iter().find(|w| !crate::feeds::can_be_asked(w)) {
            return Some(format!(
                "\"feeds\" names \"{word}\". It takes a feed's name, or the start of one: \"desk-*\"."
            ));
        }
        if !self.shows.is_empty() && !is_a_name(&self.shows) {
            return Some(
                "\"shows\" takes the name of one folder in a project: small letters, digits and hyphens."
                    .into(),
            );
        }
        let ids: Vec<&str> = self.settings.iter().map(|s| s.id.as_str()).collect();
        if (1..ids.len()).any(|i| ids[..i].contains(&ids[i])) {
            return Some("two of \"settings\" have the same \"id\".".into());
        }
        let wrong = self.settings.iter().find_map(Setting::problem);
        wrong
            .or_else(|| self.connect.iter().find_map(Service::problem))
            .map(|why| format!("In mod.json, {why}"))
    }
}

/// What the person agreed to for one mod.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Agreed {
    on: bool,
    /// What it could do when it was turned on.
    wants: Vec<String>,
    /// Its files as they were then. Not looked at for a draft, which changes
    /// at every save.
    check: String,
    /// What the person chose, by setting. One not here is at its first option.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    chose: BTreeMap<String, String>,
}

impl Agreed {
    fn may(&self, want: &str) -> bool {
        self.wants.iter().any(|w| w == want)
    }

    fn may_keep(&self) -> bool {
        self.may("ask keep")
    }
}

/// What a mod keeps for one project, and how often it was changed.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Kept {
    n: u64,
    value: Value,
}

/// One mod as its folder has it now.
struct Found {
    manifest: Manifest,
    js: Option<String>,
    css: String,
    guide: Option<String>,
    check: String,
    problem: Option<String>,
}

pub struct Mods {
    folder: PathBuf,
    /// The first part of the address mods' frames are read under. It is not
    /// the page's word, which a mod must never learn: with this one a
    /// request gets a mod's own files and nothing else.
    word: String,
    shelf: String,
    /// Where repositories are copied from.
    repositories: String,
    feeds: crate::feeds::Feeds,
    stages: crate::stage::Stages,
    obsidian: crate::vault::Obsidian,
    /// One change to the record at a time.
    changing: Mutex<()>,
}

/// Whether `name` can be a mod's folder, or a feed: small letters, digits and single
/// hyphens, so that it is one plain name on every system.
pub fn is_a_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name.split('-').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
        && ![DRAFTS, REMOVED, "con", "nul", "prn", "aux"].contains(&name)
}

/// A mod's own file, if it has one: a plain file, read no further than
/// `MOST_BYTES`. A link is not followed.
fn own_file(folder: &Path, name: &str) -> Result<Option<String>, String> {
    let path = folder.join(name);
    let Ok(about) = std::fs::symlink_metadata(&path) else { return Ok(None) };
    if !about.is_file() {
        return Err(format!("{name} is not a plain file."));
    }
    if about.len() > MOST_BYTES {
        return Err(format!("{name} is over {} KB.", MOST_BYTES / 1024));
    }
    std::fs::read_to_string(&path).map(Some).map_err(|e| format!("{name} could not be read ({e})."))
}

/// Moves a draft's own files to a folder of their own. The draft's folder
/// stays: the agent writing it works in there, and Windows moves no folder
/// that a program works in.
fn move_draft(from: &Path, to: &Path) -> Result<(), String> {
    let copied = std::fs::create_dir_all(to).map_err(|e| e.to_string()).and_then(|()| {
        for name in FILES {
            if let Some(text) = own_file(from, name)? {
                std::fs::write(to.join(name), text).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    });
    if let Err(why) = copied {
        // Only ever what was written just now.
        let _ = std::fs::remove_dir_all(to);
        return Err(format!("Its files could not be moved ({why}). Nothing was changed."));
    }
    for name in FILES {
        let _ = std::fs::remove_file(from.join(name));
    }
    Ok(())
}

fn read_mod(folder: &Path) -> Found {
    let mut found = Found {
        manifest: Manifest::default(),
        js: None,
        css: String::new(),
        guide: None,
        check: String::new(),
        problem: None,
    };
    let mut wrong = |why: String| found.problem = found.problem.take().or(Some(why));
    let mut read = |name: &str| {
        own_file(folder, name).unwrap_or_else(|why| {
            wrong(why);
            None
        })
    };
    let (text, js, css) = (read("mod.json"), read("mod.js"), read("mod.css").unwrap_or_default());
    let guide = read("guide.md");
    match text.as_deref().map(serde_json::from_str::<Manifest>) {
        None => wrong("It has no mod.json.".into()),
        Some(Err(why)) => wrong(format!("mod.json could not be read: {why}.")),
        Some(Ok(manifest)) => {
            if let Some(why) = manifest.problem() {
                wrong(why);
            } else if js.is_none() && manifest.look.is_null() && manifest.layout.is_null() {
                wrong("It has no mod.js, no \"look\" and no \"layout\", so there is nothing to show.".into());
            }
            found.manifest = manifest;
        }
    }
    found.check = crate::skill_files::sum((&text, &js, &css, &guide));
    (found.js, found.css, found.guide) = (js, css, guide);
    found
}

/// What the mods in `on` were allowed that starts with `verb`, without it.
fn allowed(on: &[(String, Agreed)], verb: &str) -> Vec<String> {
    on.iter().flat_map(|(_, a)| &a.wants).filter_map(|w| w.strip_prefix(verb)).map(str::to_string).collect()
}

impl Mods {
    /// The mods kept under `folder`. `new_word` gives a word nobody has been told, a new one each time.
    /// `open` hands one of Obsidian's addresses to the system.
    pub fn new(folder: &Path, new_word: fn() -> String, open: fn(&str) -> Result<(), String>) -> Self {
        // Only a copy of the shelf on this machine may stand in for it: the checks have one.
        let stand_in =
            std::env::var("LILLIGNODE_MOD_SHELF").ok().filter(|at| at.starts_with("http://127.0.0.1:"));
        // Nor may anything but a folder on this machine stand in for GitHub.
        let theirs = std::env::var("LILLIGNODE_REPOSITORIES").ok().filter(|at| at.starts_with("file://"));
        Mods {
            folder: folder.to_path_buf(),
            word: new_word(),
            shelf: stand_in.unwrap_or_else(|| SHELF.to_string()),
            repositories: theirs.unwrap_or_else(|| crate::found::FROM.to_string()),
            feeds: crate::feeds::Feeds::new(folder),
            stages: crate::stage::Stages::new(new_word),
            obsidian: crate::vault::Obsidian::here(open),
            changing: Mutex::new(()),
        }
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    /// Where a mod is, by its id: its folder's name, after "drafts/" for a draft.
    fn place(&self, id: &str) -> Option<PathBuf> {
        let name = id.strip_prefix("drafts/").unwrap_or(id);
        is_a_name(name).then(|| {
            let mods = self.folder.join(FOLDER);
            if id == name {
                mods.join(name)
            } else {
                mods.join(DRAFTS).join(name)
            }
        })
    }

    fn here(&self, id: &str) -> Result<PathBuf, String> {
        self.place(id).filter(|at| at.is_dir()).ok_or_else(|| format!("There is no mod named \"{id}\" here."))
    }

    fn record(&self) -> BTreeMap<String, Agreed> {
        let text = std::fs::read_to_string(self.folder.join(RECORD)).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn change(&self, with: impl FnOnce(&mut BTreeMap<String, Agreed>)) -> Result<(), String> {
        let _one = self.changing.lock().unwrap_or_else(|p| p.into_inner());
        let mut record = self.record();
        with(&mut record);
        let text = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())?;
        crate::private::write_whole(&self.folder, RECORD, &text)
            .map_err(|e| format!("Which mods are on could not be saved ({e}). Nothing was changed."))
    }

    fn ids(&self) -> Vec<String> {
        let names = |folder: PathBuf, before: &str| {
            let mut names: Vec<String> = std::fs::read_dir(folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| is_a_name(name))
                .map(|name| format!("{before}{name}"))
                .collect();
            names.sort();
            names
        };
        let mods = self.folder.join(FOLDER);
        [names(mods.clone(), ""), names(mods.join(DRAFTS), "drafts/")].concat()
    }

    /// Every mod here, as the page and the terminal show them.
    pub fn list(&self) -> Value {
        let record = self.record();
        let one = |id: String| {
            let found = read_mod(&self.place(&id).unwrap_or_default());
            let agreed = record.get(&id).cloned().unwrap_or_default();
            let (m, draft) = (&found.manifest, id.starts_with("drafts/"));
            let wants = m.wants();
            let new: Vec<&String> = wants.iter().filter(|w| !agreed.wants.contains(w)).collect();
            let changed = agreed.on && !draft && agreed.check != found.check;
            let waits = changed || (agreed.on && !new.is_empty());
            let settings = m.settings.iter().map(|s| {
                let known = |id: &&String| s.options.iter().any(|o| o.id == **id);
                let first = s.options.first().map(|o| &o.id);
                let chosen = agreed.chose.get(&s.id).filter(known).or(first);
                json!({ "id": s.id, "name": s.name, "options": s.options, "chosen": chosen })
            });
            json!({
                "id": id, "draft": draft, "name": m.name, "about": m.about, "version": m.version, "by": m.by,
                "wants": wants, "new": new, "pane": found.js.is_some(), "look": m.look, "layout": m.layout,
                "settings": settings.collect::<Vec<_>>(), "guide": found.guide.is_some(), "connect": m.connect,
                "check": found.check, "problem": found.problem,
                // Turned on, and off until the person has read what is new.
                "waits": waits,
                // A draft that cannot be read at this save stays on: the page keeps showing the one before.
                "on": agreed.on && !waits && (draft || found.problem.is_none()),
            })
        };
        let nothing = crate::skill_files::sum((None::<String>, None::<String>, "", None::<String>));
        json!({
            "box": self.word,
            "folder": crate::agent_settings::shown_path(&self.folder.join(FOLDER)),
            // Which of a step's lines is for this computer.
            "windows": cfg!(windows),
            // Where a draft was kept or taken out, only the folder its agent works in is left.
            "mods": self.ids().into_iter().map(one).filter(|m| m["draft"] != true || m["on"] == true || m["check"] != nothing).collect::<Vec<_>>(),
        })
    }

    /// The mods that are on, each with what was agreed. One whose files changed
    /// is off until it was looked at; a draft then runs on as it was before.
    fn on(&self) -> Vec<(String, Agreed)> {
        let runs = |id: &str, agreed: &Agreed| {
            id.starts_with("drafts/")
                || self.place(id).is_some_and(|at| {
                    let found = read_mod(&at);
                    found.problem.is_none() && found.check == agreed.check
                })
        };
        self.record().into_iter().filter(|(id, agreed)| agreed.on && runs(id, agreed)).collect()
    }

    /// The feeds the mods that are on were allowed, in `kept` what each of them
    /// keeps, and in `shown` the pages they may show from `projects`. For those
    /// that may, `documents` has each project's notes, and `obsidian` what it is to Obsidian.
    pub fn feeds(&self, projects: &[PathBuf]) -> Value {
        let on = self.on();
        let mut read = self.feeds.read(&allowed(&on, "feed "));
        read["shown"] = self.stages.open(projects, &allowed(&on, "show "));
        let of_each = |want: &str, about: &dyn Fn(&Path) -> Value| {
            let may = on.iter().any(|(_, agreed)| agreed.may(want));
            let all = projects.iter().filter(|_| may).map(|p| (p.display().to_string(), about(p)));
            Value::Object(all.collect())
        };
        read["documents"] = of_each("read documents", &crate::vault::documents);
        read["obsidian"] = of_each("ask obsidian", &|project| self.obsidian.about(project));
        let keeps = on.iter().filter(|(_, agreed)| agreed.may_keep());
        read["kept"] = keeps
            .map(|(id, _)| {
                let kept =
                    self.kept(id).map_or_else(|why| json!({ "problem": why }), |of| json!({ "of": of }));
                (id.to_string(), kept)
            })
            .collect::<serde_json::Map<_, _>>()
            .into();
        read
    }

    /// Where a mod's own file of what it keeps is: its folder, and its name in there.
    fn kept_at(&self, id: &str) -> (PathBuf, String) {
        let folder = self.folder.join(KEPT);
        match id.strip_prefix("drafts/") {
            Some(name) => (folder.join(DRAFTS), format!("{name}.json")),
            None => (folder, format!("{id}.json")),
        }
    }

    /// What a mod keeps, by the project's folder. One that cannot be read is
    /// told, and never taken for empty: what is there would be written over.
    fn kept(&self, id: &str) -> Result<BTreeMap<String, Kept>, String> {
        let (folder, name) = self.kept_at(id);
        match std::fs::read_to_string(folder.join(&name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(format!("What it keeps could not be read ({e}). Nothing was changed.")),
            Ok(text) => serde_json::from_str(&text).map_err(|e| {
                format!("What it keeps, {KEPT}/{name}, could not be read ({e}). Nothing was changed.")
            }),
        }
    }

    /// Keeps `value` for a mod and one project. `n` counts the changes: a
    /// change made to what was there before another one is refused.
    fn store(&self, id: &str, project: &str, n: u64, value: &Value) -> Result<Value, String> {
        self.here(id)?;
        if !self.record().get(id).is_some_and(|agreed| agreed.on && agreed.may_keep()) {
            return Err("It is not allowed to keep anything. Nothing was changed.".into());
        }
        if project.is_empty() || project.len() > 4096 || !value.is_object() {
            return Err("That cannot be kept. Nothing was changed.".into());
        }
        if value.to_string().len() > MOST_KEPT {
            return Err(format!("That is over {} KB, so nothing was changed.", MOST_KEPT / 1024));
        }
        let _one = self.changing.lock().unwrap_or_else(|p| p.into_inner());
        let mut kept = self.kept(id)?;
        if kept.get(project).map_or(0, |k| k.n) != n {
            return Err(
                "It was changed somewhere else a moment ago, so nothing was changed. Try again.".into()
            );
        }
        if !kept.contains_key(project) && kept.len() >= MOST_PROJECTS {
            return Err(format!(
                "It keeps something for {MOST_PROJECTS} projects already. Nothing was changed."
            ));
        }
        kept.insert(project.to_string(), Kept { n: n + 1, value: value.clone() });
        let (folder, name) = self.kept_at(id);
        let text = serde_json::to_string_pretty(&kept).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&folder)
            .and_then(|()| crate::private::write_whole(&folder, &name, &text))
            .map_err(|e| format!("It could not be saved ({e}). Nothing was changed."))?;
        Ok(json!({ "words": "" }))
    }

    /// Whether the mod `id` is on and allowed `what`, in a `project` that is one of `open`.
    fn may_in(&self, id: &str, what: &str, project: &Path, open: &[PathBuf]) -> bool {
        self.on().iter().any(|(on, agreed)| on == id && agreed.may(what))
            && open.iter().any(|folder| folder == project)
    }

    /// Copies a repository into a project that the mod is in, as the person
    /// was asked on the page. `found.rs` says what the copy is.
    fn bring(
        &self,
        id: &str,
        project: &str,
        repo: &str,
        commit: &str,
        open: &[PathBuf],
    ) -> Result<Value, String> {
        let project = Path::new(project);
        if !self.may_in(id, "ask bring", project, open) {
            return Err("It is not allowed to bring anything into this project. Nothing was changed.".into());
        }
        crate::found::bring(project, &self.repositories, repo, commit)
    }

    /// Opens a project that the mod is in, or a note there, in the person's
    /// own Obsidian, or shows Obsidian's `vaults`. `vault.rs` says what that is.
    fn obsidian(&self, id: &str, ask: &Value, open: &[PathBuf]) -> Result<Value, String> {
        if ask["from_phone"] == true {
            return Err("Obsidian opens on the computer Lillignode runs on, so press this there.".into());
        }
        let project = Path::new(ask["project"].as_str().unwrap_or(""));
        if !self.may_in(id, "ask obsidian", project, open) {
            return Err("It is not allowed to open this project in Obsidian. Nothing was opened.".into());
        }
        if ask["vaults"] == true {
            return self.obsidian.show_vaults();
        }
        self.obsidian.open(project, ask["file"].as_str().unwrap_or(""))
    }

    /// Whether `word` is one that a project's pages are read under.
    pub fn shows_under(&self, word: &str) -> bool {
        self.stages.place(word).is_some()
    }

    /// The file at `path` among a project's pages that are read under `word`,
    /// while a mod that is on may show them and the project is one of `open`.
    /// `here` is the address of all of them.
    pub fn page(&self, word: &str, path: &str, here: &str, open: &[PathBuf]) -> Option<crate::stage::Shown> {
        let (project, name) = self.stages.place(word)?;
        if !open.contains(&project) || !allowed(&self.on(), "show ").contains(&name) {
            return None;
        }
        crate::stage::shown(&project, &name, path, here)
    }

    /// The document a mod's frame holds, or None where it has no pane. What
    /// the frame may do is the page's answer's to say (`POLICY`).
    pub fn document(&self, id: &str) -> Option<String> {
        let found = read_mod(&self.here(id).ok()?);
        let js = found.js?;
        // Nothing written in a file ends the tag it stands in.
        let shut = |text: &str, tag: &str| {
            let mut out = text.replace("<!--", "<\\!--");
            for (at, _) in text.to_ascii_lowercase().match_indices(&format!("</{tag}")).collect::<Vec<_>>() {
                let end = at + 2 + tag.len();
                out = out.replace(&text[at..end], &format!("<\\/{}", &text[at + 2..end]));
            }
            out
        };
        let head = format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>A mod</title>\
             <style>{TOKENS_CSS}{BOX_CSS}</style><style>{}</style><body><div id=\"mod\"></div>",
            shut(&found.css, "style"),
        );
        // Where mod.js starts, so that a mistake in it is told by its own line.
        let before = head.lines().count() + BOX_JS.lines().count() - 1;
        let js = shut(&js, "script");
        Some(format!(
            "{head}<script data-before=\"{before}\">{BOX_JS}</script><script>{js}</script></body></html>"
        ))
    }

    /// What the page or the terminal asks for, by its `action`. Answers what
    /// came of it as {outcome, words}, with what else was asked for. `open`
    /// are the folders where an agent is open.
    pub fn act(&self, ask: &Value, open: &[PathBuf]) -> Value {
        let said = |name: &str| ask[name].as_str().unwrap_or("");
        let id = said("id");
        let done = match said("action") {
            "on" => self.turn_on(id, said("check")),
            "off" => self
                .change(|record| {
                    if let Some(agreed) = record.get_mut(id) {
                        agreed.on = false
                    }
                })
                .map(|()| json!({ "words": "Turned off." })),
            "choose" => self.choose(id, said("setting"), said("option")),
            "store" => self.store(id, said("project"), ask["n"].as_u64().unwrap_or(0), &ask["value"]),
            "bring" => self.bring(id, said("project"), said("repo"), said("commit"), open),
            "obsidian" => self.obsidian(id, ask, open),
            "make" => self.make(id),
            "keep" => self.keep(id),
            "remove" => self.remove(id),
            "problem" => self.tell_writer(id, said("words")),
            "shelf" => self.on_the_shelf().map(|mods| json!({ "words": "", "shelf": mods })),
            "get" => self.get(id).map(|words| json!({ "words": words })),
            _ => Err("That is not something Lillignode does with a mod.".into()),
        };
        match done {
            Ok(mut answer) => {
                answer["outcome"] = json!("sent");
                answer
            }
            Err(why) => json!({ "outcome": "refused", "words": why }),
        }
    }

    /// Turns a mod on, as the person was shown it: `check` is what the notice was read from.
    fn turn_on(&self, id: &str, check: &str) -> Result<Value, String> {
        let found = read_mod(&self.here(id)?);
        if found.check != check {
            return Err("It has changed since you read what it wants. Read it again, then turn it on.".into());
        }
        if let Some(why) = found.problem {
            return Err(format!("It cannot be turned on. {why}"));
        }
        let wants = found.manifest.wants();
        if !found.manifest.feeds.is_empty() {
            self.feeds.make_room()?;
        }
        self.change(|record| {
            let agreed = record.entry(id.to_string()).or_default();
            (agreed.on, agreed.wants, agreed.check) = (true, wants, found.check);
        })?;
        Ok(json!({ "words": "Turned on." }))
    }

    /// Keeps what the person chose for one of a mod's settings.
    fn choose(&self, id: &str, setting: &str, option: &str) -> Result<Value, String> {
        let settings = read_mod(&self.here(id)?).manifest.settings;
        let known = settings.iter().any(|s| s.id == setting && s.options.iter().any(|o| o.id == option));
        if !known {
            return Err("The mod no longer has that to choose. Nothing was changed.".into());
        }
        self.change(|record| {
            let agreed = record.entry(id.to_string()).or_default();
            agreed.chose.insert(setting.to_string(), option.to_string());
        })?;
        Ok(json!({ "words": "" }))
    }

    /// What a mod says of itself to the person, as it is now.
    /// Reading it changes nothing, so it needs no leave to change things.
    pub fn guide(&self, id: &str) -> Value {
        let text = self.here(id).and_then(|at| own_file(&at, "guide.md"));
        match text.and_then(|text| text.ok_or_else(|| "It has no guide.".into())) {
            Ok(text) => json!({ "text": text }),
            Err(problem) => json!({ "problem": problem }),
        }
    }

    /// Starts a draft: a folder with a small mod that works and the guide to
    /// writing one, for the agent that will write it. It is on at once: what
    /// it wants is what Lillignode itself put there.
    fn make(&self, name: &str) -> Result<Value, String> {
        if !is_a_name(name) {
            return Err("A mod's name is small letters, digits and hyphens, 40 at most.".into());
        }
        let id = format!("drafts/{name}");
        let at = self.place(&id).ok_or("That name cannot be used.")?;
        if at.join("mod.json").exists() || self.place(name).is_some_and(|kept| kept.exists()) {
            return Err(format!("There is already a mod named \"{name}\". Nothing was changed."));
        }
        let manifest = Manifest {
            name: name.replace('-', " "),
            about: "A new mod.".into(),
            version: "0.1.0".into(),
            reads: vec!["agents".into()],
            ..Default::default()
        };
        let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "\n";
        let made = std::fs::create_dir_all(&at).and_then(|()| {
            // Each program reads its own name for the same guide.
            for (file, text) in [
                ("mod.json", text.as_str()),
                ("mod.js", FIRST_JS),
                ("AGENTS.md", GUIDE),
                ("CLAUDE.md", "@AGENTS.md\n"),
            ] {
                std::fs::write(at.join(file), text)?;
            }
            Ok(())
        });
        made.map_err(|e| format!("Its folder could not be made ({e})."))?;
        let mut answer = self.turn_on(&id, &read_mod(&at).check)?;
        answer["id"] = json!(id);
        answer["folder"] = json!(crate::agent_settings::shown_path(&at));
        Ok(answer)
    }

    /// Keeps a draft: it is no longer changed by a save.
    fn keep(&self, id: &str) -> Result<Value, String> {
        let name = id.strip_prefix("drafts/").ok_or("Only a draft can be kept.")?;
        let (from, to) = (self.here(id)?, self.place(name).ok_or("That name cannot be used.")?);
        let found = read_mod(&from);
        if let Some(why) = found.problem {
            return Err(format!("It stays a draft, because it cannot be read as it is. {why}"));
        }
        if to.exists() {
            return Err(format!("There is already a mod named \"{name}\", so this one stays a draft."));
        }
        move_draft(&from, &to)?;
        // What was set out in the draft goes with it, unless a mod of that name left something here before.
        let ((old_in, old), (new_in, new)) = (self.kept_at(id), self.kept_at(name));
        if !new_in.join(&new).exists() {
            let _ = std::fs::rename(old_in.join(old), new_in.join(new));
        }
        self.change(|record| {
            let agreed = record.remove(id).unwrap_or_default();
            record.insert(name.to_string(), Agreed { check: found.check, ..agreed });
        })?;
        Ok(
            json!({ "words": "Kept. A change to its files now turns it off until you have looked.", "id": name }),
        )
    }

    /// Moves a mod's folder to `mods/removed`, under a name that is free there.
    fn set_aside(&self, at: &Path) -> Result<PathBuf, String> {
        let removed = self.folder.join(FOLDER).join(REMOVED);
        let name = at.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let free = (1..).map(|n| removed.join(format!("{name}-{n}"))).find(|to| !to.exists());
        let to = free.ok_or("There is no room for it.")?;
        if at.parent().is_some_and(|folder| folder.ends_with(DRAFTS)) {
            move_draft(at, &to)?;
        } else {
            std::fs::create_dir_all(&removed)
                .and_then(|()| std::fs::rename(at, &to))
                .map_err(|e| format!("Its folder could not be moved ({e}). Nothing was changed."))?;
        }
        Ok(to)
    }

    fn remove(&self, id: &str) -> Result<Value, String> {
        let to = self.set_aside(&self.here(id)?)?;
        self.change(|record| {
            record.remove(id);
        })?;
        Ok(
            json!({ "words": format!("Taken out. Its files are in {}.", crate::agent_settings::shown_path(&to)) }),
        )
    }

    /// Writes what went wrong with a draft where the agent writing it looks. Empty: nothing did.
    fn tell_writer(&self, id: &str, words: &str) -> Result<Value, String> {
        if !id.starts_with("drafts/") {
            return Err("Only a draft is told what went wrong.".into());
        }
        let words: String = words.chars().filter(|c| *c == '\n' || !c.is_control()).take(2000).collect();
        crate::private::write_whole(
            &self.here(id)?,
            PROBLEM,
            if words.is_empty() { "None.\n" } else { &words },
        )
        .map_err(|e| e.to_string())?;
        Ok(json!({ "words": "" }))
    }

    /// One file from the shelf, with the system's own `curl`.
    fn fetch(&self, path: &str) -> Result<String, String> {
        let mut run = Command::new("curl");
        crate::private::not_from_here(&mut run)
            .args(["-fsS", "--proto", if self.shelf == SHELF { "=https" } else { "=http" }])
            .args(["--max-time", "20", "--max-filesize"])
            .arg(MOST_BYTES.to_string())
            .arg(format!("{}{path}", self.shelf))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut run, 0x0800_0000);
        let mut child = run.spawn().map_err(|e| format!("curl, which gets mods, could not be run ({e})."))?;
        let mut text = Vec::new();
        let read = child.stdout.take().map(|out| out.take(MOST_BYTES + 1).read_to_end(&mut text));
        let ended = child.wait();
        if !matches!(read, Some(Ok(n)) if n as u64 <= MOST_BYTES) || !ended.is_ok_and(|s| s.success()) {
            return Err("The mods could not be reached. Nothing was changed.".into());
        }
        String::from_utf8(text).map_err(|_| "What came is not text. Nothing was changed.".into())
    }

    /// The mods anyone may get, from the shelf's own list.
    pub fn on_the_shelf(&self) -> Result<Vec<Value>, String> {
        let text = self.fetch("index.json")?;
        let list: Value =
            serde_json::from_str(&text).map_err(|_| "The list of mods could not be read.".to_string())?;
        let mods = list["mods"].as_array().cloned().unwrap_or_default();
        let here = self.ids();
        Ok(mods
            .into_iter()
            .filter(|m| m["id"].as_str().is_some_and(is_a_name))
            .map(|m| {
                json!({
                    "id": m["id"], "name": m["name"], "about": m["about"], "version": m["version"],
                    "here": here.iter().any(|id| m["id"] == **id),
                })
            })
            .collect())
    }

    /// Gets one mod from the shelf. It arrives turned off; one that was on
    /// before stays on only if it is the same as it was.
    pub fn get(&self, id: &str) -> Result<String, String> {
        if !is_a_name(id) {
            return Err(format!("\"{id}\" is not a mod's name."));
        }
        let text = self.fetch("index.json")?;
        let list: Value =
            serde_json::from_str(&text).map_err(|_| "The list of mods could not be read.".to_string())?;
        let listed = list["mods"].as_array().into_iter().flatten().find(|m| m["id"] == id);
        let files = &listed.ok_or_else(|| format!("There is no mod named \"{id}\" to get."))?["files"];
        let (now, at) = (
            self.folder.join(FOLDER).join(format!(".getting-{}", std::process::id())),
            self.place(id).ok_or("That name cannot be used.")?,
        );
        let got = (|| {
            std::fs::create_dir_all(&now).map_err(|e| format!("There is nowhere to put it ({e})."))?;
            for name in FILES {
                if files.as_array().is_some_and(|files| files.iter().any(|f| f == name)) {
                    let text = self.fetch(&format!("mods/{id}/{name}"))?;
                    std::fs::write(now.join(name), text)
                        .map_err(|e| format!("{name} could not be saved ({e})."))?;
                }
            }
            let found = read_mod(&now);
            if let Some(why) = found.problem {
                return Err(format!("What came cannot be used, so nothing was changed. {why}"));
            }
            if at.exists() {
                self.set_aside(&at)?;
            }
            std::fs::rename(&now, &at).map_err(|e| format!("It could not be put in its place ({e})."))?;
            Ok(format!("{} is here, turned off. Turn it on under Mods in the page.", found.manifest.name))
        })();
        // Only ever what was written just now.
        let _ = std::fs::remove_dir_all(&now);
        got
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(name: &str) -> (PathBuf, Mods) {
        let folder = std::env::temp_dir().join(format!("lillignode-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        (
            folder.clone(),
            Mods::new(&folder, || "boxword".into(), |_| Err("nothing is opened in a test".into())),
        )
    }

    fn one(mods: &Mods, id: &str) -> Value {
        mods.list()["mods"].as_array().unwrap().iter().find(|m| m["id"] == id).cloned().unwrap_or_default()
    }

    fn act(mods: &Mods, action: &str, id: &str, check: &Value) -> Value {
        mods.act(&json!({ "action": action, "id": id, "check": check }), &[])
    }

    #[test]
    fn a_name_never_leads_out_of_the_mods_folder() {
        let (folder, mods) = mods("names");
        std::fs::write(folder.join("mod.js"), "1").unwrap();
        for id in [
            "",
            "..",
            "../x",
            "a/b",
            "drafts/..",
            "drafts",
            "removed",
            "a\\b",
            "A",
            "a--b",
            "-a",
            "con",
            "/etc",
        ] {
            assert!(mods.place(id).is_none() || !is_a_name(id), "{id}");
            assert!(mods.document(id).is_none(), "{id}");
            assert_eq!(act(&mods, "remove", id, &Value::Null)["outcome"], "refused", "{id}");
            assert_eq!(act(&mods, "make", id, &Value::Null)["outcome"], "refused", "{id}");
        }
        assert!(folder.join("mod.js").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_mod_is_on_only_as_the_person_read_it() {
        let (folder, mods) = mods("agreed");
        assert_eq!(act(&mods, "make", "counter", &Value::Null)["id"], "drafts/counter");
        let id = "drafts/counter";
        let at = folder.join(FOLDER).join(DRAFTS).join("counter");
        assert_eq!(one(&mods, id)["on"], true, "a new draft is on");

        // A draft goes on through its saves, until one wants more.
        std::fs::write(at.join("mod.js"), "2").unwrap();
        assert_eq!(one(&mods, id)["on"], true);
        std::fs::write(at.join("mod.json"), r#"{"name":"c","reads":["agents","plan"]}"#).unwrap();
        let now = one(&mods, id);
        assert_eq!(
            (&now["on"], &now["waits"], &now["new"]),
            (&json!(false), &json!(true), &json!(["read plan"]))
        );
        // Allowed as it was read, not as it became since.
        std::fs::write(at.join("mod.json"), r#"{"name":"c","reads":["agents","plan"],"asks":["answer"]}"#)
            .unwrap();
        assert_eq!(act(&mods, "on", id, &now["check"])["outcome"], "refused");
        assert_eq!(act(&mods, "on", id, &one(&mods, id)["check"])["outcome"], "sent");

        // Kept, any change turns it off.
        assert_eq!(act(&mods, "keep", id, &Value::Null)["outcome"], "sent");
        assert_eq!(one(&mods, "counter")["on"], true);
        // Its agent goes on in the folder it works in, which is no mod any more and may become one again.
        assert!(at.join("AGENTS.md").exists() && one(&mods, id).is_null());
        std::fs::write(folder.join(FOLDER).join("counter").join("mod.js"), "3").unwrap();
        assert_eq!(one(&mods, "counter")["on"], false);

        // Taken out, its files are still there.
        assert_eq!(act(&mods, "remove", "counter", &Value::Null)["outcome"], "sent");
        assert!(folder.join(FOLDER).join(REMOVED).join("counter-1").join("mod.js").exists());
        assert_eq!(act(&mods, "make", "counter", &Value::Null)["outcome"], "sent");
        assert_eq!(act(&mods, "remove", id, &Value::Null)["outcome"], "sent");
        assert!(folder.join(FOLDER).join(REMOVED).join("counter-2").join("mod.js").exists());
        assert!(at.exists() && one(&mods, id).is_null());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_setting_starts_at_its_first_option_and_keeps_what_was_chosen() {
        let (folder, mods) = mods("chose");
        act(&mods, "make", "desk", &Value::Null);
        let (id, at) = ("drafts/desk", folder.join(FOLDER).join(DRAFTS).join("desk"));
        let write = |options: &str| {
            let text = format!(
                r#"{{"name":"d","settings":[{{"id":"money","name":"Money","options":[{options}]}}]}}"#
            );
            std::fs::write(at.join("mod.json"), text).unwrap();
        };
        let (play, real) = (r#"{"id":"play","name":"Play"}"#, r#"{"id":"real","name":"Real"}"#);
        let chosen = |id: &str| one(&mods, id)["settings"][0]["chosen"].clone();
        let choose = |setting: &str, option: &str| {
            let ask = json!({ "action": "choose", "id": id, "setting": setting, "option": option });
            mods.act(&ask, &[])["outcome"].clone()
        };
        write(&format!("{play},{real}"));
        assert_eq!(chosen(id), "play");
        assert_eq!((choose("money", "other"), choose("other", "real")), (json!("refused"), json!("refused")));
        assert_eq!(chosen(id), "play");
        assert_eq!(choose("money", "real"), "sent");
        assert_eq!(chosen(id), "real");

        // Turned off and on, and kept, it is as it was. An option that is gone is not chosen any more.
        act(&mods, "off", id, &Value::Null);
        act(&mods, "on", id, &one(&mods, id)["check"]);
        assert_eq!(chosen(id), "real");
        write(&format!(r#"{play},{{"id":"none","name":"None"}}"#));
        assert_eq!(chosen(id), "play");
        write(&format!("{play},{real}"));
        assert_eq!(act(&mods, "keep", id, &Value::Null)["outcome"], "sent");
        assert_eq!(chosen("desk"), "real");

        // Taken out and got again, it starts over.
        act(&mods, "remove", "desk", &Value::Null);
        act(&mods, "make", "desk", &Value::Null);
        write(&format!("{play},{real}"));
        assert_eq!(chosen(id), "play");
        for wrong in
            [play.to_string(), format!("{play},{play}"), format!(r#"{play},{{"id":"A b","name":"x"}}"#)]
        {
            write(&wrong);
            assert!(one(&mods, id)["problem"].is_string(), "{wrong}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_guide_is_read_and_a_change_to_it_is_a_change() {
        let (folder, mods) = mods("guide");
        act(&mods, "make", "desk", &Value::Null);
        let (id, at) = ("drafts/desk", folder.join(FOLDER).join(DRAFTS).join("desk"));
        assert_eq!(
            (&one(&mods, id)["guide"], mods.guide(id)),
            (&json!(false), json!({ "problem": "It has no guide." }))
        );
        std::fs::write(at.join("guide.md"), "# Desk").unwrap();
        assert_eq!(mods.guide(id)["text"], "# Desk");
        act(&mods, "keep", id, &Value::Null);
        assert_eq!((&one(&mods, "desk")["on"], &one(&mods, "desk")["guide"]), (&json!(true), &json!(true)));
        std::fs::write(folder.join(FOLDER).join("desk").join("guide.md"), "# Other").unwrap();
        assert_eq!(one(&mods, "desk")["waits"], true);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_mod_shows_one_plain_folder_and_the_person_is_told_which() {
        let (folder, mods) = mods("shows");
        act(&mods, "make", "viewer", &Value::Null);
        let (id, at) = ("drafts/viewer", folder.join(FOLDER).join(DRAFTS).join("viewer"));
        for wrong in ["..", ".git", "a/b", "/etc", "C:", "Previews", " "] {
            std::fs::write(at.join("mod.json"), json!({ "name": "v", "shows": wrong }).to_string()).unwrap();
            assert!(one(&mods, id)["problem"].as_str().unwrap().contains("\"shows\" takes"), "{wrong}");
        }
        // A draft that is on has no such folder before the person said so.
        std::fs::write(at.join("mod.json"), r#"{"name":"v","shows":"previews"}"#).unwrap();
        let (now, project) = (one(&mods, id), folder.join("project"));
        assert_eq!((&now["on"], &now["new"]), (&json!(false), &json!(["show previews"])));
        let shown = || mods.feeds(std::slice::from_ref(&project))["shown"].clone();
        let key = project.display().to_string();
        assert_eq!(shown()[&key], json!({}));
        act(&mods, "on", id, &now["check"]);
        assert_eq!(shown()[&key]["previews"]["files"], json!([]));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn feeds_reach_only_a_mod_that_is_on_and_was_allowed_them() {
        let (folder, mods) = mods("feeds");
        act(&mods, "make", "desk", &Value::Null);
        let (id, at) = ("drafts/desk", folder.join(FOLDER).join(DRAFTS).join("desk"));
        let count = || mods.feeds(&[])["feeds"].as_object().unwrap().len();
        std::fs::write(at.join("mod.json"), r#"{"name":"d","feeds":["desk-*"]}"#).unwrap();
        let now = one(&mods, id);
        assert_eq!((&now["on"], &now["new"]), (&json!(false), &json!(["feed desk-*"])));
        assert!(!folder.join("feeds").exists());
        std::fs::create_dir_all(folder.join("feeds")).unwrap();
        let feed = r#"{"from":"A bank","at":"2026-01-31T15:04:05Z","data":1}"#;
        std::fs::write(folder.join("feeds").join("desk-a.json"), feed).unwrap();
        assert_eq!(count(), 0, "not allowed yet");
        act(&mods, "on", id, &now["check"]);
        assert_eq!(count(), 1);
        act(&mods, "off", id, &Value::Null);
        assert_eq!(count(), 0, "turned off");
        act(&mods, "on", id, &now["check"]);
        act(&mods, "keep", id, &Value::Null);
        assert_eq!((&one(&mods, "desk")["on"], count()), (&json!(true), 1));
        std::fs::write(folder.join(FOLDER).join("desk").join("mod.js"), "1").unwrap();
        assert_eq!(
            (&one(&mods, "desk")["on"], count()),
            (&json!(false), 0),
            "changed, so off until looked at"
        );
        act(&mods, "make", "desk", &Value::Null);
        std::fs::write(at.join("mod.json"), r#"{"name":"d","feeds":["*"]}"#).unwrap();
        assert!(one(&mods, id)["problem"].as_str().unwrap().contains("\"feeds\" names"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_repository_goes_only_into_a_project_with_an_agent_open_and_by_a_mod_that_may() {
        let (folder, mods) = mods("brings");
        let (at, project) = (folder.join("mods/board"), folder.join("project"));
        std::fs::create_dir_all(&at).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(at.join("mod.js"), "").unwrap();
        // The name is no repository's, so nothing is fetched even where it is allowed.
        let turned_away = |asks: &str, open: &[PathBuf]| {
            std::fs::write(at.join("mod.json"), format!(r#"{{"name":"B","asks":[{asks}]}}"#)).unwrap();
            act(&mods, "on", "board", &json!(read_mod(&at).check));
            let ask =
                json!({ "action": "bring", "id": "board", "project": project, "repo": "none", "commit": "" });
            let went = mods.act(&ask, open);
            assert_eq!(went["outcome"], "refused");
            went["words"].as_str().unwrap().starts_with("It is not allowed")
        };
        let here = std::slice::from_ref(&project);
        assert!(!turned_away(r#""bring""#, here));
        assert!(turned_away(r#""bring""#, &[]), "its last agent is closed");
        assert!(turned_away("", here), "the mod may not");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn obsidian_is_opened_only_on_a_project_with_an_agent_open_and_by_a_mod_that_may() {
        let (folder, mut mods) = mods("obsidian");
        let (at, project, theirs) = (folder.join("mods/vault"), folder.join("shop"), folder.join("theirs"));
        for made in [&at, &project, &theirs] {
            std::fs::create_dir_all(made).unwrap();
        }
        mods.obsidian = crate::vault::Obsidian::standing_in(theirs.clone());
        std::fs::write(
            theirs.join("obsidian.json"),
            json!({ "vaults": { "a": { "path": project } } }).to_string(),
        )
        .unwrap();
        std::fs::write(project.join("a.md"), "").unwrap();
        std::fs::write(at.join("mod.js"), "").unwrap();
        let wants = |text: &str| {
            std::fs::write(at.join("mod.json"), format!(r#"{{"name":"V",{text}}}"#)).unwrap();
            act(&mods, "on", "vault", &json!(read_mod(&at).check));
        };
        let here = std::slice::from_ref(&project);
        let ask = |more: Value, open: &[PathBuf]| {
            let mut ask = json!({ "action": "obsidian", "id": "vault", "project": project, "file": "a.md" });
            ask.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            mods.act(&ask, open)["outcome"].clone()
        };
        let told = |of: &str| mods.feeds(here)[of].as_object().unwrap().len();
        wants(r#""reads":["agents"]"#);
        assert_eq!((ask(json!({}), here), told("documents"), told("obsidian")), (json!("refused"), 0, 0));
        wants(r#""reads":["documents"]"#);
        assert_eq!((told("documents"), told("obsidian")), (1, 0));
        wants(r#""asks":["obsidian"]"#);
        assert_eq!((told("documents"), told("obsidian")), (0, 1));
        assert_eq!(ask(json!({}), &[]), "refused", "its last agent is closed");
        assert_eq!(ask(json!({ "from_phone": true }), here), "refused");
        assert_eq!(ask(json!({ "from_phone": true, "vaults": true }), here), "refused");
        assert!(!theirs.join("opened.txt").exists());
        assert_eq!(ask(json!({}), here), "sent");
        assert_eq!(std::fs::read_to_string(theirs.join("opened.txt")).unwrap().lines().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_mod_keeps_something_for_each_project_and_writes_over_nothing_it_did_not_read() {
        let (folder, mods) = mods("kept");
        let at = folder.join("mods/board");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("mod.js"), "").unwrap();
        let manifest =
            |asks: &str| std::fs::write(at.join("mod.json"), format!(r#"{{"name":"B","asks":[{asks}]}}"#));
        let on = || mods.act(&json!({ "action": "on", "id": "board", "check": read_mod(&at).check }), &[]);
        let store = |project: &str, n: u64, value: Value| {
            let ask = json!({ "action": "store", "id": "board", "project": project, "n": n, "value": value });
            mods.act(&ask, &[])["outcome"] == "sent"
        };
        manifest("").unwrap();
        on();
        assert!(!store("/a", 0, json!({ "x": 1 })), "it was not allowed to");
        manifest(r#""keep""#).unwrap();
        on();
        assert!(store("/a", 0, json!({ "x": 1 })) && store("/b", 0, json!({ "x": 2 })));
        assert!(!store("/a", 0, json!({ "x": 9 })), "someone else changed it since");
        assert!(store("/a", 1, json!({ "x": 3 })));
        for bad in [json!([1]), json!("x"), json!(null), json!({ "x": "y".repeat(MOST_KEPT) })] {
            assert!(!store("/a", 2, bad));
        }
        assert!(!store("", 0, json!({})));
        let of = mods.feeds(&[])["kept"]["board"]["of"].clone();
        assert_eq!((&of["/a"]["value"]["x"], &of["/b"]["value"]["x"]), (&json!(3), &json!(2)));
        // One that cannot be read is told, and stays as it is.
        let file = folder.join("mods-kept/board.json");
        std::fs::write(&file, "{ half").unwrap();
        assert!(mods.feeds(&[])["kept"]["board"]["problem"].is_string() && !store("/c", 0, json!({})));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ half");
        // Off, it is given nothing.
        mods.act(&json!({ "action": "off", "id": "board" }), &[]);
        assert!(mods.feeds(&[])["kept"]["board"].is_null() && !store("/c", 0, json!({})));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn steps_to_connect_lead_to_https_and_hold_one_line_each() {
        let wrong = |step: &str| {
            let text = format!(r#"{{"name":"D","connect":[{{"id":"a","name":"A","steps":[{step}]}}]}}"#);
            serde_json::from_str::<Manifest>(&text).unwrap().problem()
        };
        assert_eq!(
            wrong(r#"{"words":"Go","link":"https://example.com","line":{"*":"tool add x"},"ask":"Hi"}"#),
            None
        );
        for bad in [
            r#"{"words":""}"#,
            r#"{"words":"Go","link":"http://example.com"}"#,
            r#"{"words":"Go","link":"javascript:alert(1)"}"#,
            r#"{"words":"Go","line":{"*":"tool add x\nrm y"}}"#,
            r#"{"words":"Go","line_windows":{"*":"a\r"}}"#,
        ] {
            assert!(wrong(bad).is_some(), "{bad}");
        }
        assert!(wrong("").is_some(), "no steps");
    }

    #[test]
    fn nothing_in_a_file_ends_the_tag_it_stands_in() {
        let (folder, mods) = mods("tags");
        act(&mods, "make", "tags", &Value::Null);
        let at = folder.join(FOLDER).join(DRAFTS).join("tags");
        std::fs::write(at.join("mod.js"), "\"</ScRipt><b>\"; \"<!--\"").unwrap();
        std::fs::write(at.join("mod.css"), "a{}</STYLE><i>").unwrap();
        let page = mods.document("drafts/tags").unwrap();
        assert_eq!(page.to_lowercase().matches("</script").count(), 2, "one for each of the two scripts");
        assert_eq!(page.to_lowercase().matches("</style").count(), 2);
        assert!(page.contains("<\\/ScRipt><b>"));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
