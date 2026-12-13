//! A PATH entry that is not a full path (an empty one from a doubled or
//! trailing separator, or ".") would mean the current folder. Programs are
//! not looked for there.

mod common;

use common::Scratch;

#[test]
fn an_empty_or_relative_path_entry_does_not_find_programs_in_the_current_folder() {
    if std::env::var_os("LG_PATH_CHILD").is_some() {
        println!("FOUND={:?}", lillignode::local::resolve_command("lg-path-tool"));
        return;
    }
    let dir = Scratch::new("path");
    let (tool, system) = if cfg!(windows) {
        ("lg-path-tool.cmd", std::env::var("SystemRoot").unwrap())
    } else {
        ("lg-path-tool", "/usr/bin".to_string())
    };
    std::fs::write(dir.join(tool), if cfg!(windows) { "@rem does nothing\r\n" } else { "#!/bin/sh\n" })
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join(tool), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let sep = if cfg!(windows) { ";" } else { ":" };
    for path in [format!("{system}{sep}{sep}"), format!(".{sep}{system}")] {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["an_empty_or_relative_path_entry", "--nocapture"])
            .env("LG_PATH_CHILD", "1")
            .env("PATH", &path)
            .current_dir(&*dir)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(said.contains("FOUND="), "{said}");
        assert!(
            said.contains("FOUND=None"),
            "with PATH {path:?}, a program was taken from the current folder: {said}"
        );
    }
}
