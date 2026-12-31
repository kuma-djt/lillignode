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
//! Code 2.1.355, Codex 0.179.0, Grok Build 2.0.25). Pi's are those in the
//! docs that come with Pi 1.11.0.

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
    /// Sign in button runs it (`sign_in.rs`). Empty: it is signed in to on its
    /// own screen only.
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

/// Whether `agent` is signed in to on its own screen only, and not from the page.
pub fn own_screen_only(agent: &str) -> bool {
    AGENTS.iter().any(|a| a.name == agent && a.sign_in_args.is_empty())
}

/// How Pi's `--list-models` begins when it is signed in to nothing. It ends as
/// a success either way.
pub const PI_SIGNED_OUT: &str = "No models available.";

/// What `kimi provider list` answers when it has no service to run on, as a
/// success too.
pub const KIMI_SIGNED_OUT: &str = "No providers configured.";

/// What Lillignode says of an agent whose own status command says it is not
/// signed in.
pub const NOT_SIGNED_IN: &str = "not signed in";

/// The plan named in an agent's words about its sign-in, as "max" in "signed
/// in with claude.ai (max plan)". None where they name none.
pub fn plan_named(said: &str) -> Option<&str> {
    said.rsplit_once(" (")?.1.strip_suffix(" plan)")
}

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
        account: "a Claude plan that includes Claude Code (Pro, Max, Team or Enterprise; not the free plan) or an Anthropic Console account",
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
    GuideAgent {
        name: "Pi",
        command: "pi",
        what: "An open source coding agent that runs models from many services. It runs in your terminal as pi.",
        docs: "pi.dev",
        install_windows: &["irm https://pi.dev/install.ps1 | iex"],
        install_unix: &["curl -fsSL https://pi.dev/install.sh | sh"],
        sign_in: &[
            "Type pi in a terminal, then /login, and choose whose models to use. Some open your browser to sign",
            "in with a plan you have; others take an API key, in Pi's own way. It stays with Pi.",
        ],
        // It must be told which service, and only its own screen lists them.
        sign_in_args: &[],
        account: "an account or an API key with at least one service whose models it runs",
        check_installed: &["--version"],
        check_signed_in: Some(&["--offline", "--list-models"]),
    },
    GuideAgent {
        name: "Antigravity",
        command: "agy",
        what: "Google's coding agent, which runs Gemini. It runs in your terminal as agy.",
        docs: "antigravity.google/docs/cli/overview",
        install_windows: &["irm https://antigravity.google/cli/install.ps1 | iex"],
        install_unix: &["curl -fsSL https://antigravity.google/cli/install.sh | bash"],
        sign_in: &[
            "Type agy login in a terminal. It opens your browser to sign in with Google. The first time you type",
            "agy, it asks for your agreement to Google's terms, on its own screen.",
        ],
        sign_in_args: &["login"],
        account: "a Google account that can use Antigravity, or a Gemini API key set in Antigravity's own way",
        check_installed: &["--version"],
        check_signed_in: Some(&["login", "--status"]),
    },
    GuideAgent {
        name: "OpenCode",
        command: "opencode",
        what: "An open source coding agent that runs models from many services. It runs in your terminal as opencode.",
        docs: "opencode.ai/docs",
        install_windows: &["npm install -g @opencode/cli@latest"],
        install_unix: &["curl -fsSL https://opencode.ai/v2/install | bash"],
        sign_in: &[
            "Type opencode in a terminal, then /connect, and choose whose models to use. Some open your browser",
            "to sign in with a plan you have; others take an API key, in OpenCode's own way. It stays with OpenCode.",
        ],
        // It must be told which service, and only its own screen lists them.
        sign_in_args: &[],
        account: "an account or an API key with at least one service whose models it runs",
        check_installed: &["--version"],
        check_signed_in: Some(&["auth", "list", "--standalone"]),
    },
    GuideAgent {
        name: "Copilot CLI",
        command: "copilot",
        what: "GitHub's coding agent. It runs in your terminal as copilot.",
        docs: "docs.github.com/copilot/how-tos/copilot-cli",
        install_windows: &["npm install -g @github/copilot"],
        install_unix: &["npm install -g @github/copilot"],
        sign_in: &[
            "Type copilot in a terminal, then /login. Your browser opens; sign in with your GitHub account.",
        ],
        // It has no command that says whether it is signed in, so signing in
        // from the page could replace a sign-in that works.
        sign_in_args: &[],
        account: "a GitHub account with a Copilot plan",
        check_installed: &["--version"],
        check_signed_in: None,
    },
    GuideAgent {
        name: "Qwen Code",
        command: "qwen",
        what: "Alibaba's coding agent. It runs in your terminal as qwen.",
        docs: "qwenlm.github.io/qwen-code-docs",
        install_windows: &["npm install -g @qwen-code/qwen-code"],
        install_unix: &["npm install -g @qwen-code/qwen-code"],
        sign_in: &["Type qwen in a terminal. It asks which account or key to use; /auth asks again."],
        // As Copilot CLI's: nothing says whether it is signed in.
        sign_in_args: &[],
        account: "a Qwen or Alibaba Cloud plan, or a key for a model service",
        check_installed: &["--version"],
        check_signed_in: None,
    },
    GuideAgent {
        name: "Kimi Code",
        command: "kimi",
        what: "Moonshot AI's coding agent. It runs in your terminal as kimi.",
        docs: "moonshotai.github.io/kimi-code",
        install_windows: &["irm https://code.kimi.ai/kimi-code/install.ps1 | iex"],
        install_unix: &["curl -fsSL https://code.kimi.ai/kimi-code/install.sh | bash"],
        sign_in: &["Type kimi in a terminal, then /login, and choose a Kimi account or a key."],
        // Its own `kimi login` prints a code to type in the browser, which the page does not show.
        sign_in_args: &[],
        account: "a Kimi account, or a key for a model service",
        check_installed: &["--version"],
        check_signed_in: Some(&["provider", "list"]),
    },
    GuideAgent {
        name: "Muse Code",
        command: "muse",
        what: "Meta's coding agent. It runs in your terminal as muse.",
        docs: "dev.meta.ai/docs/muse-code",
        install_windows: &["irm https://dev.meta.ai/install.ps1 | iex"],
        install_unix: &["curl -fsSL https://dev.meta.ai/install.sh | bash"],
        sign_in: &["Type muse in a terminal. It asks how to sign in the first time; /login asks again."],
        // Its own `muse login` prints a code to approve in the browser, which the page does not show.
        sign_in_args: &[],
        account: "a Meta account, or a key for Meta's model service",
        check_installed: &["--version"],
        check_signed_in: None,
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
    let (worked, text) = ask(program, args, withheld, CHECK_WITHIN)?;
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(100).collect();
    Ok((worked, first))
}

/// Runs one of an agent's own commands that only answers a question, and
/// gives whether it ended well and what it printed. Run from the person's
/// own folder, as its sign-in is, so that both speak of the same account
/// whatever folder Lillignode was started in.
pub(crate) fn ask(
    program: &PathBuf,
    args: &[&str],
    withheld: &[String],
    within: Duration,
) -> Result<(bool, String), String> {
    let mut cmd = Command::new(program);
    crate::private::as_an_agent(&mut cmd, withheld);
    cmd.args(args);
    let home = crate::agent_settings::home();
    if home.is_dir() {
        cmd.current_dir(home);
    }
    answered(cmd, within)
}

/// Runs a command that only answers a question, with no window and nothing
/// typed into it: whether it ended well, and what it printed.
pub(crate) fn answered(mut cmd: Command, within: Duration) -> Result<(bool, String), String> {
    use std::io::Read;
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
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
    let end = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                // Not answered in time: ended, not left running.
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("it did not answer within {} seconds", within.as_secs()));
            }
        }
    };
    // A program it left running may hold its output open: not waited for.
    let end = Instant::now() + Duration::from_secs(1);
    while !reader.is_finished() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let text = if reader.is_finished() { reader.join().unwrap_or_default() } else { String::new() };
    Ok((status.success(), text))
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
        (Ok(_), Some(args)) => match run(&program, args, withheld) {
            // These end well either way: their words decide, if known.
            Ok((true, said)) if matches!(agent.name, "Grok Build" | "Pi" | "Kimi Code") => {
                crate::agent_settings::read_sign_in(agent.name, &said).map(|read| {
                    if read == NOT_SIGNED_IN {
                        Err(said)
                    } else {
                        Ok(())
                    }
                })
            }
            Ok((_, said)) if agent.name == "OpenCode" => {
                crate::agent_settings::read_sign_in(agent.name, &said).map(|read| {
                    if read.starts_with("signed in") {
                        Ok(())
                    } else {
                        Err(read)
                    }
                })
            }
            Ok((true, _)) => Some(Ok(())),
            Ok((false, said)) | Err(said) => Some(Err(said)),
        },
        _ => None,
    };
    Checked { installed, signed_in, took: began.elapsed() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question an agent answers is asked from the person's own folder, and
    /// a program it leaves running does not hold the answer up.
    #[test]
    fn a_question_is_asked_at_home_and_never_waits_for_what_it_left_running() {
        let (shell, flag, here, leaves) = if cfg!(windows) {
            ("cmd.exe", "/C", "cd", "start /b ping -n 15 127.0.0.1")
        } else {
            ("sh", "-c", "pwd -P", "sleep 14 &")
        };
        let (shell, _) = crate::local::resolve_program(shell).unwrap();
        let (_, said) = ask(&shell, &[flag, here], &[], CHECK_WITHIN).unwrap();
        let folder = |p: &std::path::Path| p.canonicalize().unwrap();
        assert_eq!(folder(said.trim().as_ref()), folder(&crate::agent_settings::home()));
        let began = Instant::now();
        let _ = ask(&shell, &[flag, leaves], &[], CHECK_WITHIN);
        assert!(began.elapsed() < Duration::from_secs(8), "waited {:?}", began.elapsed());
    }

    /// Grok Build's `models` ends well signed in or out, so only words known
    /// here are taken for an answer.
    #[cfg(windows)]
    #[test]
    fn words_of_grok_builds_not_known_here_are_not_taken_for_signed_in() {
        let grok = AGENTS.iter().find(|a| a.name == "Grok Build").unwrap();
        let file = std::env::temp_dir().join(format!("lillignode-grok-words-{}.cmd", std::process::id()));
        let says = |words: &str| {
            std::fs::write(&file, format!("@echo {words}\r\n")).unwrap();
            check(grok, |_| Some(file.clone()), &[]).signed_in
        };
        assert_eq!(says("Could not reach the service."), None);
        assert!(matches!(says(GROK_SIGNED_OUT), Some(Err(_))));
        assert_eq!(says("You are logged in with grok.com."), Some(Ok(())));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn every_agent_has_every_step_and_none_asks_for_a_key_here() {
        assert_eq!(AGENTS.len(), 10);
        for a in AGENTS {
            assert!(
                !a.install_windows.is_empty() && !a.install_unix.is_empty() && !a.sign_in.is_empty(),
                "{}",
                a.name
            );
            assert!(!a.check_installed.is_empty() && !a.what.is_empty() && !a.docs.contains("://"));
            assert!(!a.what.contains("  ") && !a.account.contains("  "), "a gap in {}'s text", a.name);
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
