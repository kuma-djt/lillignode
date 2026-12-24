//! Signing in to an agent from the page: the agent's own sign-in command,
//! which opens its own page in the person's browser.
//!
//! Lillignode sees nothing of the sign-in. What the command prints (a link,
//! a one-time code, an account name) goes nowhere: it is not read, shown,
//! logged or kept. Its input is held open and never written to, so a
//! sign-in that needs a code pasted back is finished on the agent's own
//! screen instead. How it went is asked of the agent's own status command.
//!
//! A sign-in can replace the one an agent has (Codex clears the old one
//! first), so none is started unless the agent has just said that it is not
//! signed in.

use crate::guide::{self, GuideAgent, NOT_SIGNED_IN};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a sign-in may wait for the person before it is ended.
const WITHIN: Duration = Duration::from_secs(10 * 60);

/// Where one agent's sign-in stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    /// None was started from the page.
    Idle,
    /// Its status command is being asked, before anything is started.
    Starting,
    /// Its command runs: the person has its page in the browser.
    Waiting,
    /// Its command ended, and the agent says it is signed in.
    SignedIn,
    /// Its command ended, and the agent says it is not signed in.
    NotFinished,
    /// Its command ended, and the agent did not say either way.
    Unsaid,
    /// The person pressed Cancel.
    Cancelled,
    /// Nobody finished it within the time allowed.
    TimedOut,
}

impl Progress {
    /// The word the page is given for it.
    pub fn word(self) -> &'static str {
        match self {
            Progress::Idle => "idle",
            Progress::Starting => "starting",
            Progress::Waiting => "waiting",
            Progress::SignedIn => "signed-in",
            Progress::NotFinished => "not-finished",
            Progress::Unsaid => "unsaid",
            Progress::Cancelled => "cancelled",
            Progress::TimedOut => "timed-out",
        }
    }
}

struct Job {
    /// Tells this sign-in from a later one of the same agent.
    turn: u64,
    progress: Progress,
    child: Option<Child>,
}

type Jobs = Arc<Mutex<HashMap<&'static str, Job>>>;
type AskStatus = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The sign-ins started from the page, one at a time for each agent.
pub struct PageSignIns {
    jobs: Jobs,
    /// Set as Lillignode closes: none is started after it.
    closed: AtomicBool,
    /// Runs an agent's own status command and gives its answer in
    /// Lillignode's words (`agent_settings::sign_in`).
    ask: AskStatus,
    withheld: Vec<String>,
    within: Duration,
    /// For tests: run this instead of an agent's own command.
    stand_in: Option<Vec<String>>,
}

impl PageSignIns {
    pub fn new(withheld: Vec<String>, ask: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Self {
        PageSignIns {
            jobs: Jobs::default(),
            closed: AtomicBool::new(false),
            ask: Arc::new(ask),
            withheld,
            within: WITHIN,
            stand_in: None,
        }
    }

    /// Where the sign-in of the agent named stands.
    fn progress(&self, agent: &str) -> Progress {
        locked(&self.jobs).get(agent).map_or(Progress::Idle, |j| j.progress)
    }

    /// Does what the page asked, `status`, `start` or `cancel`, for the agent
    /// named as the guide names it, and says where its sign-in stands. An
    /// error says why nothing was started.
    pub fn handle(&self, agent: &str, action: &str) -> Result<Progress, String> {
        let known = guide::AGENTS
            .iter()
            .find(|a| a.name == agent)
            .ok_or_else(|| format!("{agent} is not an agent Lillignode knows how to sign in to."))?;
        if action == "start" && known.sign_in_args.is_empty() {
            return Err(format!("{agent} is signed in to on its own screen. Nothing was started."));
        }
        match action {
            "status" => {}
            "start" => self.start(known)?,
            "cancel" => self.cancel(known.name),
            other => return Err(format!("{other} is not something Lillignode does here.")),
        }
        Ok(self.progress(known.name))
    }

    fn start(&self, a: &'static GuideAgent) -> Result<(), String> {
        let (turn, before) = {
            let mut jobs = locked(&self.jobs);
            let last = jobs.get(a.name);
            if last.is_some_and(|j| matches!(j.progress, Progress::Starting | Progress::Waiting)) {
                return Err(format!("Signing in to {} has already started.", a.name));
            }
            let (turn, before) = last.map_or((1, Progress::Idle), |j| (j.turn + 1, j.progress));
            jobs.insert(a.name, Job { turn, progress: Progress::Starting, child: None });
            (turn, before)
        };
        // Asked now, not taken from an earlier answer: the person may have
        // signed in somewhere else since.
        let said = (self.ask)(a.name);
        let ready = match said.as_deref() {
            Some(NOT_SIGNED_IN) => self.command(a),
            Some(_) => Err(format!("{} is signed in already, so nothing was started.", a.name)),
            None => Err(format!(
                "{} did not say whether it is signed in, so nothing was started: signing in again could replace \
                 a sign-in that works. Start it, and sign in on its own screen if it asks.",
                a.name
            )),
        };
        let mut jobs = locked(&self.jobs);
        // Cancelled while its status was asked: nothing is started.
        let Some(job) = jobs.get_mut(a.name).filter(|j| j.turn == turn && j.progress == Progress::Starting)
        else {
            return Ok(());
        };
        let started = ready.and_then(|mut run| {
            if self.closed.load(Ordering::SeqCst) {
                return Err("Lillignode is closing, so nothing was started.".into());
            }
            run.spawn()
                .map_err(|e| format!("{} would not run its sign-in ({e}). Nothing was changed.", a.name))
        });
        match started {
            Ok(child) => {
                job.child = Some(child);
                job.progress = Progress::Waiting;
            }
            Err(why) => {
                job.progress = before;
                return Err(why);
            }
        }
        drop(jobs);
        let (jobs, ask, within) = (self.jobs.clone(), self.ask.clone(), self.within);
        std::thread::spawn(move || watch(&jobs, &ask, a, turn, within));
        Ok(())
    }

    /// The agent's own sign-in command, ready to run.
    fn command(&self, a: &GuideAgent) -> Result<Command, String> {
        let own = || Some((crate::local::resolve_program(a.command)?.0, a.sign_in_args.to_vec()));
        let stand_in = self.stand_in.as_ref();
        let (program, args) = stand_in
            .map(|argv| (PathBuf::from(&argv[0]), argv[1..].iter().map(String::as_str).collect()))
            .or_else(own)
            .ok_or_else(|| format!("{} was not found on this machine. Nothing was started.", a.name))?;
        let mut run = Command::new(program);
        run.args(args);
        crate::private::as_an_agent(&mut run, &self.withheld);
        run.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        // The person's own folder, so that no project's settings decide
        // where they sign in.
        let home = crate::agent_settings::home();
        if home.is_dir() {
            run.current_dir(home);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            run.creation_flags(0x0800_0000); // no window
        }
        Ok(run)
    }

    fn cancel(&self, name: &str) {
        let child = {
            let mut jobs = locked(&self.jobs);
            // Once its command has ended there is nothing to cancel: how it
            // went is being asked.
            let running = |j: &&mut Job| j.progress == Progress::Starting || j.child.is_some();
            let Some(job) = jobs.get_mut(name).filter(running) else { return };
            job.progress = Progress::Cancelled;
            job.child.take()
        };
        if let Some(child) = child {
            stop(child, name);
        }
    }

    /// Ends every sign-in still waiting, as Lillignode closes, and starts no
    /// more.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        for a in guide::AGENTS {
            self.cancel(a.name);
        }
    }
}

/// The jobs, whether or not a thread failed while it held them.
fn locked(jobs: &Jobs) -> MutexGuard<'_, HashMap<&'static str, Job>> {
    jobs.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits for a sign-in to end, by itself or at its time limit, then asks the
/// agent how it went. The command's own exit is not taken for an answer.
fn watch(jobs: &Jobs, ask: &AskStatus, a: &'static GuideAgent, turn: u64, within: Duration) {
    let end = Instant::now() + within;
    let late = loop {
        std::thread::sleep(Duration::from_millis(100));
        let mut jobs = locked(jobs);
        let Some(job) = jobs.get_mut(a.name).filter(|j| j.turn == turn) else { return };
        let Some(child) = job.child.as_mut() else { return }; // cancelled
        if !matches!(child.try_wait(), Ok(None)) {
            job.child = None;
            break false;
        }
        if Instant::now() >= end {
            let child = job.child.take().expect("seen just above");
            drop(jobs);
            stop(child, a.name);
            break true;
        }
    };
    let progress = match ask(a.name) {
        Some(said) if said != NOT_SIGNED_IN => Progress::SignedIn,
        _ if late => Progress::TimedOut,
        Some(_) => Progress::NotFinished,
        None => Progress::Unsaid,
    };
    if let Some(job) = locked(jobs).get_mut(a.name) {
        if job.turn == turn && job.progress == Progress::Waiting {
            job.progress = progress;
        }
    }
}

/// Ends a sign-in command, and never the browser it opened: a browser the
/// command started is its child, and ending the whole tree would close every
/// window the person has in it.
fn stop(mut child: Child, name: &str) {
    let command = guide::AGENTS.iter().find(|a| a.name == name).map_or("", |a| a.command);
    #[cfg(windows)]
    {
        // Ended first, so that it starts nothing after the look; its id is
        // not used again while `child` is held.
        let _ = child.kill();
        own_processes(child.id(), command).into_iter().for_each(end_process);
    }
    #[cfg(unix)]
    {
        // Looked for first: once a launcher has ended, nothing says which
        // programs were its own. Each is known again by when it started.
        let own: Vec<(u32, Option<u64>)> = own_processes(child.id(), command)
            .into_iter()
            .map(|id| (id, crate::seat_key::started(id)))
            .collect();
        // Asked first: a launcher that can pass this on to the program it
        // runs, as npm's do, has the time to.
        if let Ok(pid) = i32::try_from(child.id()) {
            // SAFETY: sends a signal to a child not yet waited for, so the
            // id is still its own; no memory is touched.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        let end = Instant::now() + Duration::from_secs(2);
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = child.kill();
        // A plain shell script passes nothing on: what it ran is ended here.
        for (id, since) in own {
            if since.is_some() && crate::seat_key::started(id) == since {
                end_process(id);
            }
        }
    }
    let _ = child.wait();
}

/// Windows: ends the sign-ins when the terminal window is closed, the person
/// signs out or the computer shuts down. Lillignode is then ended without
/// coming to its own last lines.
#[cfg(windows)]
pub fn close_with_the_window(sign_ins: Arc<PageSignIns>) {
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    if CLOSING.set(sign_ins).is_ok() {
        // SAFETY: the handler is a plain function, there for good.
        unsafe { SetConsoleCtrlHandler(Some(window_closing), 1) };
    }
}

#[cfg(windows)]
static CLOSING: std::sync::OnceLock<Arc<PageSignIns>> = std::sync::OnceLock::new();

/// Leaves everything else to Windows, as with no handler at all (0).
#[cfg(windows)]
unsafe extern "system" fn window_closing(event: u32) -> i32 {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        if let Some(sign_ins) = CLOSING.get() {
            sign_ins.close();
        }
    }
    0
}

/// What a launcher is, by name, on this system.
const LAUNCHERS: &[&str] =
    if cfg!(windows) { &["cmd", "node"] } else { &["sh", "bash", "dash", "zsh", "node"] };

/// The programs `pid` started that are the agent's own, as npm's
/// `claude.cmd` starts `claude.exe` and a shell script starts `codex`. Known
/// by name, and by having started after the one that started them: an id can
/// be used again. A browser is neither a launcher nor the agent, so it stays.
fn own_processes(pid: u32, command: &str) -> Vec<u32> {
    let all = crate::seat_key::processes();
    let ours = |exe: &str| {
        let exe = exe.to_ascii_lowercase();
        let exe = exe.strip_suffix(".exe").unwrap_or(&exe);
        exe == command || LAUNCHERS.contains(&exe)
    };
    let mut found = vec![pid];
    let mut at = 0;
    while at < found.len() {
        let up = found[at];
        let since = crate::seat_key::started(up);
        for (id, parent, exe) in &all {
            if *parent == up
                && ours(exe)
                && !found.contains(id)
                && since.is_some()
                && crate::seat_key::started(*id) >= since
            {
                found.push(*id);
            }
        }
        at += 1;
    }
    found.split_off(1)
}

#[cfg(unix)]
fn end_process(pid: u32) {
    if let Ok(pid) = i32::try_from(pid) {
        // SAFETY: sends a signal; no memory is touched.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

#[cfg(windows)]
fn end_process(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    // SAFETY: the handle is checked before it is used, and closed once.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !h.is_null() {
            TerminateProcess(h, 1);
            CloseHandle(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    const CODEX: &str = "Codex";

    /// Sign-ins that run `script` in place of an agent's own command, and
    /// answer the status question with `said` at the time.
    fn stand_in(script: &str, said: &Arc<Mutex<Option<&'static str>>>) -> PageSignIns {
        let shell = if cfg!(windows) { ["cmd", "/C"] } else { ["sh", "-c"] };
        let said = said.clone();
        let mut signs = PageSignIns::new(Vec::new(), move |_| said.lock().unwrap().map(String::from));
        signs.stand_in = Some(shell.into_iter().chain([script]).map(String::from).collect());
        signs
    }

    fn says(words: Option<&'static str>) -> Arc<Mutex<Option<&'static str>>> {
        Arc::new(Mutex::new(words))
    }

    fn until(signs: &PageSignIns, want: Progress) {
        let end = Instant::now() + Duration::from_secs(20);
        while signs.progress(CODEX) != want {
            assert!(Instant::now() < end, "never {want:?}, but {:?}", signs.progress(CODEX));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Reads one line of input, which nobody ever types.
    const WAITS: &str = if cfg!(windows) { "set /p line=" } else { "read line" };

    #[test]
    fn how_it_went_is_what_the_agent_says_not_how_its_command_ended() {
        let said = says(Some(NOT_SIGNED_IN));
        let signs = stand_in("exit 0", &said);
        signs.handle(CODEX, "start").unwrap();
        until(&signs, Progress::NotFinished);
        // Signed in while its page was open: the command's own failure does not hide it.
        let signs = stand_in(WAITS, &said);
        signs.handle(CODEX, "start").unwrap();
        *said.lock().unwrap() = Some("signed in using ChatGPT");
        locked(&signs.jobs).get_mut(CODEX).unwrap().child.as_mut().unwrap().kill().unwrap();
        until(&signs, Progress::SignedIn);
    }

    /// Its input stays open, so a command that asks for a code waits for the
    /// browser rather than failing at once; Cancel ends it.
    #[test]
    fn a_sign_in_waits_for_the_person_one_at_a_time_and_can_be_cancelled() {
        let signs = stand_in(WAITS, &says(Some(NOT_SIGNED_IN)));
        assert_eq!(signs.handle(CODEX, "status"), Ok(Progress::Idle));
        assert_eq!(signs.handle(CODEX, "start"), Ok(Progress::Waiting));
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(signs.progress(CODEX), Progress::Waiting);
        assert!(signs.handle(CODEX, "start").unwrap_err().contains("already started"));
        assert_eq!(signs.handle(CODEX, "cancel"), Ok(Progress::Cancelled));
        assert!(locked(&signs.jobs)[CODEX].child.is_none());
        // And again, from the start.
        assert_eq!(signs.handle(CODEX, "start"), Ok(Progress::Waiting));
        signs.close();
        assert_eq!(signs.progress(CODEX), Progress::Cancelled);
        // Closing: none after it, and what was known before still stands.
        assert!(signs.handle(CODEX, "start").unwrap_err().contains("closing"));
        assert_eq!(signs.progress(CODEX), Progress::Cancelled);
    }

    #[test]
    fn a_sign_in_nobody_finishes_ends_at_its_limit() {
        let mut signs = stand_in(WAITS, &says(Some(NOT_SIGNED_IN)));
        signs.within = Duration::from_millis(300);
        signs.handle(CODEX, "start").unwrap();
        until(&signs, Progress::TimedOut);
    }

    /// Its command has ended and the agent is being asked how it went: Cancel
    /// does not hide the answer, and no answer is not taken for a no.
    #[test]
    fn a_cancel_after_it_ended_changes_nothing_and_no_answer_is_said() {
        let (asked, go) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (a, g) = (asked.clone(), go.clone());
        let mut signs = PageSignIns::new(Vec::new(), move |_| {
            if a.fetch_add(1, Ordering::SeqCst) == 0 {
                return Some(NOT_SIGNED_IN.into());
            }
            while !g.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            None
        });
        signs.stand_in = stand_in("exit 0", &says(None)).stand_in;
        signs.handle(CODEX, "start").unwrap();
        while asked.load(Ordering::SeqCst) < 2 {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(signs.handle(CODEX, "cancel"), Ok(Progress::Waiting));
        go.store(true, Ordering::SeqCst);
        until(&signs, Progress::Unsaid);
    }

    /// The window's own close button, which gives Lillignode no last lines.
    #[cfg(windows)]
    #[test]
    fn closing_the_window_ends_a_sign_in() {
        let signs = Arc::new(stand_in(WAITS, &says(Some(NOT_SIGNED_IN))));
        close_with_the_window(signs.clone());
        signs.handle(CODEX, "start").unwrap();
        use windows_sys::Win32::System::Console::{CTRL_CLOSE_EVENT, CTRL_C_EVENT};
        assert_eq!(unsafe { window_closing(CTRL_C_EVENT) }, 0);
        assert_eq!(signs.progress(CODEX), Progress::Waiting);
        assert_eq!(unsafe { window_closing(CTRL_CLOSE_EVENT) }, 0);
        assert_eq!(signs.progress(CODEX), Progress::Cancelled);
        assert!(locked(&signs.jobs)[CODEX].child.is_none());
    }

    /// Codex clears the sign-in it has before it starts another.
    #[test]
    fn a_sign_in_that_works_is_never_replaced() {
        for (said, why) in [(Some("signed in using ChatGPT"), "signed in already"), (None, "did not say")] {
            let signs = stand_in(WAITS, &says(said));
            let refused = signs.handle(CODEX, "start").unwrap_err();
            assert!(refused.contains(why) && refused.contains("nothing was started"), "{refused}");
            assert_eq!(signs.progress(CODEX), Progress::Idle);
        }
    }

    #[test]
    fn cancelling_while_its_status_is_asked_starts_nothing() {
        let (asked, go) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (a, g) = (asked.clone(), go.clone());
        let mut signs = PageSignIns::new(Vec::new(), move |_| {
            a.fetch_add(1, Ordering::SeqCst);
            while g.load(Ordering::SeqCst) == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
            Some(NOT_SIGNED_IN.into())
        });
        signs.stand_in = Some(vec!["definitely-not-a-program-here".into()]);
        std::thread::scope(|s| {
            let started = s.spawn(|| signs.handle(CODEX, "start"));
            while asked.load(Ordering::SeqCst) == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(signs.handle(CODEX, "cancel"), Ok(Progress::Cancelled));
            go.store(1, Ordering::SeqCst);
            assert_eq!(started.join().unwrap(), Ok(Progress::Cancelled));
        });
    }

    #[test]
    fn a_program_that_is_not_there_and_words_not_known_are_said() {
        let mut signs = stand_in("", &says(Some(NOT_SIGNED_IN)));
        signs.stand_in = Some(vec!["definitely-not-a-program-here".into()]);
        assert!(signs.handle(CODEX, "start").unwrap_err().contains("would not run"));
        assert_eq!(signs.progress(CODEX), Progress::Idle);
        assert!(signs.handle("Rm", "start").is_err());
        assert!(signs.handle(CODEX, "sign-out").is_err());
    }

    /// Cancel ends the program a launcher runs, an npm one or a plain shell
    /// script, and leaves alone what that program opened: here a `ping` or a
    /// `sleep`, standing in for the browser.
    #[test]
    fn cancel_ends_the_agents_own_programs_and_not_the_browser() {
        // The outer shell is the launcher; the inner one, the program; the last, the browser.
        let (script, shell, opened) = if cfg!(windows) {
            ("cmd /C ping -n 30 127.0.0.1", "cmd.exe", "PING.EXE")
        } else {
            ("sh -c 'sleep 30; true'; true", "sh", "sleep")
        };
        let signs = stand_in(script, &says(Some(NOT_SIGNED_IN)));
        signs.handle(CODEX, "start").unwrap();
        let first = locked(&signs.jobs)[CODEX].child.as_ref().unwrap().id();
        let child_of = |up: u32, exe: &str| {
            let end = Instant::now() + Duration::from_secs(20);
            loop {
                let all = crate::seat_key::processes();
                // A Mac's `sh` hands over to another shell, and is listed under that one's name.
                let named =
                    |name: &str| name.eq_ignore_ascii_case(exe) || (exe == "sh" && LAUNCHERS.contains(&name));
                if let Some(p) = all.iter().find(|p| p.1 == up && named(&p.2)) {
                    return p.0;
                }
                assert!(Instant::now() < end, "{exe} never started");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let program = child_of(first, shell);
        let browser = child_of(program, opened);
        signs.handle(CODEX, "cancel").unwrap();
        // An ended program stays listed until the system has cleared it away.
        let end = Instant::now() + Duration::from_secs(5);
        let alive = loop {
            let alive: Vec<u32> = crate::seat_key::processes().into_iter().map(|p| p.0).collect();
            if !alive.contains(&program) || Instant::now() >= end {
                break alive;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let browser_lives = alive.contains(&browser);
        end_process(browser);
        assert!(!alive.contains(&first) && !alive.contains(&program), "its own programs end");
        assert!(browser_lives, "what they opened does not");
    }
}
