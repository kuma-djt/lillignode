//! A skill's own file, for the hub: listed with where it lives, opened to
//! read, edited, copied to another agent, made new, and turned off and on
//! (`skill_switch`).
//!
//! A skill is a folder holding `SKILL.md`, in a skills folder its program
//! reads. Only those folders are listed, and a skill is found again only
//! by the id the list gave it: the page never names a path to write.
//!
//! Every write keeps what it changes first, in Lillignode's own folder,
//! and leaves a receipt: Undo puts the file back, or takes a copy away,
//! only while what was written is still there unchanged.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most of a skill's file read.
pub const MOST_TEXT: usize = 256 * 1024;
/// The most the hub edits: what one request from the page can carry.
pub const MOST_EDIT: usize = 48 * 1024;
/// The most files, and bytes, a copy takes.
const MOST_COPIED_FILES: usize = 200;
const MOST_COPIED_BYTES: u64 = 8 * 1024 * 1024;
/// The most skills listed for one agent.
const MOST_SKILLS: usize = 200;

pub const THIS_PROJECT: &str = "This project";
pub const EVERYWHERE: &str = "Everywhere";

/// One skill as the hub lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    /// "This project" or "Everywhere".
    pub tag: &'static str,
    /// Where it was found, in the inventory's older words.
    pub whose: &'static str,
    /// Its folder, holding `SKILL.md`.
    pub dir: PathBuf,
    /// How the page names it again: a check of its file's path.
    pub id: String,
    /// Turned off, so its program does not read it.
    pub off: bool,
}

/// The seat a skill is shown under: its kind, its folder, its kind's own
/// folder, and Lillignode's, where backups and held skills are kept.
#[derive(Clone, Copy)]
pub struct Seat<'a> {
    pub kind: &'a str,
    pub folder: &'a Path,
    pub own: Option<&'a Path>,
    pub keeps: Option<&'a Path>,
}

impl Seat<'_> {
    /// Where each change's backup and receipt go.
    pub fn backups(&self) -> Result<PathBuf, String> {
        self.keeps.map(|k| k.join("backups")).ok_or_else(|| {
            "Lillignode has no folder of its own to keep a backup in, so nothing was changed.".to_string()
        })
    }
}

/// The skills folders a kind reads for a seat in `folder`, with where each
/// is. `own` is its own folder (`~/.claude`, `~/.codex`, `~/.grok`).
pub fn roots(kind_name: &str, folder: &Path, own: Option<&Path>) -> Vec<(PathBuf, &'static str)> {
    let project: &[&str] = match kind_name {
        "Claude Code" => &[".claude"],
        // Codex reads both; a copy goes to the first.
        "Codex" => &[".agents", ".codex"],
        "Grok Build" => &[".grok"],
        "Pi" => &[".pi"],
        "Antigravity" => &[".agents"],
        "OpenCode" => &[".opencode"],
        // Copilot CLI reads all three; a copy goes to the first.
        "Copilot CLI" => &[".github", ".agents", ".claude"],
        "Qwen Code" => &[".qwen", ".agents"],
        "Kimi Code" => &[".kimi-code", ".agents"],
        _ => return Vec::new(),
    };
    // Kimi Code reads a project's at its top only.
    let folder = if kind_name == "Kimi Code" { top_of(folder) } else { folder };
    let mut found: Vec<(PathBuf, &str)> =
        project.iter().map(|p| (folder.join(p).join("skills"), THIS_PROJECT)).collect();
    if let Some(own) = own {
        found.push((own.join("skills"), EVERYWHERE));
    }
    found
}

/// The top of the Git repository `folder` is in, or `folder` where it is in none.
pub fn top_of(folder: &Path) -> &Path {
    folder.ancestors().find(|d| d.join(".git").exists()).unwrap_or(folder)
}

/// Which other agents read the folder the skill `dir` is in ("Grok Build and
/// Copilot CLI also read this folder"); None where no other does.
pub fn also_read(kind_name: &str, folder: &Path, dir: &Path) -> Option<String> {
    let at = dir.parent()?;
    // Grok Build reads Claude Code's folders beside its own.
    let claudes = at.ends_with(Path::new(".claude").join("skills"));
    let others: Vec<&str> = crate::abilities::KINDS
        .iter()
        .map(|k| k.name)
        .filter(|name| *name != kind_name)
        .filter(|name| {
            (*name == "Grok Build" && claudes) || roots(name, folder, None).iter().any(|(root, _)| root == at)
        })
        .collect();
    let (last, rest) = others.split_last()?;
    let names = if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) };
    Some(format!("{names} also read{} this folder", if rest.is_empty() { "s" } else { "" }))
}

/// The id the page names a skill by.
pub fn id_of(dir: &Path) -> String {
    sum(dir.join("SKILL.md"))
}

fn shown_name(n: &str) -> String {
    n.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Where Codex's own skills come from, said beside each.
const CODEX_KEEPS: [&str; 2] = ["built into Codex", "a Codex plugin"];

/// Where Codex keeps skills of its own, as Codex 0.179.0 lists them in its
/// /skills: those built into it, and each plugin's, in the newest copy of
/// that plugin it keeps. Codex writes these itself and puts them back when it
/// updates: the hub reads them and does not edit them.
fn codex_reads(own: &Path) -> Vec<(PathBuf, &'static str)> {
    let dirs = crate::agent_settings::folders_in;
    let mut found = vec![(own.join("skills").join(".system"), CODEX_KEEPS[0])];
    // plugins\cache\<where it came from>\<plugin>\<version>\skills
    for plugin in dirs(&own.join("plugins").join("cache")).iter().flat_map(|from| dirs(from)) {
        let newest = dirs(&plugin).into_iter().max_by_key(|v| v.metadata().and_then(|m| m.modified()).ok());
        found.extend(newest.map(|v| (v.join("skills"), CODEX_KEEPS[1])));
    }
    found
}

/// Every skill a seat has, project first, those turned off among them.
pub fn list(at: Seat) -> Vec<Skill> {
    let mut found = Vec::new();
    let held = crate::skill_switch::held(at);
    let tagged = roots(at.kind, at.folder, at.own)
        .into_iter()
        .map(|(root, tag)| (root, tag, if tag == THIS_PROJECT { "this project" } else { "its own folder" }));
    let codex = at.own.filter(|_| at.kind == "Codex").map(codex_reads).unwrap_or_default();
    for (root, tag, whose) in tagged.chain(codex.into_iter().map(|(root, whose)| (root, EVERYWHERE, whose))) {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.join("SKILL.md").is_file()).collect())
            .unwrap_or_default();
        dirs.extend(
            held.iter()
                .filter(|h| h.from.parent().is_some_and(|p| crate::engine::same_folder(p, &root)))
                .map(|h| h.dir.clone()),
        );
        dirs.sort_by_key(|d| d.file_name().map(|n| n.to_os_string()));
        for dir in dirs {
            let name = dir.file_name().map(|n| shown_name(&n.to_string_lossy())).unwrap_or_default();
            let off = held.iter().any(|h| h.dir == dir);
            found.push(Skill { name, tag, whose, id: id_of(&dir), dir, off });
        }
    }
    found.truncate(MOST_SKILLS);
    crate::skill_switch::mark_off(at, &mut found);
    found
}

/// When a change to a skill reaches a seat of this kind.
pub fn takes_effect(kind_name: &str) -> &'static str {
    match kind_name {
        // Read again at each turn.
        "Claude Code" | "Codex" => "next turn",
        _ => "next start",
    }
}

pub(crate) fn sum(of: impl std::hash::Hash) -> String {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    of.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub(crate) fn find(at: Seat, id: &str) -> Result<Skill, String> {
    list(at).into_iter().find(|s| s.id == id).ok_or_else(|| {
        "That skill is no longer where the list said. Nothing was read or written; the list is read again \
         in a moment."
            .to_string()
    })
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} could not be read: {e}.", shown(path)))?;
    if bytes.len() > MOST_TEXT {
        return Err(format!(
            "{} is {} KB, more than the {} KB the hub opens. Open it in an editor of your own.",
            shown(path),
            bytes.len() / 1024,
            MOST_TEXT / 1024
        ));
    }
    String::from_utf8(bytes).map_err(|_| format!("{} is not text the hub can show.", shown(path)))
}

pub(crate) fn shown(path: &Path) -> String {
    crate::agent_settings::shown_path(path)
}

/// A skill opened: its text and where it is.
pub fn open(at: Seat, id: &str) -> Value {
    let found = find(at, id).and_then(|s| {
        let file = s.dir.join("SKILL.md");
        read_text(&file).map(|text| (s, file, text))
    });
    match found {
        Ok((s, file, text)) => json!({
            "name": s.name, "tag": s.tag, "path": shown(&file), "text": text,
            "sum": sum(text.as_bytes()), "takes_effect": takes_effect(at.kind), "off": s.off,
            "editable": text.len() <= MOST_EDIT && !CODEX_KEEPS.contains(&s.whose), "most_edit_kb": MOST_EDIT / 1024,
            "kept_by": CODEX_KEEPS.contains(&s.whose).then_some(s.whose),
        }),
        Err(problem) => json!({ "problem": problem }),
    }
}

/// What a receipt keeps, beside the copy of what was there before.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Kept {
    /// "edit", "copy", "make", or a switch's "settings", "held" or "back".
    pub what: String,
    pub name: String,
    /// The file edited, the folder a copy made, or the folder a skill has when it is on.
    pub path: PathBuf,
    /// Each file written, and the check of what was written to it.
    pub wrote: Vec<(PathBuf, String)>,
    /// The one change made in a settings file. The file itself is not kept: it can hold keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<crate::skill_switch::Change>,
}

pub(crate) fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// A new folder for one change's receipt, under `backups`.
pub(crate) fn receipt_dir(backups: &Path, name: &str) -> Result<(String, PathBuf), String> {
    let safe: String =
        name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(40).collect();
    for n in 0..100 {
        let id = format!("{}-{safe}{}", now_ms(), if n == 0 { String::new() } else { format!("-{n}") });
        let dir = backups.join(&id);
        if std::fs::create_dir_all(backups).is_ok() && std::fs::create_dir(&dir).is_ok() {
            return Ok((id, dir));
        }
    }
    Err(format!("No backup could be made in {}, so nothing was written.", shown(backups)))
}

pub(crate) fn keep(dir: &Path, kept: &Kept) -> Result<(), String> {
    let text = serde_json::to_string_pretty(kept).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("receipt.json"), text).map_err(|e| format!("The receipt could not be kept: {e}."))
}

/// Writes a skill's file whole. One that is a link is refused: a project from
/// someone else could lead it to any file of the person's.
fn write_skill(file: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::symlink_metadata(file)?.is_symlink() {
        return Err(std::io::Error::other("it is a link to another file"));
    }
    crate::private::write_over(file, text)
}

/// Saves a skill's new text. `was` is the check of the text the person
/// edited: if the file has changed since, nothing is written.
pub fn save(at: Seat, id: &str, was: &str, text: &str) -> Value {
    let done = (|| {
        if text.len() > MOST_EDIT {
            return Err(format!(
                "The hub edits up to {} KB, and this is more. Nothing was written.",
                MOST_EDIT / 1024
            ));
        }
        let s = find(at, id)?;
        if CODEX_KEEPS.contains(&s.whose) {
            return Err(format!(
                "{} is {}: Codex puts it back as it was when it updates, so the hub does not edit it. Copy it to \
                 make one of your own. Nothing was written.",
                s.name, s.whose
            ));
        }
        let file = s.dir.join("SKILL.md");
        let before = read_text(&file)?;
        if sum(before.as_bytes()) != was {
            return Err(format!(
                "{} changed since you opened it, so nothing was written. Open it again to see the new text.",
                shown(&file)
            ));
        }
        if before == text {
            return Err("Nothing has changed, so nothing was written.".to_string());
        }
        let (receipt, dir) = receipt_dir(&at.backups()?, &s.name)?;
        std::fs::write(dir.join("SKILL.md"), &before)
            .map_err(|e| format!("No backup could be made ({e}), so nothing was written."))?;
        keep(
            &dir,
            &Kept {
                what: "edit".into(),
                name: s.name.clone(),
                path: file.clone(),
                wrote: vec![(file.clone(), sum(text.as_bytes()))],
                change: None,
            },
        )?;
        write_skill(&file, text)
            .map_err(|e| format!("{} could not be written: {e}. It is as it was.", shown(&file)))?;
        Ok(json!({
            "receipt": receipt, "name": s.name, "path": shown(&file), "backup": shown(&dir),
            "sum": sum(text.as_bytes()), "takes_effect": takes_effect(at.kind),
        }))
    })();
    done.unwrap_or_else(|problem| json!({ "problem": problem }))
}

/// Where a copy of a skill would go, for another kind, and whether it is
/// one press or asks first.
#[derive(Debug, PartialEq, Eq)]
pub struct CopyPlan {
    pub to_kind: &'static str,
    pub dir: PathBuf,
    pub tag: &'static str,
    /// Why it asks first; empty for a plain copy.
    pub asks: Vec<String>,
    /// There is a skill of that name there already.
    pub taken: bool,
    /// The kind reads the skill already, where it is.
    pub reads_it: bool,
    pub files: usize,
}

pub(crate) fn files_in(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let (mut out, mut stack, mut bytes) = (Vec::new(), vec![dir.to_path_buf()], 0u64);
    while let Some(d) = stack.pop() {
        let entries = std::fs::read_dir(&d).map_err(|e| format!("{} could not be read: {e}.", shown(&d)))?;
        for e in entries.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_symlink() {
                return Err(format!("{} holds a link, which the hub does not copy.", shown(dir)));
            }
            if kind.is_dir() {
                stack.push(e.path());
            } else {
                bytes += e.metadata().map_or(0, |m| m.len());
                out.push(e.path());
            }
        }
        if out.len() > MOST_COPIED_FILES || bytes > MOST_COPIED_BYTES {
            return Err(format!("{} holds more than the hub copies. Copy it yourself.", shown(dir)));
        }
    }
    out.sort();
    Ok(out)
}

/// Whether a folder can be made of it, the same on every system.
fn a_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The folder of a kind's own, which every project uses, if it is known.
fn home_of(kind_name: &str) -> Option<PathBuf> {
    crate::abilities::KINDS.iter().find(|k| k.name == kind_name).and_then(|k| k.home())
}

/// The plan for copying skill `id` to `to_kind`: into this project, or
/// into that kind's own folder that every project uses.
pub fn plan(
    at: Seat,
    id: &str,
    to: (&str, Option<&Path>),
    everywhere: bool,
    name_as: Option<&str>,
) -> Result<(Skill, CopyPlan), String> {
    let s = find(at, id)?;
    let (to_kind, to_own) = to;
    let to_kind =
        crate::abilities::KINDS.iter().map(|k| k.name).find(|k| *k == to_kind && *k != at.kind).ok_or_else(
            || "The hub copies a skill to another agent kind it knows. Nothing was copied.".to_string(),
        )?;
    let name = name_as.unwrap_or(&s.name);
    if !a_name(name) {
        return Err("A skill's name is letters, digits, - and _. Nothing was copied.".to_string());
    }
    let wanted = if everywhere { EVERYWHERE } else { THIS_PROJECT };
    let (root, tag) = roots(to_kind, at.folder, to_own)
        .into_iter()
        .find(|(_, t)| *t == wanted)
        .ok_or_else(|| format!("Lillignode does not know {to_kind}'s own folder. Nothing was copied."))?;
    let dir = root.join(name);
    let taken = dir.exists();
    // Grok Build reads Claude Code's skills folders as they are.
    let reads_it = to_kind == "Grok Build" && at.kind == "Claude Code" && !s.off && name_as.is_none();
    let files = files_in(&s.dir)?.len();
    let mut asks = Vec::new();
    if everywhere {
        asks.push(format!("It goes in {to_kind}'s own folder, which every project uses."));
    }
    if taken {
        asks.push(format!("{to_kind} has a skill named {name} there already."));
    }
    if reads_it {
        asks.push(format!("{to_kind} already reads this skill from Claude Code's folder. Which of two of one name it uses is not known."));
    }
    Ok((s, CopyPlan { to_kind, dir, tag, asks, taken, reads_it, files }))
}

pub fn plan_json(p: &CopyPlan) -> Value {
    json!({
        "to_kind": p.to_kind, "path": shown(&p.dir.join("SKILL.md")), "tag": p.tag, "asks": p.asks,
        "taken": p.taken, "reads_it": p.reads_it, "files": p.files, "takes_effect": takes_effect(p.to_kind),
    })
}

/// Copies a skill. `agreed` is the person's yes to a plan that asks first;
/// a name already taken is never written over.
pub fn copy(
    at: Seat,
    id: &str,
    to: (&str, Option<&Path>),
    (everywhere, name_as, agreed): (bool, Option<&str>, bool),
) -> Value {
    let done = (|| {
        let (s, p) = plan(at, id, to, everywhere, name_as)?;
        if p.taken {
            return Err(format!(
                "{} is there already, and the hub does not write over it. Nothing was copied.",
                shown(&p.dir)
            ));
        }
        if !p.asks.is_empty() && !agreed {
            return Ok(json!({ "asks": plan_json(&p) }));
        }
        let mut files = Vec::new();
        for from in files_in(&s.dir)? {
            let bytes = std::fs::read(&from)
                .map_err(|e| format!("{} could not be read ({e}). Nothing was copied.", shown(&from)))?;
            files.push((from.strip_prefix(&s.dir).unwrap_or(&from).to_path_buf(), bytes));
        }
        let receipt = put_new(at, "copy", &s.name, &p.dir, Some(&s.dir), &files)?;
        Ok(json!({
            "receipt": receipt, "name": s.name, "copied": plan_json(&p), "path": shown(&p.dir.join("SKILL.md")),
        }))
    })();
    done.unwrap_or_else(|problem| json!({ "problem": problem }))
}

/// Where a new skill would go and its whole text: its name and what it is
/// for at the head, as every kind reads them, then what it says.
fn made(
    at: Seat,
    name: &str,
    says: &str,
    everywhere: bool,
) -> Result<(PathBuf, &'static str, String), String> {
    let no = |why: String| Err(format!("{why} Nothing was made."));
    let says = says.trim();
    if !a_name(name) {
        return no("A skill's name is letters, digits, - and _, up to 64 of them.".into());
    }
    let Some(first) = says.lines().next() else {
        return no("Say what the skill is for: its agent picks it by that.".into());
    };
    let wanted = if everywhere { EVERYWHERE } else { THIS_PROJECT };
    let Some((root, tag)) = roots(at.kind, at.folder, at.own).into_iter().find(|(_, t)| *t == wanted) else {
        return no(format!("Lillignode does not know where {} keeps its skills.", at.kind));
    };
    let dir = root.join(name);
    if dir.exists() || list(at).iter().any(|s| s.tag == tag && s.name.eq_ignore_ascii_case(name)) {
        return no(format!("{} has a skill named {name} there already.", at.kind));
    }
    let about: String =
        first.trim_start_matches(['#', ' ']).chars().filter(|c| !c.is_control()).take(200).collect();
    // A string written as JSON reads the same in YAML, whatever is in it.
    let text = format!("---\nname: {name}\ndescription: {}\n---\n\n{says}\n", json!(about));
    if text.len() > MOST_EDIT {
        return no(format!("The hub writes up to {} KB, and this is more.", MOST_EDIT / 1024));
    }
    Ok((dir, tag, text))
}

/// The card for a new skill, or the skill made: one file in a folder of
/// its own. Nothing is written over.
pub fn make(at: Seat, name: &str, says: &str, everywhere: bool, only_plan: bool) -> Value {
    let done = (|| {
        let (dir, tag, text) = made(at, name, says, everywhere)?;
        let mut card = json!({ "name": name, "tag": tag, "path": shown(&dir.join("SKILL.md")), "takes_effect": takes_effect(at.kind) });
        if only_plan {
            card["text"] = text.into();
            let shared =
                also_read(at.kind, at.folder, &dir).map(|r| format!("{r}, so the skill is there as well."));
            let trust = (at.kind == "Grok Build" && !everywhere)
                .then(|| "Grok Build reads a project's skills only once you trust the folder there.".into());
            card["notes"] = json!(shared.into_iter().chain(trust).collect::<Vec<String>>());
        } else {
            card["receipt"] =
                put_new(at, "make", name, &dir, None, &[("SKILL.md".into(), text.into_bytes())])?.into();
            card["id"] = id_of(&dir).into();
        }
        Ok(card)
    })();
    done.unwrap_or_else(|problem: String| json!({ "problem": problem }))
}

/// Writes a skill's files in a folder of its own, made new, and leaves the
/// receipt. Where one cannot be written, those that were are taken away.
/// Copied from `source`, a file that may be run there may be run here too.
fn put_new(
    at: Seat,
    what: &str,
    name: &str,
    dir: &Path,
    source: Option<&Path>,
    files: &[(PathBuf, Vec<u8>)],
) -> Result<String, String> {
    let (receipt, keep_dir) = receipt_dir(&at.backups()?, name)?;
    let mut kept =
        Kept { what: what.into(), name: name.into(), path: dir.into(), wrote: Vec::new(), change: None };
    let put = (|| {
        let could_not = |e| format!("{} could not be made: {e}. Nothing was written.", shown(dir));
        std::fs::create_dir_all(dir.parent().unwrap_or(dir)).map_err(could_not)?;
        std::fs::create_dir(dir).map_err(could_not)?;
        for (file, bytes) in files {
            let to = dir.join(file);
            let from = source.map(|s| s.join(file));
            std::fs::create_dir_all(to.parent().unwrap_or(dir))
                .and_then(|()| write_as(&to, bytes, from.as_deref()))
                .map_err(|e| {
                    format!(
                        "{} could not be written ({e}). What was written was taken away again.",
                        shown(&to)
                    )
                })?;
            kept.wrote.push((to, sum(bytes)));
        }
        keep(&keep_dir, &kept)
    })();
    if let Err(why) = put {
        let _ = take_away(&kept);
        let _ = std::fs::remove_dir_all(&keep_dir);
        return Err(why);
    }
    Ok(receipt)
}

/// Writes a new file, with the permissions `from` has where that is given
/// and the system has such permissions (Mac and Linux).
fn write_as(to: &Path, bytes: &[u8], from: Option<&Path>) -> std::io::Result<()> {
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(from) = from {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        open.mode(std::fs::metadata(from)?.permissions().mode() & 0o777);
    }
    #[cfg(not(unix))]
    let _ = from;
    open.open(to)?.write_all(bytes)
}

/// Takes a copy's files away, each only if it is still what was written,
/// then its folders where they are empty. Says what it left.
fn take_away(kept: &Kept) -> Vec<PathBuf> {
    let mut left = Vec::new();
    for (file, check) in &kept.wrote {
        match std::fs::read(file) {
            Ok(b) if sum(&b) == *check => {
                if std::fs::remove_file(file).is_err() {
                    left.push(file.clone());
                }
            }
            Ok(_) => left.push(file.clone()),
            Err(_) => {}
        }
    }
    let mut dirs: Vec<PathBuf> =
        kept.wrote.iter().filter_map(|(f, _)| f.parent().map(Path::to_path_buf)).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs.into_iter().chain([kept.path.clone()]) {
        if d.starts_with(&kept.path) {
            let _ = std::fs::remove_dir(&d);
        }
    }
    left
}

/// Undoes the change a receipt names: an edit is put back, a copy taken
/// away, each only while what was written is still there unchanged.
pub fn undo(at: Seat, receipt: &str) -> Value {
    let backups = at.backups().unwrap_or_default();
    let done = (|| {
        at.backups()?;
        if receipt.is_empty() || !receipt.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err("There is no such change to undo.".to_string());
        }
        let dir = backups.join(receipt);
        let kept: Kept = std::fs::read_to_string(dir.join("receipt.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .ok_or_else(|| "That change has no receipt any more, so it cannot be undone here.".to_string())?;
        match kept.what.as_str() {
            "edit" => {
                let (file, check) = kept.wrote.first().ok_or("That receipt is empty.")?;
                let now = std::fs::read(file)
                    .map_err(|e| format!("{} could not be read: {e}. Nothing was undone.", shown(file)))?;
                if sum(&now) != *check {
                    return Err(format!(
                        "{} has changed since this edit, so it was not put back. The old text is kept in {}.",
                        shown(file),
                        shown(&dir.join("SKILL.md"))
                    ));
                }
                let before = std::fs::read_to_string(dir.join("SKILL.md"))
                    .map_err(|e| format!("The backup could not be read: {e}. Nothing was undone."))?;
                write_skill(file, &before)
                    .map_err(|e| format!("{} could not be written: {e}. Nothing was undone.", shown(file)))?;
                Ok(
                    json!({ "undone": "edit", "name": kept.name, "path": shown(file), "sum": sum(before.as_bytes()) }),
                )
            }
            what @ ("copy" | "make") => {
                let left = take_away(&kept);
                if !left.is_empty() {
                    return Err(format!(
                        "{} changed since it was written, so {} left in place: {}.",
                        shown(&kept.path),
                        if left.len() == 1 { "one file was" } else { "some files were" },
                        left.iter().map(|f| shown(f)).collect::<Vec<_>>().join(", ")
                    ));
                }
                Ok(json!({ "undone": what, "name": kept.name, "path": shown(&kept.path) }))
            }
            _ => crate::skill_switch::undo(at, &kept),
        }
    })();
    let answer = done.unwrap_or_else(|problem| json!({ "problem": problem }));
    if answer.get("undone").is_some() {
        // Undone once: its receipt goes, the backup with it.
        let _ = std::fs::remove_dir_all(backups.join(receipt));
    }
    answer
}

/// Whether an ask only reads, so it needs no leave to write.
pub fn only_reads(ask: &Value) -> bool {
    matches!(ask["do"].as_str(), Some("open" | "targets" | "switch_plan" | "make_plan"))
}

/// The hub's one door to a skill's file: `ask` names what to do.
/// `seat` is the kind and folder of the agent the page shows it under, and
/// `keeps` Lillignode's own folder.
pub fn answer((kind, folder): (&str, &Path), ask: &Value, keeps: Option<&Path>) -> Value {
    let own = home_of(kind);
    let at = Seat { kind, folder, own: own.as_deref(), keeps };
    let text = |k: &str| ask.get(k).and_then(Value::as_str).unwrap_or("");
    let yes = |k: &str| ask.get(k).and_then(Value::as_bool).unwrap_or(false);
    let id = text("id");
    let name_as = Some(text("name_as")).filter(|n| !n.is_empty());
    match text("do") {
        "open" => open(at, id),
        "save" => save(at, id, text("was"), text("text")),
        "undo" => undo(at, text("receipt")),
        "targets" => {
            let others: Vec<Value> = crate::abilities::KINDS
                .iter()
                .filter(|k| k.name != kind && !roots(k.name, folder, None).is_empty())
                .map(|k| {
                    let to_own = k.home();
                    match plan(at, id, (k.name, to_own.as_deref()), false, None) {
                        Ok((_, p)) => json!({ "kind": k.name, "plan": plan_json(&p), "everywhere": to_own.as_deref().map(|o| shown(&o.join("skills"))) }),
                        Err(problem) => json!({ "kind": k.name, "problem": problem }),
                    }
                })
                .collect();
            json!({ "targets": others })
        }
        "copy" => {
            let to_own = home_of(text("to"));
            copy(at, id, (text("to"), to_own.as_deref()), (yes("everywhere"), name_as, yes("agreed")))
        }
        "make_plan" | "make" => {
            make(at, text("name"), text("says"), yes("everywhere"), text("do") == "make_plan")
        }
        "switch_plan" => crate::skill_switch::plan(at, id, yes("on")),
        "switch" => crate::skill_switch::switch(at, id, yes("on"), text("was")),
        _ => json!({ "problem": "The hub asked for something Lillignode does not do. Nothing was changed." }),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn temp(name: &str) -> crate::Scratch {
        crate::Scratch::new(&format!("lillignode-skills-{name}"))
    }

    fn at<'a>(kind: &'a str, folder: &'a Path, own: Option<&'a Path>, keeps: &'a Path) -> Seat<'a> {
        Seat { kind, folder, own, keeps: Some(keeps) }
    }

    pub(crate) fn skill(root: &Path, name: &str, text: &str) -> PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), text).unwrap();
        dir
    }

    /// A project from someone else can hold a link, as the skill's file or under the name an edit is
    /// first written to. The file it leads to is not written, and the skill's permissions are kept.
    #[cfg(unix)]
    #[test]
    fn an_edit_is_never_written_through_a_link() {
        use std::os::unix::fs::PermissionsExt;
        let (project, keeps) = (temp("p"), temp("k"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "one\n");
        let theirs = project.join("elsewhere");
        std::fs::write(&theirs, "kept\n").unwrap();
        for name in ["SKILL.lillignode-new", "SKILL.md.part", "SKILL.md.new"] {
            std::os::unix::fs::symlink(&theirs, dir.join(name)).unwrap();
        }
        let file = dir.join("SKILL.md");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
        let here = at("Claude Code", &project, None, &keeps);
        let saved = save(here, &id_of(&dir), &sum(b"one\n"), "two\n");
        assert!(saved["receipt"].is_string(), "{saved}");
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "kept\n");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o640);
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(&theirs, &file).unwrap();
        let refused = save(here, &id_of(&dir), &sum(b"kept\n"), "two\n");
        assert!(refused["problem"].as_str().unwrap().contains("a link"), "{refused}");
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "kept\n");
    }

    /// Codex's own skills, where Codex 0.179.0 keeps those its /skills
    /// lists: built in (`skills\.system`, seven there, skill-creator one of
    /// them) and its plugins' (`plugins\cache\<from>\<plugin>\<version>\skills`,
    /// 33 there), each plugin's newest copy only. Listed for every project,
    /// with where they come from; opened and turned off like the rest, but
    /// not edited, since Codex puts them back.
    #[test]
    fn codexs_own_skills_are_listed_from_where_codex_keeps_them_and_not_edited() {
        let (project, own, keeps) = (temp("cp"), temp("co"), temp("ck"));
        skill(
            &own.join("skills").join(".system"),
            "skill-creator",
            "---\nname: skill-creator\n---\nMake one.\n",
        );
        let pages = own.join("plugins").join("cache").join("openai-curated-remote").join("pages");
        skill(&pages.join("0.1.49").join("skills"), "gone-since", "Old.\n");
        std::thread::sleep(std::time::Duration::from_millis(50));
        skill(&pages.join("0.1.50").join("skills"), "write-page", "Write a page.\n");
        skill(&project.join(".agents").join("skills"), "mine", "Mine.\n");
        let seat = at("Codex", &project, Some(&own), &keeps);
        let found = list(seat);
        let shown: Vec<_> = found.iter().map(|s| (s.name.as_str(), s.tag, s.whose)).collect();
        assert_eq!(
            shown,
            [
                ("mine", THIS_PROJECT, "this project"),
                ("skill-creator", EVERYWHERE, "built into Codex"),
                ("write-page", EVERYWHERE, "a Codex plugin")
            ]
        );
        let built_in = &found[1];
        let opened = open(seat, &built_in.id);
        assert_eq!(
            (opened["editable"].as_bool(), opened["kept_by"].as_str()),
            (Some(false), Some("built into Codex"))
        );
        let refused =
            save(seat, &built_in.id, &sum(opened["text"].as_str().unwrap().as_bytes()), "Changed.\n");
        assert!(refused["problem"].as_str().unwrap().ends_with("Nothing was written."), "{refused}");
        assert_eq!(
            std::fs::read_to_string(built_in.dir.join("SKILL.md")).unwrap(),
            "---\nname: skill-creator\n---\nMake one.\n"
        );
        // Another kind reads none of Codex's own.
        assert!(list(at("Claude Code", &project, Some(&own), &keeps)).is_empty());
    }

    #[test]
    fn skills_are_listed_with_where_they_live_and_found_again_by_their_id_only() {
        let (project, own, keeps) = (temp("p"), temp("o"), temp("k"));
        skill(&project.join(".claude").join("skills"), "ship", "Ship it.\n");
        skill(&own.join("skills"), "tidy", "Tidy.\n");
        // A folder without SKILL.md is not a skill.
        std::fs::create_dir_all(project.join(".claude").join("skills").join("empty")).unwrap();
        let found = list(at("Claude Code", &project, Some(&own), &keeps));
        let shown: Vec<_> = found.iter().map(|s| (s.name.as_str(), s.tag)).collect();
        assert_eq!(shown, [("ship", THIS_PROJECT), ("tidy", EVERYWHERE)]);
        // Codex reads .agents and .codex in the project; Grok Build its .grok.
        skill(&project.join(".agents").join("skills"), "a", "A");
        skill(&project.join(".codex").join("skills"), "c", "C");
        skill(&project.join(".grok").join("skills"), "g", "G");
        let names = |k| list(at(k, &project, None, &keeps)).into_iter().map(|s| s.name).collect::<Vec<_>>();
        assert_eq!(names("Codex"), ["a", "c"]);
        assert_eq!(names("Grok Build"), ["g"]);
        assert!(names("program").is_empty());
        let opened = open(at("Claude Code", &project, Some(&own), &keeps), &found[0].id);
        assert_eq!(opened["text"], "Ship it.\n");
        assert_eq!(opened["tag"], THIS_PROJECT);
        assert_eq!(opened["takes_effect"], "next turn");
        // An id the list did not give reads nothing.
        assert!(
            open(at("Claude Code", &project, Some(&own), &keeps), "0000000000000000")["problem"].is_string()
        );
    }

    #[test]
    fn an_edit_keeps_a_backup_first_and_undo_puts_it_back_only_while_unchanged() {
        let (project, keeps) = (temp("p"), temp("k"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "one\n");
        let id = id_of(&dir);
        let here = at("Claude Code", &project, None, &keeps);
        let was = open(here, &id)["sum"].as_str().unwrap().to_string();
        // A stale check writes nothing.
        assert!(save(here, &id, "stale", "two\n")["problem"].is_string());
        assert_eq!(std::fs::read_to_string(dir.join("SKILL.md")).unwrap(), "one\n");
        let saved = save(here, &id, &was, "two\n");
        let receipt = saved["receipt"].as_str().expect("saved").to_string();
        assert_eq!(std::fs::read_to_string(dir.join("SKILL.md")).unwrap(), "two\n");
        assert_eq!(
            std::fs::read_to_string(keeps.join("backups").join(&receipt).join("SKILL.md")).unwrap(),
            "one\n"
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing left beside it");
        // Changed since: not put back, and the old text is still kept.
        std::fs::write(dir.join("SKILL.md"), "three\n").unwrap();
        assert!(undo(here, &receipt)["problem"].as_str().unwrap().contains("has changed"));
        std::fs::write(dir.join("SKILL.md"), "two\n").unwrap();
        assert_eq!(undo(here, &receipt)["undone"], "edit");
        assert_eq!(std::fs::read_to_string(dir.join("SKILL.md")).unwrap(), "one\n");
        // Undone once only, and a receipt is never a path.
        assert!(undo(here, &receipt)["problem"].is_string());
        assert!(undo(here, "../x")["problem"].is_string());
    }

    #[test]
    fn a_plain_copy_is_one_press_and_undo_takes_it_away() {
        let (project, other_own, keeps) = (temp("p"), temp("o"), temp("k"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "Ship.\n");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts").join("run.sh"), "echo\n").unwrap();
        let id = id_of(&dir);
        let here = at("Claude Code", &project, None, &keeps);
        let to = ("Codex", Some(other_own.as_path()));
        let done = copy(here, &id, to, (false, None, false));
        let receipt = done["receipt"].as_str().expect("copied in one press").to_string();
        let copied = project.join(".agents").join("skills").join("ship");
        assert_eq!(std::fs::read_to_string(copied.join("SKILL.md")).unwrap(), "Ship.\n");
        assert!(copied.join("scripts").join("run.sh").is_file());
        // The same again: never written over.
        assert!(copy(here, &id, to, (false, None, true))["problem"].is_string());
        assert_eq!(undo(here, &receipt)["undone"], "copy");
        assert!(!copied.exists(), "the copy is taken away whole");
        assert!(dir.join("SKILL.md").is_file(), "the first is untouched");
    }

    /// A copied skill's script may still be run, and a file that could not be run still cannot.
    #[cfg(unix)]
    #[test]
    fn a_copied_skill_keeps_its_permission_to_run() {
        use std::os::unix::fs::PermissionsExt;
        let (project, other_own, keeps) = (temp("p"), temp("o"), temp("k"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "Ship.\n");
        let script = dir.join("run.sh");
        std::fs::write(&script, "#!/bin/sh\necho ran\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
        let to = ("Codex", Some(other_own.as_path()));
        let done = copy(at("Claude Code", &project, None, &keeps), &id_of(&dir), to, (false, None, false));
        assert!(done["receipt"].is_string(), "{done}");
        let copied = project.join(".agents").join("skills").join("ship");
        let mode = |f: &str| std::fs::metadata(copied.join(f)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode("run.sh"), 0o700);
        assert_eq!(mode("SKILL.md") & 0o111, 0);
    }

    #[test]
    fn a_copy_into_a_folder_every_project_uses_or_one_already_read_asks_first() {
        let (project, other_own, keeps) = (temp("p"), temp("o"), temp("k"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "Ship.\n");
        let id = id_of(&dir);
        let here = at("Claude Code", &project, None, &keeps);
        // Everywhere: asked first, nothing written until agreed.
        let to = ("Codex", Some(other_own.as_path()));
        let asked = copy(here, &id, to, (true, None, false));
        assert!(asked["asks"]["asks"][0].as_str().unwrap().contains("every project"), "{asked}");
        assert!(!other_own.join("skills").join("ship").exists());
        let done = copy(here, &id, to, (true, None, true));
        assert!(done["receipt"].is_string(), "{done}");
        assert!(other_own.join("skills").join("ship").join("SKILL.md").is_file());
        // Grok Build reads Claude Code's folder already: asked, and offered under another name as a plain copy.
        let grok = ("Grok Build", None);
        assert!(copy(here, &id, grok, (false, None, false))["asks"]["reads_it"] == true);
        let renamed = copy(here, &id, grok, (false, Some("ship-grok"), false));
        assert!(renamed["receipt"].is_string(), "{renamed}");
        assert!(project.join(".grok").join("skills").join("ship-grok").join("SKILL.md").is_file());
        // Not to its own kind, and not under a name that is a path.
        assert!(copy(here, &id, ("Claude Code", None), (false, None, true))["problem"].is_string());
        assert!(copy(here, &id, grok, (false, Some("../x"), true))["problem"].is_string());
    }

    #[test]
    fn a_folder_other_agents_read_too_names_each_of_them_and_no_other() {
        let folder = temp("shared");
        let read =
            |kind: &str, dir: &str| also_read(kind, &folder, &folder.join(dir).join("skills").join("ship"));
        let said = read("Codex", ".agents").unwrap();
        assert!(said.starts_with("Antigravity") && said.contains("Copilot CLI") && !said.contains("Codex"));
        assert_eq!(read("Pi", ".pi"), None);
        assert_eq!(read("OpenCode", ".opencode"), None);
        // Everywhere: Grok Build reads Claude Code's own folder, and Copilot CLI does not.
        let own = temp("home").join(".claude").join("skills").join("ship");
        let said = also_read("Claude Code", &folder, &own);
        assert_eq!(said.as_deref(), Some("Grok Build also reads this folder"));
    }

    #[test]
    fn a_new_skill_is_shown_first_then_made_and_undo_takes_it_away_only_while_unchanged() {
        for (kind, dir) in [("Claude Code", ".claude"), ("Codex", ".agents"), ("Grok Build", ".grok")] {
            let (project, own, keeps) = (temp("p"), temp("o"), temp("k"));
            let here = at(kind, &project, Some(&own), &keeps);
            let says = "# Check \"links\": before a release\n\nOpen each one.\n";
            let card = make(here, "links", says, false, true);
            let text = "---\nname: links\ndescription: \"Check \\\"links\\\": before a release\"\n---\n\n# Check \"links\": before a release\n\nOpen each one.\n";
            assert_eq!(card["text"], text, "{card}");
            let file = project.join(dir).join("skills").join("links").join("SKILL.md");
            assert!(!file.exists(), "a card writes nothing");
            let made = make(here, "links", says, false, false);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
            assert_eq!(made["id"], list(here)[0].id.as_str());
            // A name that is there, in any case, is not written over; one that is a path, or no words, makes nothing.
            for (name, says) in [("links", "x"), ("Links", "x"), ("../x", "x"), ("", "x"), ("y", " \n")] {
                assert!(make(here, name, says, false, false)["problem"].is_string(), "{name}");
            }
            let receipt = made["receipt"].as_str().unwrap();
            std::fs::write(&file, "mine now\n").unwrap();
            assert!(
                undo(here, receipt)["problem"].as_str().unwrap().contains("left in place") && file.exists()
            );
            std::fs::write(&file, text).unwrap();
            assert_eq!(undo(here, receipt)["undone"], "make");
            assert!(!file.parent().unwrap().exists(), "its folder goes too");
            // Everywhere: the kind's own folder.
            assert_eq!(make(here, "links", says, true, false)["tag"], EVERYWHERE);
            assert!(own.join("skills").join("links").join("SKILL.md").is_file());
        }
    }
}
