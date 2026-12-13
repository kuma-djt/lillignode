//! A skill's own file, for the hub: listed with where it lives, opened to
//! read, edited and copied to another agent.
//!
//! A skill is a folder holding `SKILL.md`, in a skills folder its program
//! reads. Only those folders are listed, and a skill is found again only
//! by the id the list gave it: the page never names a path to write.
//!
//! Every write keeps what it changes first, in Lillignode's own folder,
//! and leaves a receipt: Undo puts the file back, or takes a copy away,
//! only while what was written is still there unchanged.

use serde_json::{json, Value};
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
}

/// The skills folders a kind reads for a seat in `folder`, with where each
/// is. `own` is its own folder (`~/.claude`, `~/.codex`, `~/.grok`).
pub fn roots(kind_name: &str, folder: &Path, own: Option<&Path>) -> Vec<(PathBuf, &'static str)> {
    let project: &[&str] = match kind_name {
        "Claude Code" => &[".claude"],
        // Codex reads both; a copy goes to the first.
        "Codex" => &[".agents", ".codex"],
        "Grok Build" => &[".grok"],
        _ => return Vec::new(),
    };
    let mut found: Vec<(PathBuf, &str)> =
        project.iter().map(|p| (folder.join(p).join("skills"), THIS_PROJECT)).collect();
    if let Some(own) = own {
        found.push((own.join("skills"), EVERYWHERE));
    }
    found
}

/// The id the page names a skill by.
pub fn id_of(dir: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    dir.join("SKILL.md").hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn shown_name(n: &str) -> String {
    n.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Every skill a kind reads for a seat in `folder`, project first.
pub fn list(kind_name: &str, folder: &Path, own: Option<&Path>) -> Vec<Skill> {
    let mut found = Vec::new();
    for (root, tag) in roots(kind_name, folder, own) {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.join("SKILL.md").is_file()).collect())
            .unwrap_or_default();
        dirs.sort();
        for dir in dirs {
            let name = dir.file_name().map(|n| shown_name(&n.to_string_lossy())).unwrap_or_default();
            let whose = if tag == THIS_PROJECT { "this project" } else { "its own folder" };
            found.push(Skill { name, tag, whose, id: id_of(&dir), dir });
        }
    }
    found.truncate(MOST_SKILLS);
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

fn sum(bytes: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn find(kind_name: &str, folder: &Path, own: Option<&Path>, id: &str) -> Result<Skill, String> {
    list(kind_name, folder, own).into_iter().find(|s| s.id == id).ok_or_else(|| {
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

fn shown(path: &Path) -> String {
    crate::agent_settings::shown_path(path)
}

/// A skill opened: its text and where it is.
pub fn open(kind_name: &str, folder: &Path, own: Option<&Path>, id: &str) -> Value {
    let found = find(kind_name, folder, own, id).and_then(|s| {
        let file = s.dir.join("SKILL.md");
        read_text(&file).map(|text| (s, file, text))
    });
    match found {
        Ok((s, file, text)) => json!({
            "name": s.name, "tag": s.tag, "path": shown(&file), "text": text,
            "sum": sum(text.as_bytes()), "takes_effect": takes_effect(kind_name),
            "editable": text.len() <= MOST_EDIT, "most_edit_kb": MOST_EDIT / 1024,
        }),
        Err(problem) => json!({ "problem": problem }),
    }
}

/// What a receipt keeps, beside the copy of what was there before.
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    /// "edit" or "copy".
    what: String,
    name: String,
    /// The file edited, or the folder a copy made.
    path: PathBuf,
    /// Each file written, and the check of what was written to it.
    wrote: Vec<(PathBuf, String)>,
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// A new folder for one change's receipt, under `backups`.
fn receipt_dir(backups: &Path, name: &str) -> Result<(String, PathBuf), String> {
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

fn keep(dir: &Path, kept: &Kept) -> Result<(), String> {
    let text = serde_json::to_string_pretty(kept).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("receipt.json"), text).map_err(|e| format!("The receipt could not be kept: {e}."))
}

/// Writes through a file beside it, then puts it in place, so a reader
/// never sees half of it.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let beside = path.with_extension("lillignode-new");
    std::fs::write(&beside, bytes)?;
    std::fs::rename(&beside, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&beside);
    })
}

/// Saves a skill's new text. `was` is the check of the text the person
/// edited: if the file has changed since, nothing is written.
pub fn save(
    kind_name: &str,
    folder: &Path,
    own: Option<&Path>,
    id: &str,
    was: &str,
    text: &str,
    backups: &Path,
) -> Value {
    let done = (|| {
        if text.len() > MOST_EDIT {
            return Err(format!(
                "The hub edits up to {} KB, and this is more. Nothing was written.",
                MOST_EDIT / 1024
            ));
        }
        let s = find(kind_name, folder, own, id)?;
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
        let (receipt, dir) = receipt_dir(backups, &s.name)?;
        std::fs::write(dir.join("SKILL.md"), &before)
            .map_err(|e| format!("No backup could be made ({e}), so nothing was written."))?;
        keep(
            &dir,
            &Kept {
                what: "edit".into(),
                name: s.name.clone(),
                path: file.clone(),
                wrote: vec![(file.clone(), sum(text.as_bytes()))],
            },
        )?;
        write_whole(&file, text.as_bytes())
            .map_err(|e| format!("{} could not be written: {e}. It is as it was.", shown(&file)))?;
        Ok(json!({
            "receipt": receipt, "name": s.name, "path": shown(&file), "backup": shown(&dir),
            "sum": sum(text.as_bytes()), "takes_effect": takes_effect(kind_name),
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

fn files_in(dir: &Path) -> Result<Vec<PathBuf>, String> {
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

/// Kinds a skill can be copied to, and their own folders.
fn kind_own(kind_name: &str) -> Option<(&'static str, Option<PathBuf>)> {
    crate::abilities::KINDS.iter().find(|k| k.name == kind_name).map(|k| (k.name, k.home()))
}

/// The plan for copying skill `id` to `to_kind`: into this project, or
/// into that kind's own folder that every project uses.
pub fn plan(
    kind_name: &str,
    folder: &Path,
    own: Option<&Path>,
    id: &str,
    to: (&str, Option<&Path>),
    everywhere: bool,
    name_as: Option<&str>,
) -> Result<(Skill, CopyPlan), String> {
    let s = find(kind_name, folder, own, id)?;
    let (to_kind, to_own) = to;
    let to_kind = crate::abilities::KINDS
        .iter()
        .map(|k| k.name)
        .find(|k| *k == to_kind && *k != kind_name)
        .ok_or_else(|| {
        "The hub copies a skill to another agent kind it knows. Nothing was copied.".to_string()
    })?;
    let name = name_as.unwrap_or(&s.name);
    if name.is_empty()
        || name.len() > 64
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("A skill's name is letters, digits, - and _. Nothing was copied.".to_string());
    }
    let wanted = if everywhere { EVERYWHERE } else { THIS_PROJECT };
    let (root, tag) = roots(to_kind, folder, to_own)
        .into_iter()
        .find(|(_, t)| *t == wanted)
        .ok_or_else(|| format!("Lillignode does not know {to_kind}'s own folder. Nothing was copied."))?;
    let dir = root.join(name);
    let taken = dir.exists();
    // Grok Build reads Claude Code's skills folders as they are.
    let reads_it = to_kind == "Grok Build" && kind_name == "Claude Code" && name_as.is_none();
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
    kind_name: &str,
    folder: &Path,
    own: Option<&Path>,
    id: &str,
    to: (&str, Option<&Path>),
    (everywhere, name_as, agreed): (bool, Option<&str>, bool),
    backups: &Path,
) -> Value {
    let done = (|| {
        let (s, p) = plan(kind_name, folder, own, id, to, everywhere, name_as)?;
        if p.taken {
            return Err(format!(
                "{} is there already, and the hub does not write over it. Nothing was copied.",
                shown(&p.dir)
            ));
        }
        if !p.asks.is_empty() && !agreed {
            return Ok(json!({ "asks": plan_json(&p) }));
        }
        let files = files_in(&s.dir)?;
        let (receipt, keep_dir) = receipt_dir(backups, &s.name)?;
        let mut wrote = Vec::new();
        let mut kept =
            Kept { what: "copy".into(), name: s.name.clone(), path: p.dir.clone(), wrote: Vec::new() };
        std::fs::create_dir_all(p.dir.parent().unwrap_or(&p.dir))
            .map_err(|e| format!("{} could not be made: {e}. Nothing was copied.", shown(&p.dir)))?;
        std::fs::create_dir(&p.dir)
            .map_err(|e| format!("{} could not be made: {e}. Nothing was copied.", shown(&p.dir)))?;
        for from in &files {
            let to = p.dir.join(from.strip_prefix(&s.dir).unwrap_or(from));
            let bytes = std::fs::read(from).map_err(|e| e.to_string());
            let written = bytes.and_then(|b| {
                std::fs::create_dir_all(to.parent().unwrap_or(&p.dir)).map_err(|e| e.to_string())?;
                std::fs::write(&to, &b).map_err(|e| e.to_string())?;
                Ok(sum(&b))
            });
            match written {
                Ok(check) => wrote.push((to, check)),
                Err(e) => {
                    kept.wrote = wrote;
                    let _ = take_away(&kept);
                    let _ = std::fs::remove_dir_all(&keep_dir);
                    return Err(format!(
                        "{} could not be copied ({e}). What was copied was taken away again.",
                        shown(from)
                    ));
                }
            }
        }
        kept.wrote = wrote;
        keep(&keep_dir, &kept)?;
        Ok(json!({
            "receipt": receipt, "name": s.name, "copied": plan_json(&p), "path": shown(&p.dir.join("SKILL.md")),
        }))
    })();
    done.unwrap_or_else(|problem| json!({ "problem": problem }))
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
pub fn undo(receipt: &str, backups: &Path) -> Value {
    let done = (|| {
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
                let before = std::fs::read(dir.join("SKILL.md"))
                    .map_err(|e| format!("The backup could not be read: {e}. Nothing was undone."))?;
                write_whole(file, &before)
                    .map_err(|e| format!("{} could not be written: {e}. Nothing was undone.", shown(file)))?;
                Ok(json!({ "undone": "edit", "name": kept.name, "path": shown(file), "sum": sum(&before) }))
            }
            "copy" => {
                let left = take_away(&kept);
                if !left.is_empty() {
                    return Err(format!(
                        "{} changed since the copy, so {} left in place: {}.",
                        shown(&kept.path),
                        if left.len() == 1 { "one file was" } else { "some files were" },
                        left.iter().map(|f| shown(f)).collect::<Vec<_>>().join(", ")
                    ));
                }
                Ok(json!({ "undone": "copy", "name": kept.name, "path": shown(&kept.path) }))
            }
            _ => Err("There is no such change to undo.".to_string()),
        }
    })();
    let answer = done.unwrap_or_else(|problem| json!({ "problem": problem }));
    if answer.get("undone").is_some() {
        // Undone once: its receipt goes, the backup with it.
        let _ = std::fs::remove_dir_all(backups.join(receipt));
    }
    answer
}

/// The hub's one door to a skill's file: `ask` names what to do.
/// `seat` is the kind and folder of the agent the page shows it under.
pub fn answer(seat: (&str, &Path), ask: &Value, backups: &Path) -> Value {
    let (kind_name, folder) = seat;
    let own = kind_own(kind_name).and_then(|(_, own)| own);
    let own = own.as_deref();
    let text = |k: &str| ask.get(k).and_then(Value::as_str).unwrap_or("");
    let id = text("id");
    let to = || {
        let to = text("to");
        (to, kind_own(to).and_then(|(_, own)| own))
    };
    let name_as = Some(text("name_as")).filter(|n| !n.is_empty());
    let everywhere = ask.get("everywhere").and_then(Value::as_bool).unwrap_or(false);
    match text("do") {
        "open" => open(kind_name, folder, own, id),
        "save" => save(kind_name, folder, own, id, text("was"), text("text"), backups),
        "undo" => undo(text("receipt"), backups),
        "targets" => {
            let src_own = own;
            let others: Vec<Value> = crate::abilities::KINDS
                .iter()
                .filter(|k| k.name != kind_name && !roots(k.name, folder, None).is_empty())
                .map(|k| {
                    let to_own = k.home();
                    match plan(kind_name, folder, src_own, id, (k.name, to_own.as_deref()), false, None) {
                        Ok((_, p)) => json!({ "kind": k.name, "plan": plan_json(&p), "everywhere": to_own.as_deref().map(|o| shown(&o.join("skills"))) }),
                        Err(problem) => json!({ "kind": k.name, "problem": problem }),
                    }
                })
                .collect();
            json!({ "targets": others })
        }
        "copy" => {
            let (to_kind, to_own) = to();
            copy(
                kind_name,
                folder,
                own,
                id,
                (to_kind, to_own.as_deref()),
                (everywhere, name_as, ask.get("agreed").and_then(Value::as_bool).unwrap_or(false)),
                backups,
            )
        }
        _ => json!({ "problem": "The hub asked for something Lillignode does not do. Nothing was changed." }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("lillignode-skills-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn skill(root: &Path, name: &str, text: &str) -> PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), text).unwrap();
        dir
    }

    #[test]
    fn skills_are_listed_with_where_they_live_and_found_again_by_their_id_only() {
        let (project, own) = (temp("p"), temp("o"));
        skill(&project.join(".claude").join("skills"), "ship", "Ship it.\n");
        skill(&own.join("skills"), "tidy", "Tidy.\n");
        // A folder without SKILL.md is not a skill.
        std::fs::create_dir_all(project.join(".claude").join("skills").join("empty")).unwrap();
        let found = list("Claude Code", &project, Some(&own));
        let shown: Vec<_> = found.iter().map(|s| (s.name.as_str(), s.tag)).collect();
        assert_eq!(shown, [("ship", THIS_PROJECT), ("tidy", EVERYWHERE)]);
        // Codex reads .agents and .codex in the project; Grok Build its .grok.
        skill(&project.join(".agents").join("skills"), "a", "A");
        skill(&project.join(".codex").join("skills"), "c", "C");
        skill(&project.join(".grok").join("skills"), "g", "G");
        let names = |k| list(k, &project, None).into_iter().map(|s| s.name).collect::<Vec<_>>();
        assert_eq!(names("Codex"), ["a", "c"]);
        assert_eq!(names("Grok Build"), ["g"]);
        assert!(names("program").is_empty());
        let opened = open("Claude Code", &project, Some(&own), &found[0].id);
        assert_eq!(opened["text"], "Ship it.\n");
        assert_eq!(opened["tag"], THIS_PROJECT);
        assert_eq!(opened["takes_effect"], "next turn");
        // An id the list did not give reads nothing.
        assert!(open("Claude Code", &project, Some(&own), "0000000000000000")["problem"].is_string());
        let _ = (std::fs::remove_dir_all(&project), std::fs::remove_dir_all(&own));
    }

    #[test]
    fn an_edit_keeps_a_backup_first_and_undo_puts_it_back_only_while_unchanged() {
        let (project, backups) = (temp("p"), temp("b"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "one\n");
        let id = id_of(&dir);
        let was = open("Claude Code", &project, None, &id)["sum"].as_str().unwrap().to_string();
        // A stale check writes nothing.
        assert!(save("Claude Code", &project, None, &id, "stale", "two\n", &backups)["problem"].is_string());
        assert_eq!(std::fs::read_to_string(dir.join("SKILL.md")).unwrap(), "one\n");
        let saved = save("Claude Code", &project, None, &id, &was, "two\n", &backups);
        let receipt = saved["receipt"].as_str().expect("saved").to_string();
        assert_eq!(std::fs::read_to_string(dir.join("SKILL.md")).unwrap(), "two\n");
        assert_eq!(std::fs::read_to_string(backups.join(&receipt).join("SKILL.md")).unwrap(), "one\n");
        assert!(!dir.join("SKILL.lillignode-new").exists(), "nothing left beside it");
        // Changed since: not put back, and the old text is still kept.
        std::fs::write(dir.join("SKILL.md"), "three\n").unwrap();
        assert!(undo(&receipt, &backups)["problem"].as_str().unwrap().contains("has changed"));
        std::fs::write(dir.join("SKILL.md"), "two\n").unwrap();
        assert_eq!(undo(&receipt, &backups)["undone"], "edit");
        assert_eq!(std::fs::read_to_string(dir.join("SKILL.md")).unwrap(), "one\n");
        // Undone once only, and a receipt is never a path.
        assert!(undo(&receipt, &backups)["problem"].is_string());
        assert!(undo("../x", &backups)["problem"].is_string());
        let _ = (std::fs::remove_dir_all(&project), std::fs::remove_dir_all(&backups));
    }

    #[test]
    fn a_plain_copy_is_one_press_and_undo_takes_it_away() {
        let (project, other_own, backups) = (temp("p"), temp("o"), temp("b"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "Ship.\n");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts").join("run.sh"), "echo\n").unwrap();
        let id = id_of(&dir);
        let to = ("Codex", Some(other_own.as_path()));
        let done = copy("Claude Code", &project, None, &id, to, (false, None, false), &backups);
        let receipt = done["receipt"].as_str().expect("copied in one press").to_string();
        let copied = project.join(".agents").join("skills").join("ship");
        assert_eq!(std::fs::read_to_string(copied.join("SKILL.md")).unwrap(), "Ship.\n");
        assert!(copied.join("scripts").join("run.sh").is_file());
        // The same again: never written over.
        assert!(copy("Claude Code", &project, None, &id, to, (false, None, true), &backups)["problem"]
            .is_string());
        assert_eq!(undo(&receipt, &backups)["undone"], "copy");
        assert!(!copied.exists(), "the copy is taken away whole");
        assert!(dir.join("SKILL.md").is_file(), "the first is untouched");
        let _ = (
            std::fs::remove_dir_all(&project),
            std::fs::remove_dir_all(&other_own),
            std::fs::remove_dir_all(&backups),
        );
    }

    #[test]
    fn a_copy_into_a_folder_every_project_uses_or_one_already_read_asks_first() {
        let (project, other_own, backups) = (temp("p"), temp("o"), temp("b"));
        let dir = skill(&project.join(".claude").join("skills"), "ship", "Ship.\n");
        let id = id_of(&dir);
        // Everywhere: asked first, nothing written until agreed.
        let to = ("Codex", Some(other_own.as_path()));
        let asked = copy("Claude Code", &project, None, &id, to, (true, None, false), &backups);
        assert!(asked["asks"]["asks"][0].as_str().unwrap().contains("every project"), "{asked}");
        assert!(!other_own.join("skills").join("ship").exists());
        let done = copy("Claude Code", &project, None, &id, to, (true, None, true), &backups);
        assert!(done["receipt"].is_string(), "{done}");
        assert!(other_own.join("skills").join("ship").join("SKILL.md").is_file());
        // Grok Build reads Claude Code's folder already: asked, and offered under another name as a plain copy.
        let grok = ("Grok Build", None);
        assert!(
            copy("Claude Code", &project, None, &id, grok, (false, None, false), &backups)["asks"]
                ["reads_it"]
                == true
        );
        let renamed =
            copy("Claude Code", &project, None, &id, grok, (false, Some("ship-grok"), false), &backups);
        assert!(renamed["receipt"].is_string(), "{renamed}");
        assert!(project.join(".grok").join("skills").join("ship-grok").join("SKILL.md").is_file());
        // Not to its own kind, and not under a name that is a path.
        assert!(copy(
            "Claude Code",
            &project,
            None,
            &id,
            ("Claude Code", None),
            (false, None, true),
            &backups
        )["problem"]
            .is_string());
        assert!(copy("Claude Code", &project, None, &id, grok, (false, Some("../x"), true), &backups)
            ["problem"]
            .is_string());
        let _ = (
            std::fs::remove_dir_all(&project),
            std::fs::remove_dir_all(&other_own),
            std::fs::remove_dir_all(&backups),
        );
    }
}
