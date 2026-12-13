//! Claude Code under its own supervisor. Off unless `"claude_supervisor":
//! true`.
//!
//! Claude Code can run a session in the background, kept alive by a
//! service of its own (`claude --bg`), and show it in any terminal
//! (`claude attach <id>`). With this on, a Claude Code agent is started
//! that way: Lillignode starts it with `--bg` and a name of its own, reads
//! its id back from Claude Code's own list by that name (never from what
//! `--bg` prints), saves the id with the agent, and runs `claude attach
//! <id>` in the agent's place. Quitting Lillignode ends only the attach;
//! the session goes on. Starting again attaches again. Closing the agent
//! (x) asks Claude Code to stop it.
//!
//! Claude Code calls this a research preview. What Claude Code's docs say
//! of a restart of the machine: sessions stop, and within 48 hours can be
//! started again from their saved conversation.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::background::{ask, BgState, Reading};

/// What a saved agent holds while it runs under Claude Code's supervisor:
/// the session's id, and the name Lillignode gave it.
pub const SESSION: &str = "claude_session";

/// How long `claude --bg` may take to say it has started.
const START_WITHIN: Duration = Duration::from_secs(30);

/// How long the new session may take to appear in Claude Code's list.
const LISTED_WITHIN: Duration = Duration::from_secs(20);

/// Where Claude Code is, and what no session it starts is given.
#[derive(Clone, Debug)]
pub struct Supervisor {
    /// The `claude` Lillignode asks for its list and to stop a session.
    pub program: PathBuf,
    /// Environment variables no agent is given.
    pub withheld: Vec<String>,
}

/// Whether text from the workspace file can be a session's id: letters,
/// digits, `-` and `_`, at most 64, not starting with `-` (it would be read
/// as an option). Anything else is never passed to Claude Code.
pub fn good_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('-')
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A name for a new session: Lillignode's, and new each time.
pub fn new_name() -> String {
    format!("lillignode-{}", &uuid::Uuid::new_v4().simple().to_string()[..8])
}

impl Supervisor {
    fn command(&self, program: &Path) -> Command {
        let mut cmd = Command::new(program);
        crate::private::not_from_here(&mut cmd);
        for name in &self.withheld {
            cmd.env_remove(name);
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        cmd
    }

    /// Starts a session in the background with these arguments, in this
    /// folder, under `name`, and gives back its id, read from Claude Code's
    /// own list by that name.
    pub fn start(&self, command: &str, args: &[String], folder: &Path, name: &str) -> Result<String, String> {
        let program = crate::local::resolve_command(command)
            .ok_or_else(|| format!("\"{command}\" is not installed or not on PATH"))?;
        let mut cmd = self.command(&program);
        cmd.arg("--bg").arg("--name").arg(name).args(args).current_dir(folder);
        let mut child =
            cmd.spawn().map_err(|e| format!("Claude Code would not start in the background ({e})"))?;
        let end = Instant::now() + START_WITHIN;
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return Err("Claude Code would not start the session in the background".into()),
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = child.kill();
                    self.stop_by_name_later(name);
                    return Err("Claude Code did not say it had started the session".into());
                }
            }
        }
        let end = Instant::now() + LISTED_WITHIN;
        while Instant::now() < end {
            if let Reading::Sessions(sessions) = ask(&self.program, &self.withheld) {
                // Names are not promised unique: only one with this name is taken.
                let found: Vec<_> = sessions.iter().filter(|s| s.name.as_deref() == Some(name)).collect();
                if let [one] = found.as_slice() {
                    return Ok(one.id.clone());
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        self.stop_by_name_later(name);
        Err("the session was started, but Claude Code's list did not show it; it is stopped if it appears"
            .into())
    }

    /// A session Lillignode started and could not take on is not left
    /// running with nobody holding it: looked for by its name for a minute,
    /// and stopped if it appears (only if exactly one has that name).
    fn stop_by_name_later(&self, name: &str) {
        let (me, name) = (self.clone(), name.to_string());
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(60);
            while Instant::now() < end {
                if let Reading::Sessions(sessions) = ask(&me.program, &me.withheld) {
                    let found: Vec<_> =
                        sessions.iter().filter(|s| s.name.as_deref() == Some(name.as_str())).collect();
                    if let [one] = found.as_slice() {
                        me.stop(&one.id);
                        return;
                    }
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });
    }

    /// Whether Claude Code's list still has this session, in a state it can
    /// be attached to. Unknown (the list cannot be read) counts as there:
    /// attaching then says what is wrong itself.
    pub fn still_there(&self, id: &str) -> Option<bool> {
        match ask(&self.program, &self.withheld) {
            Reading::Sessions(sessions) => {
                Some(sessions.iter().any(|s| s.id == id && !matches!(s.state, BgState::Stopped)))
            }
            Reading::Unknown(_) => None,
        }
    }

    /// Asks Claude Code to stop a session, and does not wait for it.
    pub fn stop(&self, id: &str) {
        if !good_id(id) {
            return;
        }
        let mut cmd = self.command(&self.program);
        cmd.arg("stop").arg(id);
        if let Ok(mut child) = cmd.spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_lillignodes_and_new_each_time() {
        let (a, b) = (new_name(), new_name());
        assert!(a.starts_with("lillignode-") && a.len() == "lillignode-".len() + 8);
        assert_ne!(a, b);
    }

    #[test]
    fn a_claude_that_is_not_there_is_said() {
        let s = Supervisor { program: PathBuf::from("not-there-anywhere"), withheld: Vec::new() };
        let why = s.start("not-there-anywhere", &[], Path::new("."), "x").unwrap_err();
        assert!(why.contains("not installed"), "{why}");
        assert_eq!(s.still_there("abc"), None, "a list that cannot be read is not taken to mean it has gone");
        assert!(good_id("b431a6e9") && good_id("a_b-c"));
        for bad in ["", "-rf", "a b", "a&b", "a\"b", "a%PATH%", &"x".repeat(65)] {
            assert!(!good_id(bad), "{bad:?}");
        }
    }
}
