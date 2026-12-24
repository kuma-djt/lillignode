//! Windows' command interpreter looks for a program in the folder it is in
//! before it looks on PATH. Every program Lillignode starts is told not to,
//! so an agent's `.cmd` launcher does not take a program out of the project.
//! These check that the setting reaches the launcher; nothing is planted.
//!
//!   cargo test --test not_from_here

mod common;

use std::path::Path;

/// Every start in `src/` asks for the setting: as many `private::not_from_here`
/// or `private::as_an_agent` as there are programs started, file by file.
/// Agents go through `local::command_for`, checked below by running one.
#[test]
fn every_program_lillignode_starts_is_told() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut started = 0;
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        // Each file's tests come after its own code.
        let code = text.split("\n#[cfg(test)]\n").next().unwrap();
        // Each arm of a `match` that picks one program is the same start.
        let arms = code.matches("let mut c = Command::new(").count();
        let starts = code.matches("Command::new(").count() - arms + arms.min(1);
        let told = code.matches("not_from_here(&mut").count() + code.matches("as_an_agent(&mut").count();
        assert_eq!(starts, told, "{}: programs started, and starts told", path.display());
        started += starts;
    }
    assert!(started >= 12, "only {started} starts were found: this check is reading the wrong thing");
}

#[cfg(windows)]
mod a_launcher {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use crate::common::Scratch;
    use lillignode::agent::{AgentBackend, AgentEvent, AgentSpec, Size};

    /// A folder holding a harmless launcher that prints whether it was told,
    /// and the launcher.
    fn launcher(name: &str) -> (Scratch, PathBuf) {
        let dir = Scratch::new(&format!("here-{name}"));
        let file = dir.join("say.cmd");
        std::fs::write(&file, "@echo TOLD=[%NoDefaultCurrentDirectoryInExePath%]\r\n").unwrap();
        (dir, file)
    }

    /// Runs this one test again in a process of its own, without the
    /// setting: the shell that runs the checks may have it already, and the
    /// check would then pass for the wrong reason.
    fn alone(test: &str) -> bool {
        if std::env::var_os("LG_HERE_ALONE").is_some() {
            return false;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([&format!("a_launcher::{test}"), "--exact", "--nocapture"])
            .env("LG_HERE_ALONE", "1")
            .env_remove(lillignode::private::NOT_FROM_HERE)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{said}{}", String::from_utf8_lossy(&out.stderr));
        assert!(said.contains("1 passed"), "the check did not run: {said}");
        true
    }

    #[test]
    fn of_an_agent_is_told() {
        if alone("of_an_agent_is_told") {
            return;
        }
        let (_dir, file) = launcher("agent");
        let (tx, rx) = std::sync::mpsc::channel::<AgentEvent>();
        let mut agents = lillignode::local::LocalAgents::new(tx);
        let folder = file.parent().unwrap().to_path_buf();
        let spec = AgentSpec { command: file.display().to_string(), args: vec![], folder, env: vec![] };
        let id = agents.start(&spec, Size { rows: 24, cols: 80 }).unwrap();
        let mut term = lillignode::terminal::Terminal::new(24, 80);
        let end = Instant::now() + Duration::from_secs(15);
        while Instant::now() < end && !term.screen().contents().contains("TOLD=[") {
            if let Ok(AgentEvent::Output(_, bytes)) = rx.recv_timeout(Duration::from_millis(200)) {
                agents.took(bytes.len());
                let reply = term.feed(&bytes);
                if !reply.is_empty() {
                    let _ = agents.send(id, &reply);
                }
            }
        }
        let screen = term.screen().contents();
        agents.close(id);
        assert!(screen.contains("TOLD=[1]"), "{screen:?}");
    }

    #[test]
    fn the_guide_checks_is_told() {
        if alone("the_guide_checks_is_told") {
            return;
        }
        let (_dir, file) = launcher("guide");
        let said = lillignode::guide::check(&lillignode::guide::AGENTS[2], |_| Some(file.clone()), &[]);
        assert_eq!(said.installed.expect("the stand-in ran").1, "TOLD=[1]");
    }
}
