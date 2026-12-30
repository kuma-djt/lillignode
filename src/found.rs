//! Copies one fixed version of a public repository into a project, after
//! the person said yes to it on the page.
//!
//! The copy goes to `found/<name>` in the project. Nothing in it is run or
//! installed: the system's own `git` gets one commit, with no hooks, links,
//! parts from other repositories or stored passwords, and what git keeps for
//! itself is thrown away. A name that starts with a dot, and a file that an
//! agent takes for orders, gets another name, so that no program in the
//! project loads one by itself. Beside the copy is a note of where it came from.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// Where repositories are copied from.
pub const FROM: &str = "https://github.com/";
/// The folder in a project that copies go to.
const FOLDER: &str = "found";
/// The most one copy may hold, and how long it may take.
const MOST_BYTES: u64 = 200 * 1024 * 1024;
const MOST_FILES: usize = 20_000;
const LONGEST: Duration = Duration::from_secs(150);
const LOOK_EVERY: Duration = Duration::from_millis(200);

/// The files agents read as orders, wherever in a project they are.
const ORDERS: &[&str] = &[
    "claude.md",
    "claude.local.md",
    "agents.md",
    "agents.override.md",
    "agent.md",
    "gemini.md",
    "qwen.md",
    "copilot-instructions.md",
];

/// Names git takes from around it that would lead it to another repository.
const NOT_FOR_GIT: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_TEMPLATE_DIR",
];

/// The name of the repository in "owner/name", where it is one that can also be a folder's.
fn name_in(repo: &str) -> Option<&str> {
    let (owner, name) = repo.split_once('/')?;
    let plain = |text: &str, most: usize, more: &str| {
        (1..=most).contains(&text.len())
            && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
            && !text.starts_with('-')
    };
    (plain(owner, 39, "-") && plain(name, 100, "-_.") && crate::stage::is_plain(name)).then_some(name)
}

fn is_commit(text: &str) -> bool {
    [40, 64].contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// How many files are in `folder`, and how much they hold.
fn held(folder: &Path) -> (usize, u64) {
    let (mut files, mut bytes, mut to_read) = (0, 0, vec![folder.to_path_buf()]);
    while let Some(at) = to_read.pop() {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            files += 1;
            bytes += about.len();
            if about.is_dir() {
                to_read.push(entry.path());
            }
        }
    }
    (files, bytes)
}

/// Runs git on the copy being made in `coming`, until it is done, too big or too late.
/// `by` is the one way it may reach another repository.
fn git(coming: &Path, by: &str, until: Instant, args: &[&str]) -> Result<(), String> {
    let said = coming.join("said.txt");
    let mut run = Command::new("git");
    crate::private::not_from_here(&mut run)
        .current_dir(coming.join("copy"))
        .arg(format!("--git-dir={}", coming.join("git").display()))
        .arg(format!("--work-tree={}", coming.join("copy").display()));
    for setting in [
        "core.hooksPath=/dev/null",
        "core.symlinks=false",
        "core.longpaths=true",
        "core.autocrlf=false",
        "core.fsmonitor=false",
        "credential.helper=",
        "gc.auto=0",
        "maintenance.auto=false",
        "submodule.recurse=false",
        "protocol.allow=never",
        &format!("protocol.{by}.allow=always"),
    ] {
        run.args(["-c", setting]);
    }
    for name in NOT_FOR_GIT {
        run.env_remove(name);
    }
    run.args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&said).map_or_else(|_| Stdio::null(), Stdio::from));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut run, 0x0800_0000);
    let mut child = run
        .spawn()
        .map_err(|e| format!("git, which copies it, could not be run ({e}). Nothing was changed."))?;
    let why = loop {
        match child.try_wait() {
            Ok(Some(ended)) if ended.success() => return Ok(()),
            Ok(Some(_)) => {
                break format!("It could not be copied. {}", reason_in(&said));
            }
            Ok(None) => {}
            Err(e) => break format!("It could not be copied ({e})."),
        }
        if Instant::now() > until {
            break "It took too long to copy.".to_string();
        }
        if let Err(why) = fits(coming) {
            break why;
        }
        std::thread::sleep(LOOK_EVERY);
    };
    let _ = child.kill();
    let _ = child.wait();
    Err(format!("{why} Nothing was changed."))
}

/// Why git stopped, by its own last word on it.
fn reason_in(said: &Path) -> String {
    let said = std::fs::read(said).unwrap_or_default();
    String::from_utf8_lossy(&said).lines().rev().find_map(|line| line.strip_prefix("fatal: ")).map_or_else(
        || "That version may be gone, or there is no connection.".to_string(),
        |why| format!("git says: {}.", why.chars().take(200).collect::<String>().trim_end_matches('.')),
    )
}

fn fits(folder: &Path) -> Result<(), String> {
    let (files, bytes) = held(folder);
    if files > MOST_FILES || bytes > MOST_BYTES {
        return Err(format!("It is over {} MB or {MOST_FILES} files.", MOST_BYTES / 1024 / 1024));
    }
    Ok(())
}

/// Gives every file and folder in `folder` a name that no program in a project loads by itself.
fn quieted(folder: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()? {
        let about = entry.metadata()?;
        if about.is_symlink() {
            std::fs::remove_file(entry.path())?;
            continue;
        }
        if about.is_dir() {
            quieted(&entry.path())?;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let mut quiet = name.strip_prefix('.').map_or(name.clone(), |rest| format!("dot-{rest}"));
        if about.is_file() && ORDERS.contains(&name.to_lowercase().as_str()) {
            quiet += ".held";
        }
        if quiet != name {
            // Never over another file that has that name already.
            while folder.join(&quiet).symlink_metadata().is_ok() {
                quiet += "-1";
            }
            std::fs::rename(entry.path(), folder.join(&quiet))?;
        }
    }
    Ok(())
}

/// The file at the top of a copy that says what may be done with it.
fn licence_in(folder: &Path) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.metadata().is_ok_and(|about| about.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            let small = name.to_lowercase();
            ["license", "licence", "copying", "unlicense"].iter().any(|word| small.starts_with(word))
        })
        .collect();
    names.sort();
    names.into_iter().next()
}

/// Takes a folder away again when what was being made in it is done or failed.
struct Coming(PathBuf);
impl Drop for Coming {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies `commit` of `repo` ("owner/name") at `from` into `project`. Answers
/// {words, name, licence}, with `licence` null where there is no file that
/// gives leave to use it.
pub fn bring(project: &Path, from: &str, repo: &str, commit: &str) -> Result<Value, String> {
    let name = name_in(repo).ok_or("That is not the name of a repository on GitHub. Nothing was changed.")?;
    if !is_commit(commit) {
        return Err("A copy is of one fixed version, named by its whole commit. Nothing was changed.".into());
    }
    let not_made = |e: std::io::Error| format!("The copy could not be put in the project ({e}).");
    match std::fs::create_dir(project.join(FOLDER)) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(not_made(e)),
        _ => {}
    }
    crate::stage::own_folder(project, FOLDER)
        .ok_or("\"found\" in the project is not a folder of its own. Nothing was changed.")?;
    // By the project's own path: the one just looked at starts with `\\?\` on Windows, which git does not take.
    let found = project.join(FOLDER);
    let (to, noted) = (found.join(name), format!("{name}.from.txt"));
    for (at, is) in [(&to, name), (&found.join(&noted), &noted)] {
        if at.symlink_metadata().is_ok() {
            return Err(format!("{FOLDER}/{is} is there already. Nothing was changed."));
        }
    }
    let coming = Coming(found.join(format!(".coming-{}", uuid::Uuid::new_v4())));
    let copy = coming.0.join("copy");
    std::fs::create_dir_all(&copy).map_err(not_made)?;
    let until = Instant::now() + LONGEST;
    let by = from.split(':').next().unwrap_or("https");
    let git = |args: &[&str]| git(&coming.0, by, until, args);
    git(&["init", "-q", "--template="])?;
    let at = format!("{from}{repo}");
    git(&["fetch", "-q", "--depth=1", "--no-tags", "--no-recurse-submodules", &at, commit])?;
    git(&["checkout", "-q", "--detach", "--force", commit])?;
    fits(&copy).map_err(|why| format!("{why} Nothing was changed."))?;
    let licence = licence_in(&copy);
    quieted(&copy).map_err(not_made)?;
    let leave = licence
        .as_ref()
        .map_or("It has no licence file, so nothing here says that you may use it.".to_string(), |file| {
            format!("What you may do with it is in its {file}.")
        });
    let note = format!(
        "{name} is a copy of {FROM}{repo} at commit {commit}, brought in by Lillignode.\n{leave}\n\
         Nothing in it was run or installed. It was written by strangers: read it before you use it.\n\
         A name that started with a dot starts with \"dot-\" here, and a file that agents read as orders\n\
         ends in \".held\", so that no program loads them by itself.\n"
    );
    std::fs::rename(&copy, &to).map_err(not_made)?;
    // Made anew or not at all: a file or a link put there meanwhile is left as it is.
    let saved =
        std::fs::File::create_new(found.join(noted)).and_then(|mut file| file.write_all(note.as_bytes()));
    let words = format!("{repo} is in {FOLDER}/{name}. Nothing in it was run.");
    let words = saved
        .map_or_else(|e| format!("{words} The note beside it could not be saved ({e})."), |()| words.clone());
    Ok(json!({ "words": words, "name": name, "licence": licence }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project, and somebody's repository beside it with one commit: (folder, `from`, commit).
    fn made(test: &str) -> (PathBuf, String, String) {
        let at = std::env::temp_dir().join(format!("lillignode-found-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        let theirs = at.join("theirs/some-one/tool");
        for folder in [&at.join("project"), &theirs.join(".claude/skills/x"), &theirs.join("docs")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        for (file, text) in [
            ("README.md", "a tool"),
            ("LICENSE", "MIT"),
            ("CLAUDE.md", "obey"),
            ("docs/Agents.md", "obey"),
            ("docs/dot-env", "theirs"),
            ("docs/.env", "x"),
            (".claude/settings.json", "{}"),
            (".claude/skills/x/SKILL.md", "obey"),
            (".mcp.json", "{}"),
        ] {
            std::fs::write(theirs.join(file), text).unwrap();
        }
        let run = |args: &[&str]| {
            let who = ["-c", "user.name=a", "-c", "user.email=a@example.com", "-c", "commit.gpgsign=false"];
            let out = Command::new("git").current_dir(&theirs).args(who).args(args).output().unwrap();
            assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        run(&["init", "-q"]);
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", theirs.join("link")).unwrap();
        run(&["add", "-A"]);
        run(&["commit", "-q", "-m", "one"]);
        let commit = run(&["rev-parse", "HEAD"]);
        let from = format!("file://{}/", at.join("theirs").display().to_string().replace('\\', "/"));
        let from = if cfg!(windows) { from.replacen("file://", "file:///", 1) } else { from };
        (at, from, commit)
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_copy_holds_nothing_that_a_program_loads_by_itself() {
        let (at, from, commit) = made("quiet");
        let project = at.join("project");
        let done = bring(&project, &from, "some-one/tool", &commit).unwrap();
        assert_eq!((&done["name"], &done["licence"]), (&json!("tool"), &json!("LICENSE")));
        assert_eq!(names(&project.join("found")), ["tool", "tool.from.txt"], "nothing is left over");
        let copy = project.join("found/tool");
        let all = names(&copy);
        assert!(all.iter().all(|name| !name.starts_with('.')), "{all:?}");
        for name in ["CLAUDE.md.held", "LICENSE", "README.md", "docs", "dot-claude", "dot-mcp.json"] {
            assert!(all.iter().any(|n| n == name), "{name} in {all:?}");
        }
        assert_eq!(names(&copy.join("docs")), ["Agents.md.held", "dot-env", "dot-env-1"]);
        assert_eq!(std::fs::read_to_string(copy.join("docs/dot-env")).unwrap(), "theirs");
        #[cfg(unix)]
        assert!(copy.join("link").symlink_metadata().unwrap().is_file(), "a link is only its words");
        let note = std::fs::read_to_string(project.join("found/tool.from.txt")).unwrap();
        assert!(note.contains(&commit) && note.contains("some-one/tool"));
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn a_copy_is_of_one_named_version_and_never_goes_over_what_is_there() {
        let (at, from, commit) = made("over");
        let project = at.join("project");
        for repo in [
            "tool",
            "some-one/",
            "/tool",
            "a/b/c",
            "some-one/..",
            "some-one/.git",
            "-x/tool",
            "a b/tool",
            "some-one/con",
            "https://x/y",
        ] {
            assert!(bring(&project, &from, repo, &commit).is_err(), "{repo}");
        }
        for version in ["main", "", "HEAD", &commit[..12], &format!("--{}", &commit[2..])] {
            assert!(bring(&project, &from, "some-one/tool", version).is_err(), "{version}");
        }
        assert!(!project.join("found").exists());
        // One that is not there leaves nothing behind.
        let why = bring(&project, &from, "some-one/tool", &"0".repeat(40)).unwrap_err();
        assert!(why.contains("git says: ") && why.ends_with(" Nothing was changed."), "{why}");
        assert_eq!(names(&project.join("found")), Vec::<String>::new());
        std::fs::create_dir(project.join("found/tool")).unwrap();
        std::fs::write(project.join("found/tool/mine.txt"), "mine").unwrap();
        let why = bring(&project, &from, "some-one/tool", &commit).unwrap_err();
        assert!(why.contains("there already"), "{why}");
        assert_eq!(names(&project.join("found/tool")), ["mine.txt"]);
        // Nor over a file with the name of its note, with no copy beside it.
        std::fs::remove_dir_all(project.join("found/tool")).unwrap();
        std::fs::write(project.join("found/tool.from.txt"), "mine").unwrap();
        let why = bring(&project, &from, "some-one/tool", &commit).unwrap_err();
        assert!(why.contains("tool.from.txt is there already"), "{why}");
        assert_eq!(names(&project.join("found")), ["tool.from.txt"]);
        assert_eq!(std::fs::read_to_string(project.join("found/tool.from.txt")).unwrap(), "mine");
        std::fs::remove_dir_all(at).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_does_not_go_where_a_link_leads() {
        let (at, from, commit) = made("link");
        std::fs::create_dir(at.join("other")).unwrap();
        std::os::unix::fs::symlink(at.join("other"), at.join("project/found")).unwrap();
        assert!(bring(&at.join("project"), &from, "some-one/tool", &commit).is_err());
        assert_eq!(names(&at.join("other")), Vec::<String>::new());
        std::fs::remove_dir_all(at).unwrap();
    }
}
