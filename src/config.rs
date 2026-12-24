//! The user's settings: one small JSON file beside the saved workspace.
//!
//!   { "menu_keys": ["ctrl+q", "f12"], "bell": true, "cost": true,
//!     "cost_warning_tokens": 500000, "billing": "key" }
//!
//! `bell`: ring the terminal bell once when an agent starts needing you.
//! On unless set to false.
//!
//! `cost`: show what each Claude Code conversation has used. Off unless set
//! to true, or `hub` is on (its tokens per project come from the same records;
//! `"cost": false` keeps them unread). While it is off Lillignode reads none of Claude Code's records.
//!
//! `cost_warning_tokens`: a count of tokens. A conversation that reaches it
//! is marked in the sidebar and named once in a notice. It is a warning
//! only: nothing is stopped. Needs `cost` to be true.
//!
//! `billing`: "key" if Claude Code is paid for by API key, "subscription" if
//! by a subscription. With "key" the sidebar shows an estimate in dollars;
//! otherwise it shows tokens. Left out, Lillignode does not assume either.
//!
//! `colors`: "auto" (the default: Lillignode works it out from the terminal),
//! "full", "256", "16" or "none". For a terminal whose colours come out
//! wrong.
//!
//! `page`: serve a page on this machine, for a browser: each agent's status
//! and screen. On unless set to false. It listens only on this machine
//! (127.0.0.1), at `page_port` (7501 unless said), under a random word in
//! its address. Anyone with the whole address can read it.
//!
//! From 0.4 the page's abilities and the crew are on with the page unless
//! the file sets them false: `page_can_type`, `page_can_start`, `page_can_turn_off`,
//! `page_settings`, `handoffs`, `connector` and `crew_talk` (each needs the
//! one before it in the chain page, typing, hand-offs, connector, crew
//! talk), and `page_look` is "next". Set one false and what needs it is off
//! too, unless the file sets that on, which is then a mistake and said.
//!
//! `hub`: true to have the page's agent hub (`/<word>/hub`): what is left on
//! each vendor's plan, what each project has cost, each agent's model with a
//! way to change it, and what each agent has (plugins, skills, hooks,
//! scheduled tasks, tool servers). With it, each Claude Code Lillignode
//! starts is given, for that run only, a status line of Lillignode's own,
//! which is where Claude Code reports its plan and model; it takes the place
//! of the person's own status line in that seat. Off unless set to true.
//! Needs `page`.
//!
//! `hub_edits`: with the hub and `page_can_type` on, the hub can edit a
//! skill's file, copy it to another agent, turn it off and on, and make a
//! new one, each with Undo.
//! On with the hub unless set false. Needs `hub`.
//!
//! `page_can_act`: true to let that page act on the cards of its Board:
//! approve, revise, hold, done, got it. What is done is added to a file
//! beside the workspace, `board-outbox.jsonl`; the Board's own file is
//! never written. Off unless set to true, whatever `page` and
//! `page_can_type` are. Needs `page`.
//!
//! A missing file means the defaults. A file that cannot be used also means
//! the defaults, with a message saying what was wrong: a mistake in this
//! file must never leave the user without a way into the menu.

use std::path::Path;

use serde::Deserialize;

pub const FILE: &str = "config.json";
pub const DEFAULT_MENU_KEYS: [&str; 2] = ["ctrl+q", "f12"];
/// Where the page is served unless the settings file says otherwise.
pub const DEFAULT_PAGE_PORT: u16 = 7501;

/// A key that opens Lillignode's menu, as the settings file names it. The
/// terminal face decides whether a key pressed is this one (`keys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKey {
    /// Ctrl and a lower-case letter.
    Ctrl(char),
    /// Alt and a lower-case letter.
    Alt(char),
    /// F1 to F12.
    F(u8),
}

impl MenuKey {
    pub fn parse(spec: &str) -> Result<MenuKey, String> {
        let lower = spec.trim().to_ascii_lowercase();
        let bad = || {
            format!("change \"{spec}\" to ctrl+letter, alt+letter or f1 to f12; Lillignode cannot use it as a key")
        };
        if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            return if (1..=12).contains(&n) { Ok(MenuKey::F(n)) } else { Err(bad()) };
        }
        let (ctrl, letter) = match lower.split_once('+') {
            Some(("ctrl", l)) => (true, l),
            Some(("alt", l)) => (false, l),
            _ => return Err(bad()),
        };
        let mut chars = letter.chars();
        let (Some(c @ 'a'..='z'), None) = (chars.next(), chars.next()) else { return Err(bad()) };
        // These reach a terminal program as Enter, Tab, Backspace, or are the
        // keys every agent relies on to interrupt and to end input.
        if ctrl && "cdhijm".contains(c) {
            return Err(format!("pick another menu key than \"{spec}\"; agents need it"));
        }
        Ok(if ctrl { MenuKey::Ctrl(c) } else { MenuKey::Alt(c) })
    }

    /// How the key is written on screen: "Ctrl+Q", "F12".
    pub fn label(&self) -> String {
        match self {
            MenuKey::F(n) => format!("F{n}"),
            MenuKey::Alt(c) => format!("Alt+{}", c.to_ascii_uppercase()),
            MenuKey::Ctrl(c) => format!("Ctrl+{}", c.to_ascii_uppercase()),
        }
    }
}

/// How many colours the terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Any colour.
    Full,
    /// The 256 numbered colours.
    Indexed,
    /// The 16 named colours, which the terminal's own theme decides.
    Basic,
    /// No colour: bold and reversed only.
    None,
}

/// What the user asked for in the settings file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colors {
    /// Work it out from the terminal.
    #[default]
    Auto,
    Set(Depth),
}

impl Colors {
    pub fn parse(text: &str) -> Result<Colors, String> {
        match text {
            "auto" => Ok(Colors::Auto),
            "full" => Ok(Colors::Set(Depth::Full)),
            "256" => Ok(Colors::Set(Depth::Indexed)),
            "16" => Ok(Colors::Set(Depth::Basic)),
            "none" => Ok(Colors::Set(Depth::None)),
            other => Err(format!(
                "make \"colors\" \"auto\", \"full\", \"256\", \"16\" or \"none\"; it is \"{other}\""
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Never empty.
    pub menu_keys: Vec<MenuKey>,
    /// Ring the terminal bell once each time an agent starts needing you.
    pub bell: bool,
    /// Show what each conversation has used. Off unless the user asks, or the hub is on.
    pub cost: bool,
    /// The count of tokens at which a conversation is marked. A warning only.
    pub cost_warning_tokens: Option<u64>,
    /// How the user pays for Claude Code, if they have said.
    pub billing: Billing,
    /// How many colours to draw with, if the user has said.
    pub colors: Colors,
    /// Serve the page on this machine. On unless `"page": false`.
    pub page: bool,
    /// The port the page is served at.
    pub page_port: u16,
    /// Let the page type to agents. On with `page` unless set false: then
    /// the page is read only.
    pub page_can_type: bool,
    /// Let the page act on the Board's cards. Off unless the user asks,
    /// apart from `page` and from `page_can_type`.
    pub page_can_act: bool,
    /// The agent hub on the page, and Claude Code's status line for it.
    /// Off unless the user asks. Needs `page`.
    pub hub: bool,
    /// Let the hub edit and copy skills. On with `hub` unless set false.
    pub hub_edits: bool,
    /// Let the page start projects and saved teams. On with `page` unless
    /// set false: starting agents is more than typing to them.
    pub page_can_start: bool,
    /// Let the page start an agent's own sign-in, which opens its own page in
    /// the browser. On where the page can start agents unless set false.
    pub page_can_sign_in: bool,
    /// Let the page set a phone up to use it, from a button. On where the
    /// page can start agents unless set false; no phone is let in until the
    /// person has set one up.
    pub page_phone: bool,
    /// Let the page turn Lillignode off, its agents with it. On where the
    /// page can type unless set false: a read-only page stops nothing.
    pub page_can_turn_off: bool,
    /// Show, on the page, the tool servers each agent of yours has, read
    /// without starting them. On with `page` unless `"page_settings": false`.
    pub page_settings: bool,
    /// The lead gnomes' folder (with reentry/ and handoff/ in it): the
    /// catch-up line and the hand-off checklist on the page. Off unless named.
    pub lead_gnomes: Option<std::path::PathBuf>,
    /// The page may offer a notification, with a sound, when an agent comes
    /// to need you. Off unless `"page_notify": true`.
    pub page_notify: bool,
    /// When Lillignode itself makes a project's folder, empty, in a start,
    /// it answers Claude Code's question whether to trust that folder with
    /// its Yes, for the person. On unless `"trust_new_folders": false`;
    /// never for a folder that was there before.
    pub trust_new_folders: bool,
    /// What a settings file with a mistake in it names for another
    /// program: withheld from agents all the same.
    pub withheld_anyway: Vec<String>,
    /// One outside program to start and talk to over its own pipe for the
    /// Board, in place of the Board's files. Off unless named.
    pub board_adapter: Option<BoardAdapter>,
    /// One outside program Lillignode may ask what an agent that says
    /// nothing seems to be doing. Its answers are shown as guesses. Off
    /// unless named.
    pub helper: Option<BoardAdapter>,
    /// Claude Code's own background sessions, read from `claude agents
    /// --json --all`: the program to ask. Off unless
    /// `"claude_background": true` (then `claude`) or a program is named.
    pub claude_background: Option<String>,
    /// Agents keep running after the window closes, in a background host.
    /// Off unless `"keep_running": true`.
    pub keep_running: bool,
    /// Claude Code agents run under Claude Code's own supervisor (`claude
    /// --bg`), shown with `claude attach`. Off unless
    /// `"claude_supervisor": true`.
    pub claude_supervisor: bool,
    /// Every Claude Code background session in the list, not only those
    /// Lillignode started. Off unless `"claude_background_all": true`.
    pub claude_background_all: bool,
    /// Hand-offs between agents, approved on the page. On with
    /// `page_can_type`, which it needs, unless `"handoffs": false`.
    pub handoffs: bool,
    /// Each agent Lillignode starts is given the local connector for its run
    /// (`src/connector.rs`). On with `handoffs`, which it needs, unless
    /// `"connector": false`.
    pub connector: bool,
    /// Tell the agent that proposed a hand-off what became of it, and the
    /// lead when the receiver finishes: one line each, from Lillignode, as
    /// information. Off unless `"tell_sender": true` (needs `"handoffs"`).
    pub tell_sender: bool,
    /// Crew talk: each agent is told its project's goal and crew, helpers take
    /// work only from their parent, a sender is told when its hand-off is
    /// finished, a hand-off card can be approved for the whole project, and
    /// Lillignode holds the talk at its bounds. On with `connector`, which it
    /// needs, unless `"crew_talk": false`.
    pub crew_talk: bool,
    /// The bounds crew talk is held at: `"crew_messages"` (20),
    /// `"crew_turns_in_a_row"` (4) and `"crew_no_progress"` (6).
    pub crew_bounds: crate::crew_talk::Bounds,
    /// How the page looks: "next" unless the settings name "cards", "soft",
    /// "bold" or "plain" (the 0.3 page).
    pub page_look: PageLook,
    /// Where new projects live: each new project named N is this folder
    /// plus N, made only when the person presses Start. None until the
    /// settings name one (asked once, at the first start); until then
    /// `projects_folder()` gives the default, Documents\Lillignode.
    pub projects_folder: Option<std::path::PathBuf>,
}

/// The page's looks. "Next", the 0.4 look on a page of its own, unless the
/// settings name another. `React` is a try-out of a page in React; the other
/// four are the 0.3 page, styled four ways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageLook {
    Plain,
    Soft,
    Cards,
    Bold,
    #[default]
    Next,
    React,
}

impl Config {
    /// The environment variables named for the Board's program and the
    /// helper: given to those programs only, and taken out of every agent's
    /// environment.
    pub fn withheld_from_agents(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let named = [&self.board_adapter, &self.helper].into_iter().flatten().flat_map(|p| p.env.iter());
        for name in named.chain(self.withheld_anyway.iter()) {
            let same = |n: &String| if cfg!(windows) { n.eq_ignore_ascii_case(name) } else { n == name };
            if !names.iter().any(same) {
                names.push(name.clone());
            }
        }
        names
    }
}

/// The program that keeps the Board: what to run, and its arguments.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardAdapter {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// The names of the environment variables it is given, besides what
    /// any program needs to run (its path, its temporary folder, the
    /// user's folders). Nothing else of Lillignode's environment reaches it.
    #[serde(default)]
    pub env: Vec<String>,
}

/// How the user pays, which decides whether a dollar figure means anything
/// to them. Lillignode cannot tell by itself, so it is Unsaid until the user
/// says: `"billing": "key"` or `"billing": "subscription"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Billing {
    #[default]
    Unsaid,
    /// By API key: billed per token, so an estimate in dollars is shown.
    Key,
    /// A subscription: not billed per token. Tokens only.
    Subscription,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            menu_keys: DEFAULT_MENU_KEYS
                .iter()
                .map(|k| MenuKey::parse(k).expect("defaults are valid"))
                .collect(),
            bell: true,
            cost: false,
            cost_warning_tokens: None,
            billing: Billing::Unsaid,
            colors: Colors::Auto,
            page: true,
            page_port: DEFAULT_PAGE_PORT,
            page_can_type: true,
            page_can_act: false,
            hub: false,
            hub_edits: false,
            page_can_start: true,
            page_can_sign_in: true,
            page_phone: true,
            page_can_turn_off: true,
            page_settings: true,
            lead_gnomes: None,
            page_notify: false,
            trust_new_folders: true,
            withheld_anyway: Vec::new(),
            board_adapter: None,
            helper: None,
            claude_background: None,
            keep_running: false,
            handoffs: true,
            connector: true,
            tell_sender: false,
            crew_talk: true,
            crew_bounds: crate::crew_talk::Bounds::default(),
            claude_supervisor: false,
            claude_background_all: false,
            page_look: PageLook::Next,
            projects_folder: None,
        }
    }
}

impl Config {
    /// Where new projects live: the settings' `projects_folder`, else the
    /// user's Documents\Lillignode.
    pub fn projects_folder(&self) -> std::path::PathBuf {
        self.projects_folder.clone().unwrap_or_else(default_projects_folder)
    }

    /// "Ctrl+Q or F12"
    pub fn menu_keys_label(&self) -> String {
        self.menu_keys.iter().map(MenuKey::label).collect::<Vec<_>>().join(" or ")
    }

    /// Name function keys first, keeping the user's order otherwise. For
    /// terminals that take Ctrl and Alt keys for themselves (VS Code takes
    /// Ctrl+Q), so the first key named on screen is one that works there.
    /// Every key still opens the menu.
    pub fn function_keys_first(&mut self) {
        self.menu_keys.sort_by_key(|k| !matches!(k, MenuKey::F(_)));
    }
}

/// The terminal Lillignode is running in, from `TERM_PROGRAM`, when it is one
/// that keeps Ctrl+Q for itself.
pub fn terminal_takes_ctrl_keys(term_program: Option<&str>) -> bool {
    term_program == Some("vscode")
}

/// A setting that is either switched on or names the program to use.
#[derive(Deserialize)]
#[serde(untagged)]
enum OnOrProgram {
    On(bool),
    Program(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    menu_keys: Option<Vec<String>>,
    bell: Option<bool>,
    cost: Option<bool>,
    cost_warning_tokens: Option<u64>,
    billing: Option<String>,
    colors: Option<String>,
    page: Option<bool>,
    page_port: Option<u32>,
    page_can_type: Option<bool>,
    page_can_act: Option<bool>,
    hub: Option<bool>,
    hub_edits: Option<bool>,
    page_can_start: Option<bool>,
    page_can_sign_in: Option<bool>,
    page_phone: Option<bool>,
    page_can_turn_off: Option<bool>,
    page_settings: Option<bool>,
    lead_gnomes: Option<std::path::PathBuf>,
    page_notify: Option<bool>,
    trust_new_folders: Option<bool>,
    board_adapter: Option<BoardAdapter>,
    helper: Option<BoardAdapter>,
    claude_background: Option<OnOrProgram>,
    keep_running: Option<bool>,
    handoffs: Option<bool>,
    connector: Option<bool>,
    tell_sender: Option<bool>,
    crew_talk: Option<bool>,
    crew_messages: Option<u64>,
    crew_turns_in_a_row: Option<u64>,
    crew_no_progress: Option<u64>,
    claude_supervisor: Option<bool>,
    claude_background_all: Option<bool>,
    /// Retired: the first screen has one layout now. Still accepted, and
    /// ignored, so a settings file that names it is not refused.
    #[serde(rename = "welcome_look")]
    _welcome_look: Option<serde::de::IgnoredAny>,
    page_look: Option<String>,
    projects_folder: Option<std::path::PathBuf>,
}

/// The settings file's text, without the byte-order mark some Windows
/// tools put at its start.
fn read_text(path: &Path) -> std::io::Result<String> {
    std::fs::read_to_string(path).map(|t| t.strip_prefix('\u{FEFF}').map(str::to_string).unwrap_or(t))
}

fn parse(text: &str) -> Result<Config, String> {
    let file: File = serde_json::from_str(text).map_err(|e| json_fix(&e))?;
    let mut config = Config::default();
    if let Some(bell) = file.bell {
        config.bell = bell;
    }
    // Reading Claude Code's record is off unless asked, or the hub is on: its tokens come from it.
    config.cost = file.cost.unwrap_or(file.hub == Some(true));
    config.cost_warning_tokens = match file.cost_warning_tokens {
        None => None,
        Some(0) => {
            return Err(
                "give \"cost_warning_tokens\" a count above 0, or leave it out for no warning".to_string()
            );
        }
        // Said, so the user does not wait for a warning that cannot come.
        Some(_) if !config.cost => {
            return Err("add \"cost\": true, or take out \"cost_warning_tokens\", which needs it".to_string());
        }
        Some(count) => Some(count),
    };
    config.billing = match file.billing.as_deref() {
        None => Billing::Unsaid,
        Some("key") => Billing::Key,
        Some("subscription") => Billing::Subscription,
        Some(other) => {
            return Err(format!("make \"billing\" \"key\" or \"subscription\"; it is \"{other}\""));
        }
    };
    if let Some(colors) = &file.colors {
        config.colors = Colors::parse(colors)?;
    }
    // On unless the file says otherwise. Each of the page's abilities is on
    // with the page and off without it, unless the file says.
    config.page = file.page.unwrap_or(config.page);
    config.page_port = match file.page_port {
        None => DEFAULT_PAGE_PORT,
        // Said, so the user does not look for a page that is not there.
        Some(_) if !config.page => {
            return Err("add \"page\": true, or take out \"page_port\", which needs it".to_string());
        }
        Some(port @ 1024..=65535) => port as u16,
        Some(port) => {
            return Err(format!("make \"page_port\" a number from 1024 to 65535; it is {port}"));
        }
    };
    config.page_can_type = match file.page_can_type {
        // Said, so the user does not look for a box that is not there.
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_can_type\", which needs it".to_string());
        }
        can => can.unwrap_or(config.page),
    };
    config.page_can_act = match file.page_can_act {
        // Said, so the user does not look for buttons that are not there.
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_can_act\", which needs it".to_string());
        }
        can => can.unwrap_or(false),
    };
    config.hub = match file.hub {
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"hub\", which needs it".to_string());
        }
        on => on.unwrap_or(false),
    };
    config.hub_edits = match file.hub_edits {
        Some(true) if !config.hub => {
            return Err("add \"hub\": true, or take out \"hub_edits\", which needs it".to_string());
        }
        on => on.unwrap_or(config.hub),
    };
    config.page_notify = match file.page_notify {
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_notify\", which needs it".to_string());
        }
        on => on.unwrap_or(false),
    };
    config.trust_new_folders = file.trust_new_folders.unwrap_or(true);
    config.page_can_start = match file.page_can_start {
        // Said, so the user does not look for buttons that are not there.
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_can_start\", which needs it".to_string());
        }
        can => can.unwrap_or(config.page),
    };
    config.page_can_sign_in = match file.page_can_sign_in {
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_can_sign_in\", which needs it".to_string());
        }
        can => can.unwrap_or(config.page_can_start),
    };
    config.page_phone = match file.page_phone {
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_phone\", which needs it".to_string());
        }
        on => on.unwrap_or(config.page_can_start),
    };
    config.page_can_turn_off = match file.page_can_turn_off {
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_can_turn_off\", which needs it".to_string());
        }
        can => can.unwrap_or(config.page_can_type),
    };
    config.page_settings = match file.page_settings {
        Some(true) if !config.page => {
            return Err("add \"page\": true, or take out \"page_settings\", which needs it".to_string());
        }
        on => on.unwrap_or(config.page),
    };
    config.lead_gnomes = match file.lead_gnomes {
        // What they say is shown only on the page.
        Some(_) if !config.page => {
            return Err("add \"page\": true, or take out \"lead_gnomes\", which needs it".to_string());
        }
        folder => folder,
    };
    config.board_adapter = match file.board_adapter {
        // The Board is only on the page.
        Some(_) if !config.page => {
            return Err("add \"page\": true, or take out \"board_adapter\", which needs it".to_string());
        }
        Some(adapter) if adapter.command.trim().is_empty() => {
            return Err("give \"board_adapter\" a \"command\" to run, or take it out".to_string());
        }
        adapter => adapter,
    };
    config.helper = match file.helper {
        Some(helper) if helper.command.trim().is_empty() => {
            return Err("give \"helper\" a \"command\" to run, or take it out".to_string());
        }
        helper => helper,
    };
    config.claude_background = match file.claude_background {
        None | Some(OnOrProgram::On(false)) => None,
        Some(OnOrProgram::On(true)) => Some("claude".to_string()),
        Some(OnOrProgram::Program(p)) if p.trim().is_empty() => {
            return Err("give \"claude_background\" true or a program to run, or take it out".to_string());
        }
        Some(OnOrProgram::Program(p)) => Some(p),
    };
    config.keep_running = file.keep_running.unwrap_or(false);
    config.claude_supervisor = file.claude_supervisor.unwrap_or(false);
    config.claude_background_all = match file.claude_background_all {
        Some(true) if config.claude_background.is_none() => {
            return Err(
                "add \"claude_background\": true, or take out \"claude_background_all\", which needs it"
                    .to_string(),
            );
        }
        all => all.unwrap_or(false),
    };
    config.handoffs = match file.handoffs {
        // A hand-off is typing into an agent from the page.
        Some(true) if !config.page_can_type => {
            return Err(
                "add \"page\": true and \"page_can_type\": true, or take out \"handoffs\", which needs them"
                    .to_string(),
            );
        }
        on => on.unwrap_or(config.page_can_type),
    };
    config.connector = match file.connector {
        Some(true) if !config.handoffs => {
            return Err("add \"handoffs\": true, or take out \"connector\", which needs it".to_string())
        }
        on => on.unwrap_or(config.handoffs),
    };
    config.tell_sender = match file.tell_sender {
        Some(true) if !config.handoffs => {
            return Err("add \"handoffs\": true, or take out \"tell_sender\", which needs it".to_string());
        }
        on => on.unwrap_or(false),
    };
    config.crew_talk = match file.crew_talk {
        Some(true) if !config.connector => {
            return Err("add \"connector\": true, or take out \"crew_talk\", which needs it".to_string());
        }
        on => on.unwrap_or(config.connector),
    };
    for (name, given, slot) in [
        ("crew_messages", file.crew_messages, &mut config.crew_bounds.messages),
        ("crew_turns_in_a_row", file.crew_turns_in_a_row, &mut config.crew_bounds.turns),
        ("crew_no_progress", file.crew_no_progress, &mut config.crew_bounds.no_progress),
    ] {
        let Some(n) = given else { continue };
        if !config.crew_talk {
            return Err(format!("add \"crew_talk\": true, or take out \"{name}\", which needs it"));
        }
        if !(1..=1000).contains(&n) {
            return Err(format!("give \"{name}\" a whole number from 1 to 1000, or take it out"));
        }
        *slot = n as usize;
    }
    config.page_look = match file.page_look.as_deref() {
        Some("plain") => PageLook::Plain,
        Some("soft") => PageLook::Soft,
        Some("cards") => PageLook::Cards,
        Some("bold") => PageLook::Bold,
        None | Some("next") => PageLook::Next,
        Some("react") => PageLook::React,
        Some(_) => return Err(
            "give \"page_look\" one of \"plain\", \"soft\", \"cards\", \"bold\", \"next\" or \"react\", or take it out"
                .to_string(),
        ),
    };
    config.projects_folder = match file.projects_folder {
        Some(f) if !f.is_absolute() => {
            return Err("give \"projects_folder\" as a full path, from the drive, or take it out".to_string());
        }
        f => f,
    };
    let Some(specs) = file.menu_keys else { return Ok(config) };
    if specs.is_empty() {
        return Err(
            "name at least one key in \"menu_keys\"; with none there is no way into the menu".to_string()
        );
    }
    config.menu_keys = specs.iter().map(|s| MenuKey::parse(s)).collect::<Result<Vec<_>, _>>()?;
    Ok(config)
}

/// What to do about a settings file that is not valid JSON or does not
/// match the settings, said first, then what was found and where.
fn json_fix(e: &serde_json::Error) -> String {
    let full = e.to_string();
    // serde_json ends its message with " at line L column C".
    let what = full.rsplit_once(" at line ").map_or(full.as_str(), |(what, _)| what);
    let at = format!("line {}, column {}", e.line(), e.column());
    if let Some(rest) = what.strip_prefix("unknown field `") {
        let name = rest.split('`').next().unwrap_or(rest);
        return format!("take out or correct \"{name}\" at {at}; Lillignode has no such setting");
    }
    format!("correct {at}: {what}")
}

/// The default home for new projects: the user's Documents\Lillignode.
pub fn default_projects_folder() -> std::path::PathBuf {
    crate::agent_settings::home().join("Documents").join("Lillignode")
}

/// Names `projects_folder` in the settings file, as the person answered at
/// the first start. The file's own text is kept as it is: the one setting
/// goes in after its opening brace. A file that is not a settings object,
/// or that names one already, is left alone and said.
pub fn write_projects_folder(dir: &Path, folder: &Path) -> Result<(), String> {
    let path = dir.join(FILE);
    let value = serde_json::to_string(&folder.display().to_string()).map_err(|e| e.to_string())?;
    let line = format!("\"projects_folder\": {value}");
    let text = match read_text(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("{{\n  {line}\n}}\n"),
        Err(e) => return Err(format!("the settings file could not be read ({e})")),
        Ok(text) => {
            let parsed: serde_json::Value =
                serde_json::from_str(&text).map_err(|_| "the settings file is not valid JSON".to_string())?;
            let Some(object) = parsed.as_object() else {
                return Err("the settings file is not a list of settings".to_string());
            };
            if object.contains_key("projects_folder") {
                return Err("the settings file already names \"projects_folder\"".to_string());
            }
            let brace = text.find('{').ok_or("the settings file has no opening brace")?;
            let comma = if object.is_empty() { "" } else { "," };
            format!("{}{{\n  {line}{comma}{}", &text[..brace], &text[brace + 1..])
        }
    };
    // Written only if it still reads as settings, with the one setting added.
    parse(&text).map_err(|why| format!("the settings would not read after the change ({why})"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{} could not be made ({e})", dir.display()))?;
    crate::private::write_over(&path, &text)
        .map_err(|e| format!("{} could not be written ({e})", path.display()))
}

/// Sets `"projects_folder"` in the settings file in `dir`: added as
/// `write_projects_folder` adds it, or, where the file already names one,
/// only that value is replaced and every other byte is kept. Written only
/// if the file still reads as settings afterwards.
pub fn set_projects_folder(dir: &Path, folder: &Path) -> Result<(), String> {
    const KEY: &str = "\"projects_folder\"";
    const ODD: &str = "the settings file names \"projects_folder\" in a way not understood";
    let path = dir.join(FILE);
    let text = match read_text(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return write_projects_folder(dir, folder),
        Err(e) => return Err(format!("the settings file could not be read ({e})")),
        Ok(text) => text,
    };
    let parsed: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| "the settings file is not valid JSON".to_string())?;
    if !parsed.get("projects_folder").is_some_and(|v| v.is_string()) {
        return write_projects_folder(dir, folder);
    }
    // The key, its colon, then its string: only that string is replaced.
    let key = text.find(KEY).ok_or(ODD)?;
    let colon = key + KEY.len() + text[key + KEY.len()..].find(':').ok_or(ODD)?;
    let open = colon + 1 + text[colon + 1..].find('"').ok_or(ODD)?;
    let mut close = None;
    let mut escaped = false;
    for (i, c) in text[open + 1..].char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => {
                close = Some(open + 1 + i);
                break;
            }
            _ => {}
        }
    }
    let close = close.ok_or(ODD)?;
    let value = serde_json::to_string(&folder.display().to_string()).map_err(|e| e.to_string())?;
    let changed = format!("{}{}{}", &text[..open], value, &text[close + 1..]);
    parse(&changed).map_err(|why| format!("the settings would not read after the change ({why})"))?;
    crate::private::write_over(&path, &changed)
        .map_err(|e| format!("{} could not be written ({e})", path.display()))
}

/// Sets `"trust_new_folders"` in the settings file to `on`, changing only
/// that value (or adding it), and keeping every other byte.
pub fn set_trust_new_folders(dir: &Path, on: bool) -> Result<(), String> {
    const KEY: &str = "\"trust_new_folders\"";
    let path = dir.join(FILE);
    let value = if on { "true" } else { "false" };
    let text =
        match read_text(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("{{\n  {KEY}: {value}\n}}\n"),
            Err(e) => return Err(format!("the settings file could not be read ({e})")),
            Ok(text) => {
                let parsed: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|_| "the settings file is not valid JSON".to_string())?;
                let Some(object) = parsed.as_object() else {
                    return Err("the settings file is not a list of settings".to_string());
                };
                match object.get("trust_new_folders") {
                    Some(serde_json::Value::Bool(was)) => {
                        let odd = "the settings file names \"trust_new_folders\" in a way not understood";
                        let key = text.find(KEY).ok_or(odd)?;
                        let after = key + KEY.len();
                        let colon = after + text[after..].find(':').ok_or(odd)?;
                        let old = if *was { "true" } else { "false" };
                        let at = colon + 1 + text[colon + 1..].find(old).ok_or(odd)?;
                        format!("{}{value}{}", &text[..at], &text[at + old.len()..])
                    }
                    Some(_) => return Err(
                        "the settings file names \"trust_new_folders\" as something other than true or false"
                            .to_string(),
                    ),
                    None => {
                        let brace = text.find('{').ok_or("the settings file has no opening brace")?;
                        let comma = if object.is_empty() { "" } else { "," };
                        format!("{}{{\n  {KEY}: {value}{comma}{}", &text[..brace], &text[brace + 1..])
                    }
                }
            }
        };
    parse(&text).map_err(|why| format!("the settings would not read after the change ({why})"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{} could not be made ({e})", dir.display()))?;
    crate::private::write_over(&path, &text)
        .map_err(|e| format!("{} could not be written ({e})", path.display()))
}

/// Returns the settings to use and, if the file was there but unusable, what
/// to tell the user. The file stays strict: one mistake and none of it is
/// used. The message's first sentence says what that means and how to fix
/// it, so a message cut short for lack of room keeps both
/// (`App::notice_parts`).
pub fn load(dir: &Path) -> (Config, Option<String>) {
    let path = dir.join(FILE);
    let mut config = Config::default();
    let fix = match read_text(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (config, None),
        Err(e) => format!(
            "make it readable ({e}). Until then no environment variable is kept from agents, as none can be \
             read from it"
        ),
        Ok(text) => match parse(&text) {
            Ok(config) => return (config, None),
            Err(fix) => {
                // Even a file with a mistake in it keeps what it names for
                // another program from the agents: withholding fails closed.
                config.withheld_anyway = named_env(&text).unwrap_or_default();
                fix
            }
        },
    };
    let problem = format!(
        "Settings not used; to fix: {fix}. Until then every setting is at its default ({} opens the \
         menu): {}. The file was not changed. It is {}.",
        config.menu_keys_label(),
        defaults_in_words(&config),
        path.display()
    );
    (config, Some(problem))
}

/// What the defaults leave on and off, for a settings file that could not
/// be used: the things a person would look for first.
fn defaults_in_words(config: &Config) -> String {
    let page = if config.page {
        format!("the page is on, at port {}", config.page_port)
    } else {
        "the page is off".into()
    };
    let hub = if config.hub { "the agent hub is on" } else { "the agent hub is off" };
    let cost = if config.cost { "tokens are read" } else { "tokens are not read" };
    format!("{page}, {hub}, and {cost}")
}

/// The variables a settings file names for the Board's program or the
/// helper, read from the file as it is, whether or not the rest of it is
/// right. None if it is not JSON at all.
fn named_env(text: &str) -> Option<Vec<String>> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Some(env_lists_in(text));
    };
    let mut names = Vec::new();
    for program in ["board_adapter", "helper"] {
        for name in value[program]["env"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
            names.push(name.to_string());
        }
    }
    Some(names)
}

/// In a file that is not JSON at all: every quoted name in a list that
/// follows `"env"`, so a stray comma does not hand agents a key.
fn env_lists_in(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for (at, _) in text.match_indices("\"env\"") {
        let rest = &text[at + 5..];
        let Some(open) = rest.find('[') else { continue };
        let Some(close) = rest[open..].find(']') else { continue };
        for piece in rest[open + 1..open + close].split(',') {
            let name = piece.trim().trim_matches('"').trim();
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                names.push(name.to_string());
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_two_different_kinds_of_key() {
        let c = Config::default();
        assert_eq!(c.menu_keys_label(), "Ctrl+Q or F12");
        assert_eq!(c.menu_keys, [MenuKey::Ctrl('q'), MenuKey::F(12)]);
    }

    #[test]
    fn reads_the_users_keys() {
        let c = parse(r#"{"menu_keys": ["Alt+M", "f9"]}"#).unwrap();
        assert_eq!(c.menu_keys_label(), "Alt+M or F9");
        assert_eq!(c.menu_keys, [MenuKey::Alt('m'), MenuKey::F(9)]);
    }

    #[test]
    fn in_vs_code_the_function_key_is_named_first_and_both_still_work() {
        assert!(terminal_takes_ctrl_keys(Some("vscode")));
        assert!(!terminal_takes_ctrl_keys(Some("WezTerm")));
        assert!(!terminal_takes_ctrl_keys(None));
        let mut c = Config::default();
        c.function_keys_first();
        assert_eq!(c.menu_keys_label(), "F12 or Ctrl+Q");
        assert!(c.menu_keys.contains(&MenuKey::Ctrl('q')));
        // The user's own order is kept among keys of one kind.
        let mut c = parse(r#"{"menu_keys": ["alt+m", "f9", "ctrl+t", "f2"]}"#).unwrap();
        c.function_keys_first();
        assert_eq!(c.menu_keys_label(), "F9 or F2 or Alt+M or Ctrl+T");
    }

    #[test]
    fn the_projects_folder_is_documents_unless_said_and_is_written_keeping_the_file() {
        assert_eq!(Config::default().projects_folder, None);
        assert!(Config::default()
            .projects_folder()
            .ends_with(std::path::Path::new("Documents").join("Lillignode")));
        let full = if cfg!(windows) {
            r#"{"projects_folder": "D:\\Work"}"#
        } else {
            r#"{"projects_folder": "/work"}"#
        };
        assert!(parse(full).unwrap().projects_folder.unwrap().is_absolute());
        assert!(parse(r#"{"projects_folder": "work"}"#).unwrap_err().contains("\"projects_folder\""));
        let dir = std::env::temp_dir().join(format!("lillignode-config-projects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let home = std::env::temp_dir().join("Projects here");
        // No file: one is made, with that one setting.
        write_projects_folder(&dir, &home).unwrap();
        assert_eq!(load(&dir).0.projects_folder.as_deref(), Some(home.as_path()));
        assert!(write_projects_folder(&dir, &home).unwrap_err().contains("already names"));
        // A file of the person's: its own text kept, the one setting added.
        let theirs = "{\n  \"page\": true,\n  \"page_port\": 7571\n}\n";
        std::fs::write(dir.join(FILE), theirs).unwrap();
        write_projects_folder(&dir, &home).unwrap();
        let now = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(now.contains("  \"page\": true,\n  \"page_port\": 7571\n}"), "{now}");
        let (loaded, problem) = load(&dir);
        assert!(
            problem.is_none() && loaded.page && loaded.projects_folder.as_deref() == Some(home.as_path())
        );
        // Changed later (from the page's "?"): only its value is replaced, every other byte kept.
        let other = std::env::temp_dir().join("Other \"place\"");
        set_projects_folder(&dir, &other).unwrap();
        let after = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(
            after.contains(
                "  \"page\": true,
  \"page_port\": 7571
}"
            ),
            "{after}"
        );
        assert_eq!(load(&dir).0.projects_folder.as_deref(), Some(other.as_path()));
        set_projects_folder(&dir, &home).unwrap();
        assert_eq!(load(&dir).0.projects_folder.as_deref(), Some(home.as_path()));
        // Not settings: left alone.
        std::fs::write(dir.join(FILE), "[1]").unwrap();
        assert!(write_projects_folder(&dir, &home).is_err());
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "[1]");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_page_look_is_next_unless_said() {
        assert_eq!(Config::default().page_look, PageLook::Next);
        assert_eq!(parse("{}").unwrap().page_look, PageLook::Next);
        assert_eq!(parse(r#"{"page_look": "cards"}"#).unwrap().page_look, PageLook::Cards);
        assert_eq!(parse(r#"{"page_look": "plain"}"#).unwrap().page_look, PageLook::Plain);
        assert_eq!(parse(r#"{"page_look": "soft"}"#).unwrap().page_look, PageLook::Soft);
        assert_eq!(parse(r#"{"page_look": "react"}"#).unwrap().page_look, PageLook::React);
        assert!(parse(r#"{"page_look": "neon"}"#).unwrap_err().contains("\"page_look\""));
    }

    #[test]
    fn the_retired_welcome_look_is_still_accepted_and_changes_nothing() {
        for v in [r#"{"welcome_look": "stacked"}"#, r#"{"welcome_look": "big"}"#, "{}"] {
            assert_eq!(parse(v).unwrap(), parse("{}").unwrap(), "{v}");
        }
    }

    /// Crew talk is on unless the settings say otherwise, and needs the
    /// connector; its three bounds default to 20, 4 and 6, each a setting of
    /// its own. With the connector off it is off.
    #[test]
    fn crew_talk_is_on_by_default_and_its_bounds_are_settings() {
        let on = r#"{"page": true, "page_can_type": true, "handoffs": true, "connector": true"#;
        assert!(Config::default().crew_talk);
        assert!(parse("{}").unwrap().crew_talk);
        assert!(!parse(r#"{"crew_talk": false}"#).unwrap().crew_talk);
        assert!(!parse(r#"{"connector": false}"#).unwrap().crew_talk, "off with the connector");
        assert_eq!(
            Config::default().crew_bounds,
            crate::crew_talk::Bounds { messages: 20, turns: 4, no_progress: 6 }
        );
        assert!(parse(r#"{"page": true, "page_can_type": true, "handoffs": true, "connector": false, "crew_talk": true}"#)
            .unwrap_err()
            .contains("connector"));
        let c = parse(&format!("{on}, \"crew_talk\": true}}")).unwrap();
        assert!(c.crew_talk);
        let c = parse(&format!(
            "{on}, \"crew_talk\": true, \"crew_messages\": 8, \"crew_turns_in_a_row\": 2, \"crew_no_progress\": 3}}"
        ))
        .unwrap();
        assert_eq!(c.crew_bounds, crate::crew_talk::Bounds { messages: 8, turns: 2, no_progress: 3 });
        assert_eq!(parse(&format!("{on}, \"crew_messages\": 8}}")).unwrap().crew_bounds.messages, 8);
        assert!(parse(r#"{"crew_talk": false, "crew_messages": 8}"#).unwrap_err().contains("crew_talk"));
        assert!(parse(&format!("{on}, \"crew_talk\": true, \"crew_turns_in_a_row\": 0}}"))
            .unwrap_err()
            .contains("crew_turns_in_a_row"));
    }

    #[test]
    fn the_page_notifies_only_when_asked_and_only_with_the_page() {
        assert!(!Config::default().page_notify);
        assert_eq!(Config::default().claude_background, None);
        assert!(!Config::default().keep_running);
        assert!(parse(r#"{"keep_running": true}"#).unwrap().keep_running);
        assert!(Config::default().handoffs && Config::default().connector, "on in 0.4");
        assert!(!Config::default().tell_sender);
        assert!(!Config::default().claude_supervisor && !Config::default().claude_background_all);
        assert!(parse(r#"{"claude_supervisor": true}"#).unwrap().claude_supervisor);
        assert!(parse(r#"{"claude_background_all": true}"#).unwrap_err().contains("claude_background"));
        assert!(
            parse(r#"{"claude_background": true, "claude_background_all": true}"#)
                .unwrap()
                .claude_background_all
        );
        assert!(parse(r#"{"page_can_type": false, "handoffs": true}"#)
            .unwrap_err()
            .contains("page_can_type"));
        assert!(!parse(r#"{"page_can_type": false}"#).unwrap().handoffs, "off with typing");
        assert!(parse(r#"{"page": true, "page_can_type": true, "handoffs": true}"#).unwrap().handoffs);
        assert!(parse(r#"{"page": true, "page_can_type": true, "handoffs": false, "connector": true}"#)
            .unwrap_err()
            .contains("handoffs"));
        assert!(
            parse(r#"{"page": true, "page_can_type": true, "handoffs": true, "connector": true}"#)
                .unwrap()
                .connector
        );
        assert_eq!(
            parse(r#"{"claude_background": true}"#).unwrap().claude_background.as_deref(),
            Some("claude")
        );
        assert_eq!(parse(r#"{"claude_background": false}"#).unwrap().claude_background, None);
        assert_eq!(
            parse(r#"{"claude_background": "C:/x/claude.exe"}"#).unwrap().claude_background.as_deref(),
            Some("C:/x/claude.exe")
        );
        assert!(parse(r#"{"claude_background": " "}"#).unwrap_err().contains("claude_background"));
        assert!(parse(r#"{"page": true, "page_notify": true}"#).unwrap().page_notify);
        assert!(parse(r#"{"page": false, "page_notify": true}"#).unwrap_err().contains("\"page_notify\""));
    }

    #[test]
    fn a_settings_file_that_is_not_json_still_withholds_what_it_lists() {
        let text = r#"{ "board_adapter": { "command": "a", "env": ["SERVICE_URL", "SERVICE_KEY"], }, }"#;
        assert!(serde_json::from_str::<serde_json::Value>(text).is_err());
        assert_eq!(named_env(text).unwrap(), ["SERVICE_URL", "SERVICE_KEY"]);
    }

    #[test]
    fn a_settings_file_with_a_mistake_still_withholds_what_it_names() {
        let dir = std::env::temp_dir().join(format!("lillignode-withheld-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // page_can_act with the page off: a mistake, so nothing else is used.
        std::fs::write(
            dir.join(FILE),
            r#"{"page": false, "page_can_act": true, "board_adapter": {"command": "a", "env": ["SERVICE_URL", "SERVICE_KEY"]}}"#,
        )
        .unwrap();
        let (config, problem) = load(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert!(problem.is_some() && config.board_adapter.is_none());
        assert_eq!(config.withheld_from_agents(), ["SERVICE_URL", "SERVICE_KEY"]);
    }

    #[test]
    fn what_the_boards_program_and_the_helper_are_given_is_withheld_from_agents() {
        assert!(Config::default().withheld_from_agents().is_empty());
        let c = parse(
            r#"{"page": true, "page_can_act": true,
                "board_adapter": {"command": "a", "env": ["SERVICE_URL", "SERVICE_KEY"]},
                "helper": {"command": "h", "env": ["service_key", "GUESS_KEY"]}}"#,
        )
        .unwrap();
        // Windows matches names whatever their case; other systems do not.
        if cfg!(windows) {
            assert_eq!(c.withheld_from_agents(), ["SERVICE_URL", "SERVICE_KEY", "GUESS_KEY"]);
        } else {
            assert_eq!(c.withheld_from_agents(), ["SERVICE_URL", "SERVICE_KEY", "service_key", "GUESS_KEY"]);
        }
    }

    #[test]
    fn the_helper_is_off_unless_named_and_needs_a_program() {
        assert_eq!(Config::default().helper, None);
        assert_eq!(parse(r#"{"page": true}"#).unwrap().helper, None);
        let named = parse(r#"{"helper": {"command": "guess", "args": ["--fast"], "env": ["KEY"]}}"#).unwrap();
        assert_eq!(
            named.helper,
            Some(BoardAdapter {
                command: "guess".into(),
                args: vec!["--fast".into()],
                env: vec!["KEY".into()]
            })
        );
        assert_eq!(
            parse(r#"{"page": false, "helper": {"command": "g"}}"#).unwrap().helper.unwrap().command,
            "g",
            "it needs no page"
        );
        assert!(parse(r#"{"helper": {"command": " "}}"#).unwrap_err().contains("\"helper\""));
        assert!(parse(r#"{"helper": {"command": "x", "screen": true}}"#).is_err());
    }

    #[test]
    fn the_page_is_on_unless_switched_off_and_its_port_must_be_usable() {
        assert!(Config::default().page);
        assert!(parse(r#"{"bell": false}"#).unwrap().page);
        let adapter =
            parse(r#"{"page": true, "board_adapter": {"command": "python", "args": ["hub.py"]}}"#).unwrap();
        assert_eq!(
            adapter.board_adapter,
            Some(BoardAdapter { command: "python".into(), args: vec!["hub.py".into()], env: vec![] })
        );
        assert_eq!(parse(r#"{"page": true}"#).unwrap().board_adapter, None);
        assert!(parse(r#"{"page": false, "board_adapter": {"command": "python"}}"#)
            .unwrap_err()
            .contains("\"page\": true"));
        assert!(parse(r#"{"page": true, "board_adapter": {"command": " "}}"#)
            .unwrap_err()
            .contains("command"));
        assert!(parse(r#"{"page": true, "board_adapter": {"command": "x", "key": "y"}}"#).is_err());
        let on = parse(r#"{"page": true}"#).unwrap();
        assert_eq!((on.page, on.page_port), (true, DEFAULT_PAGE_PORT));
        // Tokens per project are read from Claude Code's own record: with the hub on, reading it
        // is on unless the file says otherwise.
        assert!(parse(r#"{"page": true, "hub": true}"#).unwrap().cost);
        assert!(!parse(r#"{"page": true, "hub": true, "cost": false}"#).unwrap().cost);
        assert!(!parse(r#"{"page": true}"#).unwrap().cost, "off without the hub");
        // The hub: off unless asked, and it needs the page.
        assert!(!on.hub && !Config::default().hub);
        assert!(parse(r#"{"hub": true}"#).unwrap().hub);
        assert!(parse(r#"{"page": false, "hub": true}"#).unwrap_err().contains("\"hub\""));
        assert!(parse(r#"{"hub": "yes"}"#).is_err());
        // Editing and copying skills: on with the hub unless set false, and it needs the hub.
        assert!(parse(r#"{"hub": true}"#).unwrap().hub_edits && !on.hub_edits);
        assert!(!parse(r#"{"hub": true, "hub_edits": false}"#).unwrap().hub_edits);
        assert!(parse(r#"{"hub_edits": true}"#).unwrap_err().contains("\"hub_edits\""));
        assert_eq!(parse(r#"{"page": true, "page_port": 8123}"#).unwrap().page_port, 8123);
        assert_eq!(parse(r#"{"page_port": 8123}"#).unwrap().page_port, 8123, "the page is on by default");
        // Signing in from the page: where it can start agents, unless said otherwise.
        assert!(on.page_can_sign_in && Config::default().page_can_sign_in);
        assert!(!parse(r#"{"page_can_sign_in": false}"#).unwrap().page_can_sign_in);
        assert!(!parse(r#"{"page_can_start": false}"#).unwrap().page_can_sign_in);
        assert!(!parse(r#"{"page": false}"#).unwrap().page_can_sign_in);
        assert!(parse(r#"{"page": false, "page_can_sign_in": true}"#)
            .unwrap_err()
            .contains("page_can_sign_in"));
        // Setting a phone up from the page: where it can start agents, unless said otherwise.
        assert!(on.page_phone && Config::default().page_phone);
        assert!(!parse(r#"{"page_phone": false}"#).unwrap().page_phone);
        assert!(!parse(r#"{"page_can_start": false}"#).unwrap().page_phone);
        assert!(parse(r#"{"page": false, "page_phone": true}"#).unwrap_err().contains("page_phone"));
        // Turning everything off from the page: where it can type, unless said otherwise.
        assert!(on.page_can_turn_off && Config::default().page_can_turn_off);
        assert!(!parse(r#"{"page_can_turn_off": false}"#).unwrap().page_can_turn_off);
        assert!(!parse(r#"{"page_can_type": false}"#).unwrap().page_can_turn_off, "read only stops nothing");
        assert!(parse(r#"{"page": false, "page_can_turn_off": true}"#)
            .unwrap_err()
            .contains("page_can_turn_off"));
        let off = parse(r#"{"page": false}"#).unwrap();
        assert!(!off.page && !off.page_can_type && !off.page_can_start && !off.page_settings);
        assert!(!off.handoffs && !off.connector && !off.crew_talk, "off with the page");
        // Each mistake is said, with what to do.
        let needs = parse(r#"{"page": false, "page_port": 8123}"#).unwrap_err();
        assert!(needs.starts_with("add \"page\": true"), "{needs}");
        for port in ["0", "80", "70000"] {
            let bad = parse(&format!(r#"{{"page": true, "page_port": {port}}}"#)).unwrap_err();
            assert!(bad.starts_with("make \"page_port\" a number from 1024 to 65535"), "{bad}");
        }
        assert!(parse(r#"{"page": "yes"}"#).is_err());
    }

    #[test]
    fn the_page_cannot_act_on_the_board_unless_asked_apart_from_the_other_two() {
        assert!(!Config::default().page_can_act);
        // On, and able to type, it still cannot act.
        assert!(!parse(r#"{"page": true}"#).unwrap().page_can_act);
        let typing = parse(r#"{"page": true, "page_can_type": true}"#).unwrap();
        assert!(typing.page_can_type && !typing.page_can_act);
        // Able to act, it still need not type.
        let acting = parse(r#"{"page": true, "page_can_type": false, "page_can_act": true}"#).unwrap();
        assert!(acting.page_can_act && !acting.page_can_type);
        assert!(parse(r#"{"page_can_act": true}"#).unwrap().page_can_act, "the page is on by default");
        let needs = parse(r#"{"page": false, "page_can_act": true}"#).unwrap_err();
        assert!(needs.starts_with("add \"page\": true, or take out \"page_can_act\""), "{needs}");
        assert!(!parse(r#"{"page_can_act": false}"#).unwrap().page_can_act, "off needs nothing");
        assert!(parse(r#"{"page": true, "page_can_act": 1}"#).is_err());
    }

    #[test]
    fn the_page_types_unless_switched_off_and_never_without_the_page() {
        assert!(Config::default().page_can_type);
        // On with the page, unless said; off without it.
        assert!(parse(r#"{"page": true}"#).unwrap().page_can_type);
        assert!(!parse(r#"{"page": false}"#).unwrap().page_can_type);
        let read_only = parse(r#"{"page": true, "page_can_type": false}"#).unwrap();
        assert!(!read_only.page_can_type && !read_only.handoffs, "read only: no hand-offs either");
        assert!(parse(r#"{"page": true, "page_can_type": true}"#).unwrap().page_can_type);
        // Asked for with no page: said, not passed over.
        let needs = parse(r#"{"page": false, "page_can_type": true}"#).unwrap_err();
        assert!(needs.starts_with("add \"page\": true, or take out \"page_can_type\""), "{needs}");
        assert!(!parse(r#"{"page_can_type": false}"#).unwrap().page_can_type, "off needs nothing");
        assert!(parse(r#"{"page": true, "page_can_type": "yes"}"#).is_err());
    }

    #[test]
    fn the_bell_is_on_unless_switched_off() {
        assert!(Config::default().bell);
        assert!(!parse(r#"{"bell": false}"#).unwrap().bell);
        let both = parse(r#"{"bell": false, "menu_keys": ["f9"]}"#).unwrap();
        assert!(!both.bell);
        assert_eq!(both.menu_keys_label(), "F9");
        assert!(parse(r#"{"bell": "off"}"#).is_err(), "a value that is not true or false is reported");
    }

    #[test]
    fn cost_is_off_unless_asked_for_and_a_warning_needs_it_on() {
        let c = Config::default();
        assert!(!c.cost);
        assert_eq!(c.cost_warning_tokens, None);
        assert!(!parse(r#"{"bell": false}"#).unwrap().cost);
        let c = parse(r#"{"cost": true}"#).unwrap();
        assert!(c.cost);
        assert_eq!(c.cost_warning_tokens, None);
        let c = parse(r#"{"cost": true, "cost_warning_tokens": 500000}"#).unwrap();
        assert_eq!(c.cost_warning_tokens, Some(500_000));

        let problem = parse(r#"{"cost_warning_tokens": 500000}"#).unwrap_err();
        assert!(problem.starts_with("add \"cost\": true"), "{problem}");
        assert!(parse(r#"{"cost": false, "cost_warning_tokens": 5}"#).is_err());
        let problem = parse(r#"{"cost": true, "cost_warning_tokens": 0}"#).unwrap_err();
        assert!(problem.contains("leave it out for no warning"), "{problem}");
        assert!(parse(r#"{"cost": true, "cost_warning_tokens": -5}"#).is_err());
        assert!(parse(r#"{"cost": true, "cost_warning_tokens": "500k"}"#).is_err());
        assert!(parse(r#"{"cost": "yes"}"#).is_err());
    }

    #[test]
    fn billing_is_unsaid_unless_the_user_says_and_a_misspelling_is_reported() {
        assert_eq!(Config::default().billing, Billing::Unsaid);
        assert_eq!(parse(r#"{"billing": "key"}"#).unwrap().billing, Billing::Key);
        assert_eq!(parse(r#"{"billing": "subscription"}"#).unwrap().billing, Billing::Subscription);
        let problem = parse(r#"{"billing": "api"}"#).unwrap_err();
        assert!(problem.starts_with("make \"billing\" \"key\" or \"subscription\""), "{problem}");
        assert!(parse(r#"{"billing": true}"#).is_err());
    }

    #[test]
    fn refuses_settings_that_would_lock_the_user_out_or_break_agents() {
        assert!(parse(r#"{"menu_keys": []}"#).unwrap_err().contains("no way into the menu"));
        assert!(parse(r#"{"menu_keys": ["ctrl+c"]}"#).unwrap_err().contains("agents need it"));
        assert!(parse(r#"{"menu_keys": ["q"]}"#).is_err());
        assert!(parse(r#"{"menu_keys": ["f13"]}"#).is_err());
        // A misspelt setting is reported, not ignored.
        assert!(parse(r#"{"menu_key": ["f9"]}"#).is_err());
        assert!(parse("not json").is_err());
    }

    /// An empty folder of this test's own. A process id is reused by the
    /// operating system, so a folder left by an earlier run that stopped
    /// part way can carry the same name: it is emptied first, never trusted.
    fn fresh_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-test-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_folder_left_by_an_earlier_run_is_emptied_before_use() {
        let stale = fresh_dir("stale");
        std::fs::write(stale.join(FILE), r#"{"menu_keys": ["ctrl+c"]}"#).unwrap();
        let dir = fresh_dir("stale");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(load(&dir), (Config::default(), None));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_unusable_file_falls_back_to_defaults_and_says_so() {
        let dir = fresh_dir("unusable");
        assert_eq!(load(&dir), (Config::default(), None));
        std::fs::write(dir.join(FILE), r#"{"menu_keys": ["ctrl+c"]}"#).unwrap();
        let (config, problem) = load(&dir);
        assert_eq!(config, Config::default());
        let problem = problem.unwrap();
        // What it means comes first, then how to fix it, in one sentence.
        assert!(
            problem.starts_with(
                "Settings not used; to fix: pick another menu key than \"ctrl+c\"; agents need it."
            ),
            "{problem}"
        );
        assert!(problem.contains("Ctrl+Q or F12 opens the menu"), "{problem}");
        assert!(problem.contains("was not changed"), "{problem}");
        assert!(problem.contains("every setting is at its default"), "{problem}");

        // Not JSON, or a setting that does not exist: the place is named.
        std::fs::write(dir.join(FILE), "{\n  \"colours\": \"none\"\n}").unwrap();
        let problem = load(&dir).1.unwrap();
        assert!(
            problem.starts_with(
                "Settings not used; to fix: take out or correct \"colours\" at line 2, column 11; Lillignode has no such setting."
            ),
            "{problem}"
        );
        std::fs::write(dir.join(FILE), "{\"bell\": off}").unwrap();
        let problem = load(&dir).1.unwrap();
        assert!(problem.starts_with("Settings not used; to fix: correct line 1, column 10: "), "{problem}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A settings file saved with a byte-order mark (as Windows tools
    /// often save it) is read, and a change to it keeps it readable.
    #[test]
    fn a_settings_file_that_starts_with_a_byte_order_mark_is_read() {
        let dir = fresh_dir("bom");
        std::fs::write(dir.join(FILE), "\u{FEFF}{\"page\": true, \"bell\": false}").unwrap();
        let (config, problem) = load(&dir);
        assert_eq!(problem, None);
        assert!(config.page && !config.bell, "{config:?}");
        set_trust_new_folders(&dir, true).unwrap();
        set_projects_folder(&dir, &std::env::temp_dir().join("projects")).unwrap();
        let (config, problem) = load(&dir);
        assert_eq!(problem, None);
        assert!(config.page && config.trust_new_folders, "{config:?}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
