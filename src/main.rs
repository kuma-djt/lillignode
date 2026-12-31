use std::io::Write;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use crossterm::execute;

use lillignode::agent::AgentEvent;
use lillignode::app::App;
use lillignode::config::{self, Config};
use lillignode::input::{self, Input};
use lillignode::local::LocalAgents;
use lillignode::remote::Agents;
use lillignode::{page, snapshot, state, ui};

/// A copy for the page is published no more often than this, however fast
/// agents write.
const PUBLISH_EVERY: Duration = Duration::from_millis(50);

/// How long agents' output is taken in before keys are looked for and the
/// screen is drawn again, however much more is waiting.
const OUTPUT_FOR: Duration = Duration::from_millis(30);

enum Msg {
    /// A key, paste or resize, and when it was read.
    Input(Input, Instant),
    Agent(AgentEvent),
    /// Something is waiting in the keyboard's own queue.
    Keyboard,
    /// Text typed on the page for an agent.
    Typed(page::Typed),
    /// Something done to a card of the Board on the page.
    Acted(page::Acted),
    Started(Box<page::Started>),
    /// The page asked to turn Lillignode off.
    TurnOff(page::TurnOff),
    /// Something done to a hand-off on the page.
    Handed(page::Handed),
    /// A phone was let in, or too many wrong PINs shut the door to new ones.
    Phone(lillignode::phone_door::Told),
}

impl From<AgentEvent> for Msg {
    fn from(e: AgentEvent) -> Self {
        Msg::Agent(e)
    }
}

fn help(config: &Config) -> String {
    format!(
        "\
Lillignode runs several AI coding agents at once in one terminal window.

Usage: lillignode            open your workspace
       lillignode --where    print where your workspace and settings are kept
       lillignode mod list   the mods for the React page you can get
       lillignode mod get <name>  get one; it arrives turned off
       lillignode --no-mods  open this once with every mod off
       lillignode --version
       lillignode --help

Inside Lillignode, typing goes to the agent in front. Press {keys} for
Lillignode's own menu: switch agents, read back history, new agent, close, quit,
v for two agents side by side (in a window at least 109 columns wide), and t
for saved teams: a new name saves the agents open now, a saved name starts
them again (each asks first). Teams are kept in teams.json beside your
workspace.

To change the menu keys, put this in the settings file (see --where):
  {{ \"menu_keys\": [\"ctrl+q\", \"f12\"] }}
Allowed: ctrl+letter, alt+letter, f1 to f12.

What each Claude Code conversation has used is shown while the page's hub is on;
\"cost\": false turns that off. It is experimental. Lillignode reads Claude Code's
own record of each conversation on this machine, and changes nothing.

The page shows your agents in a browser on this machine only, at
http://127.0.0.1:7501/ (set \"page_port\" for another port) and a random word.
Lillignode shows the whole address when it starts and in its status report.
While the page can type, the word is new each start; the menu, then w, makes
a new one at any time. Anyone with the whole address can see every agent's
name, status and screen, and type to them.
\"page\": false turns the page off, and everything below with it.

On with the page unless you set them to false:
  \"page_can_type\"   a box to type to the agent the page shows
  \"page_can_start\"  start projects and saved setups from the page
  \"page_can_sign_in\"  a button that starts an agent's own sign-in, in your
                    browser (on where the page can start agents)
  \"page_phone\"      a button that sets your phone up to use the page, through
                    Tailscale; no phone is let in until you do (on where the
                    page can start agents)
  \"page_can_turn_off\"  a button that stops every agent and Lillignode, after
                    asking (on where the page can type)
  \"page_settings\"   show the tool servers each agent of yours has (read only)
  \"handoffs\"        an agent can pass work to another: at once inside one
                    project while crew talk is on, otherwise on a card you
                    approve on the page
  \"connector\"       each agent Lillignode starts gets tools to list its crew
                    and propose hand-offs, for that start only
  \"crew_talk\"       agents know their project's goal and crew, pass
                    hand-offs inside it at once unless you choose
                    \"Ask me first\", and are held at
                    \"crew_messages\" (20), \"crew_turns_in_a_row\" (4) and
                    \"crew_no_progress\" (6)
  \"hub\"             Your setup on the page: what is left on each plan, each
                    agent's model, skills, hooks and tool servers. Claude Code
                    agents get its status line in place of yours.
                    \"hub_edits\" set false makes its skills read only

Off unless you add them:
  \"page_can_act\": true     buttons on the Board's cards; what you press is
                           added to board-outbox.jsonl beside your workspace
  \"tell_sender\": true      tell an agent what became of its hand-off, and the
                           lead when it is done
  \"lead_gnomes\": \"<folder>\" the catch-up line and hand-off checklist (two
                           scripts, no model)
  \"page_notify\": true      a browser notification when an agent needs you
  \"projects_folder\": \"<folder>\" where a new project's folder is made (asked at
                           the first start; Documents\\Lillignode unless you say)

The page's Board shows cards from board.json beside your workspace; Lillignode
never writes to board.json. \"board_adapter\": {{ \"command\": \"...\", \"args\":
[], \"env\": [] }} names a program that keeps the Board instead, from a service
of yours. The variables in its \"env\" are given to it alone and taken out of
every agent's environment.

\"helper\": {{ \"command\": \"...\", \"args\": [], \"env\": [] }} names a program
Lillignode asks what an agent that reports nothing seems to be doing. It is
sent that agent's screen; its answers are shown as guesses. It does not need
the page.

\"claude_background\": true shows Claude Code's own background sessions (those
started with claude --bg) under the agents and on the page: what Claude Code's
own list says each is doing, read with claude agents --json --all every 3 seconds.
Claude Code calls that list a research preview; when it cannot be read, each
session says Unknown. Name a program in place of true to ask another claude.

\"keep_running\": true keeps agents running after Lillignode closes, in a
background Lillignode of its own; start lillignode again and they are back, with
their screens. Not after the machine restarts: then they start again as before.
To turn everything off: the button at the top right of the page, the menu key
then q then o, or, with no Lillignode open, lillignode --off.

\"claude_supervisor\": true starts each Claude Code agent under Claude Code's own
background service (claude --bg) and shows it with claude attach: quitting
Lillignode leaves it running, and Claude Code can start it again after the
machine restarts. With \"claude_background\" on, only the sessions Lillignode
started are listed; \"claude_background_all\": true lists every one.

The menu key, then l, makes the agent in front the lead. With hand-offs on,
an agent can propose passing work to another: lillignode handoff --to <agent>
--text <words> (lillignode crew lists the names). Nothing is typed until you
approve its card on the page.

The README says what each setting sends, keeps and can do.

Each agent uses its own account. Lillignode does not ask for your keys and
sends nothing anywhere.",
        keys = config.menu_keys_label()
    )
}

/// `lillignode handoff --to <agent> [--from <agent>] --text <words>`
/// (`--text -` reads them from standard input): writes one proposal beside
/// the workspace and ends. It types into no agent; the person approves it
/// on the page.
fn handoff_command(state_dir: &Result<std::path::PathBuf, String>, config: &Config) -> ExitCode {
    let usage =
        "Use: lillignode handoff --to <agent> [--from <agent>] --text <words>   (--text - reads them \
                 from standard input). lillignode crew lists the agents.";
    let args: Vec<String> = std::env::args().skip(2).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{usage}
It writes the hand-off beside the workspace; nothing is typed into the agent until the person approves its card on Lillignode's page.");
        return ExitCode::SUCCESS;
    }
    let (mut to, mut from, mut text) = (None, None, None);
    let mut i = 0;
    while i < args.len() {
        let value = args.get(i + 1).cloned();
        match args[i].as_str() {
            "--to" => to = value,
            "--from" => from = value,
            "--text" => text = value,
            other => {
                eprintln!(
                    "lillignode handoff does not understand \"{other}\". Nothing was proposed.\n{usage}"
                );
                return ExitCode::FAILURE;
            }
        }
        i += 2;
    }
    let (Some(to), Some(text)) = (to, text) else {
        eprintln!("Nothing was proposed: --to and --text are both needed.\n{usage}");
        return ExitCode::FAILURE;
    };
    let words = if text == "-" {
        let mut words = String::new();
        if std::io::Read::read_to_string(&mut std::io::stdin(), &mut words).is_err() {
            eprintln!("Nothing was proposed: standard input could not be read.");
            return ExitCode::FAILURE;
        }
        words.trim_end().to_string()
    } else {
        text
    };
    let dir = match state_dir {
        Ok(dir) => dir,
        Err(why) => {
            eprintln!("Nothing was proposed: Lillignode has nowhere to keep it ({why}).");
            return ExitCode::FAILURE;
        }
    };
    if !config.handoffs {
        eprintln!(
            "Hand-offs are off in this Lillignode. Nothing was proposed. The person can switch them on with \
             \"handoffs\": true in its settings."
        );
        return ExitCode::FAILURE;
    }
    match lillignode::handoff::propose(dir, &to, from.as_deref(), None, &words) {
        Ok(_) => {
            println!(
                "Proposed: a hand-off to {to}. Nothing is typed into it until the person approves it on \
                 Lillignode's page."
            );
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("Nothing was proposed: {why}.");
            ExitCode::FAILURE
        }
    }
}

/// `lillignode crew`: the agents in the workspace, by the names a hand-off
/// takes, and which is the lead.
/// The local connector, as an agent's own MCP client starts it: over
/// standard input and output, until the agent closes it.
fn connector_command(state_dir: &Result<std::path::PathBuf, String>) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let given =
        |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    // The seat's key, asked for through Lillignode's key pipe and held in
    // memory only. Without it the connector still reads the crew and
    // proposes; its proposals are not tied to its seat.
    let key_file = given("--key-file").or(given("--seats")).map(std::path::PathBuf::from);
    let (seat, key) = match (given("--seats"), key_file.as_deref()) {
        (Some(_), Some(file)) => {
            let (seat, key) = lillignode::connector::seat_among(file);
            (seat, Some(key))
        }
        (_, file) => (given("--seat").map(String::from), file.map(lillignode::connector::key_by)),
    };
    let key = key.and_then(|key| {
        key.map_err(|why| {
            eprintln!("{why}. Proposals from here are not tied to this seat; they still wait for the person.")
        })
        .ok()
    });
    let named = given("--state").map(std::path::PathBuf::from);
    let state_dir = named.map_or_else(|| state_dir.clone(), Ok);
    let Ok(dir) = &state_dir else {
        eprintln!("Lillignode has no workspace folder, so the connector has nothing to read.");
        return ExitCode::FAILURE;
    };
    // A bot of a project: one tool, and its own jobs only.
    if let Some(code) = given("--bot") {
        lillignode::bot_connector::serve_here(dir, code);
        return ExitCode::SUCCESS;
    }
    if let Some(file) = key_file.filter(|f| f.is_file()) {
        std::thread::spawn(move || {
            lillignode::connector::wait_for_the_end(&file, std::time::Duration::from_secs(2));
            std::process::exit(0);
        });
    }
    lillignode::connector::serve(dir, seat.as_deref(), key.as_deref());
    ExitCode::SUCCESS
}

/// `lillignode mod list` and `lillignode mod get <name>`: the mods anyone may get.
fn mod_command(state_dir: &Result<std::path::PathBuf, String>) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mods = match state_dir {
        Ok(dir) => lillignode::mods::Mods::new(dir, page::new_word, lillignode::desktop::open_in_obsidian),
        Err(why) => {
            eprintln!("Lillignode has nowhere to keep mods: {why}.");
            return ExitCode::FAILURE;
        }
    };
    let done = match args[..] {
        ["get", name] => mods.get(name),
        ["list"] => mods.on_the_shelf().map(|found| {
            let line = |m: &serde_json::Value| {
                // The list is somebody else's text: nothing in it moves the terminal's cursor.
                let word = |name: &str| m[name].as_str().unwrap_or("").replace(char::is_control, " ");
                let here = if m["here"] == true { " (here)" } else { "" };
                format!("{}{here}: {}", word("id"), word("about"))
            };
            found.iter().map(line).collect::<Vec<_>>().join("\n")
        }),
        _ => Err("Say \"lillignode mod list\", or \"lillignode mod get\" and a name from it.".into()),
    };
    match done {
        Ok(words) => {
            println!("{words}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// `lillignode --off`: stops the agents that go on running in the background
/// with no Lillignode open, and the background Lillignode with them.
fn off_command(state_dir: &Result<std::path::PathBuf, String>) -> ExitCode {
    let ended = match state_dir {
        Ok(dir) => lillignode::remote::turn_off(dir),
        Err(why) => Err(format!("its folder could not be found ({why})")),
    };
    match ended {
        Ok(Some(n)) => {
            let agents = if n == 1 { "1 agent".to_string() } else { format!("{n} agents") };
            println!("Lillignode is off. It stopped {agents}. They come back next time you run lillignode.");
            ExitCode::SUCCESS
        }
        Ok(None) => {
            println!(
                "Nothing of Lillignode is running in the background. One open in a terminal is turned off \
                 there: the menu key, then Shift+Q."
            );
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("Lillignode was not turned off: {why}.");
            ExitCode::FAILURE
        }
    }
}

/// Claude Code's status line for a seat Lillignode started: what it hands
/// over is read on stdin, its plan and model kept in `--file`, and one line
/// printed for Claude Code to show.
fn status_line_command() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let Some(file) = args.iter().position(|a| a == "--file").and_then(|i| args.get(i + 1)) else {
        println!("Lillignode's status line was started without its file");
        return ExitCode::FAILURE;
    };
    let words = lillignode::hub::status_line_command(
        std::path::Path::new(file),
        &mut std::io::stdin().lock(),
        std::time::SystemTime::now(),
    );
    println!("{words}");
    ExitCode::SUCCESS
}

fn crew_command(state_dir: &Result<std::path::PathBuf, String>) -> ExitCode {
    let Ok(dir) = state_dir else {
        eprintln!("Lillignode has no workspace to read.");
        return ExitCode::FAILURE;
    };
    let saved = lillignode::state::load(dir).workspace;
    if saved.agents.is_empty() {
        println!("No agents are saved in this workspace.");
        return ExitCode::SUCCESS;
    }
    // Each crew's lead (a crew is the agents in one folder); older files keep one, as "lead".
    let one = |v: &serde_json::Value| {
        Some((v["name"].as_str()?.to_string(), std::path::PathBuf::from(v["folder"].as_str()?)))
    };
    let leads: Vec<(String, std::path::PathBuf)> = match saved.other.get("leads").and_then(|v| v.as_array()) {
        Some(all) => all.iter().filter_map(one).collect(),
        None => saved.other.get("lead").and_then(one).into_iter().collect(),
    };
    for agent in &saved.agents {
        let folder = agent.folder.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let is_lead = leads.iter().any(|(name, f)| *name == agent.name && *f == agent.folder);
        let mark = if is_lead { "   (its crew's lead)" } else { "" };
        println!("{} ({folder}){mark}", agent.name);
    }
    for bot in lillignode::bots::Bots::open(dir).all() {
        println!("{}   (a bot)", lillignode::engine::bot_label(bot));
    }
    if !leads.is_empty() {
        println!("--to lead names the lead of the sender's crew.");
    }
    ExitCode::SUCCESS
}

/// The keys waiting, then `first`, then what else is waiting until `until`.
/// A key that comes meanwhile is taken where its `Msg::Keyboard` stands: the
/// loop may wait a whole second once that word is gone from the queue.
fn keys_first<'a>(
    keys: &'a Receiver<Msg>,
    first: Option<Msg>,
    rest: &'a Receiver<Msg>,
    until: Instant,
) -> impl Iterator<Item = Msg> + 'a {
    let more = std::iter::from_fn(move || {
        if Instant::now() >= until {
            return None;
        }
        match rest.try_recv().ok()? {
            Msg::Keyboard => Some(keys.try_recv().unwrap_or(Msg::Keyboard)),
            other => Some(other),
        }
    });
    keys.try_iter().chain(first).chain(more)
}

/// Windows looks for a library asked for by name alone in this program's own
/// folder and the system's, and nowhere else: the terminal library asks for
/// `conpty.dll` that way, and the current folder is often a project's.
#[cfg(windows)]
fn only_our_own_libraries() -> bool {
    use windows_sys::Win32::System::LibraryLoader::{
        SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    // SAFETY: takes two flags and no pointers.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) != 0
    }
}

fn main() -> ExitCode {
    // Before anything else, so before any library is asked for.
    #[cfg(windows)]
    if !only_our_own_libraries() {
        eprintln!("Lillignode did not start: Windows would not limit where it looks for libraries.");
        return ExitCode::FAILURE;
    }
    let mut state_dir = state::default_dir();
    let (mut config, config_problem) = match &state_dir {
        Ok(dir) => config::load(dir),
        Err(_) => (Config::default(), None),
    };
    if config::terminal_takes_ctrl_keys(std::env::var("TERM_PROGRAM").ok().as_deref()) {
        config.function_keys_first();
    }
    let mut with_mods = true;
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--help" | "-h") => {
            println!("{}", help(&config));
            return ExitCode::SUCCESS;
        }
        Some("--off") => return off_command(&state_dir),
        // Opened once with no mods, for one that makes the page hard to use.
        Some("--no-mods") => with_mods = false,
        Some("mod") => return mod_command(&state_dir),
        Some("--version" | "-V") => {
            println!("Lillignode {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        // The background host, started by a window: not for a person to run.
        Some("--host") => {
            // Before anything it holds is worth taking.
            if let Err(why) = lillignode::door::lock_this_process() {
                eprintln!("The background host did not start: it could not be locked ({why}).");
                return ExitCode::FAILURE;
            }
            return match &state_dir {
                Ok(dir) => match lillignode::host::serve(
                    dir,
                    config.withheld_from_agents(),
                    if config.handoffs { lillignode::handoff::agents_env(dir) } else { Vec::new() },
                ) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(why) => {
                        eprintln!("The background host stopped: {why}.");
                        ExitCode::FAILURE
                    }
                },
                Err(why) => {
                    eprintln!("The background host has nowhere to keep its address: {why}.");
                    ExitCode::FAILURE
                }
            };
        }
        // Run by an agent: propose a hand-off, or list the crew.
        Some("handoff") => return handoff_command(&state_dir, &config),
        Some("crew") => return crew_command(&state_dir),
        Some("connector") => return connector_command(&state_dir),
        // Run by Claude Code as a seat's status line, when the hub is on.
        Some("status-line") => return status_line_command(),
        Some("--where") => {
            return match &state_dir {
                Ok(dir) => {
                    println!("workspace: {}", state::file_in(dir).display());
                    println!("settings:  {}", dir.join(config::FILE).display());
                    if config.page {
                        println!(
                            "page:      http://127.0.0.1:{}/ and a word; Lillignode shows it. {}",
                            config.page_port,
                            match (config.page_can_type, config.page_can_act) {
                                (false, false) => "Read only.",
                                (true, false) => "It can type to agents.",
                                (false, true) => "It can act on the Board.",
                                (true, true) => "It can type to agents and act on the Board.",
                            }
                        );
                        println!("page word: {}", dir.join(page::WORD_FILE).display());
                        println!("board:     {}", dir.join(lillignode::board::FILE).display());
                        if config.page_can_act {
                            println!("outbox:    {}", dir.join(lillignode::board::OUTBOX).display());
                        }
                    }
                    if let Some(problem) = &config_problem {
                        println!("\n{problem}");
                    }
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("Lillignode has nowhere to save your workspace: {why}.");
                    ExitCode::FAILURE
                }
            };
        }
        Some(other) => {
            eprintln!(
                "Lillignode does not understand \"{other}\". Nothing was started.\n\n{}",
                help(&config)
            );
            return ExitCode::FAILURE;
        }
    }

    // Held until Lillignode closes. See `state::claim`.
    let _claim = match &state_dir {
        Ok(dir) => match state::claim(dir) {
            Ok(file) => Some(file),
            Err(state::ClaimError::InUse) => {
                eprintln!(
                    "Lillignode is already open in another window and is using your workspace. \
                     Nothing was started here. Switch to that window, or close it and run lillignode again."
                );
                return ExitCode::FAILURE;
            }
            Err(state::ClaimError::Other(why)) => {
                state_dir = Err(why);
                None
            }
        },
        Err(_) => None,
    };

    let launch_dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("Lillignode cannot read the current folder ({e}). Nothing was started. Change to a folder that exists and run it again.");
            return ExitCode::FAILURE;
        }
    };

    let mut terminal = match ratatui::try_init() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Lillignode could not take over this terminal ({e}). Nothing was started. Run it in a terminal window, not through a pipe.");
            return ExitCode::FAILURE;
        }
    };
    let restore_terminal = || {
        let _ = execute!(std::io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    };
    // Ask the terminal to mark pastes, so a paste is known to be one.
    let _ = execute!(std::io::stdout(), EnableBracketedPaste);
    let window = match terminal.size() {
        Ok(size) => ratatui::layout::Rect::new(0, 0, size.width, size.height),
        Err(e) => {
            restore_terminal();
            eprintln!("Lillignode could not read the size of this terminal ({e}). Nothing was started.");
            return ExitCode::FAILURE;
        }
    };

    let (tx, rx) = mpsc::channel::<Msg>();
    // What the Board's program and the helper are given is theirs alone.
    // Agents run in this window, or, when the settings ask, in the
    // background host, so they go on running when it closes. A host that
    // cannot be reached is said, and agents run here as before.
    let supervisor = config.claude_supervisor.then(|| lillignode::supervisor::Supervisor {
        program: lillignode::local::resolve_command("claude").unwrap_or_else(|| "claude".into()),
        withheld: config.withheld_from_agents(),
    });
    let given = match (&state_dir, config.handoffs) {
        (Ok(dir), true) => lillignode::handoff::agents_env(dir),
        _ => Vec::new(),
    };
    let mut host_problem = None;
    let mut host_warning = None;
    let backend = match (&state_dir, config.keep_running) {
        (Ok(dir), true) => match lillignode::remote::RemoteAgents::attach(dir, tx.clone()) {
            Ok(mut remote) => {
                host_warning = remote.warning.take();
                Agents::Host(remote)
            }
            // Another window has the agents: this one must not start them
            // a second time.
            Err(lillignode::remote::NotAttached::Busy(why)) => {
                restore_terminal();
                eprintln!(
                    "Lillignode is already open in another window, which has your agents ({why}). Nothing \
                     was started here. Switch to that window, or quit it and run lillignode again."
                );
                return ExitCode::FAILURE;
            }
            // Not the host this file would start: its agents may be at work, so
            // no second host is put beside it.
            Err(lillignode::remote::NotAttached::Other(pid)) => {
                restore_terminal();
                eprintln!(
                    "Your agents are kept by a background Lillignode that runs from another file than this one \
                     (an earlier version, or a copy in another folder) or with other rights (as \
                     administrator), and the two do not work together. \
                     Nothing was started or stopped here. To go on, start that other Lillignode and quit it \
                     with the menu key, then Shift+Q: this stops its agents. If you no longer have it, end \
                     process {pid}, which stops them too. Then run lillignode again."
                );
                return ExitCode::FAILURE;
            }
            Err(lillignode::remote::NotAttached::Failed(why)) => {
                host_problem = Some(why);
                Agents::Here(
                    LocalAgents::new(tx.clone())
                        .withholding(config.withheld_from_agents())
                        .giving(given.clone()),
                )
            }
        },
        _ => Agents::Here(
            LocalAgents::new(tx.clone()).withholding(config.withheld_from_agents()).giving(given),
        ),
    };
    // Where the page's word is kept: beside the workspace.
    let page_folder = state_dir.as_ref().ok().cloned();
    let mut app = App::launch_with(
        backend,
        ui::agent_size(window, false),
        state_dir,
        launch_dir,
        config,
        config_problem,
        supervisor,
    );
    app.set_window(window);
    // For the first screen: which agents are on this machine (looked for,
    // not started), and whether there is a settings file at all.
    app.found_agents = Some(lillignode::kind::found(|command| {
        lillignode::local::resolve_command(command).filter(|p| lillignode::local::can_run(p))
    }));
    // Only "not there": a file that cannot be looked at is not called absent.
    app.no_settings_file = matches!(&page_folder, Some(dir)
        if matches!(std::fs::metadata(dir.join(lillignode::config::FILE)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound));
    // Cost is read from Claude Code's own records, and only when the user
    // has asked for it. Where the records are is found here, in the real
    // program only.
    if app.config.cost {
        app.engine.ws.read_cost_from(lillignode::cost::claude_folder_from_env());
        app.engine.ws.set_cost_warning(app.config.cost_warning_tokens);
    }
    app.colors = lillignode::look::depth(app.config.colors, |name| std::env::var(name).ok(), cfg!(windows));
    // The page: only when the user has asked for it. It is handed the
    // reading half; this loop publishes to the other. Only when the user
    // has also asked that it may type is it handed anything else: a way to
    // put what was typed on this loop's own queue, behind the keyboard.
    // The advisory helper, if the settings name one: started in the folder
    // Lillignode saves in, and handed to the engine, which asks it.
    if let Some(named) = app.config.helper.clone() {
        let folder = page_folder.clone().unwrap_or_else(|| std::path::PathBuf::from("."));
        match lillignode::helper::Helper::start(&named.command, &named.args, &named.env, &folder) {
            Ok(helper) => {
                app.engine.set_helper(helper);
                app.helper_started(&named.command, Ok(()));
            }
            Err(why) => app.helper_started(&named.command, Err(why)),
        }
    }
    if let (Some(dir), true) = (&page_folder, app.config.handoffs) {
        app.engine.allow_handoffs(dir.clone());
        app.engine.page_can_start = app.config.page_can_start;
        if app.config.tell_sender {
            app.engine.tell_senders();
        }
        if app.config.crew_talk {
            app.engine.crew_talk(app.config.crew_bounds);
        }
    }
    // The lead gnomes, if the settings name their folder: two scripts, run
    // with this machine's Python. What they say is shown on the page only.
    if let Some(folder) = app.config.lead_gnomes.clone() {
        let agent_folders: Vec<std::path::PathBuf> =
            app.engine.ws.entries().iter().map(|e| e.saved.folder.clone()).collect();
        let clash = lillignode::lead_gnomes::folder_clash(&folder, &agent_folders).map(|f| {
            format!(
                "an agent works in {}, which holds them or lies inside their folder; an agent there could change what Lillignode runs",
                f.display()
            )
        });
        let started = clash
            .map_or(Ok(()), Err)
            .and_then(|_| lillignode::lead_gnomes::scripts(&folder))
            .and_then(|(reentry, handoff)| {
                let python = lillignode::lead_gnomes::find_python()
                    .ok_or_else(|| "Python was not found".to_string())?;
                let r = lillignode::lead_gnomes::Gnome::start("re-entry", &python, &reentry)?;
                let h = lillignode::lead_gnomes::Gnome::start("hand-off", &python, &handoff)?;
                Ok((r, h))
            });
        match started {
            Ok((r, h)) => app.engine.set_lead_gnomes(r, h, lillignode::cost::claude_folder_from_env()),
            Err(why) => app.say_once(format!(
                "The lead gnomes were not started: {why}. Nothing else changed; the page works without them."
            )),
        }
    }
    if let Some(why) = host_problem {
        app.host_unreachable(&why);
    }
    if let Some(warning) = host_warning {
        app.say_once(warning);
    }
    app.engine.may_run_bots();
    // Claude Code's own background sessions, if the settings ask: its own
    // list, read every few seconds on a thread of its own. Only those
    // Lillignode started are shown, unless the settings ask for all.
    if let Some(named) = app.config.claude_background.clone() {
        let program = lillignode::local::resolve_command(&named).unwrap_or_else(|| named.clone().into());
        let withheld = app.config.withheld_from_agents();
        app.engine.set_background(lillignode::background::Watcher::start(program, withheld));
        app.engine.show_all_background(app.config.claude_background_all);
    }
    // Where new projects go, shared with the page: the "?" page can change it.
    let projects_home = std::sync::Arc::new(std::sync::Mutex::new(app.config.projects_folder()));
    let trust_new = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(app.config.trust_new_folders));
    // Whether the person ever said where new projects go (else the default is only a suggestion).
    let home_chosen =
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(app.config.projects_folder.is_some()));
    // What each agent's own sign-in status command says, asked in the background, and the
    // sign-ins the page starts, which ask the same way and tell the same reading.
    let (sign_in, page_sign_ins) = if app.config.page {
        let names = lillignode::guide::AGENTS.iter().map(|a| a.name).collect();
        let withheld = app.config.withheld_from_agents();
        let ask = move |name: &str| lillignode::agent_settings::sign_in(name, &withheld);
        let read = page::SignIns::new(names, ask.clone());
        let told = read.clone();
        let started = lillignode::sign_in::PageSignIns::new(app.config.withheld_from_agents(), move |name| {
            ask(name).inspect(|words| told.heard(name, words))
        });
        let started = std::sync::Arc::new(started);
        #[cfg(windows)]
        lillignode::sign_in::close_with_the_window(started.clone());
        (read, Some(started))
    } else {
        (page::SignIns::default(), None)
    };
    // Using the page from a phone: nothing runs or listens until the person sets one up.
    let phone = app.config.page_phone.then(|| {
        let tx = tx.clone();
        std::sync::Arc::new(lillignode::phone_setup::Phone::new(
            lillignode::phone_setup::find,
            page_folder.as_deref(),
            app.config.withheld_from_agents(),
            move |told| drop(tx.send(Msg::Phone(told))),
        ))
    });
    let publisher = app.config.page.then(snapshot::channel).and_then(|(publisher, reader)| {
        let typing = app.config.page_can_type.then(|| {
            let tx = tx.clone();
            let pass: page::Typing = std::sync::Arc::new(move |typed| tx.send(Msg::Typed(typed)).is_ok());
            pass
        });
        let acting = app.config.page_can_act.then(|| {
            let tx = tx.clone();
            let pass: page::Acting = std::sync::Arc::new(move |acted| tx.send(Msg::Acted(acted)).is_ok());
            pass
        });
        // The Board's adapter, if the settings name one: started here, in
        // the folder Lillignode saves in, and handed to the page and to
        // the app (which sends it what was done to a card).
        let adapter = app.config.board_adapter.clone().map(|named| {
            let folder = page_folder.clone().unwrap_or_else(|| std::path::PathBuf::from("."));
            lillignode::adapter::Link::start(&named.command, &named.args, &named.env, &folder)
                .unwrap_or_else(|why| lillignode::adapter::Link::failed(&why))
        });
        app.board_adapter = adapter.clone();
        if let Some(named) = app.config.board_adapter.clone() {
            app.adapter_named(&named.command, &named.args);
        }
        let starting = app.config.page_can_start.then(|| {
            let tx = tx.clone();
            let pass: page::Starting =
                std::sync::Arc::new(move |started| tx.send(Msg::Started(Box::new(started))).is_ok());
            pass
        });
        let turning_off = app.config.page_can_turn_off.then(|| {
            let tx = tx.clone();
            let pass: page::TurningOff = std::sync::Arc::new(move |asked| tx.send(Msg::TurnOff(asked)).is_ok());
            pass
        });
        let handing = app.config.handoffs.then(|| {
            let tx = tx.clone();
            let pass: page::Handing = std::sync::Arc::new(move |handed| tx.send(Msg::Handed(handed)).is_ok());
            pass
        });
        // Editing an agent from the page goes where the page's typing may: the same yes.
        let seating = app.config.page_can_type.then(|| {
            let tx = tx.clone();
            let pass: page::Handing = std::sync::Arc::new(move |handed| tx.send(Msg::Handed(handed)).is_ok());
            pass
        });
        let ways = page::Ways {
            phone: phone.clone().map(|phone| page::Phoning {
                visits: {
                    let phone = phone.clone();
                    std::sync::Arc::new(move || phone.visits())
                },
                ask: std::sync::Arc::new(move |action: &str, value: &str| phone.handle(action, value)),
            }),
            seating,
            typing,
            acting,
            adapter,
            starting,
            turning_off,
            react: app.config.react_page,
            notify: app.config.page_notify,
            mods: page_folder
                .as_deref()
                .filter(|_| with_mods)
                .map(|folder| std::sync::Arc::new(lillignode::mods::Mods::new(folder, page::new_word, lillignode::desktop::open_in_obsidian))),
            handing,
            // Looked for the way Lillignode starts programs; nothing is run. Check again
            // first reads PATH as a new terminal would get it.
            agents: Some(std::sync::Arc::new(|again: bool| {
                if again {
                    lillignode::local::read_path_again();
                }
                lillignode::guide::AGENTS
                    .iter()
                    .map(|a| page::KnownAgent {
                        name: a.name,
                        found: lillignode::local::resolve_command(a.command).is_some(),
                        what: a.what,
                        install: if cfg!(windows) { a.install_windows } else { a.install_unix },
                        docs: a.docs,
                    })
                    .collect()
            })),
            // Setting an agent up from the page: its maker's install line, run in view, then checked.
            setup: {
                let setups = std::sync::Arc::new(lillignode::setup::Setups::new(app.config.withheld_from_agents()));
                let set: page::SettingUp = std::sync::Arc::new(move |agent: &str, action: &str| setups.handle(agent, action));
                Some(set)
            },
            // An agent's own sign-in, which opens its own page in the browser.
            signing_in: page_sign_ins.clone().filter(|_| app.config.page_can_sign_in).map(|sign_ins| {
                let pass: page::SigningIn = std::sync::Arc::new(move |agent: &str, action: &str| {
                    sign_ins.handle(agent, action).map(|p| p.word())
                });
                pass
            }),
            // Each agent's own sign-in status command, run in the background: its
            // answer as Lillignode words it, never an account name.
            sign_in,
            // The folder Lillignode was started in decides each agent's
            // project servers.
            connector: app.config.connector,
            tell_sender: app.config.tell_sender,
            // Under the background host each seat is tied; under Claude Code's own
            // background service it is not.
            untied: app.config.claude_supervisor.then_some("claude-code"),
            projects_folder: Some(lillignode::agent_settings::shown_path(&app.config.projects_folder())),
            // The system's own folder dialog, opened only by Browse on a page that may start crews.
            choose_folder: app.config.page_can_start.then(|| {
                let home = projects_home.clone();
                let choose: page::ChooseFolder = std::sync::Arc::new(move |from: Option<String>| {
                    // Nothing typed yet: the dialog opens where new projects go now.
                    let from = from.filter(|f| !f.trim().is_empty()).or_else(|| {
                        home.lock().ok().map(|h| h.display().to_string())
                    });
                    let from = from.map(|f| match f.strip_prefix('~') {
                        Some(rest) if rest.is_empty() || rest.starts_with(['\\', '/']) => {
                            lillignode::agent_settings::home().join(rest.trim_start_matches(['\\', '/']))
                        }
                        _ => std::path::PathBuf::from(f),
                    });
                    lillignode::desktop::choose_folder(from.as_deref(), lillignode::desktop::TITLE_PROJECT_FOLDER)
                        .map(|chosen| chosen.map(|f| lillignode::agent_settings::shown_path(&f)))
                });
                choose
            }),
            // The projects Lillignode's own record knows, and what a new one's name would make.
            projects: Some({
                let home = projects_home.clone();
                let trust_new = trust_new.clone();
                let chosen = home_chosen.clone();
                let state = page_folder.clone();
                let read: page::Projects = std::sync::Arc::new(move |name: Option<&str>| {
                    let home = home.lock().map(|h| h.clone()).unwrap_or_default();
                    let shown = |p: &std::path::Path| lillignode::agent_settings::shown_path(p);
                    match name {
                        Some(name) => {
                            let check = lillignode::projects::check_new(&home, name, &shown);
                            serde_json::json!({
                                "folder": shown(&check.folder),
                                "exists": check.exists,
                                "problem": check.problem,
                            })
                        }
                        None => serde_json::json!({
                            "folder": shown(&home),
                            "trust_new_folders": trust_new.load(std::sync::atomic::Ordering::SeqCst),
                            "chosen": chosen.load(std::sync::atomic::Ordering::SeqCst),
                            "problem": lillignode::projects::cannot_make_in(&home, &shown),
                            "known": lillignode::projects::read(state.as_deref())
                                .iter()
                                .map(|k| {
                                    let (folder, path) = (shown(&k.folder), k.folder.display().to_string());
                                    serde_json::json!({ "folder": folder, "folder_path": path, "used_at": k.used_at, "name": k.name })
                                })
                                .collect::<Vec<_>>(),
                        }),
                    }
                });
                read
            }),
            // An agent's About page: read only. It reads files by the names the agent reads and
            // runs nothing, so it is offered wherever the page is.
            about: Some({
                let about: page::About = std::sync::Arc::new(|kind, folder, file| match file {
                    Some((at, check)) => lillignode::agent_settings::about_file(kind, folder, at, check),
                    None => lillignode::agent_settings::about(kind, folder),
                });
                about
            }),
            hub: app.config.hub,
            // A skill's file: opened from the hub, and changed where the page may send and
            // the settings allow, with each change's backup kept beside the saved workspace.
            skills: app.config.hub.then(|| {
                let (edits, keeps) = (app.config.hub_edits, page_folder.clone());
                let door: page::SkillDoor = std::sync::Arc::new(move |kind, folder, ask| {
                    if !edits && !lillignode::skill_files::only_reads(ask) {
                        return serde_json::json!({ "problem": "Changing skills from the hub is off in Lillignode's settings (\"hub_edits\": false). Nothing was changed." });
                    }
                    lillignode::skill_files::answer((kind, folder), ask, keeps.as_deref())
                });
                door
            }),
            settings: app.config.page_settings.then(|| {
                let folder = std::env::current_dir().unwrap_or_default();
                let withheld = app.config.withheld_from_agents();
                let read: page::Settings =
                    std::sync::Arc::new(move || lillignode::agent_settings::shown(&folder, &withheld));
                read
            }),
        };
        let watched = reader.clone();
        match page::serve(reader, app.config.page_port, page_folder.as_deref(), ways) {
            Ok(served) => {
                if let Some(phone) = &phone {
                    phone.begin(served.place(), watched);
                }
                app.page_serving(served);
                Some(publisher)
            }
            Err(why) => {
                app.page_started(Err(why));
                None
            }
        }
    });
    let mut published_at: Option<Instant> = None;
    let started = Instant::now();
    // Keys have a queue of their own, so none waits behind agents' output.
    let (keys_tx, keys_rx) = mpsc::channel::<Msg>();
    input::spawn_reader(move |input, at| {
        keys_tx.send(Msg::Input(input, at)).is_ok() && tx.send(Msg::Keyboard).is_ok()
    });

    // Measurement only: with LILLIGNODE_TIMING=<file>, record for each key how
    // long Lillignode held it before handing it to the agent, and how long until
    // the agent's response was drawn. Nothing is recorded otherwise.
    let mut timing = std::env::var_os("LILLIGNODE_TIMING").and_then(|f| std::fs::File::create(f).ok());
    let mut key_read: Option<Instant> = None;
    let mut handed_over_us = 0u128;
    let mut output_since_key = false;

    let mut draw_error = None;
    let mut painter = ui::Painter::default();
    while !app.engine.closing() {
        app.clock = started.elapsed().as_secs();
        // The window's size is asked for, not only heard about. A resize
        // that arrives in the same moment as keys can go unreported (seen
        // on Linux and macOS); the screen would then be drawn at the new
        // size while text was fitted, and agents sized, for the old one.
        if let Ok(size) = terminal.size() {
            let now = ratatui::layout::Rect::new(0, 0, size.width, size.height);
            if now != app.window() {
                app.set_window(now);
            }
        }
        // Nothing is written when the screen would be the same: see `Painter`.
        if let Err(e) = painter.paint(&mut terminal, |frame| {
            app.too_small = ui::areas(frame.area()).is_none();
            ui::render(frame, &app)
        }) {
            draw_error = Some(e);
            break;
        }
        if let (Some(t0), true, Some(file)) = (key_read, output_since_key, timing.as_mut()) {
            let _ = writeln!(file, "{handed_over_us} {}", t0.elapsed().as_micros());
            key_read = None;
        }
        output_since_key = false;

        // Block for one message, then take every key, and what else is
        // already waiting for a moment, so a burst of output costs one redraw.
        // Wake at least once a second, so a status that has gone past its
        // deadline is shown without waiting for a key or output. Sooner
        // when a copy for the page was held back, so the page is never more
        // than a moment behind.
        let mut wait = Duration::from_secs(1);
        if let Some(publisher) = &publisher {
            // Each turn of this loop follows something that may have
            // changed what the page shows, or a second of quiet.
            let since = published_at.map_or(PUBLISH_EVERY, |at| at.elapsed());
            if since >= PUBLISH_EVERY {
                // Only the screens an open page is showing are copied.
                let screens = publisher.screens_shown();
                publisher.publish(app.engine.published(SystemTime::now(), &screens));
                published_at = Some(Instant::now());
            } else {
                wait = PUBLISH_EVERY - since;
            }
        }
        let first = match rx.recv_timeout(wait) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        app.engine.ws.tick(Instant::now());
        for msg in keys_first(&keys_rx, first, &rx, Instant::now() + OUTPUT_FOR) {
            match msg {
                Msg::Keyboard => {}
                Msg::Agent(event) => {
                    output_since_key = key_read.is_some();
                    app.on_agent_event(event);
                }
                Msg::Input(Input::Key(key), read_at) => {
                    app.on_key(key);
                    key_read = Some(read_at);
                    handed_over_us = read_at.elapsed().as_micros();
                }
                Msg::Input(Input::Paste(text), _) => app.on_paste(text),
                // Its sender has stopped waiting and been told it is not
                // known whether it was done: now it is known. It was not.
                Msg::Acted(acted) if acted.asked.elapsed() > page::ANSWER_WITHIN => {}
                Msg::Started(started) if started.asked.elapsed() > page::ANSWER_WITHIN => {}
                Msg::Started(started) => {
                    app.launch_models = started.models.clone();
                    app.launch_duet = started.duet.clone();
                    app.launch_saved =
                        started.saved.iter().any(Option::is_some).then(|| lillignode::app::SavedCrew {
                            name: started.name.clone(),
                            shown: started.shown.clone(),
                            agents: started.saved.clone(),
                        });
                    let (outcome, words) = if let Some(ask) = &started.setup {
                        app.setup_from_page(&started.run, ask, started.beside)
                    } else if let Some(on) = started.trust_new_folders {
                        let done = app.trust_new_folders_from_page(&started.run, on);
                        trust_new.store(app.config.trust_new_folders, std::sync::atomic::Ordering::SeqCst);
                        done
                    } else if !started.projects_folder.trim().is_empty() {
                        let done = app.projects_folder_from_page(&started.run, &started.projects_folder);
                        if let Ok(mut home) = projects_home.lock() {
                            *home = app.config.projects_folder();
                        }
                        home_chosen
                            .store(app.config.projects_folder.is_some(), std::sync::atomic::Ordering::SeqCst);
                        done
                    } else if started.members.is_empty() {
                        app.start_team_from_page(&started.run, &started.name, &started.shown, started.join)
                    } else if let Some(beside) = started.beside {
                        app.add_to_crew_from_page(
                            &started.run,
                            beside,
                            &started.members,
                            started.helper,
                            &started.instructions,
                        )
                    } else {
                        let place = if started.project.trim().is_empty() {
                            lillignode::app::Place::Folder {
                                typed: started.folder.clone(),
                                create: started.create,
                            }
                        } else {
                            lillignode::app::Place::Project(started.project.clone())
                        };
                        app.start_crew_at_from_page_with(
                            &started.run,
                            &place,
                            &started.members,
                            started.join,
                            &started.first_message,
                        )
                    };
                    app.launch_models.clear();
                    app.launch_duet.clear();
                    app.launch_saved = None;
                    let _ = started.answer.send(page::TypedAnswer { outcome, words });
                }
                Msg::TurnOff(ask) if ask.asked.elapsed() > page::ANSWER_WITHIN => {}
                Msg::TurnOff(ask) => {
                    let (outcome, words) = app.turn_off_from_page(&ask.run);
                    let _ = ask.answer.send(page::TypedAnswer { outcome, words });
                }
                Msg::Phone(told) => app.phone_told(told),
                Msg::Handed(handed) if handed.asked.elapsed() > page::ANSWER_WITHIN => {}
                Msg::Handed(handed) => {
                    let (outcome, words) = app.handed_from_page(&handed);
                    let _ = handed.answer.send(page::TypedAnswer { outcome, words });
                }
                Msg::Typed(typed) if typed.asked.elapsed() > page::ANSWER_WITHIN => {}
                Msg::Acted(acted) => {
                    let seen = lillignode::board::Seen {
                        title: acted.title.clone(),
                        recommendation: acted.recommendation.clone(),
                    };
                    let (outcome, words) =
                        app.acted_from_page(&acted.card, &acted.action, &acted.note, &seen, acted.undo);
                    let _ = acted.answer.send(page::TypedAnswer { outcome, words });
                }
                Msg::Typed(typed) => {
                    let (outcome, words) = if !typed.choose.is_empty() {
                        app.answer_from_page(&typed.run, typed.agent, &typed.check, &typed.choose)
                    } else if !typed.keys.is_empty() {
                        app.keys_from_page(&typed.run, typed.agent, &typed.keys)
                    } else if typed.enter {
                        app.enter_from_page(&typed.run, typed.agent)
                    } else if typed.again {
                        app.again_from_page(&typed.run, typed.agent)
                    } else if !typed.next_model.is_empty() {
                        app.next_model_from_page(&typed.run, typed.agent, &typed.next_model)
                    } else if !typed.switch_model.is_empty() {
                        app.switch_model_from_page(&typed.run, typed.agent, &typed.switch_model)
                    } else if typed.by_mod {
                        app.sent_by_mod(&typed.run, typed.agent, &typed.text, typed.agreed)
                    } else {
                        app.typed_from_page(&typed.run, typed.agent, &typed.text, typed.agreed)
                    };
                    // A page that has stopped waiting is told nothing.
                    let _ = typed.answer.send(page::TypedAnswer { outcome, words });
                }
                Msg::Input(Input::Resize { cols, rows }, _) => {
                    app.set_window(ratatui::layout::Rect::new(0, 0, cols, rows));
                }
            }
        }
        if app.after_events() {
            // Once per agent per change into Needs you, whichever agent is in
            // front: Lillignode cannot tell whether its window is in view. A
            // failed write only loses the bell. Off with "bell": false.
            let mut out = std::io::stdout();
            let _ = out.write_all(b"\x07");
            let _ = out.flush();
        }
    }
    // The page is told Lillignode has gone, not left to find out.
    drop(publisher);
    // A sign-in nobody finished does not go on waiting without Lillignode.
    if let Some(sign_ins) = &page_sign_ins {
        sign_ins.close();
    }
    // Nor does a phone's way in.
    if let Some(phone) = &phone {
        phone.close();
    }
    // The Board's adapter ends with Lillignode; anything still inside its
    // ten seconds to undo is not sent.
    if let Some(adapter) = &app.board_adapter {
        adapter.stop();
    }

    let stopped = app.engine.ws.running_labels();
    let ended = app.engine.ws.ended_labels();
    let saved = app.save();
    // Cards for the person and finished-work records, as they are at the quit.
    app.engine.keep_cards(std::time::Instant::now());
    let everything = app.engine.stops_everything_on_quit();
    // Those that go on: under the background host, or Claude Code's own.
    let kept = if everything { Vec::new() } else { app.engine.ws.kept_on_quit() };
    let left = app.engine.ws.stop_all(everything);
    let stopped: Vec<String> =
        stopped.into_iter().filter(|l| !kept.contains(l) && !left.contains(l)).collect();
    restore_terminal();

    if let Some(e) = draw_error {
        eprintln!("Lillignode could not draw to this terminal ({e}) and closed.");
    }
    println!("{}", lillignode::workspace::closing_line_both(&stopped, &kept, &ended));
    if !kept.is_empty() && app.engine.ws.keeps_running() {
        println!("To turn them off without opening it: lillignode --off");
    }
    if let Some(line) = lillignode::workspace::not_ended_line(&left) {
        eprintln!("{line}");
    }
    let remembered = app.engine.ws.entries().len();
    match saved {
        Ok(()) if remembered > 0 => {
            println!("Your workspace was saved. Its agents reopen next time you run lillignode.")
        }
        Ok(()) => {}
        Err(problem) => eprintln!("{problem}"),
    }
    for problem in &app.start_problems {
        eprintln!("Earlier, on starting: {problem}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key that comes while output is being taken in is taken in the same
    /// turn: the word that it is there is gone from the queue, and the loop
    /// would otherwise sleep with the key still waiting.
    #[test]
    fn a_key_that_comes_while_output_is_taken_in_is_not_left_waiting() {
        let (tx, rx) = mpsc::channel();
        let (keys_tx, keys_rx) = mpsc::channel();
        let output = || Msg::Agent(AgentEvent::Output(lillignode::agent::AgentId(1), b"x".to_vec()));
        tx.send(output()).unwrap();
        let mut turn = keys_first(&keys_rx, Some(output()), &rx, Instant::now() + Duration::from_secs(60));
        assert!(matches!(turn.next(), Some(Msg::Agent(_))));
        assert!(matches!(turn.next(), Some(Msg::Agent(_))));
        keys_tx.send(Msg::Input(Input::Resize { cols: 1, rows: 1 }, Instant::now())).unwrap();
        tx.send(Msg::Keyboard).unwrap();
        assert!(matches!(turn.next(), Some(Msg::Input(..))), "the key is left in its queue");
        assert!(turn.next().is_none());
    }

    /// Every setting a person may put in the settings file is named in
    /// `--help`, with what is kept beside the workspace.
    #[test]
    fn help_names_every_setting_and_what_is_kept_beside_the_workspace() {
        let said = help(&Config::default());
        for setting in [
            "menu_keys",
            "cost",
            "page",
            "page_port",
            "page_can_type",
            "page_can_act",
            "page_can_start",
            "page_can_sign_in",
            "page_phone",
            "page_settings",
            "tell_sender",
            "crew_talk",
            "crew_messages",
            "crew_turns_in_a_row",
            "crew_no_progress",
            "lead_gnomes",
            "page_notify",
            "board_adapter",
            "helper",
            "claude_background",
            "keep_running",
            "handoffs",
            "connector",
            "claude_supervisor",
            "claude_background_all",
            "projects_folder",
        ] {
            assert!(said.contains(&format!("\"{setting}\"")), "--help names {setting}");
        }
        for kept in ["teams.json", "board.json", "board-outbox.jsonl"] {
            assert!(said.contains(kept), "--help names {kept}");
        }
        assert!(said.contains("then w"), "the menu key for a new address");
        assert!(said.contains(" t\nfor saved teams") || said.contains("t for saved teams"), "{said}");
    }
}
