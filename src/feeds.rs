//! Feeds: numbers an agent or a script saves for a mod to show.
//!
//! A feed is one small JSON file under `feeds` in the folder Lillignode
//! saves in. Whoever writes it holds the sign-in to wherever the numbers
//! come from. Lillignode holds none: it reads the file and hands it to the
//! mods the person allowed to have it. `docs/mods.md` says how one is written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FOLDER: &str = "feeds";
/// The most of one feed that is read, and the most feeds at a time.
const MOST_BYTES: u64 = 256 * 1024;
const MOST_FEEDS: usize = 64;
/// A file saved this recently may still be being written, so what is wrong
/// with it is not told yet.
const STILL_WRITING: Duration = Duration::from_secs(3);
/// How far ahead of this computer's clock a feed's time may be, in milliseconds.
const AHEAD: u64 = 10 * 60 * 1000;

/// One feed, as its file has it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    /// Where the numbers come from, in a word or two.
    from: String,
    /// When they were read there: a time such as `2026-01-31T15:04:05Z` in
    /// the file, and milliseconds since 1970 to a mod.
    at: Value,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    made_up: bool,
    /// What went wrong the last time whoever writes it tried, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
    #[serde(default)]
    data: Value,
}

pub struct Feeds {
    folder: PathBuf,
    /// The last of each that could be used, shown while a newer one cannot be.
    good: Mutex<BTreeMap<String, Feed>>,
}

/// Whether the feed `name` is one that `asked` names: itself, or every name
/// that starts as it does where it ends in `*`.
fn is_asked(asked: &str, name: &str) -> bool {
    asked.strip_suffix('*').map_or(asked == name, |start| name.starts_with(start))
}

/// Whether `asked` can name feeds: a feed's name, or the start of one up to a hyphen, then `*`.
pub fn can_be_asked(asked: &str) -> bool {
    crate::mods::is_a_name(asked.strip_suffix("-*").unwrap_or(asked))
}

fn read_feed(path: &Path, now: u64) -> Result<Feed, String> {
    let about = std::fs::symlink_metadata(path).map_err(|e| format!("It could not be read ({e})."))?;
    if !about.is_file() {
        return Err("It is not a plain file.".into());
    }
    if about.len() > MOST_BYTES {
        return Err(format!("It is over {} KB.", MOST_BYTES / 1024));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("It could not be read ({e})."))?;
    let mut feed: Feed = serde_json::from_str(&text).map_err(|e| format!("It is not a feed: {e}."))?;
    let at = feed
        .at
        .as_str()
        .filter(|at| at.is_ascii())
        .and_then(crate::hub::rfc3339)
        .map(|seconds| seconds * 1000);
    let at = at.ok_or("\"at\" has to be a time such as 2026-01-31T15:04:05Z.")?;
    if at > now + AHEAD {
        return Err("\"at\" is a time that has not come yet.".into());
    }
    feed.at = json!(at);
    Ok(feed)
}

impl Feeds {
    pub fn new(folder: &Path) -> Self {
        Feeds { folder: folder.join(FOLDER), good: Mutex::default() }
    }

    /// Makes the folder feeds are saved in, for a mod that was just allowed some.
    pub fn make_room(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.folder)
            .map_err(|e| format!("The folder for its feeds could not be made ({e})."))
    }

    /// The feeds here that `asked` names. One that cannot be used is given as
    /// it last could be, with what is wrong in `problem`.
    pub fn read(&self, asked: &[String]) -> Value {
        let mut names: Vec<String> = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.strip_suffix(".json").map(str::to_string))
            .filter(|name| crate::mods::is_a_name(name) && asked.iter().any(|a| is_asked(a, name)))
            .collect();
        names.sort();
        let left_out = names.len().saturating_sub(MOST_FEEDS);
        names.truncate(MOST_FEEDS);

        let now = SystemTime::now();
        let since_1970 = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        let mut good = self.good.lock().unwrap_or_else(|p| p.into_inner());
        good.retain(|name, _| names.contains(name));
        let mut feeds = serde_json::Map::new();
        for name in names {
            let path = self.folder.join(format!("{name}.json"));
            let feed = match read_feed(&path, since_1970) {
                Ok(feed) => {
                    good.insert(name.clone(), feed.clone());
                    json!(feed)
                }
                Err(why) => {
                    let saved = std::fs::symlink_metadata(&path).and_then(|about| about.modified());
                    let writing =
                        saved.is_ok_and(|at| now.duration_since(at).unwrap_or_default() < STILL_WRITING);
                    match (good.get(&name), writing) {
                        (Some(before), true) => json!(before),
                        (None, true) => continue,
                        (Some(before), false) => json!(Feed {
                            problem: Some(format!(
                                "{name}.json cannot be used, so this is from before. {why}"
                            )),
                            ..before.clone()
                        }),
                        (None, false) => {
                            json!({ "from": "", "at": null, "data": null, "problem": format!("{name}.json cannot be used. {why}") })
                        }
                    }
                }
            };
            feeds.insert(name, feed);
        }
        json!({
            "folder": crate::agent_settings::shown_path(&self.folder),
            "feeds": feeds,
            "problem": (left_out > 0).then(|| format!("Only the first {MOST_FEEDS} feeds are read. {left_out} more are left out.")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feeds(name: &str) -> (PathBuf, Feeds) {
        let folder = std::env::temp_dir().join(format!("lillignode-feeds-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let feeds = Feeds::new(&folder);
        feeds.make_room().unwrap();
        (folder, feeds)
    }

    /// Saves a feed as it was some time ago, so that it is not taken for one still being written.
    fn save(feeds: &Feeds, name: &str, text: &str) {
        let path = feeds.folder.join(name);
        std::fs::write(&path, text).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - STILL_WRITING * 2).unwrap();
    }

    const GOOD: &str = r#"{"from":"A bank","at":"2026-01-31T15:04:05Z","data":{"n":1}}"#;

    #[test]
    fn a_mod_gets_only_the_feeds_it_names() {
        let (folder, feeds) = feeds("names");
        for name in ["desk-a.json", "desk-b.json", "desktop.json", "other.json", "Desk-c.json", "desk-d.txt"]
        {
            save(&feeds, name, GOOD);
        }
        let got = |asked: &str| {
            let read = feeds.read(&[asked.to_string()]);
            read["feeds"].as_object().unwrap().keys().cloned().collect::<Vec<_>>()
        };
        assert_eq!(got("desk-*"), ["desk-a", "desk-b"]);
        assert_eq!(got("other"), ["other"]);
        assert!(feeds.read(&[])["feeds"].as_object().unwrap().is_empty());
        assert!(can_be_asked("desk-*") && can_be_asked("other"));
        for wide in ["*", "-*", "desk*", "../*", "a/b", "", "desk-*-*"] {
            assert!(!can_be_asked(wide), "{wide}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn one_that_cannot_be_used_keeps_the_last_that_could() {
        let (folder, feeds) = feeds("kept");
        let read = || feeds.read(&["desk".to_string()])["feeds"]["desk"].clone();
        save(&feeds, "desk.json", GOOD);
        let first = read();
        assert_eq!((&first["at"], &first["data"]["n"]), (&json!(1_769_871_845_000_u64), &json!(1)));

        let big = format!(r#"{{"from":"A","at":"2026-01-31T15:04:05Z","data":"{}"}}"#, "x".repeat(300_000));
        for (bad, why) in [
            ("{\"from\":", "not a feed"),
            (r#"{"from":"A","at":1769871845,"data":2}"#, "a time such as"),
            (r#"{"from":"A","at":"2026-01-31T15:04:05é0123","data":2}"#, "a time such as"),
            (r#"{"from":"A","at":"2999-01-01T00:00:00Z","data":2}"#, "not come yet"),
            (r#"{"from":"A","at":"2026-01-31T15:04:05Z","date":2}"#, "unknown field"),
            (&big, "over 256 KB"),
        ] {
            save(&feeds, "desk.json", bad);
            let now = read();
            assert_eq!((&now["data"]["n"], &now["at"]), (&json!(1), &first["at"]), "{why}");
            assert!(now["problem"].as_str().unwrap().contains(why), "{why}: {now}");
        }
        // Half written a moment ago: nothing is said yet.
        std::fs::write(feeds.folder.join("desk.json"), "{").unwrap();
        assert_eq!(read(), first);
        // Taken away, it is gone. Bad from the start, it has no numbers.
        std::fs::remove_file(feeds.folder.join("desk.json")).unwrap();
        assert!(read().is_null());
        save(&feeds, "desk.json", "{");
        assert!(read()["data"].is_null() && read()["problem"].is_string());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_not_followed() {
        let (folder, feeds) = feeds("link");
        std::fs::write(folder.join("secret.json"), GOOD).unwrap();
        std::os::unix::fs::symlink(folder.join("secret.json"), feeds.folder.join("desk.json")).unwrap();
        let read = feeds.read(&["desk".to_string()]);
        assert!(read["feeds"]["desk"]["data"].is_null(), "{read}");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
