//! Setting up an agent from the page: the maker's own install line, run
//! where the person can watch it, and a check that it worked.
//!
//! Lillignode runs only the install line shown (the one in `guide.rs`), only
//! when the person presses "Run it here", only one at a time per agent, and
//! never types into it: the line is given no input. Nothing here asks for,
//! reads or keeps a sign-in; the sign-in check is the agent's own status
//! command, as the terminal's guided setup runs it.

use crate::guide::{self, GuideAgent};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Output kept for the window: the last lines, each cut short.
const KEEP_LINES: usize = 300;
const LINE_CHARS: usize = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Run {
    Running,
    Finished(bool),
    Stopped,
}

struct Job {
    run: Run,
    lines: Vec<String>,
    child: Arc<Mutex<Option<Child>>>,
}

/// The installs this window has run or is running, by agent name.
pub struct Setups {
    jobs: Arc<Mutex<HashMap<&'static str, Job>>>,
    withheld: Vec<String>,
    /// For tests: run this instead of the maker's line.
    stand_in: Option<Vec<String>>,
}

impl Setups {
    pub fn new(withheld: Vec<String>) -> Self {
        Setups { jobs: Default::default(), withheld, stand_in: None }
    }

    /// A stand-in installer that is run in place of every maker's line.
    pub fn with_stand_in(mut self, argv: Vec<String>) -> Self {
        self.stand_in = Some(argv);
        self
    }

    /// What the page asks: `status`, `run`, `stop` or `check`, for one agent
    /// named as the guide names it. The answer is the whole picture.
    pub fn handle(&self, agent: &str, action: &str) -> Result<Value, String> {
        let known = guide::AGENTS
            .iter()
            .find(|a| a.name == agent)
            .ok_or_else(|| format!("{agent} is not an agent Lillignode knows how to set up."))?;
        match action {
            "status" => {}
            "run" => self.run(known)?,
            "stop" => self.stop(known),
            "check" => return Ok(self.picture(known, Some(self.check(known)))),
            other => return Err(format!("{other} is not something Lillignode does here.")),
        }
        Ok(self.picture(known, None))
    }

    fn command_of(&self, a: &GuideAgent) -> String {
        match &self.stand_in {
            Some(argv) => argv.join(" "),
            None => (if cfg!(windows) { a.install_windows } else { a.install_unix }).join("\n"),
        }
    }

    fn run(&self, a: &'static GuideAgent) -> Result<(), String> {
        let mut jobs = self.jobs.lock().map_err(|_| "Lillignode could not start it.".to_string())?;
        if jobs.get(a.name).is_some_and(|j| j.run == Run::Running) {
            return Err(format!("The install for {} is already running.", a.name));
        }
        let mut cmd = match &self.stand_in {
            Some(argv) => {
                let mut c = Command::new(&argv[0]);
                c.args(&argv[1..]);
                c
            }
            None if cfg!(windows) => {
                let mut c = Command::new("powershell.exe");
                c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &self.command_of(a)]);
                c
            }
            None => {
                let mut c = Command::new("sh");
                c.args(["-c", &self.command_of(a)]);
                c
            }
        };
        crate::private::as_an_agent(&mut cmd, &self.withheld);
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        // A group of its own, so that Stop ends what the install started too.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let child_slot = Arc::new(Mutex::new(None));
        let mut job = Job { run: Run::Running, lines: Vec::new(), child: child_slot.clone() };
        match cmd.spawn() {
            Err(e) => {
                job.run = Run::Finished(false);
                job.lines.push(format!("It would not run: {e}"));
                jobs.insert(a.name, job);
                return Ok(());
            }
            Ok(mut child) => {
                let out = child.stdout.take().expect("piped");
                let err = child.stderr.take().expect("piped");
                *child_slot.lock().expect("fresh") = Some(child);
                jobs.insert(a.name, job);
                let name = a.name;
                let mut readers = Vec::new();
                for source in [Box::new(out) as Box<dyn std::io::Read + Send>, Box::new(err)] {
                    let jobs = self.jobs.clone();
                    readers.push(std::thread::spawn(move || {
                        for line in BufReader::new(source).lines().map_while(Result::ok) {
                            let line: String = line.trim_end().chars().take(LINE_CHARS).collect();
                            if line.is_empty() {
                                continue;
                            }
                            if let Ok(mut jobs) = jobs.lock() {
                                if let Some(j) = jobs.get_mut(name) {
                                    j.lines.push(line);
                                    let over = j.lines.len().saturating_sub(KEEP_LINES);
                                    j.lines.drain(..over);
                                }
                            }
                        }
                    }));
                }
                let jobs = self.jobs.clone();
                std::thread::spawn(move || {
                    let ok = loop {
                        let done = match child_slot.lock() {
                            Ok(mut slot) => match slot.as_mut() {
                                Some(c) => c.try_wait().ok().flatten().map(|s| s.success()),
                                None => break None, // stopped: its state is already said
                            },
                            Err(_) => break None,
                        };
                        if let Some(ok) = done {
                            break Some(ok);
                        }
                        std::thread::sleep(Duration::from_millis(40));
                    };
                    for r in readers {
                        let _ = r.join();
                    }
                    if let (Some(ok), Ok(mut jobs)) = (ok, jobs.lock()) {
                        if let Some(j) = jobs.get_mut(name) {
                            if j.run == Run::Running {
                                j.run = Run::Finished(ok);
                            }
                        }
                    }
                });
            }
        }
        Ok(())
    }

    fn stop(&self, a: &GuideAgent) {
        let Ok(mut jobs) = self.jobs.lock() else { return };
        if let Some(j) = jobs.get_mut(a.name).filter(|j| j.run == Run::Running) {
            if let Ok(mut slot) = j.child.lock() {
                if let Some(mut c) = slot.take() {
                    crate::agent_settings::stop_tree(&mut c);
                }
            }
            j.run = Run::Stopped;
            j.lines.push("Stopped by you.".into());
        }
    }

    /// Looks again as a new terminal would, then asks the agent's own
    /// commands: is it there, and is it signed in.
    fn check(&self, a: &GuideAgent) -> Value {
        crate::local::read_path_again();
        let c = guide::check(
            a,
            |command| crate::local::resolve_command(command).filter(|p| crate::local::can_run(p)),
            &self.withheld,
        );
        let installed = match &c.installed {
            Ok((path, said)) => json!({ "found": true, "version": said, "path": path.display().to_string() }),
            Err(why) => json!({ "found": false, "why": why }),
        };
        let signed_in = match &c.signed_in {
            None => Value::Null,
            Some(Ok(())) => json!({ "ok": true }),
            Some(Err(said)) => json!({ "ok": false, "said": said }),
        };
        json!({ "installed": installed, "signed_in": signed_in })
    }

    fn picture(&self, a: &GuideAgent, checked: Option<Value>) -> Value {
        let (state, lines) = match self.jobs.lock() {
            Ok(jobs) => match jobs.get(a.name) {
                Some(j) => (
                    match j.run {
                        Run::Running => "running",
                        Run::Finished(true) => "finished",
                        Run::Finished(false) => "failed",
                        Run::Stopped => "stopped",
                    },
                    j.lines.clone(),
                ),
                None => ("idle", Vec::new()),
            },
            Err(_) => ("idle", Vec::new()),
        };
        let sign_in_command = a.check_signed_in.map(|args| format!("{} {}", a.command, args.join(" ")));
        json!({
            "agent": a.name,
            "command": self.command_of(a),
            "state": state,
            "lines": lines,
            "sign_in": a.sign_in.join(" "),
            "sign_in_command": sign_in_command,
            "checked": checked,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stand_in(script: &str) -> Setups {
        let argv = if cfg!(windows) {
            vec!["cmd".into(), "/C".into(), script.into()]
        } else {
            vec!["sh".into(), "-c".into(), script.into()]
        };
        Setups::new(Vec::new()).with_stand_in(argv)
    }

    fn until(s: &Setups, want: &str) -> Value {
        for _ in 0..200 {
            let v = s.handle("Codex", "status").unwrap();
            if v["state"] == want {
                return v;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("never reached {want}");
    }

    #[test]
    fn a_stand_in_install_runs_in_view_and_finishes() {
        let s = stand_in("echo added 1 package");
        assert_eq!(s.handle("Codex", "status").unwrap()["state"], "idle");
        let shown = s.handle("Codex", "run").unwrap();
        assert!(shown["command"].as_str().unwrap().contains("added 1 package"), "the exact command is shown");
        let v = until(&s, "finished");
        assert!(v["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().contains("added 1 package")));
    }

    #[test]
    fn a_failing_install_says_failed_and_a_running_one_can_be_stopped() {
        let bad = stand_in("exit 3");
        bad.handle("Codex", "run").unwrap();
        until(&bad, "failed");
        let slow = if cfg!(windows) { stand_in("ping -n 30 127.0.0.1") } else { stand_in("sleep 30") };
        slow.handle("Codex", "run").unwrap();
        assert!(slow.handle("Codex", "run").is_err(), "one at a time");
        slow.handle("Codex", "stop").unwrap();
        assert_eq!(until(&slow, "stopped")["state"], "stopped");
    }

    #[test]
    fn only_known_agents_and_known_actions() {
        let s = stand_in("echo x");
        assert!(s.handle("Rm", "run").is_err());
        assert!(s.handle("Codex", "format").is_err());
    }

    #[test]
    fn a_stand_in_that_will_not_start_is_told_so() {
        let s = Setups::new(Vec::new()).with_stand_in(vec!["definitely-not-a-program-here".into()]);
        s.handle("Codex", "run").unwrap();
        let v = s.handle("Codex", "status").unwrap();
        assert_eq!(v["state"], "failed");
        assert!(v["lines"][0].as_str().unwrap().contains("would not run"));
    }
}
