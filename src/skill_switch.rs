//! Turning a skill off and on, each program by its own means.
//!
//! Codex and Grok Build each have a setting for it, in the `config.toml`
//! of the folder every project uses: the one value is changed there and
//! nothing else in the file. Claude Code reads every skill in its folders,
//! so there the skill's folder is held in Lillignode's own folder while it
//! is off, and moved back to turn it on.

use crate::skill_files::{find, keep, now_ms, receipt_dir, shown, sum, Kept, Seat, Skill};
use serde_json::{json, Value};
use std::ops::Range;
use std::path::{Path, PathBuf};
use toml::Spanned;

// ---------- Held in Lillignode's folder ----------

/// A skill's folder held while it is off.
pub struct Held {
    /// Where it is now.
    pub dir: PathBuf,
    /// Where it was, and goes back to.
    pub from: PathBuf,
}

/// Beside a held folder: where it goes back to.
const HELD_FILE: &str = "held.json";

/// Every skill held for a seat's kind.
pub fn held(at: Seat) -> Vec<Held> {
    if by_setting(at.kind).is_some() {
        return Vec::new();
    }
    let Some(keeps) = at.keeps else { return Vec::new() };
    let boxes = std::fs::read_dir(keeps.join("held")).into_iter().flatten().flatten();
    boxes
        .filter_map(|b| {
            let text = std::fs::read_to_string(b.path().join(HELD_FILE)).ok()?;
            let from: PathBuf = serde_json::from_str(&text).ok()?;
            let dir = b.path().join(from.file_name()?);
            dir.join("SKILL.md").is_file().then_some(Held { dir, from })
        })
        .collect()
}

/// Moves a skill's folder into Lillignode's, and says where it went.
fn hold(at: Seat, from: &Path) -> Result<PathBuf, String> {
    let none = |why: String| format!("{why} Nothing was moved.");
    let link = std::fs::symlink_metadata(from)
        .map_err(|e| none(format!("{} could not be read: {e}.", shown(from))))?;
    if link.file_type().is_symlink() {
        return Err(none(format!(
            "{} is a link to a folder kept elsewhere, which the hub does not move.",
            shown(from)
        )));
    }
    let (Some(keeps), Some(name)) = (at.keeps, from.file_name()) else {
        return Err(none("Lillignode has no folder of its own to hold it in.".into()));
    };
    let kept_in = keeps.join("held").join(format!("{}-{}", now_ms(), name.to_string_lossy()));
    let text = serde_json::to_string(from).map_err(|e| none(e.to_string()))?;
    std::fs::create_dir_all(&kept_in)
        .and_then(|()| std::fs::write(kept_in.join(HELD_FILE), text))
        .map_err(|e| none(format!("{} could not be made: {e}.", shown(&kept_in))))?;
    let to = kept_in.join(name);
    carry(from, &to).inspect_err(|_| forget(&kept_in))?;
    Ok(to)
}

/// Takes away the box a skill was held in, and only an empty one: where a
/// move left the skill in it, it stays, and the hub still lists it.
fn forget(kept_in: &Path) {
    let still =
        std::fs::read_dir(kept_in).into_iter().flatten().flatten().any(|e| e.file_name() != HELD_FILE);
    if !still {
        let _ = std::fs::remove_dir_all(kept_in);
    }
}

/// Moves a held skill back to where it was.
fn bring_back(dir: &Path, from: &Path) -> Result<(), String> {
    if from.exists() {
        return Err(format!(
            "{} is there now, and the hub does not write over it. The skill is still held in {}.",
            shown(from),
            shown(dir)
        ));
    }
    std::fs::create_dir_all(from.parent().unwrap_or(from))
        .map_err(|e| format!("{} could not be made: {e}. Nothing was moved.", shown(from)))?;
    carry(dir, from)?;
    dir.parent().into_iter().for_each(forget);
    Ok(())
}

/// Moves a folder, whole or not at all.
fn carry(from: &Path, to: &Path) -> Result<(), String> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => carry_across(from, to),
        moved => moved.map_err(|e| format!("{} could not be moved: {e}. It is where it was.", shown(from))),
    }
}

/// To another drive: copied, then taken from where it was. Where it cannot
/// all be taken, what was is put back.
fn carry_across(from: &Path, to: &Path) -> Result<(), String> {
    let files = crate::skill_files::files_in(from)?;
    let copy = |a: &Path, b: &Path| {
        std::fs::create_dir_all(b.parent().unwrap_or(b)).and_then(|()| std::fs::copy(a, b)).map(|_| ())
    };
    let there = |f: &Path| to.join(f.strip_prefix(from).unwrap_or(f));
    let done = files.iter().try_for_each(|f| copy(f, &there(f))).and_then(|()| std::fs::remove_dir_all(from));
    let Err(e) = done else { return Ok(()) };
    let mut whole = true;
    for f in files.iter().filter(|f| !f.exists()) {
        whole &= copy(&there(f), f).is_ok();
    }
    if !whole {
        return Err(format!(
            "{} could not be moved ({e}), nor all put back: a whole copy is in {}.",
            shown(from),
            shown(to)
        ));
    }
    let _ = std::fs::remove_dir_all(to);
    Err(format!("{} could not be moved: {e}. It is where it was.", shown(from)))
}

// ---------- A setting in config.toml ----------

#[derive(Clone, Copy)]
enum Setting {
    /// `[[skills.config]]`, with a name and `enabled = false`.
    Codex,
    /// `[skills]`, with the name in `disabled`.
    Grok,
}

fn by_setting(kind: &str) -> Option<Setting> {
    match kind {
        "Codex" => Some(Setting::Codex),
        "Grok Build" => Some(Setting::Grok),
        _ => None,
    }
}

/// The skills part of either program's file, with where each value stands.
#[derive(serde::Deserialize, Default)]
struct File {
    skills: Option<Skills>,
}

#[derive(serde::Deserialize, Default)]
struct Skills {
    #[serde(default)]
    config: Vec<Entry>,
    disabled: Option<Spanned<Vec<Spanned<String>>>>,
}

#[derive(serde::Deserialize)]
struct Entry {
    name: Option<Spanned<String>>,
    enabled: Option<Spanned<bool>>,
}

impl Skills {
    fn read(text: &str) -> Result<Skills, String> {
        // The reason alone: the whole message shows the file's own lines.
        toml::from_str::<File>(text)
            .map(|f| f.skills.unwrap_or_default())
            .map_err(|e| e.message().to_string())
    }

    fn names_off(&self, how: Setting) -> Vec<String> {
        match how {
            Setting::Codex => self
                .config
                .iter()
                .filter(|e| e.enabled.as_ref().is_some_and(|on| !on.get_ref()))
                .filter_map(|e| e.name.as_ref().map(|n| n.get_ref().clone()))
                .collect(),
            Setting::Grok => {
                self.disabled.iter().flat_map(|d| d.get_ref()).map(|n| n.get_ref().clone()).collect()
            }
        }
    }
}

/// One change to a settings file: what stood at a place, and what stands there now.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Change {
    at: usize,
    old: String,
    new: String,
    /// The file was not there before.
    made: bool,
}

impl Change {
    fn put(span: Range<usize>, text: &str, new: String) -> Change {
        Change { at: span.start, old: text[span].to_string(), new, made: false }
    }

    fn done_to(&self, text: &str) -> String {
        format!("{}{}{}", &text[..self.at], self.new, &text[self.at + self.old.len()..])
    }

    /// The lines it takes out and puts in, and no others: the file can hold keys.
    fn lines(&self, text: &str) -> Vec<(char, String)> {
        let after = self.done_to(text);
        let around = |t: &str, len: usize| {
            let start = t[..self.at].rfind('\n').map_or(0, |n| n + 1);
            let end = t[self.at + len..].find('\n').map_or(t.len(), |n| self.at + len + n);
            t[start..end].lines().map(str::to_string).collect::<Vec<_>>()
        };
        let (mut out, mut put) = (around(text, self.old.len()), around(&after, self.new.len()));
        while !out.is_empty() && out.first() == put.first() {
            out.remove(0);
            put.remove(0);
        }
        while !out.is_empty() && out.last() == put.last() {
            out.pop();
            put.pop();
        }
        out.into_iter()
            .map(|l| ('-', l))
            .chain(put.into_iter().map(|l| ('+', l)))
            .filter(|(_, l)| !l.trim().is_empty())
            .collect()
    }
}

/// The change that turns `name` off or on in a file's text. Checked by
/// reading the file as it would be: that name alone is changed, and
/// everything outside the skills part is the same.
fn change_for(how: Setting, text: &str, name: &str, on: bool) -> Result<Change, String> {
    let form = || "it keeps this in a form the hub does not change, so change it there yourself".to_string();
    let skills = Skills::read(text)?;
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // A string written as JSON reads the same in TOML.
    let quoted = json!(name).to_string();
    let at_end = |block: String| {
        let gap = match text {
            "" => String::new(),
            t if t.ends_with('\n') => nl.to_string(),
            _ => nl.repeat(2),
        };
        Change::put(text.len()..text.len(), text, gap + &block + nl)
    };
    let change = match how {
        Setting::Codex => {
            let entry = skills.config.iter().find(|e| {
                e.name.as_ref().is_some_and(|n| n.get_ref() == name)
                    && e.enabled.as_ref().is_none_or(|was| *was.get_ref() != on)
            });
            match entry {
                Some(Entry { enabled: Some(was), .. }) => Change::put(was.span(), text, on.to_string()),
                Some(Entry { name: Some(n), .. }) => {
                    Change::put(n.span().end..n.span().end, text, format!("{nl}enabled = {on}"))
                }
                _ => at_end(format!("[[skills.config]]{nl}name = {quoted}{nl}enabled = {on}")),
            }
        }
        Setting::Grok => match &skills.disabled {
            Some(list) if on => {
                let names = list.get_ref();
                let i = names.iter().position(|n| n.get_ref() == name).ok_or_else(form)?;
                // With the comma after it, or the one before it where it is the last.
                let span = match (names.get(i + 1), i.checked_sub(1)) {
                    (Some(next), _) => names[i].span().start..next.span().start,
                    (None, Some(before)) => names[before].span().end..names[i].span().end,
                    (None, None) => names[i].span(),
                };
                Change::put(span, text, String::new())
            }
            Some(list) => match list.get_ref().last() {
                Some(last) => Change::put(last.span().end..last.span().end, text, format!(", {quoted}")),
                None => Change::put(list.span(), text, format!("[{quoted}]")),
            },
            None => {
                let mut end = 0;
                let head = text.split_inclusive('\n').find_map(|line| {
                    end += line.len();
                    (line.split('#').next().unwrap_or("").trim() == "[skills]").then_some(end)
                });
                match head {
                    Some(after) if text[..after].ends_with('\n') => {
                        Change::put(after..after, text, format!("disabled = [{quoted}]{nl}"))
                    }
                    _ => at_end(format!("[skills]{nl}disabled = [{quoted}]")),
                }
            }
        },
    };
    let rest = |t: &str| {
        toml::from_str::<toml::Table>(t).map(|mut t| {
            t.remove("skills");
            t
        })
    };
    let after = change.done_to(text);
    let others = |s: &Skills| {
        let mut names = s.names_off(how);
        names.retain(|n| n != name);
        names
    };
    let now = Skills::read(&after).map_err(|_| form())?;
    let same =
        rest(text).ok().is_some_and(|was| rest(&after).ok() == Some(was)) && others(&skills) == others(&now);
    if !same || now.names_off(how).iter().any(|n| n == name) == on {
        return Err(form());
    }
    Ok(change)
}

fn settings_file(at: Seat) -> Result<PathBuf, String> {
    at.own
        .map(|o| o.join("config.toml"))
        .ok_or_else(|| format!("Lillignode does not know {}'s own folder. Nothing was changed.", at.kind))
}

/// The file's text, empty where there is none yet.
fn settings_text(file: &Path) -> Result<(String, bool), String> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok((text, false)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((String::new(), true)),
        Err(e) => Err(format!("{} could not be read: {e}. Nothing was changed.", shown(file))),
    }
}

/// What its program calls a skill: the name in its file, else its folder's.
fn own_name(s: &Skill) -> String {
    let text = std::fs::read_to_string(s.dir.join("SKILL.md")).unwrap_or_default();
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let head = (lines.next().map(str::trim) == Some("---")).then(|| lines.take_while(|l| l.trim() != "---"));
    head.into_iter()
        .flatten()
        .find_map(|l| l.strip_prefix("name:"))
        .map(|n| n.trim().trim_matches(['"', '\'']).to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| s.name.clone())
}

/// What a person types to call a skill, after its program's mark. Claude
/// Code goes by its folder's name, any other by the name in its file.
pub fn called(kind: &str, s: &Skill) -> String {
    if kind == "Claude Code" {
        s.name.clone()
    } else {
        own_name(s)
    }
}

/// Marks the skills a kind's own setting turns off.
pub fn mark_off(at: Seat, skills: &mut [Skill]) {
    let Some(how) = by_setting(at.kind) else { return };
    let Ok((text, _)) = settings_file(at).and_then(|f| settings_text(&f)) else { return };
    let off = Skills::read(&text).map(|s| s.names_off(how)).unwrap_or_default();
    if !off.is_empty() {
        skills.iter_mut().for_each(|s| s.off = off.contains(&own_name(s)));
    }
}

// ---------- The switch ----------

/// What a switch would do, worked out and not done.
enum Planned {
    Setting { file: PathBuf, text: String, change: Change },
    Move { from: PathBuf, to: PathBuf },
}

fn planned(at: Seat, id: &str, on: bool) -> Result<(Skill, Planned), String> {
    let s = find(at, id)?;
    if s.off != on {
        return Err(format!("{} is already {}. Nothing was changed.", s.name, if on { "on" } else { "off" }));
    }
    let plan = match by_setting(at.kind) {
        Some(how) => {
            let file = settings_file(at)?;
            let (text, made) = settings_text(&file)?;
            let mut change = change_for(how, &text, &own_name(&s), on)
                .map_err(|why| format!("{} was not changed: {why}.", shown(&file)))?;
            change.made = made;
            Planned::Setting { file, text, change }
        }
        None if on => {
            let h = held(at).into_iter().find(|h| h.dir == s.dir).ok_or("It is not held any more.")?;
            Planned::Move { from: h.dir, to: h.from }
        }
        None => {
            let to = at.keeps.ok_or("Lillignode has no folder of its own to hold it in.")?.join("held");
            Planned::Move { from: s.dir.clone(), to }
        }
    };
    Ok((s, plan))
}

/// When a switch reaches a seat, and what else it touches, for the card.
fn notes(at: Seat, s: &Skill, p: &Planned, on: bool) -> (String, Vec<String>) {
    let (kind, name) = (at.kind, own_name(s));
    match p {
        Planned::Setting { .. } => (
            format!("{kind} reads this file when it starts. One that is running may go on as it is until its next start."),
            vec![
                "This file is for every project, not this one alone.".into(),
                format!("It goes by name: every {kind} skill named {name} is turned {}.", if on { "on" } else { "off" }),
            ],
        ),
        Planned::Move { from, to } => (
            format!("from {kind}'s {}. A conversation that has used the skill keeps what it read.", crate::skill_files::takes_effect(kind)),
            crate::skill_files::also_read(kind, at.folder, if on { to } else { from })
                .map(|r| format!("{r}, so this turns it {} there as well.", if on { "on" } else { "off" }))
                .into_iter()
                .collect(),
        ),
    }
}

/// The card for a switch: the file, the lines, when, and what else.
pub fn plan(at: Seat, id: &str, on: bool) -> Value {
    match planned(at, id, on) {
        Err(problem) => json!({ "problem": problem }),
        Ok((s, p)) => {
            let (when, notes) = notes(at, &s, &p, on);
            let mut card = json!({ "name": s.name, "on": on, "when": when, "notes": notes });
            match p {
                Planned::Setting { file, text, change } => {
                    card["tag"] = crate::skill_files::EVERYWHERE.into();
                    card["path"] = shown(&file).into();
                    card["lines"] = json!(change.lines(&text));
                    card["was"] = sum(text.as_bytes()).into();
                }
                Planned::Move { from, to } => {
                    card["tag"] = s.tag.into();
                    card["from"] = shown(&from).into();
                    card["to"] = shown(&to).into();
                }
            }
            card
        }
    }
}

/// Turns a skill off or on. `was` is the check of the settings file the
/// card was made from: if the file has changed since, nothing is written.
pub fn switch(at: Seat, id: &str, on: bool, was: &str) -> Value {
    let done = (|| {
        let (s, p) = planned(at, id, on)?;
        let (when, _) = notes(at, &s, &p, on);
        let (receipt, dir) = receipt_dir(&at.backups()?, &s.name)?;
        let mut kept = Kept {
            what: String::new(),
            name: s.name.clone(),
            path: s.dir.clone(),
            wrote: Vec::new(),
            change: None,
        };
        let did = match p {
            Planned::Setting { file, text, change } => {
                if sum(text.as_bytes()) != was {
                    Err(format!("{} changed since the card was shown, so nothing was written. Look at the change again.", shown(&file)))
                } else {
                    let after = change.done_to(&text);
                    kept.what = "settings".into();
                    kept.wrote = vec![(file.clone(), sum(after.as_bytes()))];
                    kept.change = Some(change);
                    keep(&dir, &kept).and_then(|()| {
                        std::fs::create_dir_all(file.parent().unwrap_or(&file))
                            .and_then(|()| crate::private::write_over(&file, &after))
                            .map_err(|e| {
                                format!("{} could not be written: {e}. It is as it was.", shown(&file))
                            })
                    })
                }
            }
            Planned::Move { from, to } if on => {
                (kept.what, kept.path) = ("back".into(), to.clone());
                keep(&dir, &kept).and_then(|()| bring_back(&from, &to))
            }
            Planned::Move { from, .. } => {
                kept.what = "held".into();
                keep(&dir, &kept).and_then(|()| hold(at, &from).map(|to| kept.path = to))
            }
        };
        if let Err(why) = did {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(why);
        }
        // A held skill's own receipt names where it is held.
        if kept.what == "held" {
            keep(&dir, &kept)?;
        }
        Ok(
            json!({ "receipt": receipt, "name": s.name, "on": on, "id": crate::skill_files::id_of(&kept.path), "when": when }),
        )
    })();
    done.unwrap_or_else(|problem: String| json!({ "problem": problem }))
}

/// Undoes a switch: the setting's one change, while the file is still what
/// was written, or the move.
pub(crate) fn undo(at: Seat, kept: &Kept) -> Result<Value, String> {
    let moved = |to: &Path| json!({ "undone": "switch", "name": kept.name, "path": shown(to), "id": crate::skill_files::id_of(to) });
    match (kept.what.as_str(), &kept.change, kept.wrote.first()) {
        ("settings", Some(change), Some((file, check))) => {
            let now = settings_text(file)?.0;
            if sum(now.as_bytes()) != *check {
                return Err(format!(
                    "{} has changed since, so nothing was undone. Use the skill's own switch.",
                    shown(file)
                ));
            }
            let back =
                Change { old: change.new.clone(), new: change.old.clone(), ..change.clone() }.done_to(&now);
            let put = if change.made {
                std::fs::remove_file(file)
            } else {
                crate::private::write_over(file, &back)
            };
            put.map_err(|e| format!("{} could not be written: {e}. Nothing was undone.", shown(file)))?;
            Ok(json!({ "undone": "switch", "name": kept.name, "path": shown(file) }))
        }
        ("held", ..) => {
            let h = held(at).into_iter().find(|h| h.dir == kept.path);
            let h = h.ok_or("It is not held any more, so there is nothing to undo.")?;
            bring_back(&h.dir, &h.from)?;
            Ok(moved(&h.from))
        }
        ("back", ..) => hold(at, &kept.path).map(|to| moved(&to)),
        _ => Err("There is no such change to undo.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill_files::{list, tests::skill, undo as undo_receipt};

    fn temp(name: &str) -> crate::Scratch {
        crate::Scratch::new(&format!("lillignode-switch-{name}"))
    }

    /// Off then on again, over a file that holds other things.
    fn off_and_on(how: Setting, before: &str) -> (String, String) {
        let off = change_for(how, before, "ship", false).expect("off").done_to(before);
        assert!(Skills::read(&off).unwrap().names_off(how).contains(&"ship".to_string()), "{off}");
        let on = change_for(how, &off, "ship", true).expect("on").done_to(&off);
        assert!(!Skills::read(&on).unwrap().names_off(how).contains(&"ship".to_string()), "{on}");
        (off, on)
    }

    #[test]
    fn one_value_is_changed_in_the_settings_file_and_the_rest_is_kept_as_it_was() {
        let key = "# mine\nmodel = \"m\" # kept\n[mcp.x]\ntoken = \"secret\"\n";
        let (off, on) = off_and_on(Setting::Codex, key);
        assert_eq!(off, format!("{key}\n[[skills.config]]\nname = \"ship\"\nenabled = false\n"));
        assert_eq!(on, off.replace("false", "true"));
        // Its own entry is used again, beside another's.
        let two = "[[skills.config]]\nname = \"ship\"\n[[skills.config]]\nname = \"tidy\"\nenabled = false\n";
        assert_eq!(
            off_and_on(Setting::Codex, two).0,
            two.replacen("\"ship\"", "\"ship\"\nenabled = false", 1)
        );
        let (off, on) = off_and_on(Setting::Grok, key);
        assert_eq!(off, format!("{key}\n[skills]\ndisabled = [\"ship\"]\n"));
        assert_eq!(on, off.replace("\"ship\"", ""));
        let listed = "[skills]\r\ndisabled = [ \"a\", \"b\" ] # two\r\n[ui]\r\nx = 1\r\n";
        let (off, on) = off_and_on(Setting::Grok, listed);
        assert_eq!((off, on.as_str()), (listed.replace("\"b\"", "\"b\", \"ship\""), listed));
        let first = "[skills]\ndisabled = [\"ship\", \"b\"]\n";
        assert_eq!(
            change_for(Setting::Grok, first, "ship", true).unwrap().done_to(first),
            "[skills]\ndisabled = [\"b\"]\n"
        );
        let headed = "[skills] # here\npaths = []\n";
        assert_eq!(
            off_and_on(Setting::Grok, headed).0,
            "[skills] # here\ndisabled = [\"ship\"]\npaths = []\n"
        );
        // A form it cannot change, or a file that is not TOML, is refused.
        assert!(change_for(Setting::Codex, "skills = { config = [] }\n", "ship", false).is_err());
        assert!(change_for(Setting::Grok, "skills = { paths = [] }\n", "ship", false).is_err());
        assert!(change_for(Setting::Codex, "token = \"secret", "ship", false)
            .is_err_and(|e| !e.contains("secret")));
    }

    #[test]
    fn a_setting_is_switched_by_the_skills_own_name_and_undone_only_while_unchanged() {
        for kind in ["Codex", "Grok Build"] {
            let (project, own, keeps) = (temp("p"), temp("o"), temp("k"));
            let at = Seat { kind, folder: &project, own: Some(&own), keeps: Some(&keeps) };
            let root = crate::skill_files::roots(kind, &project, None)[0].0.clone();
            skill(&root, "folder-name", "---\nname: \"said-name\"\n---\nShip.\n");
            let id = list(at)[0].id.clone();
            assert_eq!(called(kind, &list(at)[0]), "said-name");
            // No settings file yet: it is made, and undoing takes it away.
            let card = plan(at, &id, false);
            assert_eq!(card["tag"], "Everywhere", "{card}");
            assert!(card["notes"][0].as_str().unwrap().contains("every project"));
            let file = own.join("config.toml");
            assert!(!file.exists(), "a card writes nothing");
            let done = switch(at, &id, false, card["was"].as_str().unwrap());
            assert!(
                list(at)[0].off && std::fs::read_to_string(&file).unwrap().contains("said-name"),
                "{done}"
            );
            assert!(switch(at, &id, false, "")["problem"].as_str().unwrap().contains("already off"));
            assert_eq!(undo_receipt(at, done["receipt"].as_str().unwrap())["undone"], "switch");
            assert!(!file.exists() && !list(at)[0].off);
            // A file with a key in it: the card shows only the lines changed, and the receipt does not keep the key.
            std::fs::write(&file, "token = \"secret\"\n").unwrap();
            let card = plan(at, &id, false);
            assert!(!card.to_string().contains("secret"), "{card}");
            assert!(switch(at, &id, false, "stale")["problem"].as_str().unwrap().contains("changed since"));
            let done = switch(at, &id, false, card["was"].as_str().unwrap());
            let receipt = done["receipt"].as_str().unwrap();
            let kept =
                std::fs::read_to_string(keeps.join("backups").join(receipt).join("receipt.json")).unwrap();
            assert!(!kept.contains("secret"), "{kept}");
            let written = std::fs::read_to_string(&file).unwrap();
            std::fs::write(&file, format!("{written}x = 1\n")).unwrap();
            assert!(undo_receipt(at, receipt)["problem"].as_str().unwrap().contains("has changed"));
            std::fs::write(&file, written).unwrap();
            assert_eq!(undo_receipt(at, receipt)["undone"], "switch");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "token = \"secret\"\n");
        }
    }

    #[test]
    fn a_claude_code_skill_is_held_while_off_still_listed_and_moved_back_whole() {
        let (project, own, keeps) = (temp("p"), temp("o"), temp("k"));
        let at = Seat { kind: "Claude Code", folder: &project, own: Some(&own), keeps: Some(&keeps) };
        let root = project.join(".claude").join("skills");
        let dir = skill(&root, "ship", "Ship.\n");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts").join("run.sh"), "echo\n").unwrap();
        let id = list(at)[0].id.clone();
        let card = plan(at, &id, false);
        let note = |on: &str| {
            json!([format!(
                "Grok Build and Copilot CLI also read this folder, so this turns it {on} there as well."
            )])
        };
        assert!(card["notes"] == note("off") && dir.exists(), "{card}");
        let off = switch(at, &id, false, "");
        assert_eq!(plan(at, off["id"].as_str().unwrap(), true)["notes"], note("on"));
        assert!(!dir.exists(), "{off}");
        let listed = &list(at)[0];
        assert!(
            listed.off
                && listed.name == "ship"
                && listed.tag == "This project"
                && off["id"] == listed.id.as_str()
        );
        // Another project's seat does not list it.
        let other = temp("p2");
        assert!(list(Seat { folder: &other, ..at }).is_empty());
        // A new skill of that name is not written over.
        skill(&root, "ship", "Another.\n");
        assert!(switch(at, &listed.id, true, "")["problem"]
            .as_str()
            .unwrap()
            .contains("does not write over"));
        std::fs::remove_dir_all(&dir).unwrap();
        let on = switch(at, &listed.id, true, "");
        assert_eq!(on["id"], id.as_str(), "{on}");
        assert!(dir.join("scripts").join("run.sh").is_file() && !list(at)[0].off);
        assert_eq!(std::fs::read_dir(keeps.join("held")).unwrap().count(), 0, "nothing left held");
        // Undo of on, then of off, each moves it once.
        assert_eq!(undo_receipt(at, on["receipt"].as_str().unwrap())["undone"], "switch");
        assert!(!dir.exists());
        let held_id = list(at)[0].id.clone();
        assert!(switch(at, &held_id, true, "")["receipt"].is_string());
        let off = switch(at, &id, false, "");
        assert_eq!(undo_receipt(at, off["receipt"].as_str().unwrap())["id"], id.as_str());
        assert!(dir.join("SKILL.md").is_file());
    }

    #[test]
    fn a_move_to_another_drive_is_whole() {
        let (a, b) = (temp("a"), temp("b"));
        let dir = skill(&a, "ship", "Ship.\n");
        std::fs::create_dir_all(dir.join("more")).unwrap();
        std::fs::write(dir.join("more").join("x"), "x").unwrap();
        let to = b.join("ship");
        carry_across(&dir, &to).unwrap();
        assert!(!dir.exists() && to.join("SKILL.md").is_file() && to.join("more").join("x").is_file());
        // A box with a skill left in it is not taken away; an empty one is.
        std::fs::write(b.join(HELD_FILE), "\"x\"").unwrap();
        forget(&b);
        assert!(to.join("SKILL.md").is_file() && b.join(HELD_FILE).is_file());
        std::fs::remove_dir_all(&to).unwrap();
        forget(&b);
        assert!(!b.exists());
    }
}
