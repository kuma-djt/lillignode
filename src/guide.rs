//! The guided setup: from nothing to one working agent, for each agent
//! Lillignode knows by name. What to install, where to sign in, and a check
//! Lillignode runs itself to see it worked.
//!
//! Lillignode never asks for, stores or handles a key or password: signing
//! in happens in the agent's own program, in its own browser page or its
//! own settings. The check runs only the agent's own version and status
//! commands, which ask for nothing and send nothing of Lillignode's.
//!
//! The commands are those in each vendor's own docs on 2026-12-07; the
//! sign-in commands, those in each program's own help on 2026-12-22 (Claude
//! Code 2.1.355, Codex 0.179.0, Grok Build 2.0.25).

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// One agent the guide covers.
pub struct GuideAgent {
    /// What it is called, and the command that starts it.
    pub name: &'static str,
    pub command: &'static str,
    /// What it is, in one line, for a person who has not met it.
    pub what: &'static str,
    /// Where its own instructions are.
    pub docs: &'static str,
    /// What to type to install it: on Windows (PowerShell), and elsewhere.
    pub install_windows: &'static [&'static str],
    pub install_unix: &'static [&'static str],
    /// How the person signs in: in the agent's own program.
    pub sign_in: &'static [&'static str],
    /// What its command is given to sign in through the browser, as the page's
    /// Sign in button runs it (`sign_in.rs`).
    pub sign_in_args: &'static [&'static str],
    /// What it needs: an account or a plan.
    pub account: &'static str,
    /// The commands Lillignode runs to check it: one that says it is
    /// installed, and one that says it is signed in, where there is one.
    pub check_installed: &'static [&'static str],
    pub check_signed_in: Option<&'static [&'static str]>,
}

/// How Grok Build's `models` begins when it is signed out. It has no status
/// command of its own, and `models` ends as a success either way.
pub const GROK_SIGNED_OUT: &str = "You are not authenticated.";

/// What Lillignode says of an agent whose own status command says it is not
/// signed in.
pub const NOT_SIGNED_IN: &str = "not signed in";

pub const AGENTS: &[GuideAgent] = &[
    GuideAgent {
        name: "Claude Code",
        command: "claude",
        what: "Anthropic's coding agent. It runs in your terminal as claude.",
        docs: "code.claude.com/docs/en/setup",
        install_windows: &["irm https://claude.ai/install.ps1 | iex"],
        install_unix: &["curl -fsSL https://claude.ai/install.sh | bash"],
        sign_in: &[
            "Type claude in a terminal and follow the browser: sign in with your Claude account, or with an",
            "Anthropic Console account (billed by use: claude auth login --console). It stays with Claude Code.",
        ],
        sign_in_args: &["auth", "login"],
        account: "a Claude plan that includes Claude Code (Pro, Max, Team or Enterprise; not the free plan) or an                   Anthropic Console account",
        check_installed: &["--version"],
        check_signed_in: Some(&["auth", "status", "--text"]),
    },
    GuideAgent {
        name: "Codex",
        command: "codex",
        what: "OpenAI's coding agent. It runs in your terminal as codex.",
        docs: "learn.chatgpt.com/docs/codex/cli",
        install_windows: &["powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\""],
        install_unix: &["curl -fsSL https://chatgpt.com/codex/install.sh | sh"],
        sign_in: &[
            "Type codex login in a terminal. It opens your browser to sign in with ChatGPT; an API key",
            "can be used instead in Codex's own way (codex login --with-api-key).",
        ],
        sign_in_args: &["login"],
        account: "a ChatGPT plan that includes Codex, or an OpenAI API key used in Codex's own login",
        check_installed: &["--version"],
        check_signed_in: Some(&["login", "status"]),
    },
    GuideAgent {
        name: "Grok Build",
        command: "grok",
        what: "The Grok coding agent. It runs in your terminal as grok.",
        docs: "docs.grok.com/build/overview",
        install_windows: &["irm https://x.ai/cli/unified/install.ps1 | iex"],
        install_unix: &["curl -fsSL https://x.ai/cli/unified/install.sh | bash"],
        sign_in: &[
            "Type grok in a terminal. The first start opens your browser to sign in (grok login does it",
            "again). An xAI API key can be used instead, set in Grok's own way (XAI_API_KEY).",
        ],
        sign_in_args: &["login", "--oauth"],
        account: "an xAI account to sign in with, or an xAI API key",
        check_installed: &["version"],
        check_signed_in: Some(&["models"]),
    },
];

/// What a check found, in words a person reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// Found, where, and what its version command said.
    pub installed: Result<(PathBuf, String), String>,
    /// What its sign-in check said, where it has one: signed in or not.
    pub signed_in: Option<Result<(), String>>,
    pub took: Duration,
}

/// The longest a check command may take.
const CHECK_WITHIN: Duration = Duration::from_secs(10);

/// Runs `program args`, no window, nothing read from it but its output's
/// first line; None if it did not end within the limit.
fn run(program: &PathBuf, args: &[&str], withheld: &[String]) -> Result<(bool, String), String> {
    use std::io::Read;
    let mut cmd = Command::new(program);
    crate::private::as_an_agent(&mut cmd, withheld);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("it would not run ({e})"))?;
    let (mut out, mut err) = (child.stdout.take().expect("piped"), child.stderr.take().expect("piped"));
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = (&mut out).take(64 * 1024).read_to_string(&mut text);
        let _ = (&mut err).take(64 * 1024).read_to_string(&mut text);
        text
    });
    let end = Instant::now() + CHECK_WITHIN;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                // Not answered in time: ended, not left running.
                let _ = child.kill();
                let _ = child.wait();
                return Err("it did not answer within 10 seconds".into());
            }
        }
    };
    std::thread::sleep(Duration::from_millis(50));
    let text = if reader.is_finished() { reader.join().unwrap_or_default() } else { String::new() };
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(100).collect();
    Ok((status.success(), first))
}

/// Checks one agent: is it on this machine, and, where it can say, is it
/// signed in. Uses the same lookup Lillignode starts programs with.
pub fn check(agent: &GuideAgent, resolve: impl Fn(&str) -> Option<PathBuf>, withheld: &[String]) -> Checked {
    let began = Instant::now();
    let Some(program) = resolve(agent.command) else {
        return Checked {
            installed: Err(format!(
                "{} is not found on this machine's PATH as Lillignode sees it. If you have just installed it, \
                 quit Lillignode, open a new terminal, start it again and press g: a terminal opened before the \
                 install does not see it",
                agent.command
            )),
            signed_in: None,
            took: began.elapsed(),
        };
    };
    let installed = match run(&program, agent.check_installed, withheld) {
        Ok((true, said)) => Ok((program.clone(), said)),
        Ok((false, said)) => Err(format!("it is there, but its version command failed: {said}")),
        Err(why) => Err(format!("it is there, but {why}")),
    };
    let signed_in = match (&installed, agent.check_signed_in) {
        (Ok(_), Some(args)) => Some(match run(&program, args, withheld) {
            Ok((true, said)) if said != GROK_SIGNED_OUT => Ok(()),
            Ok((_, said)) | Err(said) => Err(said),
        }),
        _ => None,
    };
    Checked { installed, signed_in, took: began.elapsed() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_has_every_step_and_none_asks_for_a_key_here() {
        assert_eq!(AGENTS.len(), 3);
        for a in AGENTS {
            assert!(
                !a.install_windows.is_empty() && !a.install_unix.is_empty() && !a.sign_in.is_empty(),
                "{}",
                a.name
            );
            assert!(!a.check_installed.is_empty() && !a.what.is_empty() && !a.docs.contains("://"));
            let said = a.sign_in.join(" ").to_lowercase();
            assert!(!said.contains("paste your key") && !said.contains("enter your key"), "{}", a.name);
        }
    }

    #[test]
    fn an_agent_not_found_says_what_to_do_about_paths() {
        let c = check(&AGENTS[0], |_| None, &[]);
        assert!(matches!(&c.installed, Err(why) if why.contains("open a new terminal")));
        assert!(c.signed_in.is_none());
    }
}
