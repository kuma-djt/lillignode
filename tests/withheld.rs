//! The variables named for the Board's program and the helper are kept from
//! every agent, and so from the agents' own commands that Lillignode runs:
//! the sign-in check, the list of tool servers, and Claude Code's list of
//! background sessions.
//!
//! Each check runs stand-ins under the agents' names, with a made-up value,
//! and first shows that a stand-in would have seen it.
//!
//!   cargo test --test withheld

use std::path::{Path, PathBuf};
use std::process::Command;

const KEY: &str = "LG_TEST_SERVICE_KEY";
const ROOT: &str = "LG_TEST_WITHHELD_ROOT";

/// A folder of stand-ins that each note whether they were handed the value.
fn stand_ins(root: &Path) {
    let note = root.join("seen.txt");
    for name in ["claude", "codex", "grok"] {
        if cfg!(windows) {
            let text = format!(
                "@if defined {KEY} (echo {name} HANDED>>\"{0}\") else (echo {name} clean>>\"{0}\")\r\n@echo []\r\n",
                note.display()
            );
            std::fs::write(root.join(format!("{name}.cmd")), text).unwrap();
        } else {
            let file = root.join(name);
            let text = format!(
                "#!/bin/sh\nif [ -n \"${KEY}\" ]; then echo {name} HANDED; else echo {name} clean; fi >> \"{}\"\necho '[]'\n",
                note.display()
            );
            std::fs::write(&file, text).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
}

/// Runs this one test again in a process of its own, with the made-up value
/// set, only the stand-ins and the system's own folders on PATH, and every
/// agent's settings in a throwaway folder. In that process: the folder.
fn inside(test: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(ROOT) {
        return Some(PathBuf::from(root));
    }
    let root = std::env::temp_dir().join(format!("lg-withheld-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&root).unwrap();
    stand_ins(&root);
    let system = if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32")
    } else {
        PathBuf::from("/bin")
    };
    let out = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env(ROOT, &root)
        .env(KEY, "a-made-up-value")
        .env("PATH", std::env::join_paths([root.clone(), system]).unwrap())
        .env("CLAUDE_CONFIG_DIR", root.join("no-claude"))
        .env("CODEX_HOME", root.join("no-codex"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}{}", String::from_utf8_lossy(&out.stderr));
    assert!(said.contains("1 passed"), "the check did not run: {said}");
    None
}

/// `run` with nothing withheld hands the value over, so the stand-in can
/// tell; with it withheld, it does not.
fn kept_from(root: &Path, who: &str, run: impl Fn(&[String])) {
    let note = root.join("seen.txt");
    for (withheld, expected) in [(vec![], "HANDED"), (vec![KEY.to_string()], "clean")] {
        let _ = std::fs::remove_file(&note);
        run(&withheld);
        let seen = std::fs::read_to_string(&note).unwrap_or_default();
        assert_eq!(seen.trim(), format!("{who} {expected}"), "withheld: {withheld:?}");
    }
}

#[test]
fn the_sign_in_checks_are_not_handed_it() {
    let Some(root) = inside("the_sign_in_checks_are_not_handed_it") else { return };
    for (kind, who) in [("Claude Code", "claude"), ("Codex", "codex")] {
        kept_from(&root, who, |withheld| drop(lillignode::agent_settings::sign_in(kind, withheld)));
    }
}

#[test]
fn the_list_of_tool_servers_is_not_handed_it() {
    let Some(root) = inside("the_list_of_tool_servers_is_not_handed_it") else { return };
    kept_from(&root, "grok", |withheld| drop(lillignode::agent_settings::read_all(&root, withheld)));
}

#[test]
fn the_list_of_background_sessions_is_not_handed_it() {
    let Some(root) = inside("the_list_of_background_sessions_is_not_handed_it") else { return };
    let claude = lillignode::local::resolve_command("claude").expect("the stand-in");
    kept_from(&root, "claude", |withheld| drop(lillignode::background::ask(&claude, withheld)));
}
