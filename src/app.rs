//! What the user can do, and every sentence Lillignode says to them.
//!
//! Keys go to the focused agent while it is running. A menu key (by default
//! Ctrl+Q or F12) opens Lillignode's own menu. When there is no running agent
//! in front, the menu keys work directly, since nothing else could be meant.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::action::Action;
use crate::agent::{AgentBackend, AgentEvent, Size, StartError};
use crate::board;
use crate::config::{Billing, Config};
use crate::cost::{self, Cost, Usage, Waiting, WhyNot};
use crate::engine::{
    About, Answered, Engine, Event, Outcome, PageTyped, PasteOutcome, QuestionId, Refused, Room, RoomChange,
    Sent, SentAs, Unfinished, ViewOutcome, Viewed,
};
use crate::fit;
use crate::input::Pasted;
use crate::keys;
use crate::kind::AgentKind;
use crate::look::Depth;
use crate::page::{self, TypedOutcome};
use crate::state::{self, LoadOutcome};
use crate::status::{self, AgentStatus, Reading};
use crate::terminal::HISTORY_ROWS;
use crate::ui;
use crate::workspace::{split_options, AgentKey, Entry, RestoreReport, Status, Workspace};

pub const DEFAULT_COMMAND: &str = "claude";
const AGENT_PROMPT: &str = "Agent to start: ";
const FOLDER_PROMPT: &str = "Folder to work in: ";
/// The last line of the cost total at the foot of the sidebar.
const EXPERIMENTAL: &str = "  cost is experimental";
/// Said in the status report whenever a cost is shown. The count is left
/// as it is: what Claude Code stores at the start of a conversation is
/// real use, so it is explained, not hidden.
const FIRST_REQUEST: &str = "Experimental: this readout has not been checked against /usage. A \
    conversation's first request counts tens of thousands of tokens (about 59,000 in one check), most of \
    them Claude Code writing its own instructions to its cache. That is real use, and it is counted. It \
    is also why a cost warning set below that is passed by every agent at once.\n";

/// Marks in the bar's text, taken out before it is shown: where a key's
/// name starts, where the name of the mode starts, and where either ends.
/// They let the bar be drawn with keys emphasised and labels dim while the
/// words are written once, in one place.
const KEY: char = '\u{1}';
const MODE: char = '\u{3}';
const END: char = '\u{2}';

/// What a piece of the bar is, which decides how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPart {
    /// The mode the bar is in: MENU, HISTORY, STATUS REPORT.
    Mode,
    /// A key the user can press.
    Key,
    /// What a key does, and everything else.
    Label,
}

fn key(name: &str) -> String {
    format!("{KEY}{name}{END}")
}

fn mode(name: &str) -> String {
    format!("{MODE}{name}{END}")
}

/// The bar's text without the marks that say how to draw it.
fn unmarked(bar: &str) -> String {
    bar.chars().filter(|c| ![KEY, MODE, END].contains(c)).collect()
}

/// The menu, longest first, for the bar to pick the one that fits. The two
/// ways out come first, so no width can cut them off, and the last fits 80
/// columns: it leaves out r, which the bar names for an agent that has
/// ended, and v, which needs a wider window. Shift+Tab (previous agent)
/// works too and is in the README.
///
/// `view` is what v would do, or nothing when it would do nothing.
fn menu_tries(view: Option<&str>) -> [String; 3] {
    let mut usual = vec![("Esc", "back"), ("q", "quit"), ("Tab", "next"), ("n", "new"), ("e", "edit")];
    usual.extend([("r", "start"), ("s", "status"), ("PgUp", "history")]);
    usual.extend(view.map(|does| ("v", does)));
    usual.push(("t", "team"));
    let more = [
        ("j", "next that needs you"),
        ("x", "remove"),
        ("l", "lead"),
        ("b", "bots"),
        ("g", "set up"),
        ("w", "new page address"),
        ("Q", "quit and stop all"),
    ];
    let narrow = usual.iter().copied().filter(|(k, _)| !["r", "v"].contains(k)).collect();
    [[&usual[..], &more].concat(), usual, narrow].map(|items: Vec<(&str, &str)>| {
        let items: Vec<String> = items.iter().map(|(k, does)| format!("{} {does}", key(k))).collect();
        format!("{} {}", mode("MENU"), items.join("  "))
    })
}

pub enum Mode {
    /// Keys go to the focused agent if it is running.
    Normal,
    /// A menu key was pressed; the next key is a Lillignode command.
    Menu,
    /// Reading back what scrolled off the focused agent's screen.
    History,
    /// Asking for the agent to start, then the folder.
    NewAgent(NewAgent),
    Confirm(Confirm),
    /// Showing the last status report received from the focused agent.
    StatusReport,
    /// Asking for a team's name: a saved one starts it, a new one saves
    /// the agents open now.
    TeamName(String),
    /// The guided setup: one agent's steps, and what its check found.
    Guide(Guide),
    /// Editing one agent: its name, its standing instructions, or removing it.
    Seat(Seat),
    /// The projects' bots, one of them chosen.
    Bots(BotList),
}

/// As much of a bot's words as its list shows, so that the other bots stay in view.
const BOT_WORDS_SHOWN: usize = 600;
const BOT_LINES_SHOWN: usize = 8;

/// The list of bots as it stands: the one chosen, the job being typed for it,
/// and whether removing it was asked about.
#[derive(Default)]
pub struct BotList {
    pub chosen: u64,
    pub job: Option<String>,
    pub sure: bool,
}

/// The agent being edited, which part, and what is typed there.
pub struct Seat {
    pub agent: AgentKey,
    pub part: SeatPart,
    pub input: String,
    /// What the part held when it was opened: Enter with nothing typed
    /// over it changes nothing.
    shown: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SeatPart {
    Name,
    Instructions,
    Remove,
}

/// The guided setup as it stands: which agent, and its last check.
pub struct Guide {
    pub agent: usize,
    pub checked: Option<crate::guide::Checked>,
}

/// The new-agent form: the program, its options, the folder, and, when
/// options were typed or the kind is not the one the name suggests, a last
/// line that shows all of it before anything starts.
#[derive(Default)]
pub struct NewAgent {
    pub step: Step,
    /// What is being typed at this step.
    pub input: String,
    /// What was given at each step, kept so `n` at the last line goes back
    /// with nothing lost.
    command: String,
    options: String,
    folder: String,
    /// The kind chosen with Tab or `k`. None: the one the name suggests.
    kind: Option<AgentKind>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Program,
    Options,
    Folder,
    /// Everything given, shown back before it starts.
    Check,
}

impl NewAgent {
    fn kind(&self) -> AgentKind {
        self.kind.unwrap_or_else(|| AgentKind::of_command(&self.command))
    }

    fn next_kind(&mut self) {
        self.kind = Some(self.kind().next());
    }

    /// Whether the last line is needed: options were typed, or the kind is
    /// not the one the name suggests.
    fn needs_check(&self) -> bool {
        !self.options.trim().is_empty() || self.kind() != AgentKind::of_command(&self.command)
    }

    fn options_prompt(&self) -> String {
        format!("Options for {} as {}: ", self.command, kind_words(self.kind()))
    }
}

/// A kind in the words the form uses.
fn kind_words(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::ClaudeCode => "Claude Code",
        AgentKind::Codex => "Codex",
        AgentKind::Program => "a plain program",
    }
}

/// An unfinished agent as the quit question names it: with what it last
/// said, if anything.
fn named(u: &Unfinished) -> String {
    match &u.status {
        Some(s) => format!("{} ({})", u.label, s.text()),
        None => u.label.clone(),
    }
}

/// The line for options that cannot be started, longest first. What is said
/// after the reason's first sentence goes first (another way out, which
/// `k` offers too), then what the keys do is cut to one word each, then the
/// opening words go. The keys are left bare only when even one word each
/// does not fit. What to take out and why are kept to the last.
fn refusal_tries(why: &str) -> [String; 5] {
    let first = why.split_once(". ").map_or(why, |(first, _)| first);
    [
        format!("Cannot start it as typed. n: change it, k: another kind, Esc: cancel   {why}."),
        format!("Cannot start it as typed. n: change it, k: another kind, Esc: cancel   {first}."),
        format!("Cannot start it as typed. n change, k kind, Esc cancel   {first}."),
        format!("n change, k kind, Esc cancel   {first}."),
        format!("n / k / Esc   {first}."),
    ]
}

/// What starting an agent as this kind means, said before it starts.
fn kind_means(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::ClaudeCode => "it continues its conversation next time",
        AgentKind::Codex => "a new conversation each time",
        AgentKind::Program => "status only if it reports one",
    }
}

/// In the state folder: where new projects go was asked.
const PROJECTS_ASKED: &str = "projects-asked";

/// What the first start asks on the welcome screen, after the page is served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstAsk {
    /// "Open the page in your browser, or stay here?"
    OpenPage,
    /// "Where do new projects go?", with the folder shown.
    ProjectsFolder,
    /// The folder dialog could not be shown: the folder is typed instead.
    ProjectsFolderTyped,
}

/// What the folder dialog answers: the folder picked, none, or why there is no dialog.
type Chosen = Result<Option<PathBuf>, String>;

/// Where the folder dialog opens: the projects folder itself, or the nearest folder
/// above it that exists. Never left to the system's own starting place.
fn dialog_start(projects: &Path) -> Option<PathBuf> {
    projects.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf)
}

/// A folder for new projects as typed: a full path (or `~`), where folders
/// can be made. Why not, if not.
fn typed_projects_folder(typed: &str) -> Result<PathBuf, String> {
    let typed = typed.trim();
    let folder = match typed.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['\\', '/']) => {
            crate::agent_settings::home().join(rest.trim_start_matches(['\\', '/']))
        }
        _ => PathBuf::from(typed),
    };
    if typed.is_empty() || !folder.is_absolute() {
        return Err("Give the folder's full path, from the drive.".to_string());
    }
    let shown = |p: &std::path::Path| crate::agent_settings::shown_path(p);
    match crate::projects::cannot_make_in(&folder, &shown) {
        Some(why) => Err(why),
        None => Ok(folder),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    /// The engine's question about closing an agent, by its id.
    Close(QuestionId),
    /// The engine's question about quitting, by its id.
    Quit(QuestionId),
    /// The engine's question about a paste of several lines into an agent
    /// that would take each line as a separate Enter, by its id. The
    /// engine holds the paste.
    Paste(QuestionId),
    /// The engine's question about changing between one agent on screen
    /// and two while an agent is waiting for the user, by its id: every
    /// agent is told a new size and redraws.
    View(QuestionId),
    /// Stop showing the waiting parts of the agent in front. Asked from
    /// its status report.
    Parts,
    /// Keep the agents open now as the team named in `team_asked`.
    SaveTeam,
    /// Start the saved team named in `team_asked`; `s` saves over it with
    /// the agents open now.
    StartTeam,
    /// Quit while agents would go on in the background: leave them running,
    /// or turn everything off. The face's own question: neither is a
    /// surprise the engine must guard, and `Quit` still asks before
    /// stopping an agent at work.
    Leave,
    /// Give the page a new address: the one it has stops working at once.
    /// The face's own question: the engine holds nothing of the page.
    NewAddress,
}

/// A saved team whose agents start in another project.
pub struct SavedCrew {
    /// Its name and its fingerprint, as the page showed them.
    pub name: String,
    pub shown: String,
    /// Which of its agents each member is, in order; None is a new agent.
    pub agents: Vec<Option<usize>>,
}

pub struct App<B: AgentBackend> {
    pub engine: Engine<B>,
    /// The first agent the last crew start started, if one did.
    started_first: Option<AgentKey>,
    /// The model the page picked for each member of the start in hand, in
    /// order ("" for its default): for that launch only, set and cleared
    /// around it. Never written into the agent's own settings.
    pub launch_models: Vec<String>,
    /// Which members of the start in hand Duet is to reach, set and cleared
    /// with `launch_models`.
    pub launch_duet: Vec<bool>,
    /// The saved team that members of the start in hand come from, set and
    /// cleared with `launch_models`.
    pub launch_saved: Option<SavedCrew>,
    pub mode: Mode,
    pub config: Config,
    /// The latest thing the user should know. Stays until replaced, except
    /// a refusal (`refuse`), which goes at the next menu action.
    pub notice: Option<String>,
    /// The notice that said an action was refused, while it is still shown.
    /// It is about a key already pressed, so it does not stay to crowd what
    /// comes next, such as who needs you.
    refused: Option<String>,
    /// What is wrong with the settings file, led by how to fix it. Shown
    /// before any other notice and never cut before the fix; it goes at the
    /// next menu action, and is said again when Lillignode closes.
    settings_problem: Option<String>,
    /// The workspace could not be saved after a change. Shown before any
    /// other notice, and nothing that happens later replaces it: it goes at
    /// the next menu action, or when a save works again.
    save_problem: Option<String>,
    /// Problems found on starting, repeated on the way out so they remain in
    /// the terminal after Lillignode closes.
    pub start_problems: Vec<String>,
    /// Set by the caller each time it draws: the window cannot show agents.
    pub too_small: bool,
    /// How many colours to draw with. Full unless the caller says otherwise.
    pub colors: Depth,
    /// Whole seconds since Lillignode started, set by the caller before it
    /// draws. A Working agent's sign in the sidebar moves with it.
    pub clock: u64,
    /// The first agent the sidebar showed last time it was drawn, when not
    /// all of them fit. Kept so the list moves only as far as it must.
    pub sidebar_top: std::cell::Cell<usize>,
    /// The first line of the status report on screen, while it is open.
    pub report_top: usize,
    /// The window, as last told by `set_window`. Decides whether two
    /// agents fit side by side, and what size agents are given.
    window: Rect,
    /// The folder Lillignode was started in: the default for a new agent.
    launch_dir: PathBuf,
    /// The value of Claude Code's status off switch where Lillignode was
    /// started, if set. Every agent inherits it. Lillignode leaves it alone.
    status_off_switch: Option<String>,
    /// The Unknown notices now on screen, each with its words, so one that
    /// stops being true can be taken back. The engine says when each is
    /// given and when it is taken back.
    unknown_notice_up: Vec<(AgentKind, String)>,
    /// Windows only: Microsoft's newer pseudo-terminal is not beside
    /// `lillignode.exe`, so Claude Code's status cannot get through.
    pub newer_pty_missing: bool,
    /// The page's address, word and all, while it is being served.
    page_address: Option<String>,
    /// Who can do what with that address, said with it wherever it is shown.
    page_who: Option<String>,
    /// The page being served: held to give it a new address when asked.
    page: Option<page::Served>,
    /// The page was handed the way to type to agents.
    page_types: bool,
    /// The page was handed the way to act on the Board's cards.
    page_acts: bool,
    /// Where the Board's file and its outbox are: the folder Lillignode
    /// saves in, if it has one.
    board_folder: Option<PathBuf>,
    /// The Board's adapter, when the settings name one (running, or saying
    /// why not). With one, nothing goes to the outbox file.
    pub board_adapter: Option<crate::adapter::Link>,
    /// The program named, as said in the status report.
    board_adapter_named: Option<String>,
    /// Whether the helper's stopping has been said.
    helper_stop_said: bool,
    /// The last usage-limit notice, and whose: taken down when that agent
    /// leaves the limit, so it never says what is no longer true.
    limit_notice: Option<(String, String)>,
    /// The team a question about a team is about.
    team_asked: String,
    /// The fingerprint of the team as the question showed it: the answer
    /// starts that team, or nothing if it has changed since.
    team_digest: String,
    /// The page may start saved teams.
    page_starts: bool,
    /// The agents Lillignode knows by name that were found on this
    /// machine's PATH when it started, for the first screen: each command
    /// and what it is called. None: not looked for.
    pub found_agents: Option<Vec<(&'static str, &'static str)>>,
    /// There is no settings file: said on the first screen, so a reader
    /// knows nothing is wrong with that.
    pub no_settings_file: bool,
    /// Why the page's address will not be the same next start, if it will
    /// not.
    page_word_not_kept: Option<String>,
    /// What a start asks, one at a time: open the page (every start, once
    /// in it), then where new projects go (once ever, on the welcome screen).
    first_ask: Option<FirstAsk>,
    /// The offer to open the page was made in this run.
    page_offered: bool,
    /// Every start lands on the first screen, agents back or not; Enter or Tab goes to them.
    home: bool,
    /// How many agents there were while the first screen was shown: one more, and it is left.
    home_count: usize,
    /// Opens the page in the person's browser. Only `o` at the offer calls it;
    /// tests put a stand-in here.
    pub open_page: fn(&str) -> Result<(), String>,
    /// Opens a file a finished-work record names, with its own program. Only
    /// Open on that record calls it, once the engine has checked the file;
    /// tests put a stand-in here.
    pub open_file: fn(&Path) -> Result<(), String>,
    /// The system's own folder dialog, given where it opens and its title.
    /// Only `c` at the projects question calls it, on a thread of its own so
    /// Lillignode and the page go on while it is open; tests put a stand-in
    /// here.
    pub choose_folder: fn(Option<&Path>, &str) -> Chosen,
    /// The folder dialog's answer, while it is open.
    choosing: Option<std::sync::mpsc::Receiver<Chosen>>,
    /// The folder typed where the dialog could not be shown.
    typed_folder: String,
}

/// Said when the workspace could not be saved, with the reason.
fn save_failed(why: &str) -> String {
    format!(
        "Could not save your workspace ({why}). The last saved workspace is unchanged; changes since then \
         will not be restored."
    )
}

/// Said when the view cannot change because no agent can be shown at all.
const TOO_SMALL_FOR_VIEW: &str =
    "This window is too small to show agents, so the view was not changed. Make it bigger.";

/// Said after a paste whose tabs became spaces.
const TABS_SAID: &str = " Its tabs were sent as spaces, so none was taken as a press of Tab.";

/// "Ctrl+C, Ctrl+D", up to three different ones, then how many more.
fn control_names(left_out: &[char]) -> String {
    let mut names: Vec<String> = Vec::new();
    for c in left_out {
        let name = crate::input::control_name(*c);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let more = names.len().saturating_sub(3);
    names.truncate(3);
    let names = names.join(", ");
    if more > 0 {
        format!("{names} and {more} more")
    } else {
        names
    }
}

/// A card's title as a notice may show it: nothing that draws no
/// character or turns the text after it around, and no more than a notice
/// would ever have room for.
fn shown_title(title: &str) -> String {
    const TURNS_TEXT: &str =
        "\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{200e}\u{200f}";
    title
        .chars()
        .filter(|c| !c.is_control() && fit::char_width(*c) > 0 && !TURNS_TEXT.contains(*c))
        .take(60)
        .collect()
}

/// Said when a paste, or text from the page, was nothing but control
/// characters.
fn only_controls_sentence(left_out: &[char]) -> String {
    format!(
        "Nothing was pasted: the text was only control characters ({}). Nothing was sent.",
        control_names(left_out)
    )
}

/// The question about text that would go to an agent line by line, and
/// why it is asked. The terminal puts its keys between the two; the page
/// has buttons.
fn line_by_line_question(lines: usize, label: &str) -> (String, &'static str) {
    (
        format!("Paste {lines} lines into {label} one line at a time?"),
        "It does not take a paste as one block, so each line would be entered as if you pressed Enter \
         after it.",
    )
}

/// Said after a paste was sent, with what was taken out of it and whether
/// its tabs became spaces.
fn pasted_sentence(sent: &Sent) -> String {
    let how = if sent.how == SentAs::LineByLine { " line by line" } else { "" };
    let tabs = if sent.tabs { TABS_SAID } else { "" };
    format!("Pasted into {}{how}.{}{tabs}", sent.label, left_out_sentence(&sent.left_out))
}

/// " 2 control characters were left out (Ctrl+C, Ctrl+D).", or empty
/// when none were. Starts with a space, to follow a sentence.
fn left_out_sentence(left_out: &[char]) -> String {
    match left_out.len() {
        0 => String::new(),
        1 => format!(" 1 control character was left out ({}).", control_names(left_out)),
        n => format!(" {n} control characters were left out ({}).", control_names(left_out)),
    }
}

/// "a", "a and b", "a, b and c".
fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// How long a part has said it is waiting: "waiting since 52 minutes ago".
/// A waiting part is not ended by a clock, so its age is always said.
/// A program named in the settings, made safe to show inside a sentence:
/// no control character or hidden character, and at most 80 columns.
fn shown_command(command: &str) -> String {
    let clean: String = command.chars().map(|c| if crate::teams::hidden(c) { ' ' } else { c }).collect();
    fit::clip(clean.trim(), 80)
}

fn waiting_since(at: SystemTime) -> String {
    format!("waiting since {}", ago(Some(at)))
}

/// One part of a program, for the status report: its name, its id, what
/// it last said and when.
fn part_line(part: &status::Part) -> String {
    let id = match part.id.as_str() {
        "" => "an id the format does not allow".to_string(),
        id => format!("id {id}"),
    };
    let said = match &part.state {
        status::PartState::Waiting(kind) => {
            let kind = kind.map(|k| format!(" ({})", k.word())).unwrap_or_default();
            let dismissed = if part.dismissed { ", no longer shown at your word" } else { "" };
            format!("waiting for you{kind}, {}{dismissed}", waiting_since(part.since))
        }
        status::PartState::Said(said) => format!("{}, {}", said.text(), ago(Some(part.at))),
        status::PartState::NotUnderstood => format!("not understood, {}", ago(Some(part.at))),
    };
    format!("  {} ({id}): {said}\n", part.name())
}

fn ago(when: Option<SystemTime>) -> String {
    let Some(secs) = when.and_then(|t| t.elapsed().ok()).map(|d| d.as_secs()) else {
        return "at an unknown time".to_string();
    };
    match secs {
        0..=59 => "less than a minute ago".to_string(),
        60..=3599 => format!("{} ago", plural((secs / 60) as usize, "minute", "minutes")),
        3600..=86_399 => format!("{} ago", plural((secs / 3600) as usize, "hour", "hours")),
        _ => format!("{} ago", plural((secs / 86_400) as usize, "day", "days")),
    }
}

/// What to say about a saved workspace that could not be read. None when it
/// was read normally or there was none.
pub fn load_problem_text(outcome: &LoadOutcome) -> Option<String> {
    // The kept file is named, not its whole path: a notice too long for its
    // rows loses its middle, and a long folder would push the reason out.
    // It sits beside the workspace file, which `lillignode --where` names.
    let kept = |path: &Path| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    match outcome {
        LoadOutcome::Nothing | LoadOutcome::Loaded => None,
        LoadOutcome::UsedPrevious { unreadable_kept_as, previous_saved, why } => Some(format!(
            "Your saved workspace could not be read: {why}. Loaded the previous copy, saved {}. \
             The unreadable file was kept beside it, as {}.",
            ago(*previous_saved),
            kept(unreadable_kept_as)
        )),
        LoadOutcome::Lost { unreadable_kept_as, why, earlier_kept_as: None } => Some(format!(
            "Your saved workspace could not be read: {why}. There is no earlier copy, so the \
             workspace starts empty. The unreadable file was kept beside it, as {}.",
            kept(unreadable_kept_as)
        )),
        // The earlier copy's name is the same with `.earlier` added, so it is
        // not named again: two names would not fit the notice.
        LoadOutcome::Lost { unreadable_kept_as, why, earlier_kept_as: Some(_) } => Some(format!(
            "Your saved workspace and its earlier copy were damaged: {why}. Both were set aside, as {} \
             and its earlier copy, so the workspace starts empty.",
            kept(unreadable_kept_as)
        )),
        LoadOutcome::EarlierLost { kept_as, why } => Some(format!(
            "Your saved workspace's earlier copy, the only one there, was damaged: {why}. It was set \
             aside, as {}, so the workspace starts empty.",
            kept(kept_as)
        )),
    }
}

/// What to say about restoring. None when there was nothing to restore.
///
/// "continuing its conversation" is said only of agents that were asked to
/// continue. If one then cannot, a later message corrects it.
pub fn restore_text(report: &RestoreReport) -> Option<String> {
    let total = report.restored.len() + report.not_restored.len();
    if total == 0 {
        return None;
    }
    let came_back: Vec<String> = report
        .restored
        .iter()
        .map(|r| {
            let how = if r.still_running {
                "still running"
            } else if r.continuing {
                "continuing its conversation"
            } else {
                "new conversation"
            };
            format!("{} ({how})", r.label)
        })
        .collect();
    // Said first: what went on running while Lillignode was closed.
    let kept = report.restored.iter().filter(|r| r.still_running).count();
    let kept = match kept {
        0 => String::new(),
        1 => "1 agent kept running while Lillignode was closed. ".to_string(),
        n => format!("{n} agents kept running while Lillignode was closed. "),
    };
    if report.not_restored.is_empty() {
        return Some(format!(
            "{kept}Restored {}: {}.",
            plural(total, "agent", "agents"),
            came_back.join(", ")
        ));
    }
    let failures: Vec<String> =
        report.not_restored.iter().map(|(label, why)| format!("{label}: {why}")).collect();
    let restored = if came_back.is_empty() { String::new() } else { format!(" ({})", came_back.join(", ")) };
    // r is offered only where starting again can help.
    let cannot_help =
        report.not_restored.iter().filter(|(_, why)| crate::workspace::start_again_cannot_help(why)).count();
    let way_out = if cannot_help == 0 {
        "Switch to one, fix the cause, then r to try again or x to remove it."
    } else if cannot_help == report.not_restored.len() {
        "Switch to one, then x to remove it; r will not help."
    } else {
        "Switch to one, then x to remove it, or fix the cause and r to try again where r can help."
    };
    Some(format!(
        "{kept}Restored {} of {}{restored}. Not restored: {}. Each is still in your workspace. {way_out}",
        report.restored.len(),
        plural(total, "agent", "agents"),
        failures.join("; ")
    ))
}

impl<B: AgentBackend> App<B> {
    /// Load the saved workspace, reopen its agents, and say what happened.
    pub fn launch(
        backend: B,
        size: Size,
        state_dir: Result<PathBuf, String>,
        launch_dir: PathBuf,
        config: Config,
        config_problem: Option<String>,
    ) -> Self {
        Self::launch_with(backend, size, state_dir, launch_dir, config, config_problem, None)
    }

    /// As `launch`, with Claude Code agents under Claude Code's own
    /// supervisor when one is given: set before the workspace is restored.
    pub fn launch_with(
        backend: B,
        size: Size,
        state_dir: Result<PathBuf, String>,
        launch_dir: PathBuf,
        config: Config,
        config_problem: Option<String>,
        supervisor: Option<crate::supervisor::Supervisor>,
    ) -> Self {
        let mut ws = Workspace::new(backend, size);
        if let Ok(dir) = &state_dir {
            ws.keep_add_ons_in(dir.join("kit"));
        }
        if let Some(supervisor) = supervisor {
            ws.supervise_claude(supervisor);
        }
        let mut engine = Engine::new(ws);
        engine.settings_problem = config_problem.clone();
        // The connector, before any agent is started, so restored agents are given it too.
        if let (Ok(dir), true) = (&state_dir, config.connector && config.handoffs) {
            if let Ok(exe) = std::env::current_exe() {
                engine.ws.withheld = config.withheld_from_agents();
                engine.use_connector(dir.clone(), exe);
            }
        }
        // The hub, before any agent is started, so restored Claude Code agents are given its status line.
        if let (Ok(dir), true) = (&state_dir, config.hub) {
            if let Ok(exe) = std::env::current_exe() {
                engine.use_hub(dir, exe);
            }
        }
        let board_folder = state_dir.as_ref().ok().cloned();
        let mut start_problems: Vec<String> = config_problem.iter().cloned().collect();
        let mut said = Vec::new();
        match &state_dir {
            Ok(dir) => {
                let loaded = state::load(dir);
                if let Some(problem) = load_problem_text(&loaded.outcome) {
                    said.push(problem.clone());
                    start_problems.push(problem);
                }
                engine.save_in(dir.clone());
                // The engine saves at once: restoring may have given agents
                // new conversation ids.
                said.extend(restore_text(&engine.restore(loaded.workspace)));
                // Where the connector could not be given to an agent, said with why.
                for (seat, why) in std::mem::take(&mut engine.ws.kit_problems) {
                    said.push(format!("{seat} was started without the connector: {why}."));
                }
                for (seat, why) in std::mem::take(&mut engine.ws.untied) {
                    said.push(untied_words(&seat, &why));
                }
                for (seat, options) in std::mem::take(&mut engine.ws.other_options) {
                    said.push(other_options_words(&seat, &options));
                }
            }
            Err(why) => said.push(format!(
                "Lillignode has nowhere to save your workspace ({why}). It works, but nothing will \
                 be restored next time."
            )),
        }
        let notice = (!said.is_empty()).then(|| said.join(" "));
        let home_count = engine.ws.entries().len();
        let mut app = Self {
            home: true,
            home_count,
            started_first: None,
            launch_models: Vec::new(),
            launch_duet: Vec::new(),
            launch_saved: None,
            engine,
            mode: Mode::Normal,
            config,
            notice,
            refused: None,
            settings_problem: config_problem,
            save_problem: None,
            start_problems,
            too_small: false,
            colors: Depth::Full,
            clock: 0,
            report_top: 0,
            sidebar_top: std::cell::Cell::new(0),
            window: Rect::default(),
            launch_dir,
            status_off_switch: std::env::var(status::OFF_SWITCH).ok(),
            unknown_notice_up: Vec::new(),
            newer_pty_missing: newer_pty_missing(),
            page_address: None,
            page_who: None,
            page: None,
            page_types: false,
            page_acts: false,
            board_folder,
            board_adapter: None,
            board_adapter_named: None,
            limit_notice: None,
            helper_stop_said: false,
            team_asked: String::new(),
            team_digest: String::new(),
            page_starts: false,
            found_agents: None,
            no_settings_file: false,
            page_word_not_kept: None,
            first_ask: None,
            page_offered: false,
            open_page: crate::desktop::open_in_browser,
            open_file: crate::desktop::open_file,
            choose_folder: crate::desktop::choose_folder,
            choosing: None,
            typed_folder: String::new(),
        };
        app.say_events();
        app
    }

    /// Save the workspace. On failure the user is told, and what was saved
    /// before is left as it was.
    pub fn save(&mut self) -> Result<(), String> {
        self.engine.save().map_err(|why| save_failed(&why))
    }

    pub fn on_agent_event(&mut self, event: AgentEvent) {
        self.engine.handle(event);
        self.say_events();
    }

    /// Say what the engine reports has happened, oldest first. The engine
    /// saves the workspace after a change; a save that failed is one of the
    /// things said. Returns true if an agent began to need you or a
    /// hand-off card began to wait for you.
    fn say_events(&mut self) -> bool {
        self.settle_home();
        let still_here =
            "It is still in your workspace. Switch to it, then r to start it again or x to remove it.";
        let mut began = false;
        for event in self.engine.take_events() {
            // What happened to an agent or to the saved workspace replaces
            // the notice. What is said once in a run goes before it.
            let text = match event {
                Event::BeganNeedingYou { .. } => {
                    began = true;
                    continue;
                }
                // A process that has just started: said only when nothing else is being said, since a
                // start from the terminal or the page already says more (a card's start says nothing else).
                Event::Started { label, .. } => {
                    if self.notice.is_none() {
                        self.notice = Some(format!("Started {label}."));
                    }
                    continue;
                }
                // Waiting on time, not on you: said, with no bell.
                Event::ReachedUsageLimit { label, resets, .. } => {
                    let text = format!(
                        "{label} says it has reached a usage limit and cannot work until it resets ({}). \
                         Wait for it, or switch it to another account or plan. The sidebar shows the limit \
                         until it says otherwise.",
                        crate::status::resets_words(resets, std::time::SystemTime::now())
                    );
                    self.limit_notice = Some((label, text.clone()));
                    text
                }
                // What was said of the limit is no longer true: taken down,
                // if it is still up.
                Event::LeftUsageLimit { label, .. } => {
                    if let Some((who, text)) = self.limit_notice.take() {
                        if who != label {
                            self.limit_notice = Some((who, text));
                        } else if self.notice.as_deref() == Some(text.as_str()) {
                            self.notice = None;
                        }
                    }
                    continue;
                }
                Event::StatusBack { kind } => {
                    self.take_back_unknown_notice(kind);
                    continue;
                }
                // Never replaces a notice already up (it may be a failure
                // the user still has to act on): it goes first, the other
                // after it.
                Event::StatusUnavailable { kind, why } => {
                    if let Some(who) = kind.reporter() {
                        let text = self.unknown_notice(who, why);
                        self.unknown_notice_up.push((kind, text.clone()));
                        self.say_first(text);
                    }
                    continue;
                }
                Event::CostUnreadable { label, .. } => {
                    let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
                    self.say_first(format!(
                        "Cost shows unknown for {label}: Lillignode could not read Claude Code's record of \
                         it. Agents work as before; nothing was changed. {menu} then s says why."
                    ));
                    continue;
                }
                // Only told: no key is held, no agent stopped, no bell rung.
                Event::PassedCostWarning { label, tokens, .. } => {
                    let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
                    let limit = self.engine.ws.cost_warning().map(cost::short).unwrap_or_default();
                    self.say_first(format!(
                        "Warning only, nothing stopped: {label} is past your cost warning ({} tokens; \
                         warning at {limit} a conversation). {menu} then s shows the detail.",
                        cost::short(tokens)
                    ));
                    continue;
                }
                // Goes first and stays: what happens next (an agent that
                // could not continue, in the same instant) is said after it
                // and does not replace it.
                Event::SaveFailed { why } => {
                    self.save_problem = Some(save_failed(&why));
                    continue;
                }
                // No longer true, so no longer said.
                Event::SavedAgain => {
                    self.save_problem = None;
                    continue;
                }
                Event::Exited { label, exit, .. } if exit.clean() => format!("{label} exited. {still_here}"),
                Event::Exited { agent, label, exit } => {
                    // Started as a kind its name does not suggest, it may
                    // have been given options it does not take.
                    let chosen = self
                        .engine
                        .ws
                        .by_key(agent)
                        .filter(|e| e.kind() != AgentKind::Program && !e.kind_by_name())
                        .map(|e| {
                            format!(
                                " It was started as {0}: if it is not {0}, x removes it, then start it \
                                 again as a plain program.",
                                kind_words(e.kind())
                            )
                        })
                        .unwrap_or_default();
                    let opencode = self.engine.ws.by_key(agent).is_some_and(|e| e.row().name == "OpenCode");
                    let needs = if opencode { format!(" {}", crate::abilities::NEEDS_OPENCODE_2) } else { String::new() };
                    format!(
                        "{label} stopped with an error (exit code {}). {still_here}{chosen}{needs}",
                        exit.code
                    )
                }
                Event::StartedNewConversation { label, .. } => {
                    format!(
                        "{label} could not continue its earlier conversation (there may have been nothing \
                         in it yet), so it started a new conversation. If there was an earlier one, the \
                         agent's own resume command may still find it."
                    )
                }
                Event::CouldNotContinue { label, why, .. } => format!(
                    "{label} could not continue its earlier conversation, and starting a new one failed: \
                     {why}. {still_here}"
                ),
                // Said in the terminal each time, so nothing reaches an
                // agent from the page unseen here.
                Event::TypedFromPage { label, entered: true, .. } => {
                    format!("The page typed to {label}, then Enter.")
                }
                Event::EnterFromPage { label, .. } => format!("The page pressed Enter in {label}."),
                // Said in the terminal each time, as a send to an agent is.
                Event::CardActed { title, action, undone, .. } => {
                    let did = board::Action::parse(action).map_or(action, board::Action::name);
                    // A title is whatever the Board's file says: only what
                    // can be seen is shown, and no more than fits.
                    let title = fit::clip(&shown_title(&title), 40);
                    match (undone, self.board_adapter.is_some()) {
                        (true, false) => format!(
                            "From the page's Board: {did} was undone for \"{title}\". Its line was taken \
                             out of the outbox."
                        ),
                        (false, false) => format!(
                            "From the page's Board: {did}, for \"{title}\". It waits in the Board's outbox \
                             until it is picked up."
                        ),
                        (true, true) => format!(
                            "From the page's Board: {did} was undone for \"{title}\". Nothing went to the \
                             Board's adapter."
                        ),
                        (false, true) => format!(
                            "From the page's Board: {did}, for \"{title}\". It goes to the Board's adapter \
                             in ten seconds, unless it is undone on the page."
                        ),
                    }
                }
                Event::HandoffProposed { to, from, .. } => {
                    // A card waits on the person: the bell, as for an agent that needs them.
                    began = true;
                    let from = from.map_or_else(String::new, |f| format!(", saying it is from {f}"));
                    // Every one waiting is counted, not only the newest.
                    let waiting = match self.engine.handoffs_waiting() {
                        0 | 1 => String::new(),
                        n => format!(" {n} hand-offs wait in all."),
                    };
                    format!(
                        "A hand-off for {to} is waiting{from}.{waiting} Read it and approve it on the page; nothing is \
                         sent until you do."
                    )
                }
                Event::HandoffSent { label, .. } => match self.engine.handoffs_waiting() {
                    0 => format!("The approved hand-off was typed into {label}."),
                    1 => format!("The approved hand-off was typed into {label}. 1 more waits on the page."),
                    n => format!("The approved hand-off was typed into {label}. {n} more wait on the page."),
                },
                Event::HandoffNotSent { to, why, .. } => {
                    format!("An approved hand-off for {to} was not sent: {why}. It waits on the page to be approved again.")
                }
                Event::HandoffRefused { why } => format!("{why}. Nothing was sent."),
                Event::BotNews { words } => format!("{words}."),
                Event::LeadStarted { by, said } => format!("{by}, within the team size you set: {said}"),
                Event::TrustedNewFolder { label, folder, .. } => format!(
                    "{label} asked whether to trust {folder}. Lillignode made that folder empty for it in this start, so it answered yes. Nothing was written into {label}'s settings."
                ),
                Event::TrustNotAnswered { label, why, .. } => format!(
                    "Lillignode did not answer {label}'s trust question: {why}. Answer it on its card or in its pane."
                ),
                Event::ChoiceNotPressed { label, words, why, .. } => format!(
                    "Lillignode did not choose \"{words}\" for {label}: {why}. Answer it on its card or in its pane."
                ),
                Event::FirstMessageSent { label, .. } => format!("Sent your words to {label}."),
                Event::FirstMessageNotSent { label, why, words, .. } => format!(
                    "Your words were not sent to {label}: {why}. They were: {}",
                    crate::fit::clip(&words, 120)
                ),
                Event::NoCrewTools { label, .. } => format!(
                    "{label} has no crew tools: Codex did not start Lillignode's connector for it. It can still work. To give it its crew tools, close it and start it again."
                ),
                Event::TypedFromPage { label, entered: false, why, .. } => {
                    let why = why.as_deref().unwrap_or("the agent stopped just then");
                    format!("The page typed to {label}. Enter was not sent after it: {why}.")
                }
            };
            self.page_in_use();
            self.notice = Some(text);
        }
        began
    }

    /// Say whether the page the user asked for was started: where it is
    /// and what it shows to whom, or why it is not there and what to do.
    /// Either way agents are not affected.
    pub fn page_started(&mut self, started: Result<String, String>) {
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        let text = match started {
            // Cut to fit, a notice keeps its last sentence: if the address
            // is lost from it, how to see it again is not. So this goes
            // after anything already said, not before it.
            Ok(address) => {
                self.page_address = Some(address.clone());
                // Each wording fits the two notice rows of the narrowest
                // window with the longest address there is.
                let who = match (self.page_types, self.page_acts) {
                    (false, false) => "Anyone with this address can see your agents.",
                    (true, false) => "Anyone with this address can see your agents and type to them.",
                    (false, true) => "Anyone with this address can see your agents and act on your Board.",
                    (true, true) => "Anyone with it can see your agents, type to them and act on your Board.",
                };
                let who = if self.page_starts {
                    let mut can = vec!["see your agents"];
                    if self.page_types {
                        can.push("type to them");
                    }
                    if self.page_acts {
                        can.push("act on the Board");
                    }
                    let last = "start your teams";
                    format!("Anyone with it can {} and {last}.", can.join(", "))
                } else {
                    who.to_string()
                };
                self.page_who = Some(who.clone());
                format!("The page is on: {address}  {who} {menu} then s shows it again.")
            }
            Err(why) => format!(
                "The page was not started on port {} ({why}). Agents work as before. If another program \
                 has that port, set \"page_port\" in the settings file, or take \"page\" out.",
                self.config.page_port
            ),
        };
        self.notice = Some(match self.notice.take() {
            Some(earlier) => format!("{earlier}  {text}"),
            None => text,
        });
    }

    /// The page is being served. Says where, as `page_started` does, and
    /// keeps it, so its address can be changed when asked.
    pub fn page_serving(&mut self, served: page::Served) {
        self.page_types = served.can_type;
        self.page_acts = served.can_act;
        self.page_starts = served.can_start;
        self.page_word_not_kept = served.word_not_kept.clone();
        let address = served.url();
        self.page = Some(served);
        self.page_started(Ok(address));
        self.ask_first();
        if let Some(why) = &self.page_word_not_kept {
            self.say_first(format!(
                "The page's address could not be kept ({why}), so it lasts only until Lillignode closes."
            ));
        }
    }

    /// The folder a new agent works in when none is typed: where
    /// Lillignode was started.
    pub fn launch_dir(&self) -> &std::path::Path {
        &self.launch_dir
    }

    /// The settings name a program to keep the Board: said in the status
    /// report beside the page's address, so what runs is never a surprise.
    pub fn adapter_named(&mut self, command: &str, args: &[String]) {
        let shown: String = std::iter::once(command)
            .chain(args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        self.board_adapter_named = Some(fit::clip(&shown, 80));
    }

    /// The helper the settings name was started, or not: said once, with
    /// what it is shown, so nobody is surprised that an agent's screen
    /// leaves Lillignode for it.
    /// Something done to a hand-off on the page: what became of it, in
    /// words for the page.
    pub fn handed_from_page(&mut self, handed: &crate::page::Handed) -> (crate::page::TypedOutcome, String) {
        use crate::page::TypedOutcome;
        let outcome = match handed.action.as_str() {
            "propose" => {
                // Proposed by the person on the page: said so, not "not said".
                let from = Some(handed.from.trim().to_string())
                    .filter(|f| !f.is_empty())
                    .or_else(|| Some("you, on the page".to_string()));
                self.engine
                    .propose_handoff(from, handed.to.trim().to_string(), handed.words.clone())
                    .map(|_| "Added: it waits on its card for you to approve.".to_string())
            }
            // Editing one agent, named by its key in `id`: its name and its standing
            // instructions; removing it, which the page asks first (`remove-ask` gives
            // the words), as the window does.
            "rename" | "instructions" | "remove-ask" | "remove" => {
                let agent =
                    handed.id.parse::<u64>().ok().and_then(|n| {
                        self.engine.ws.entries().iter().map(Entry::key).find(|k| k.number() == n)
                    });
                let done = match agent {
                    None => Err("that agent is not open any more".to_string()),
                    Some(agent) => match handed.action.as_str() {
                        "rename" => self.engine.rename(agent, &handed.words).map(|said| {
                            self.notice = Some(format!("From the page: {said}"));
                            said
                        }),
                        "instructions" => self.engine.set_instructions(agent, &handed.words),
                        "remove-ask" => {
                            let (asked, rest) = self.closing_words(agent);
                            return (crate::page::TypedOutcome::Ask, format!("{asked} {rest}"));
                        }
                        _ => self.remove_from_page(agent),
                    },
                };
                return match done {
                    Ok(words) => (crate::page::TypedOutcome::Sent, words),
                    Err(why) => (crate::page::TypedOutcome::Refused, format!("Nothing was changed: {why}.")),
                };
            }
            "lead" => match self.engine.handoff_target(&handed.to) {
                Some(agent) => {
                    self.toggle_lead(agent);
                    Ok(self.notice.clone().unwrap_or_default())
                }
                None => Err(format!("no agent is named {}", handed.to)),
            },
            // A finished record's file, with its own program: only as the engine allows.
            "open" => self.engine.finished_file(&handed.id, &handed.check).and_then(|open| {
                let name = |p: &std::path::Path| {
                    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                };
                let (path, said) = match open {
                    crate::engine::ToOpen::Itself(p) if p.is_dir() => {
                        let said = format!("Opened the folder {}.", name(&p));
                        (p, said)
                    }
                    crate::engine::ToOpen::Itself(p) => {
                        let said = format!("Opened {} with its own program.", name(&p));
                        (p, said)
                    }
                    crate::engine::ToOpen::ItsFolder { folder, file } => {
                        let said = format!(
                            "{} is not a kind of file Lillignode opens, so its folder {} was opened instead.",
                            name(&file),
                            name(&folder)
                        );
                        (folder, said)
                    }
                };
                (self.open_file)(&path).map(|()| said)
            }),
            // Crew talk: Pause and Resume for the project whose folder the page names.
            "crew-ask" | "crew-pass" => self.engine.crew_ask(handed.to.trim(), handed.action == "crew-ask"),
            "crew-pause" | "crew-resume" => {
                self.engine.crew_hold(handed.to.trim(), handed.action == "crew-pause")
            }
            "job-close" => self.engine.close_job(handed.to.trim(), &handed.id),
            "pick" => {
                let agent = Some(handed.words.trim()).filter(|a| !a.is_empty());
                let step = (handed.choice, handed.check.as_str());
                self.engine.pick_step(handed.to.trim(), &handed.id, step, agent)
            }
            "pick-rule" => {
                self.engine.pick_as_rule(handed.to.trim(), &handed.id, (handed.choice, handed.check.as_str()))
            }
            "pick-answer" => {
                let step = (handed.choice, handed.check.as_str());
                self.engine.step_answer(handed.to.trim(), &handed.id, step, &handed.words)
            }
            "look-on" | "look-off" | "look-more" => {
                self.engine.look_at_job(handed.to.trim(), &handed.id, &handed.action)
            }
            "draft-in" | "draft-use" | "draft-both" | "draft-drop" => {
                self.engine.draft_said(handed.to.trim(), handed.choice, &handed.action)
            }
            "line-holds" | "line-open" => {
                let holds = handed.action == "line-holds";
                self.engine.check_line(handed.to.trim(), &handed.id, handed.choice, holds)
            }
            // A bot that Lillignode runs itself is a program started here, as an agent is.
            "bot-add" if !self.config.page_can_start && crate::bots::runs_here(handed.from.trim()) => {
                return (
                    TypedOutcome::Refused,
                    "This page cannot start agents, and Lillignode would start this bot. Nothing was added."
                        .into(),
                );
            }
            // A bot of a project: its number in `id`, and the job in `check`.
            "bot-add" | "bot-connect" | "bot-job" | "bot-copied" | "bot-answer" | "bot-drop"
            | "bot-remove" => {
                return match self.bot_from_page(handed) {
                    Ok(words) => (TypedOutcome::Sent, words),
                    Err(why) => (TypedOutcome::Refused, format!("Nothing was changed: {why}.")),
                }
            }
            "approve-all" | "start-one" if !self.config.page_can_start => {
                return (TypedOutcome::Refused, "This page cannot start agents. Nothing was started.".into());
            }
            "choose" | "choose-rule" | "accept" | "send-back" | "approve-all" | "start-one" | "not-now"
            | "keep-going" | "stop" | "tell" => self.engine.card_reply(
                &handed.id,
                &handed.check,
                &handed.action,
                handed.choice,
                &handed.words,
            ),
            action => {
                self.engine.handoff_act(&handed.id, &handed.check, action, std::time::SystemTime::now())
            }
        };
        match outcome {
            Ok(words) => (TypedOutcome::Sent, words),
            Err(why) if handed.action == "open" => (TypedOutcome::Refused, format!("Not opened: {why}.")),
            Err(why) => (TypedOutcome::Refused, format!("Nothing was sent: {why}.")),
        }
    }

    /// What the person did with a bot on the page: `id` is the bot's number,
    /// and `check` the job's where it is about one.
    fn bot_from_page(&mut self, handed: &crate::page::Handed) -> Result<String, String> {
        let now = std::time::SystemTime::now();
        let (id, job, words) = (handed.id.as_str(), handed.check.as_str(), handed.words.as_str());
        match handed.action.as_str() {
            "bot-add" => self.engine.bot_add(handed.to.trim(), words, handed.from.trim()),
            "bot-connect" => self.engine.bot_connect(id).map(|how| how.to_string()),
            "bot-job" => self.engine.bot_job(id, words, now),
            "bot-copied" => self.engine.bot_copied(id, job, now),
            "bot-answer" => self.engine.bot_answer(id, words, now),
            "bot-drop" => self.engine.bot_drop(id, job),
            "bot-remove" => self.engine.bot_remove(id),
            _ => Err("that cannot be done with a bot".into()),
        }
    }

    /// Makes an agent the lead, or no longer the lead, and says which.
    pub fn toggle_lead(&mut self, agent: AgentKey) {
        if let Some((now, label)) = self.engine.toggle_lead(agent) {
            self.notice = Some(if now {
                format!("{label} is the lead. Messages to the crew go to it first; the menu key, then l, again to undo.")
            } else {
                format!("{label} is no longer the lead. No agent is.")
            });
        }
    }

    /// A notice said before what is already there.
    pub fn say_once(&mut self, text: String) {
        self.say_first(text);
    }

    /// The settings ask that agents keep running, and the background host
    /// could not be reached: said once, and agents run in this window.
    pub fn host_unreachable(&mut self, why: &str) {
        self.say_first(format!(
            "Agents will stop when Lillignode closes: the background host could not be reached ({why}). They run in this window as before."
        ));
    }

    pub fn helper_started(&mut self, command: &str, started: Result<(), String>) {
        // Its program's own name, short: the page's address may follow in
        // the same rows. The whole command is in the status report.
        let name = std::path::Path::new(command)
            .file_name()
            .map_or_else(|| command.to_string(), |n| n.to_string_lossy().to_string());
        self.say_first(match started {
            Ok(()) => format!(
                "The helper {} is on: it is sent the screen of any agent that reports nothing. Its answers \
                 show as guesses.",
                fit::clip(&shown_command(&name), 30)
            ),
            Err(why) => format!(
                "{} No guesses are shown; agents work as before. Put \"helper\" right in the settings file, \
                 or take it out.",
                why.chars().map(|c| if crate::teams::hidden(c) { ' ' } else { c }).collect::<String>()
            ),
        });
    }

    /// Where the page is, while it is served: shown large on the welcome screen.
    pub fn page_address(&self) -> Option<&str> {
        self.page_address.as_deref()
    }

    /// What the person did from the page, said in the bar.
    pub fn said_from_page(&mut self, words: &str) {
        self.page_in_use();
        self.notice = Some(format!("From the page: {words}"));
    }

    /// What happened at the door a phone comes through, said in the bar: a
    /// phone that was let in is never a surprise.
    pub fn phone_told(&mut self, told: crate::phone_door::Told) {
        use crate::phone_door::Told;
        self.notice = Some(match told {
            Told::Alerts => {
                "A phone now gets alerts when something waits for you. Not yours? End them on the page.".to_string()
            }
            Told::LetIn => "A phone was let in with your PIN. Not yours? End its visit on the page.".to_string(),
            Told::Shut(minutes) => format!(
                "Five wrong PINs from a phone. No new phone is let in for {minutes} minutes. Nothing was changed."
            ),
        });
    }

    /// The first screen is shown: with no agents, and at every start until
    /// Enter or Tab goes to the agents or a new one starts.
    pub fn on_home(&self) -> bool {
        let n = self.engine.ws.entries().len();
        n == 0 || (self.home && n <= self.home_count)
    }

    /// A new agent leaves the first screen for it; one removed keeps it.
    fn settle_home(&mut self) {
        let n = self.engine.ws.entries().len();
        if n > self.home_count {
            self.home = false;
        } else {
            self.home_count = n;
        }
    }

    /// The first screen's keys: n starts an agent, o opens the page, Enter or
    /// Tab goes to the agents. A key that would act on an agent not on screen
    /// (x, r, l, v) is refused and says how to reach them.
    fn home_key(&mut self, key: KeyEvent) {
        let plain = key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT;
        let agents = self.engine.ws.entries().len();
        // Where new projects go, asked or typed: its keys first, so a typed o is part of the path.
        if self.first_ask.is_some_and(|a| a != FirstAsk::OpenPage) && self.first_ask_key(key) {
            return;
        }
        match key.code {
            KeyCode::Enter | KeyCode::Tab | KeyCode::BackTab if agents > 0 => {
                self.page_offered = true;
                self.ask_first();
                // Where new projects go, still unanswered, is asked here first.
                if self.first_ask.is_none() {
                    self.home = false;
                }
            }
            KeyCode::Char('o') if plain => {
                self.page_offered = true;
                self.open_page_now();
                self.ask_first();
            }
            _ if self.first_ask.is_some() && self.first_ask_key(key) => {}
            KeyCode::Char('j') if plain && agents > 0 => {
                self.home = false;
                self.command(key);
            }
            KeyCode::Char('x' | 'r' | 'l' | 'v' | 's') if plain && agents > 0 => {
                let n = if agents == 1 { "your agent".to_string() } else { format!("your {agents} agents") };
                self.refuse(format!("Enter goes to {n} first."));
            }
            _ => self.command(key),
        }
    }

    /// Opens the page in the browser, and says so or why not.
    fn open_page_now(&mut self) {
        let Some(address) = self.page_address.clone() else {
            self.refuse(
                "The page is off. \"page\": true in the settings file turns it on at the next start."
                    .to_string(),
            );
            return;
        };
        self.notice = Some(match (self.open_page)(&address) {
            Ok(()) => format!("Opening the page in your browser: {address}"),
            Err(why) => format!("The page could not be opened ({why}). Open {address} in your browser."),
        });
    }

    /// The page is open and in use: the offer to open it is put away, so it
    /// covers nothing the bar says about what the page did.
    fn page_in_use(&mut self) {
        if self.first_ask == Some(FirstAsk::OpenPage) {
            self.page_offered = true;
            self.ask_first();
        }
    }

    /// Who can see, type or act with the page's address: one sentence.
    pub fn page_who(&self) -> Option<&str> {
        self.page_who.as_deref()
    }

    /// What the first start is asking on the welcome screen, if anything.
    pub fn first_ask(&self) -> Option<FirstAsk> {
        self.first_ask
    }

    /// The first screen's questions: the offer to open the page, then, until
    /// it is answered, where new projects go when the settings file does not
    /// say, agents open or not. Asked only with a state folder to remember
    /// the answer in.
    fn ask_first(&mut self) {
        self.first_ask = None;
        let Some(dir) = self.board_folder.clone() else { return };
        // Every start: the page's address and the offer to open it, with agents back or not.
        if self.page_address.is_some() && !self.page_offered {
            self.first_ask = Some(FirstAsk::OpenPage);
            return;
        }
        if !self.on_home() {
            return;
        }
        if self.config.page_can_start
            && self.config.projects_folder.is_none()
            && !dir.join(PROJECTS_ASKED).exists()
        {
            self.first_ask = Some(FirstAsk::ProjectsFolder);
        }
    }

    /// Remembers in the state folder that a first-start question was asked.
    fn asked(&self, file: &str) {
        if let Some(dir) = &self.board_folder {
            let _ = std::fs::write(dir.join(file), "");
        }
    }

    /// A key while a first-start question is shown. True when it answered
    /// the question; false when it only put it away, to do what it does.
    fn first_ask_key(&mut self, key: KeyEvent) -> bool {
        let Some(ask) = self.first_ask else { return false };
        let plain = key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT;
        match (ask, key.code) {
            (FirstAsk::OpenPage, KeyCode::Char('o')) if plain => {
                self.page_offered = true;
                let address = self.page_address.clone().unwrap_or_default();
                self.notice = Some(match (self.open_page)(&address) {
                    Ok(()) => format!("Opening the page in your browser: {address}"),
                    Err(why) => {
                        format!("The page could not be opened ({why}). Open {address} in your browser.")
                    }
                });
                self.ask_first();
                true
            }
            (FirstAsk::OpenPage, KeyCode::Enter) => {
                self.page_offered = true;
                self.ask_first();
                true
            }
            (FirstAsk::ProjectsFolder, KeyCode::Enter) => {
                self.keep_projects_folder(crate::config::default_projects_folder());
                true
            }
            (FirstAsk::ProjectsFolder, KeyCode::Char('c')) if plain => {
                if self.choosing.is_some() {
                    self.notice = Some(
                        "The folder dialog is already open: pick the folder there, or close it.".to_string(),
                    );
                    return true;
                }
                let from = dialog_start(&self.config.projects_folder());
                let (tx, rx) = std::sync::mpsc::channel();
                let choose = self.choose_folder;
                // Its own thread: while the dialog is open, keys, agents and the page are answered.
                std::thread::spawn(move || {
                    let _ = tx.send(choose(from.as_deref(), crate::desktop::TITLE_PROJECTS_HOME));
                });
                self.choosing = Some(rx);
                self.notice = Some(
                    "The folder dialog is open: pick where new projects go there. Lillignode and the page keep \
                     working meanwhile."
                        .to_string(),
                );
                true
            }
            (FirstAsk::ProjectsFolderTyped, KeyCode::Enter) => {
                match typed_projects_folder(&self.typed_folder) {
                    Ok(folder) => {
                        self.typed_folder.clear();
                        self.keep_projects_folder(folder);
                    }
                    Err(why) => self.notice = Some(format!("{why} Type it again, or Esc to go back.")),
                }
                true
            }
            (FirstAsk::ProjectsFolderTyped, KeyCode::Esc) => {
                self.typed_folder.clear();
                self.first_ask = Some(FirstAsk::ProjectsFolder);
                true
            }
            (FirstAsk::ProjectsFolderTyped, KeyCode::Backspace) => {
                self.typed_folder.pop();
                true
            }
            (FirstAsk::ProjectsFolderTyped, KeyCode::Char(c)) if plain => {
                self.typed_folder.push(c);
                true
            }
            // Typing a folder: other keys do nothing, so none is taken by surprise.
            (FirstAsk::ProjectsFolderTyped, _) => true,
            (FirstAsk::OpenPage, _) => {
                self.page_offered = true;
                self.ask_first();
                false
            }
            // Put away, not answered: asked again at the next start.
            (FirstAsk::ProjectsFolder, _) => {
                self.first_ask = None;
                false
            }
        }
    }

    /// The folder dialog's answer, once it has one. A folder picked is kept
    /// unless one was given some other way meanwhile; a dialog that could
    /// not be shown turns the question into typing the folder.
    fn poll_chosen(&mut self) {
        let Some(rx) = &self.choosing else { return };
        let chosen = match rx.try_recv() {
            Ok(chosen) => chosen,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("The folder dialog stopped unexpectedly.".to_string())
            }
        };
        self.choosing = None;
        let home = crate::config::default_projects_folder();
        let asking = matches!(self.first_ask, Some(FirstAsk::ProjectsFolder | FirstAsk::ProjectsFolderTyped));
        match chosen {
            Ok(Some(folder)) if asking || self.config.projects_folder.is_none() => self.keep_projects_folder(folder),
            Ok(Some(folder)) => {
                self.notice = Some(format!(
                    "The folder picked in the dialog ({}) was not used: new projects already go in {}.",
                    folder.display(),
                    self.config.projects_folder().display()
                ))
            }
            Ok(None) if asking => {
                self.notice = Some(format!(
                    "No folder was chosen. Enter puts new projects in {}; c opens the folder dialog again.",
                    home.display()
                ))
            }
            Ok(None) => {}
            Err(why) if asking => {
                self.first_ask = Some(FirstAsk::ProjectsFolderTyped);
                self.typed_folder.clear();
                self.notice = Some(format!("{why} Type the folder's full path, then Enter. Esc goes back."));
            }
            Err(why) => {
                self.notice = Some(format!(
                    "{why} Name the folder as \"projects_folder\" in your settings file, or change it on the page's \
                     \"?\" page."
                ))
            }
        }
    }

    /// The folder typed for new projects, where the dialog could not be shown.
    pub fn typed_folder(&self) -> &str {
        &self.typed_folder
    }

    /// Notes in Lillignode's own record that agents were started in this
    /// folder, which makes it a project (`projects`). A failure is said in
    /// the notice; nothing else depends on it.
    fn note_project(&mut self, folder: &std::path::Path) {
        if let Err(why) = crate::projects::note(self.board_folder.as_deref(), folder) {
            self.notice = Some(format!("The list of projects could not be updated ({why})."));
        }
    }

    /// Where new projects are made, changed from the page's "?" page. Only
    /// new projects go there; nothing is moved or made now.
    pub fn projects_folder_from_page(&mut self, run: &str, typed: &str) -> (TypedOutcome, String) {
        if !self.config.page_can_start {
            return (
                TypedOutcome::Refused,
                "This page cannot change where projects go. Nothing was changed.".to_string(),
            );
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was changed."
                    .to_string(),
            );
        }
        let folder = match typed_projects_folder(typed) {
            Ok(folder) => folder,
            Err(why) => return (TypedOutcome::Refused, format!("{why} Nothing was changed.")),
        };
        let shown = |p: &std::path::Path| crate::agent_settings::shown_path(p);
        let kept = match &self.board_folder {
            Some(dir) => crate::config::set_projects_folder(dir, &folder),
            None => Err("there is no state folder".to_string()),
        };
        self.config.projects_folder = Some(folder.clone());
        // It answers where new projects go, if that is being asked.
        self.asked(PROJECTS_ASKED);
        if matches!(self.first_ask, Some(FirstAsk::ProjectsFolder | FirstAsk::ProjectsFolderTyped)) {
            self.first_ask = None;
        }
        let words = match kept {
            Ok(()) => format!(
                "New projects go in {} from now on. Projects you already have stay where they are.",
                shown(&folder)
            ),
            Err(why) => format!(
                "New projects go in {} until Lillignode closes; it could not be kept in your settings file ({why}).",
                shown(&folder)
            ),
        };
        self.said_from_page(&words);
        (TypedOutcome::Sent, words)
    }

    /// The page's button that turns Lillignode off: every agent is stopped
    /// and Lillignode closes, its background part with it. The page has
    /// asked, and named the agents at work.
    pub fn turn_off_from_page(&mut self, run: &str) -> (TypedOutcome, String) {
        if !self.config.page_can_turn_off {
            return (TypedOutcome::Refused, "This page cannot turn Lillignode off.".to_string());
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was stopped."
                    .to_string(),
            );
        }
        self.engine.turn_off();
        (TypedOutcome::Sent, "Lillignode is off.".to_string())
    }

    /// The "?" page's switch: whether Claude Code's trust question for a
    /// folder Lillignode made empty in the same start is answered yes for
    /// the person. Kept in the settings file.
    pub fn trust_new_folders_from_page(&mut self, run: &str, on: bool) -> (TypedOutcome, String) {
        if !self.config.page_can_start {
            return (TypedOutcome::Refused, "This page cannot change that. Nothing was changed.".to_string());
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was changed."
                    .to_string(),
            );
        }
        self.config.trust_new_folders = on;
        let kept = match &self.board_folder {
            Some(dir) => crate::config::set_trust_new_folders(dir, on),
            None => Err("there is no state folder".to_string()),
        };
        let what = if on {
            "Claude Code's trust question for a folder Lillignode has just made empty is answered yes for you."
        } else {
            "Claude Code's trust question is always left for you to answer, on its card."
        };
        let words = match kept {
            Ok(()) => what.to_string(),
            Err(why) => {
                format!("{what} Until Lillignode closes: it could not be kept in your settings file ({why}).")
            }
        };
        self.said_from_page(&words);
        (TypedOutcome::Sent, words)
    }

    /// The answer to where new projects go: kept in the settings file, and
    /// used at once.
    fn keep_projects_folder(&mut self, folder: PathBuf) {
        self.asked(PROJECTS_ASKED);
        self.first_ask = None;
        let written = match &self.board_folder {
            Some(dir) => crate::config::write_projects_folder(dir, &folder),
            None => Err("there is no state folder".to_string()),
        };
        self.notice = Some(match written {
            Ok(()) => format!(
                "New projects go in {}. Kept in your settings file as \"projects_folder\". Nothing is made until \
                 you start a project.",
                folder.display()
            ),
            Err(why) => format!(
                "New projects go in {} until Lillignode closes; it could not be kept in your settings file ({why}).",
                folder.display()
            ),
        });
        self.config.projects_folder = Some(folder);
    }

    /// Give the page a new address. The one before stops working at once.
    fn new_page_address(&mut self) {
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        let Some(served) = self.page.as_mut() else {
            self.refuse(
                "The page is not on, so it has no address to change. Nothing was changed.".to_string(),
            );
            return;
        };
        self.page_word_not_kept = served.change_word();
        let address = served.url();
        self.page_address = Some(address.clone());
        // The address goes first and the way to see it again last: cut to
        // fit, a notice keeps its start and its last sentence.
        let not_kept = match &self.page_word_not_kept {
            Some(why) => format!(" It could not be kept ({why}), so the next start makes another."),
            None => String::new(),
        };
        self.notice = Some(format!(
            "New page address: {address}  The old one has stopped working, for open pages too.{not_kept} \
             {menu} then s shows it again."
        ));
    }

    /// Words a mod on the page sends, on a press in it: as text typed there, but not the person's own.
    pub fn sent_by_mod(&mut self, run: &str, agent: u64, text: &str, agreed: bool) -> (TypedOutcome, String) {
        self.engine.by_mod = true;
        let answer = self.typed_from_page(run, agent, text, agreed);
        self.engine.by_mod = false;
        answer
    }

    /// Text typed on the page for the agent with this key number in this
    /// run. It goes to the engine by the command a paste uses, and what
    /// came of it is said in the terminal's own words, for the page to
    /// show. Nothing is sent to any other agent.
    pub fn typed_from_page(
        &mut self,
        run: &str,
        agent: u64,
        text: &str,
        agreed: bool,
    ) -> (TypedOutcome, String) {
        let refused = |words: String| (TypedOutcome::Refused, words);
        // Kept here as well as where the page is started: text reaches an
        // agent only if the user asked for that in the settings file.
        if !self.config.page_can_type {
            return refused("This page is read only. Nothing was sent.".to_string());
        }
        // Agents' keys begin again with each run: a key from another run
        // would name another agent.
        if run != self.engine.run().to_string() {
            return refused(
                "Lillignode was started again since this page last heard from it. Nothing was sent. \
                 Check which agent is selected, then send it again."
                    .to_string(),
            );
        }
        let Some(key) = self.engine.ws.entries().iter().map(Entry::key).find(|k| k.number() == agent) else {
            return refused(self.refusal(Refused::NoSuchAgent, ""));
        };
        let label = self.engine.ws.by_key(key).map(Entry::label).unwrap_or_default();
        // What a paste goes through: control characters out, line breaks
        // made one kind. The line breaks at its end are Send's own Enter.
        let Pasted { text, left_out } = Pasted::from(text);
        let text = text.trim_end_matches('\n').to_string();
        if text.is_empty() && left_out.is_empty() {
            return refused("There is nothing to send: the box is empty. Nothing was sent.".to_string());
        }
        let answer = match self.engine.type_from_page(key, text, left_out, agreed) {
            Ok(PageTyped::Sent { sent, entered, enter_follows }) => {
                let how = if sent.how == SentAs::LineByLine { " line by line" } else { "" };
                let enter = if entered {
                    ", then Enter."
                } else if enter_follows {
                    ". Enter follows once it has taken the words in."
                } else {
                    ". Enter was not sent after it: the agent stopped just then."
                };
                let tabs = if sent.tabs { TABS_SAID } else { "" };
                let left_out = left_out_sentence(&sent.left_out);
                (TypedOutcome::Sent, format!("Sent to {}{how}{enter}{left_out}{tabs}", sent.label))
            }
            Ok(PageTyped::OnlyControls(left_out)) => refused(only_controls_sentence(&left_out)),
            Ok(PageTyped::MustAgree { lines, label }) => {
                let (question, why) = line_by_line_question(lines, &label);
                (TypedOutcome::Ask, format!("{question} {why}"))
            }
            Err(why) => refused(self.refusal(why, &label)),
        };
        // The terminal says each send too.
        self.say_events();
        answer
    }

    /// Something done to a card of the Board on the page, or the undoing
    /// of it. Whether it may be done is decided here and in `board`; the
    /// page chose nothing. One line is added to the Board's outbox (or
    /// taken out of it), never to the Board's own file. Every one is an
    /// engine event and is said in the terminal.
    pub fn acted_from_page(
        &mut self,
        card: &str,
        action: &str,
        note: &str,
        seen: &board::Seen,
        undo: bool,
    ) -> (TypedOutcome, String) {
        // Kept here as well as where the page is started: a card is acted
        // on only if the user asked for that in the settings file.
        if !self.config.page_can_act {
            return (
                TypedOutcome::Refused,
                "This page cannot act on the Board. Nothing was sent.".to_string(),
            );
        }
        let folder = self.board_folder.as_deref();
        let now = SystemTime::now();
        let done = match &self.board_adapter {
            None if undo => board::undo(folder, card, now),
            None => board::act(folder, card, action, note, seen, now),
            // Only what is still held can be taken back: once sent on, the
            // adapter has it.
            Some(link) if undo => match link.withdraw(card) {
                Some((title, entry)) => Ok(board::Acted {
                    card: entry.card.clone(),
                    title,
                    action: board::Action::parse(&entry.action).unwrap_or(board::Action::Hold),
                    warning: None,
                    line: entry.line().to_string(),
                }),
                None => Err(
                    "There is nothing held for that card to undo: it has gone on to the Board's adapter, \
                     or was never sent. Nothing was changed."
                        .to_string(),
                ),
            },
            Some(link) => {
                let shown = link.board();
                let title = seen.title.clone();
                let hold = |entry: &board::Sent| link.hold(&title, entry);
                let held = board::Held { hold: &hold, waiting: link.held() };
                board::act_on(folder, &shown, card, action, note, seen, now, Some(held))
            }
        };
        match done {
            Ok(acted) => {
                // Undone even if keeping that it was undone failed: said
                // with what failed, and still an event and a notice.
                let words = match (undo, &acted.warning) {
                    (true, Some(but)) => format!("Undone: {}. {but}", acted.action.name()),
                    (true, None) => {
                        format!("Undone: {}. Nothing is waiting for that card.", acted.action.name())
                    }
                    (false, _) if self.board_adapter.is_some() => format!(
                        "{} goes to {} in ten seconds, unless you undo it on the card.",
                        acted.action.name(),
                        self.board_adapter
                            .as_ref()
                            .and_then(|l| l.name())
                            .unwrap_or_else(|| "the adapter".into())
                    ),
                    (false, _) => format!(
                        "Sent: {}. It waits until the Board no longer lists the card.",
                        acted.action.name()
                    ),
                };
                self.engine.card_acted(acted.card, acted.title, acted.action.word(), undo, acted.line);
                self.say_events();
                (TypedOutcome::Sent, words)
            }
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    /// Enter alone, pressed on the page in the agent with this key number
    /// in this run: to answer a prompt it is waiting at. Refused in the
    /// terminal's words, as text from the page is.
    /// The agent the page means, if it may type to it now; or why not.
    fn page_agent(&self, run: &str, agent: u64) -> Result<crate::workspace::AgentKey, String> {
        if !self.config.page_can_type {
            return Err("This page is read only. Nothing was sent.".to_string());
        }
        if run != self.engine.run().to_string() {
            return Err(
                "Lillignode was started again since this page last heard from it. Nothing was sent. \
                        Check which agent is selected, then press it again."
                    .to_string(),
            );
        }
        self.engine
            .ws
            .entries()
            .iter()
            .map(Entry::key)
            .find(|k| k.number() == agent)
            .ok_or_else(|| self.refusal(Refused::NoSuchAgent, ""))
    }

    /// One of an agent's own options, pressed on its question's card.
    pub fn answer_from_page(
        &mut self,
        run: &str,
        agent: u64,
        check: &str,
        key: &str,
    ) -> (TypedOutcome, String) {
        let key_of = match self.page_agent(run, agent) {
            Ok(k) => k,
            Err(why) => return (TypedOutcome::Refused, why),
        };
        match self.engine.answer_from_page(key_of, check, key) {
            Ok((label, option)) => {
                let words = format!("Chose \"{}\" in {label}.", crate::fit::clip(&option, 60));
                self.said_from_page(&words);
                (TypedOutcome::Sent, words)
            }
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    /// Keys typed in an agent's pane on the page.
    pub fn keys_from_page(&mut self, run: &str, agent: u64, keys: &str) -> (TypedOutcome, String) {
        let key_of = match self.page_agent(run, agent) {
            Ok(k) => k,
            Err(why) => return (TypedOutcome::Refused, why),
        };
        match self.engine.keys_from_page(key_of, keys) {
            Ok(label) => (TypedOutcome::Sent, format!("Typed in {label}.")),
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    pub fn enter_from_page(&mut self, run: &str, agent: u64) -> (TypedOutcome, String) {
        let refused = |words: String| (TypedOutcome::Refused, words);
        if !self.config.page_can_type {
            return refused("This page is read only. Nothing was sent.".to_string());
        }
        if run != self.engine.run().to_string() {
            return refused(
                "Lillignode was started again since this page last heard from it. Nothing was sent. \
                 Check which agent is selected, then press it again."
                    .to_string(),
            );
        }
        let Some(key) = self.engine.ws.entries().iter().map(Entry::key).find(|k| k.number() == agent) else {
            return refused(self.refusal(Refused::NoSuchAgent, ""));
        };
        let label = self.engine.ws.by_key(key).map(Entry::label).unwrap_or_default();
        let answer = match self.engine.enter_from_page(key) {
            Ok(label) => (TypedOutcome::Sent, format!("Pressed Enter in {label}.")),
            Err(why) => refused(self.refusal(why, &label)),
        };
        // The terminal says each press too.
        self.say_events();
        answer
    }

    /// What starting an agent again did, in the words the terminal and the
    /// page both say.
    fn started_again_words(&self, key: crate::workspace::AgentKey, continuing: bool) -> Option<String> {
        self.engine.ws.by_key(key).map(|e| match &e.status {
            Status::NotStarted(why) => {
                format!("{} still could not be started: {why}. Nothing was changed.", e.label())
            }
            _ if continuing => format!("Started {} again, continuing its conversation.", e.label()),
            _ => format!("Started {} again.", e.label()),
        })
    }

    /// The page's Start again, for an agent that has stopped: as the
    /// terminal's own key for it, and said in both places.
    /// The model an agent starts on next time, chosen on the hub. Kept in
    /// Lillignode's own record of the agent; nothing of the agent's changes.
    pub fn next_model_from_page(&mut self, run: &str, agent: u64, model: &str) -> (TypedOutcome, String) {
        let key = match self.page_agent(run, agent) {
            Ok(k) => k,
            Err(why) => {
                return (TypedOutcome::Refused, why.replace("Nothing was sent.", "Nothing was changed."))
            }
        };
        let words = match self.engine.set_next_model(key, model) {
            Ok(words) => words,
            Err(why) => return (TypedOutcome::Refused, why),
        };
        match self.save() {
            Ok(()) => (TypedOutcome::Sent, words),
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    /// Switch now, for an agent that cannot take a model while it runs:
    /// started again on the new model, continuing its conversation where
    /// its program can. Said in the terminal too.
    pub fn switch_model_from_page(&mut self, run: &str, agent: u64, model: &str) -> (TypedOutcome, String) {
        let key = match self.page_agent(run, agent) {
            Ok(k) => k,
            Err(why) => {
                return (TypedOutcome::Refused, why.replace("Nothing was sent.", "Nothing was changed."))
            }
        };
        let words = match self.engine.start_on_model(key, model) {
            Ok(words) => words,
            Err(why) => return (TypedOutcome::Refused, why),
        };
        self.notice = Some(words.clone());
        match self.save() {
            Ok(()) => (TypedOutcome::Sent, words),
            Err(why) => (TypedOutcome::Refused, format!("{words} {why}")),
        }
    }

    pub fn again_from_page(&mut self, run: &str, agent: u64) -> (TypedOutcome, String) {
        let key = match self.page_agent(run, agent) {
            Ok(k) => k,
            Err(why) => {
                return (TypedOutcome::Refused, why.replace("Nothing was sent.", "Nothing was started."))
            }
        };
        let label = self.engine.ws.by_key(key).map(Entry::label).unwrap_or_default();
        if self.engine.ws.by_key(key).is_some_and(Entry::start_again_cannot_help) {
            let why = match self.engine.ws.by_key(key).map(|e| &e.status) {
                Some(Status::NotStarted(why)) => why.clone(),
                _ => String::new(),
            };
            return (TypedOutcome::Refused, format!("{label} cannot be started again as it is saved: {why}"));
        }
        match self.engine.start_again(key) {
            Ok(continuing) => {
                let words = self.started_again_words(key, continuing).unwrap_or_default();
                self.notice = Some(words.clone());
                self.say_events();
                let started = self.engine.ws.by_key(key).is_some_and(Entry::is_running);
                (if started { TypedOutcome::Sent } else { TypedOutcome::Refused }, words)
            }
            Err(why) => (TypedOutcome::Refused, self.refusal(why, &label)),
        }
    }

    /// Put before the notice already up, which stays after it.
    fn say_first(&mut self, text: String) {
        self.notice = Some(match self.notice.take() {
            Some(earlier) => format!("{text}  {earlier}"),
            None => text,
        });
    }

    fn focused_running(&self) -> bool {
        self.engine.ws.focused().is_some_and(|e| e.is_running())
    }

    fn focused_label(&self) -> String {
        self.engine.ws.focused().map(|e| e.label()).unwrap_or_default()
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let menu_key = keys::is_menu_key(&self.config, &key);
        // The menu key puts the offer to open the page away, as any key that does not answer it does:
        // left up, it would cover in the bar whatever is done from the menu.
        if menu_key && matches!(self.mode, Mode::Normal) && self.first_ask == Some(FirstAsk::OpenPage) {
            self.page_offered = true;
            self.ask_first();
        }
        self.settle_home();
        let running = self.focused_running();
        match self.mode {
            Mode::Normal if menu_key => self.mode = Mode::Menu,
            // A window too small to show an agent takes no typing: it would
            // land in an agent the user cannot see. The menu still works, so
            // there is always a way to quit.
            Mode::Normal if self.too_small => {}
            // The first screen, agents back or not: its own keys, and the agents one key away.
            Mode::Normal if self.on_home() => self.home_key(key),
            Mode::Normal if running => {
                let shift = key.modifiers == KeyModifiers::SHIFT;
                if shift && matches!(key.code, KeyCode::PageUp | KeyCode::PageDown) {
                    self.history_key(key);
                    return;
                }
                let app_cursor =
                    self.engine.ws.focused().is_some_and(|e| e.term.screen().application_cursor());
                if let Some(bytes) = keys::encode(key, app_cursor) {
                    self.engine.ws.send_to_focused(&bytes);
                }
            }
            // The agent in front has stopped. Typing meant for it must not
            // turn into commands (x would remove it, q would quit), so
            // commands need the menu key here too, and a typed key says so.
            Mode::Normal => {
                if matches!(key.code, KeyCode::Char(_) | KeyCode::Enter) {
                    let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
                    self.notice = Some(format!(
                        "{} has stopped, so what you typed was not sent. {menu} then r starts \
                         it again, or {menu} then x removes it.",
                        self.focused_label()
                    ));
                }
            }
            // The menu key again closes the menu, as Esc does.
            Mode::Menu if menu_key => self.mode = Mode::Normal,
            Mode::Menu => {
                // Switching keeps the menu open, so reaching the fourth agent
                // is Tab Tab Tab, not three trips through the menu.
                if !matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
                    self.mode = Mode::Normal;
                }
                self.command(key);
            }
            Mode::History => self.history_key(key),
            Mode::StatusReport => self.report_key(key),
            Mode::Guide(_) => self.guide_key(key),
            Mode::NewAgent(_) => self.new_agent_key(key),
            Mode::TeamName(_) => self.team_name_key(key),
            Mode::Seat(_) => self.seat_key(key),
            Mode::Bots(_) => self.bots_key(key),
            Mode::Confirm(what) => {
                self.mode = Mode::Normal;
                let yes = key.code == KeyCode::Char('y');
                match what {
                    Confirm::SaveTeam if yes => self.save_team(&self.team_asked.clone()),
                    Confirm::SaveTeam => self.notice = Some("No team was saved.".to_string()),
                    Confirm::StartTeam if yes => match self.start_team_named(
                        &self.team_asked.clone(),
                        Some(&self.team_digest.clone()),
                        true,
                    ) {
                        Ok(words) => self.notice = Some(words),
                        Err(why) => self.refuse(why),
                    },
                    Confirm::StartTeam if key.code == KeyCode::Char('s') => {
                        if self.engine.ws.entries().is_empty() {
                            self.refuse(
                                "No agents are open to save as the team. Nothing was saved.".to_string(),
                            );
                        } else {
                            self.save_team(&self.team_asked.clone());
                        }
                    }
                    Confirm::StartTeam => self.notice = Some("No team was started.".to_string()),
                    Confirm::Close(id) => {
                        let two_before = self.engine.ws.pair().is_some();
                        match self.engine.answer(id, yes) {
                            Ok(Answered::Closed { label }) => self.closed(&label, two_before),
                            Ok(Answered::AlreadyGone) => {
                                self.notice = Some(
                                    "That agent was already gone, so nothing was closed. Nothing else was changed."
                                        .to_string(),
                                )
                            }
                            Ok(Answered::Nothing) => {}
                            // An answer about closing never quits or pastes.
                            Ok(
                                Answered::Closing
                                | Answered::Pasted(_)
                                | Answered::PasteDropped
                                | Answered::Viewed(_)
                                | Answered::ViewRefused(_),
                            ) => {
                                unreachable!("an answer about closing did something else")
                            }
                            Err(why) => self.refuse(self.refusal(why, "")),
                        }
                    }
                    Confirm::Quit(id) => {
                        if let Err(why) = self.engine.answer(id, yes) {
                            self.refuse(self.refusal(why, ""));
                        }
                    }
                    Confirm::Parts => {
                        let label = self.focused_label();
                        let dismissed = match (yes, self.engine.ws.focused_mut()) {
                            (true, Some(e)) => e.track.dismiss_waiting_parts(),
                            _ => 0,
                        };
                        self.notice = Some(match dismissed {
                            0 => format!("Left as it was: the waiting parts of {label} are still shown."),
                            n => format!(
                                "Stopped showing {} of {label}. Nothing was sent to it. A part that \
                                 repeats itself stays hidden; one that says something new and waits \
                                 is shown again.",
                                plural(n, "waiting part", "waiting parts")
                            ),
                        });
                    }
                    Confirm::Leave => match key.code {
                        KeyCode::Char('q') => {
                            let outcome = self.engine.quit();
                            self.quitting(outcome);
                        }
                        KeyCode::Char('o') => {
                            let outcome = self.engine.quit_and_stop();
                            self.quitting(outcome);
                        }
                        _ => {}
                    },
                    Confirm::NewAddress if yes => self.new_page_address(),
                    Confirm::NewAddress => {
                        self.notice = Some("The page's address was left as it was.".to_string());
                    }
                    Confirm::View(id) => match self.engine.answer(id, yes) {
                        Ok(Answered::Viewed(viewed)) => self.viewed(viewed),
                        Ok(Answered::ViewRefused(why)) => self.refuse(self.view_refusal(why)),
                        Ok(_) => {
                            self.notice =
                                Some("The view was left as it was. No agent was resized.".to_string())
                        }
                        Err(why) => self.refuse(self.refusal(why, "")),
                    },
                    Confirm::Paste(id) => match self.engine.answer(id, yes) {
                        Ok(Answered::Pasted(sent)) => self.notice = Some(pasted_sentence(&sent)),
                        // No, or its agent stopped while the question was up.
                        Ok(_) => self.notice = Some("Paste discarded. Nothing was sent.".to_string()),
                        Err(why) => self.refuse(self.refusal(why, "")),
                    },
                }
            }
        }
    }

    /// Text arrived as a paste. It goes to the agent as one paste or, where
    /// that is impossible, only after the user agrees. Its line breaks are
    /// never passed on as Enter presses unasked.
    ///
    /// Control characters were already taken out (`input::Pasted`); what
    /// was taken out is said. A paste sent as typed keys has its tabs
    /// turned into spaces, so none is taken as a press of Tab.
    pub fn on_paste(&mut self, pasted: Pasted) {
        let Pasted { text, left_out } = pasted;
        if matches!(self.mode, Mode::Normal) && self.first_ask == Some(FirstAsk::ProjectsFolderTyped) {
            let line = text.lines().next().unwrap_or("").trim();
            self.typed_folder.extend(line.chars().filter(|c| !c.is_control()));
            return;
        }
        if let Mode::NewAgent(form) = &mut self.mode {
            // A pasted folder path: take the first line only, and nothing
            // that draws no character. Such a character would put the
            // typing cursor in the wrong place, and three of them are the
            // bar's own marks.
            // The last line takes keys, not text.
            if form.step != Step::Check {
                let line = text.lines().next().unwrap_or("").trim();
                form.input.extend(line.chars().filter(|c| !c.is_control()));
            }
            return;
        }
        if let Mode::Bots(BotList { job: Some(job), .. }) = &mut self.mode {
            job.extend(text.chars().filter(|c| !c.is_control() || *c == '\n'));
            return;
        }
        // A pasted name is its first line; pasted instructions keep their
        // line breaks (shown as spaces in the bar, saved as they were).
        if let Mode::Seat(seat) = &mut self.mode {
            match seat.part {
                SeatPart::Name => {
                    seat.input.extend(text.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()))
                }
                SeatPart::Instructions => {
                    seat.input.extend(text.chars().filter(|c| !c.is_control() || *c == '\n'))
                }
                SeatPart::Remove => {}
            }
            return;
        }
        // A window too small to show an agent takes no paste (the face
        // knows what is shown); every other rule is the engine's.
        let agent = self.engine.ws.focused().map(Entry::key);
        let outcome = match (&self.mode, agent) {
            (Mode::Normal, Some(agent)) if !self.too_small => {
                // The person's own paste is an unfinished line until an Enter (the draft wait).
                let pasted = self.engine.paste(agent, text, left_out).ok();
                self.engine.ws.mark_draft(agent);
                pasted
            }
            _ => None,
        };
        self.notice = Some(match outcome {
            Some(PasteOutcome::OnlyControls(left_out)) => only_controls_sentence(&left_out),
            // A clean paste sent whole or on one line says nothing.
            Some(PasteOutcome::Sent(sent)) if sent.left_out.is_empty() && !sent.tabs => return,
            Some(PasteOutcome::Sent(sent)) => pasted_sentence(&sent),
            Some(PasteOutcome::Asked(question)) => {
                self.mode = Mode::Confirm(Confirm::Paste(question.id));
                return;
            }
            None => {
                "Paste ignored: it can only go to a running agent in front. Nothing was sent.".to_string()
            }
        });
    }

    /// A Lillignode command key. Unknown keys do nothing.
    fn command(&mut self, key: KeyEvent) {
        // A key held with Ctrl or Alt is not a command: Ctrl+X is not x.
        if key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
            return;
        }
        // The settings problem has been seen; it is said again on the way out.
        self.settings_problem = None;
        // So has a workspace that could not be saved. If it still cannot be
        // saved, that is said at the next change, and on the way out.
        self.save_problem = None;
        if let Some(refused) = self.refused.take() {
            if self.notice.as_ref() == Some(&refused) {
                self.notice = None;
            }
        }
        // A key that acts on an agent, from the menu: the first screen gives way to that agent.
        if matches!(
            key.code,
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Char('x' | 'r' | 'l' | 'v' | 's' | 'j')
        ) {
            self.home = false;
        }
        match key.code {
            KeyCode::Char('n') => {
                self.mode = Mode::NewAgent(NewAgent::default());
            }
            KeyCode::Tab => self.act(Action::Next),
            KeyCode::BackTab => self.act(Action::Previous),
            KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::Up | KeyCode::Down => {
                self.history_key(key)
            }
            KeyCode::Char('r') => self.act(Action::StartAgain),
            KeyCode::Char('x') if self.engine.ws.focused().is_some() => self.act(Action::Close),
            // The agent in front: its name, its standing instructions, removing it.
            KeyCode::Char('e') => match self.engine.ws.focused().map(Entry::key) {
                Some(agent) => self.edit_seat(agent, SeatPart::Name),
                None => self.refuse("There is no agent to edit.".to_string()),
            },
            KeyCode::Char('s') => {
                if self.engine.ws.focused().is_some() {
                    self.report_top = 0;
                    self.mode = Mode::StatusReport;
                } else {
                    self.refuse("There is no agent to show a status report for.".to_string());
                }
            }
            // The next agent that needs you, coming round after the last.
            KeyCode::Char('j') => match self.engine.ws.focus_next_needing_you() {
                Some(label) => self.notice = Some(format!("{label} needs you. The menu key, then j, again for the next.")),
                None => self.refuse("No agent needs you now.".to_string()),
            },
            // The guided setup, for each agent Lillignode knows by name.
            KeyCode::Char('g') => self.mode = Mode::Guide(Guide { agent: 0, checked: None }),
            KeyCode::Char('b') => match self.engine.bots_shown() {
                None => self.refuse(
                    "Bots need hand-offs and the connector, and one of them is off in the settings.".to_string(),
                ),
                Some(all) => match all.first() {
                    Some(first) => {
                        self.mode = Mode::Bots(BotList { chosen: first.bot.number, ..BotList::default() })
                    }
                    None => self.refuse(
                        "There is no bot yet. Add one on the page: the plus beside a project, then A bot you have."
                            .to_string(),
                    ),
                },
            },
            // A bookmark and every open page stop working: asked first.
            KeyCode::Char('w') if self.page.is_some() => self.mode = Mode::Confirm(Confirm::NewAddress),
            KeyCode::Char('w') => self.new_page_address(),
            // The agent in front becomes the lead, or stops being it.
            KeyCode::Char('l') => match self.engine.ws.focused().map(Entry::key) {
                Some(agent) => self.toggle_lead(agent),
                None => self.refuse("There is no agent to make the lead.".to_string()),
            },
            KeyCode::Char('v') if self.engine.ws.pair().is_some() => self.act(Action::ShowOne),
            KeyCode::Char('v') => self.act(Action::ShowTwo),
            KeyCode::Char('q') => self.act(Action::Quit),
            // Quit, and stop the agents the background host would keep, if there are any.
            KeyCode::Char('Q') => {
                let outcome = self.engine.quit_and_stop();
                self.quitting(outcome);
            }
            // A teams' file that cannot be read is said before a name is
            // asked for, not after.
            KeyCode::Char('t') => match crate::teams::read(self.board_folder.as_deref()) {
                Ok(_) => self.mode = Mode::TeamName(String::new()),
                Err(why) => self.refuse(format!(
                    "{why}. Lillignode has not changed it, and saves or starts no team until it can read it: fix \
                     it, or move it out of the folder lillignode --where names."
                )),
            },
            _ => {}
        }
    }

    /// Opens the form for one agent, at `part`, with what that part holds.
    pub fn edit_seat(&mut self, agent: AgentKey, part: SeatPart) {
        let Some(e) = self.engine.ws.by_key(agent) else { return };
        let shown = match part {
            SeatPart::Name => e.name(),
            SeatPart::Instructions => e.instructions().unwrap_or_default().to_string(),
            SeatPart::Remove => String::new(),
        };
        self.mode = Mode::Seat(Seat { agent, part, input: shown.clone(), shown });
    }

    /// A key in the form for one agent. Tab goes round its three parts;
    /// Enter does what the part says; Esc leaves with nothing changed.
    fn seat_key(&mut self, key: KeyEvent) {
        let Mode::Seat(seat) = &mut self.mode else { return };
        let plain = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let most = match seat.part {
            SeatPart::Name => crate::workspace::NAME_MAX,
            SeatPart::Instructions => crate::workspace::INSTRUCTIONS_MAX,
            SeatPart::Remove => 0,
        };
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.notice = Some("Nothing was changed.".to_string());
            }
            KeyCode::Tab | KeyCode::BackTab => {
                let order = [SeatPart::Name, SeatPart::Instructions, SeatPart::Remove];
                let at = order.iter().position(|p| *p == seat.part).unwrap_or(0);
                let next = if key.code == KeyCode::Tab { (at + 1) % 3 } else { (at + 2) % 3 };
                let agent = seat.agent;
                self.edit_seat(agent, order[next]);
            }
            KeyCode::Backspace => {
                seat.input.pop();
            }
            KeyCode::Char(c) if plain && seat.input.chars().count() < most => seat.input.push(c),
            KeyCode::Enter => {
                let (agent, part, typed, unchanged) =
                    (seat.agent, seat.part, seat.input.clone(), seat.input == seat.shown);
                self.mode = Mode::Normal;
                if self.engine.ws.by_key(agent).is_none() {
                    return self.refuse("That agent is not open any more. Nothing was changed.".to_string());
                }
                match part {
                    SeatPart::Remove => self.close_asking(agent),
                    _ if unchanged => self.notice = Some("Nothing was changed.".to_string()),
                    SeatPart::Name => match self.engine.rename(agent, &typed) {
                        Ok(said) => self.notice = Some(said),
                        Err(why) => self.refuse(format!("Not renamed: {why}. Nothing was changed.")),
                    },
                    SeatPart::Instructions => match self.engine.set_instructions(agent, &typed) {
                        Ok(said) => self.notice = Some(said),
                        Err(why) => self.refuse(format!("Not saved: {why}. Nothing was changed.")),
                    },
                }
            }
            _ => {}
        }
    }

    /// Removing an agent the person agreed to remove on the page, where it
    /// was asked. The engine's own question is asked and answered here, so
    /// nothing is left open in the window.
    fn remove_from_page(&mut self, agent: AgentKey) -> Result<String, String> {
        let two_before = self.engine.ws.pair().is_some();
        let q = match self.engine.close(agent) {
            Ok(Outcome::Asked(q)) => q,
            Ok(Outcome::Done) => return Ok("Done.".to_string()),
            Err(why) => return Err(self.refusal(why, "")),
        };
        match self.engine.answer(q.id, true) {
            Ok(Answered::Closed { label }) => {
                self.closed(&label, two_before);
                Ok(self.notice.clone().unwrap_or_else(|| format!("{label} was removed.")))
            }
            _ => Err("that agent was already gone, so nothing was removed".to_string()),
        }
    }

    /// Closing an agent, asked first, as the menu's x does.
    fn close_asking(&mut self, agent: AgentKey) {
        match self.engine.close(agent) {
            Ok(Outcome::Asked(q)) => self.mode = Mode::Confirm(Confirm::Close(q.id)),
            Ok(Outcome::Done) => {}
            Err(why) => self.refuse(self.refusal(why, "")),
        }
    }

    /// Typing a team's name.
    fn team_name_key(&mut self, key: KeyEvent) {
        let Mode::TeamName(input) = &mut self.mode else { return };
        let plain = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.notice = Some("No team was saved or started.".to_string());
            }
            KeyCode::Backspace => {
                input.pop();
            }
            KeyCode::Char(c) if plain && input.chars().count() < crate::teams::NAME_MAX => input.push(c),
            KeyCode::Enter => {
                let typed = input.clone();
                self.mode = Mode::Normal;
                self.team_named(&typed);
            }
            _ => {}
        }
    }

    /// A name was given: start the team of that name, or keep the agents
    /// open now as one. Asked first either way.
    fn team_named(&mut self, typed: &str) {
        let name = match crate::teams::check_name(typed) {
            Ok(name) => name,
            Err(why) => return self.refuse(format!("{why} No team was saved or started.")),
        };
        let teams = match crate::teams::read(self.board_folder.as_deref()) {
            Ok(teams) => teams,
            Err(why) => return self.refuse(format!("{why}. No team was saved or started.")),
        };
        match crate::teams::find(&teams, &name) {
            Some(team) => {
                // What would run, in full, where there is room for it: the
                // notice above the question. Nothing earlier is left there.
                let (runs, open) = self.team_runs(team);
                let mut said = Vec::new();
                if !runs.is_empty() {
                    said.push(format!("Runs: {}.", runs.join("; ")));
                }
                if !open.is_empty() {
                    said.push(format!("Already open, left as they are: {}.", open.join(", ")));
                }
                self.notice = Some(said.join("  "));
                self.team_asked = team.name.clone();
                self.team_digest = crate::teams::digest(team);
                self.mode = Mode::Confirm(Confirm::StartTeam);
            }
            None if self.engine.ws.entries().is_empty() => self.refuse(format!(
                "There is no team called \"{name}\", and no agents are open to save as one. Nothing was saved."
            )),
            None => {
                self.notice = None;
                self.team_asked = name;
                self.mode = Mode::Confirm(Confirm::SaveTeam);
            }
        }
    }

    /// A team's agents that would start, each as it runs and where, in
    /// full; and those already open, by name.
    fn team_runs(&self, team: &crate::teams::Team) -> (Vec<String>, Vec<String>) {
        let open = self.engine.already_open(team);
        let pairs = team.agents.iter().zip(open);
        let runs = pairs
            .clone()
            .filter(|(_, open)| !open)
            .map(|(a, _)| format!("{} in {}", a.runs(), a.folder.display()));
        let already = pairs.filter(|(_, open)| *open).map(|(a, _)| a.label());
        (runs.collect(), already.collect())
    }

    /// Keep the agents open now as a team, and say so.
    fn save_team(&mut self, name: &str) {
        let team = self.engine.team_of_open(name);
        let count = team.agents.len();
        match crate::teams::save(self.board_folder.as_deref(), team) {
            Ok(()) => {
                self.notice = Some(format!(
                    "Saved the team \"{name}\": {}. Menu key, then t and its name, starts it again.",
                    plural(count, "agent", "agents")
                ))
            }
            Err(why) => self.refuse(format!("{why} The team was not saved.")),
        }
    }

    /// Start a saved team by name, read again now. With `shown`, only the
    /// team as it was shown: if it has changed since, nothing is started.
    /// The words that say what came of it.
    pub fn start_team_named(
        &mut self,
        name: &str,
        shown: Option<&str>,
        front: bool,
    ) -> Result<String, String> {
        let teams = crate::teams::read(self.board_folder.as_deref())
            .map_err(|why| format!("{why}. Nothing was started."))?;
        let Some(team) = crate::teams::find(&teams, name).cloned() else {
            return Err(format!("There is no team called \"{name}\". Nothing was started."));
        };
        if shown.is_some_and(|shown| shown != crate::teams::digest(&team)) {
            return Err(format!(
                "The team \"{}\" has changed since it was shown. Nothing was started. Look at it again, then \
                 start it.",
                team.name
            ));
        }
        let done = self.engine.start_team(&team, front);
        self.say_events();
        if !done.started.is_empty() {
            let folders: std::collections::BTreeSet<PathBuf> =
                team.agents.iter().map(|a| a.folder.clone()).collect();
            for folder in folders {
                self.note_project(&folder);
            }
        }
        let mut words = if done.started.is_empty() {
            format!("Started nothing from the team \"{}\".", team.name)
        } else {
            format!("Started the team \"{}\": {}. In new conversations.", team.name, done.started.join(", "))
        };
        if !done.already.is_empty() {
            words.push_str(&format!(" Already open, left as they were: {}.", done.already.join(", ")));
        }
        for (label, why) in &done.not_started {
            words.push_str(&format!(" Not started: {label}: {why}."));
        }
        Ok(words)
    }

    /// Where a crew already runs in one of these folders (the same folder
    /// however it is spelled): the words that refuse to start there unless
    /// the person chose to add to it. A person never lands inside a running
    /// project without choosing to.
    fn crew_running_in(&self, folders: &[PathBuf]) -> Option<String> {
        let entries = self.engine.ws.entries();
        let there = folders.iter().find_map(|f| {
            entries.iter().find(|e| e.is_running() && crate::engine::same_folder(&e.saved.folder, f))
        })?;
        let folder = there.saved.folder.clone();
        let lead = self.engine.ws.lead_of(&folder).and_then(|k| self.engine.ws.by_key(k)).map(|e| e.name());
        let led = match lead {
            Some(lead) => format!("led by {lead}"),
            None => "with no lead".to_string(),
        };
        Some(format!(
            "{} already has a crew running, {led}. Nothing was started. Add these agents to that crew, or pick another \
             folder.",
            crate::agent_settings::shown_path(&folder)
        ))
    }

    /// Start a team from the page, when the settings allow it: the team as
    /// the page showed it (`shown`, its fingerprint). Refused in the
    /// terminal's words, as text and actions from the page are. Whatever
    /// Lillignode's own window is showing, it is done, and the window is left
    /// as it was: a start from the page never takes the keyboard or the
    /// screen from whoever is at it. The agent in front stays in front.
    pub fn start_team_from_page(
        &mut self,
        run: &str,
        name: &str,
        shown: &str,
        join: bool,
    ) -> (TypedOutcome, String) {
        if !self.config.page_can_start {
            return (TypedOutcome::Refused, "This page cannot start teams. Nothing was started.".to_string());
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was started. Look at \
                 the agents, then press it again."
                    .to_string(),
            );
        }
        if !join {
            // The folders of the setup's agents not running already.
            let team = crate::teams::read(self.board_folder.as_deref())
                .ok()
                .and_then(|teams| crate::teams::find(&teams, name).cloned());
            if let Some(team) = team {
                let open = self.engine.already_open(&team);
                let folders: Vec<PathBuf> = team
                    .agents
                    .iter()
                    .zip(open)
                    .filter(|(_, open)| !open)
                    .map(|(a, _)| a.folder.clone())
                    .collect();
                if let Some(why) = self.crew_running_in(&folders) {
                    return (TypedOutcome::Refused, why);
                }
            }
        }
        match self.start_team_named(name, Some(shown), false) {
            Ok(words) => {
                self.said_from_page(&words);
                (TypedOutcome::Sent, words)
            }
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    /// Start a new crew from the page's form in the folder typed, when the
    /// settings allow it, with the same guards as a team (see
    /// `start_team_from_page`). A folder that is not there is offered, not
    /// made (see `start_crew_at_from_page`).
    pub fn start_new_crew_from_page(
        &mut self,
        run: &str,
        folder: &str,
        members: &[(String, String)],
        join: bool,
    ) -> (TypedOutcome, String) {
        let place = Place::Folder { typed: folder.to_string(), create: false };
        self.start_crew_at_from_page(run, &place, members, join)
    }

    /// Start a new crew from the page in a place: a folder as typed, made
    /// on Start if it is not there and the person asked for that; or a new
    /// project, the projects folder plus its name, made on Start. A folder
    /// not there and not asked for is offered: "There is no folder X.
    /// Create it?", and nothing is made or started.
    pub fn start_crew_at_from_page(
        &mut self,
        run: &str,
        place: &Place,
        members: &[(String, String)],
        join: bool,
    ) -> (TypedOutcome, String) {
        self.start_crew_at_from_page_with(run, place, members, join, "")
    }

    /// As `start_crew_at_from_page`, with words typed on Home: sent to the
    /// first agent started as its first message once it is ready.
    pub fn start_crew_at_from_page_with(
        &mut self,
        run: &str,
        place: &Place,
        members: &[(String, String)],
        join: bool,
        first: &str,
    ) -> (TypedOutcome, String) {
        if !self.config.page_can_start {
            return (TypedOutcome::Refused, "This page cannot start crews. Nothing was started.".to_string());
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was started. Look at \
                 the agents, then press it again."
                    .to_string(),
            );
        }
        let (folder, create) = match place {
            Place::Folder { typed, create } => {
                if !create {
                    if let Some(missing) = missing_folder(typed) {
                        return (
                            TypedOutcome::Ask,
                            format!(
                                "There is no folder {}. Create it?",
                                crate::agent_settings::shown_path(&missing)
                            ),
                        );
                    }
                }
                (typed.clone(), *create)
            }
            Place::Project(name) => {
                let home = self.config.projects_folder();
                let name = match project_name_problem(name) {
                    Some(why) => {
                        return (TypedOutcome::Refused, format!("{why} Nothing was made or started."))
                    }
                    None => name.trim(),
                };
                let there = home.join(name);
                if std::fs::symlink_metadata(&there).is_ok() {
                    return (
                        TypedOutcome::Refused,
                        format!(
                            "There is already a folder {} in {}. Give the project another name, or start the crew \
                             in that folder. Nothing was made or started.",
                            name,
                            crate::agent_settings::shown_path(&home)
                        ),
                    );
                }
                (there.display().to_string(), true)
            }
        };
        self.started_first = None;
        match self.start_new_crew_making(&folder, members, join, create) {
            Ok(mut words) => {
                // The words typed on Home: sent to the first agent started, once it is ready.
                let first = first.trim();
                if let (false, Some(lead)) = (first.is_empty(), self.started_first) {
                    let name = self.engine.ws.by_key(lead).map(|e| e.name()).unwrap_or_default();
                    if self.config.page_can_type {
                        self.engine.send_when_ready(lead, first.to_string());
                        words.push_str(&format!(" Your words go to {name} when it is ready."));
                    } else {
                        words.push_str(" This page cannot type to agents, so your words were not sent.");
                    }
                }
                self.said_from_page(&words);
                (TypedOutcome::Sent, words)
            }
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    /// Something done to a saved setup from the page (see `SetupAsk`): save
    /// a running crew, take it back, rename or edit it. Nothing is started.
    pub fn setup_from_page(
        &mut self,
        run: &str,
        ask: &crate::page::SetupAsk,
        beside: Option<u64>,
    ) -> (TypedOutcome, String) {
        if !self.config.page_can_start {
            return (TypedOutcome::Refused, "This page cannot save setups. Nothing was changed.".to_string());
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was changed."
                    .to_string(),
            );
        }
        let folder = self.board_folder.clone();
        let done = match ask.action.as_str() {
            "save" => self.save_setup(folder.as_deref(), &ask.name, beside),
            "remove" => crate::teams::remove(folder.as_deref(), &ask.name)
                .map(|()| format!("The setup \"{}\" was taken back.", ask.name)),
            "update" => update_setup(folder.as_deref(), ask),
            _ => Err("That cannot be done to a setup".to_string()),
        };
        match done {
            Ok(words) => (TypedOutcome::Sent, words),
            Err(why) => (TypedOutcome::Refused, format!("{why}. Nothing was changed.")),
        }
    }

    /// Saves the running crew of the agent `beside` (the agents running in
    /// its folder) as a setup named `name`, with its lead. Never over
    /// another setup of the same name.
    fn save_setup(
        &mut self,
        folder: Option<&std::path::Path>,
        name: &str,
        beside: Option<u64>,
    ) -> Result<String, String> {
        let name = crate::teams::check_name(name)?;
        let crew_folder = beside
            .and_then(|b| {
                self.engine
                    .ws
                    .entries()
                    .iter()
                    .find(|e| e.key().number() == b)
                    .map(|e| e.saved.folder.clone())
            })
            .ok_or("That agent is no longer open")?;
        if crate::teams::read(folder)?.iter().any(|t| crate::teams::same_name(&t.name, &name)) {
            return Err(format!("There is already a setup called \"{name}\"; give this one another name"));
        }
        let mut team = self.engine.team_of_open(&name);
        team.agents.retain(|a| a.folder == crew_folder);
        team.lead = self
            .engine
            .ws
            .lead_of(&crew_folder)
            .and_then(|k| self.engine.ws.by_key(k))
            .map(|e| e.saved.name.clone());
        let n = team.agents.len();
        crate::teams::save(folder, team)?;
        Ok(format!("Saved as a setup: \"{name}\", {n} {}.", if n == 1 { "agent" } else { "agents" }))
    }

    /// Add one agent to a running crew from the page, when the settings
    /// allow it, with the same guards as starting one.
    pub fn add_to_crew_from_page(
        &mut self,
        run: &str,
        beside: u64,
        members: &[(String, String)],
        helper: bool,
        instructions: &str,
    ) -> (TypedOutcome, String) {
        if !self.config.page_can_start {
            return (
                TypedOutcome::Refused,
                "This page cannot start agents. Nothing was started.".to_string(),
            );
        }
        if run != self.engine.run().to_string() {
            return (
                TypedOutcome::Refused,
                "Lillignode was started again since this page last heard from it. Nothing was started. Look at \
                 the agents, then press it again."
                    .to_string(),
            );
        }
        match self.add_to_crew(beside, members, helper, instructions) {
            Ok(words) => {
                self.said_from_page(&words);
                (TypedOutcome::Sent, words)
            }
            Err(why) => (TypedOutcome::Refused, why),
        }
    }

    /// Adds one agent to the crew of the agent numbered `beside`, in its
    /// folder: one member, an agent Lillignode knows, by the name given. As a helper, it
    /// is marked as the helper of the agent numbered `beside`, which may not be a helper itself. Any
    /// `instructions` are kept with it, and are its first message. The lead does not change.
    pub fn add_to_crew(
        &mut self,
        beside: u64,
        members: &[(String, String)],
        helper: bool,
        instructions: &str,
    ) -> Result<String, String> {
        if members.len() != 1 {
            return Err("Add one agent at a time. Nothing was started.".to_string());
        };
        let entries = self.engine.ws.entries();
        let Some(parent) = entries.iter().find(|e| e.key().number() == beside && e.is_running()) else {
            return Err("That agent is no longer running. Nothing was started.".to_string());
        };
        let (folder, parent_name) = (parent.saved.folder.clone(), parent.name());
        let helps = parent.saved.other.get(crate::workspace::HELPER_OF).and_then(|v| v.as_str());
        // One whose own parent is gone stands by itself, and may have a helper.
        let helps = helps.filter(|of| entries.iter().any(|e| e.name() == *of && e.saved.folder == folder));
        if let (true, Some(of)) = (helper, helps) {
            return Err(format!(
                "{parent_name} is a helper of {of}, and a helper has none of its own. Nothing was started."
            ));
        }
        // Its folder must pass the same check as a new crew's.
        check_crew_folder(&folder.to_string_lossy())?;
        if instructions.chars().count() > crate::workspace::INSTRUCTIONS_MAX {
            let most = crate::workspace::INSTRUCTIONS_MAX;
            return Err(format!("Instructions are at most {most} characters. Nothing was started."));
        }
        let agents = self.crew_agents(&folder, members)?;
        let one = &agents[0];
        let name = &one.name;
        let instructions = one.instructions.as_deref().unwrap_or(instructions);
        let done = self.engine.start_crew(&agents);
        self.say_events();
        let added = match done.into_iter().next().map(|(_, k)| k) {
            Some(Ok(k)) => k,
            Some(Err(why)) => return Err(format!("{name} was not started: {why}. Nothing was started.")),
            None => return Err(format!("{name} was not started. Nothing was started.")),
        };
        if !instructions.trim().is_empty() {
            // Its length was checked above, and it is there: nothing else can refuse them.
            let _ = self.engine.set_instructions(added, instructions);
        }
        self.note_project(&folder);
        let label = self.engine.ws.by_key(added).map(|e| e.label()).unwrap_or_default();
        if helper {
            self.engine.mark_helper(added, &parent_name);
            return Ok(format!(
                "Added {label} to the crew in {}, as a helper of {parent_name}. In a new conversation.",
                crate::agent_settings::shown_path(&folder)
            ));
        }
        Ok(format!(
            "Added {label} to the crew in {}. In a new conversation.",
            crate::agent_settings::shown_path(&folder)
        ))
    }

    /// The agents of a start, as they will run in `folder`: each a kind
    /// Lillignode knows, by the command it knows for it, or one of a saved
    /// team (`launch_saved`) with its options, its instructions and whom it
    /// helps. An agent it helps is named as it is here, and one that is not
    /// among them has no helper. One thing wrong, and there are none.
    fn crew_agents(
        &self,
        folder: &Path,
        members: &[(String, String)],
    ) -> Result<Vec<crate::teams::TeamAgent>, String> {
        let saved = self.saved_members()?;
        let mut agents: Vec<crate::teams::TeamAgent> = Vec::new();
        for (i, (kind_name, name)) in members.iter().enumerate() {
            let Some(known) = crate::guide::AGENTS.iter().find(|a| a.name == kind_name.as_str()) else {
                return Err(format!(
                    "\"{}\" is not an agent Lillignode knows. Nothing was started.",
                    crate::fit::clip(kind_name, 40)
                ));
            };
            let name = name.trim();
            if let Some(why) = crew_name_problem(name) {
                return Err(format!("{why} Nothing was started."));
            }
            if self.engine.ws.entries().iter().any(|e| e.saved.name.eq_ignore_ascii_case(name)) {
                return Err(format!(
                    "An open agent is already named \"{name}\". Give each its own name. Nothing was started."
                ));
            }
            if agents.iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
                return Err(format!(
                    "Two agents are named \"{name}\". Give each its own name. Nothing was started."
                ));
            }
            let mut agent = match saved.get(i).cloned().flatten() {
                Some(was) => was,
                None => {
                    let kind = match known.command {
                        "claude" => "claude-code",
                        "codex" => "codex",
                        _ => "program",
                    };
                    crate::teams::TeamAgent {
                        name: String::new(),
                        command: known.command.to_string(),
                        kind: Some(kind.to_string()),
                        args: Vec::new(),
                        folder: PathBuf::new(),
                        helper_of: None,
                        instructions: None,
                    }
                }
            };
            agent.args = self.launch_args(i, known.name, &agent.args)?;
            if self.launch_duet.get(i) == Some(&true) {
                agent.args.extend(crate::agent_settings::reached_by_duet(known.name, name)?);
            }
            agent.name = name.to_string();
            agent.folder = folder.to_path_buf();
            // The one it helps, by the name that one has here.
            agent.helper_of = agent.helper_of.and_then(|of| {
                let at = saved.iter().position(|a| a.as_ref().is_some_and(|a| a.name == of))?;
                members.get(at).map(|(_, name)| name.trim().to_string())
            });
            agents.push(agent);
        }
        Ok(agents)
    }

    /// The saved agent each member of this launch is, read again now. Refused
    /// where the team was changed since the page showed it.
    fn saved_members(&self) -> Result<Vec<Option<crate::teams::TeamAgent>>, String> {
        let Some(from) = &self.launch_saved else { return Ok(Vec::new()) };
        let teams = crate::teams::read(self.board_folder.as_deref())
            .map_err(|why| format!("{why}. Nothing was started."))?;
        let team = crate::teams::find(&teams, &from.name).filter(|t| crate::teams::digest(t) == from.shown);
        let changed = || {
            format!(
                "The setup \"{}\" has changed since it was shown. Nothing was started. Look at it again, then use \
                 its agents.",
                crate::fit::clip(&from.name, 40)
            )
        };
        let team = team.ok_or_else(changed)?;
        from.agents
            .iter()
            .map(|at| at.map(|at| team.agents.get(at).cloned().ok_or_else(changed)).transpose())
            .collect()
    }

    /// The model picked for the `i`th member of this launch, as its
    /// program's own `--model` (see `with_model`: where the program lists the
    /// models its sign-in can use, one of those), with the options it had;
    /// no model for its default.
    fn launch_args(&self, i: usize, kind_name: &str, args: &[String]) -> Result<Vec<String>, String> {
        let picked = self.launch_models.get(i).map(|m| m.trim()).unwrap_or_default();
        // The model it was saved with stays as it was written.
        if picked == crate::teams::model_in_args(args).unwrap_or_default() {
            return Ok(args.to_vec());
        }
        if picked.is_empty() {
            return Ok(crate::agent_settings::without_model(args));
        }
        let listed = crate::agent_settings::listed_models(kind_name);
        crate::agent_settings::with_model(kind_name, args, picked, listed.as_deref())
            .map_err(|why| why.replace("Nothing was changed.", "Nothing was started."))
    }

    /// Starts a new crew (see `crew_agents`) in the folder given; the first is made the lead. Everything is
    /// checked first: one thing wrong starts nothing. With `create`, a folder
    /// that is not there is made once the rest is checked, just before the
    /// start.
    fn start_new_crew_making(
        &mut self,
        folder: &str,
        members: &[(String, String)],
        join: bool,
        create: bool,
    ) -> Result<String, String> {
        let (folder, to_make) = check_crew_folder_making(folder, create)?;
        if let Some(why) = (!join).then(|| self.crew_running_in(std::slice::from_ref(&folder))).flatten() {
            return Err(why);
        }
        if members.is_empty() || members.len() > 12 {
            return Err("A crew has 1 to 12 agents. Nothing was started.".to_string());
        }
        let mut agents = self.crew_agents(&folder, members)?;
        // Whoever stands first can lead here, so it is nobody's helper.
        agents[0].helper_of = None;
        // Made only now, when nothing else stands in the way.
        let made = if to_make {
            std::fs::create_dir_all(&folder).map_err(|e| {
                format!(
                    "The folder {} could not be made ({e}). Nothing was started.",
                    crate::agent_settings::shown_path(&folder)
                )
            })?;
            " (a new folder)".to_string()
        } else {
            String::new()
        };
        let done = self.engine.start_crew(&agents);
        self.started_first = done.first().and_then(|(_, k)| k.as_ref().ok().copied());
        let there = |name: &String| agents.iter().zip(&done).any(|(a, (_, k))| a.name == *name && k.is_ok());
        for (agent, key) in agents.iter().zip(&done).filter_map(|(a, (_, k))| Some((a, *k.as_ref().ok()?))) {
            if let Some(words) = &agent.instructions {
                let _ = self.engine.set_instructions(key, words);
            }
            if let Some(of) = agent.helper_of.as_ref().filter(|of| there(of)) {
                self.engine.mark_helper(key, of);
            }
        }
        self.say_events();
        let label_of =
            |app: &Self, k: AgentKey| app.engine.ws.by_key(k).map(|e| e.label()).unwrap_or_default();
        // The names alone: the folder is said once, after them.
        let started: Vec<String> = done
            .iter()
            .filter_map(|(_, k)| k.as_ref().ok())
            .map(|k| self.engine.ws.by_key(*k).map(|e| e.name()).unwrap_or_else(|| label_of(self, *k)))
            .collect();
        let not: Vec<String> = done
            .iter()
            .filter_map(|(l, k)| k.as_ref().err().map(|why| format!(" Not started: {l}: {why}.")))
            .collect();
        if started.is_empty() {
            return Err(format!("Started nothing from the crew.{made}{}", not.concat()));
        }
        // The lead of this crew: the first, if it started and its folder has no lead yet.
        // A project is its folder: one already running there keeps its lead, and another
        // crew's lead stays.
        if let Some(Ok(lead)) = done.first().map(|(_, k)| k.clone()) {
            let has_lead = self.engine.ws.by_key(lead).and_then(|e| self.engine.ws.lead_of(&e.saved.folder));
            if has_lead.is_none() {
                self.engine.ws.toggle_lead(lead);
            }
        }
        // A folder made now, empty: Claude Code's trust question for it is answered for the person,
        // and said when it is (`Event::TrustedNewFolder`), not here.
        if to_make && self.config.trust_new_folders {
            let claude: Vec<AgentKey> = done
                .iter()
                .filter_map(|(_, k)| k.as_ref().ok().copied())
                .filter(|k| self.engine.ws.by_key(*k).is_some_and(|e| e.kind() == AgentKind::ClaudeCode))
                .collect();
            for k in &claude {
                self.engine.trust_new_folder(*k, folder.clone());
            }
        }
        self.note_project(&folder);
        let place = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| folder.display().to_string());
        Ok(format!("Started {} in {place}{made}.{}", and_list(&started), not.concat()))
    }

    /// Do what the user asked for. The rules about when to ask first and
    /// when to refuse are here; the keys that ask are in `command`.
    fn act(&mut self, action: Action) {
        match action {
            Action::Next => self.engine.ws.focus_next(),
            Action::Previous => self.engine.ws.focus_previous(),
            Action::StartAgain => {
                let Some((key, label)) = self.engine.ws.focused().map(|e| (e.key(), e.label())) else {
                    return;
                };
                match self.engine.start_again(key) {
                    Ok(continuing) => {
                        self.notice = self.started_again_words(key, continuing);
                        self.say_events();
                    }
                    // Said, so the key is never pressed into silence.
                    Err(why) => self.refuse(self.refusal(why, &label)),
                }
            }
            // The engine always asks first; the face shows its question.
            Action::Close => {
                let Some(key) = self.engine.ws.focused().map(Entry::key) else { return };
                self.close_asking(key);
            }
            // Changing the view tells every agent a new size, and each
            // redraws. While one is waiting for an answer, that is asked
            // about first. A change that would be refused anyway is refused
            // at once, without a question.
            Action::ShowOne => {
                let outcome = self.engine.show_one();
                self.view_outcome(outcome);
            }
            // A window too small to show agents at all is the face's to know
            // and to say; every other rule is the engine's.
            Action::ShowTwo if self.too_small || ui::areas(self.window).is_none() => {
                self.refuse(TOO_SMALL_FOR_VIEW.to_string());
            }
            Action::ShowTwo => {
                let outcome = self.engine.show_two();
                self.view_outcome(outcome);
            }
            // The engine decides whether to ask; the face shows its question.
            Action::Quit if self.engine.any_kept_on_quit() => self.mode = Mode::Confirm(Confirm::Leave),
            Action::Quit => {
                let outcome = self.engine.quit();
                self.quitting(outcome);
            }
        }
    }

    /// What became of a quit: closing, or the engine's question to answer.
    fn quitting(&mut self, outcome: Result<Outcome, Refused>) {
        match outcome {
            Ok(Outcome::Asked(q)) => self.mode = Mode::Confirm(Confirm::Quit(q.id)),
            Ok(Outcome::Done) => {}
            Err(why) => self.refuse(self.refusal(why, "")),
        }
    }

    /// The guided setup's keys: choose the agent, check it, start it, or
    /// go back. Nothing here asks for or takes a key or password.
    fn guide_key(&mut self, key: KeyEvent) {
        let Mode::Guide(guide) = &mut self.mode else { return };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            // As the keys stand: 0 comes after 9.
            KeyCode::Char(c @ '0'..='9') => {
                guide.agent = ((c as usize - '0' as usize + 9) % 10).min(crate::guide::AGENTS.len() - 1);
                guide.checked = None;
            }
            KeyCode::Right | KeyCode::Tab => {
                guide.agent = (guide.agent + 1) % crate::guide::AGENTS.len();
                guide.checked = None;
            }
            KeyCode::Left | KeyCode::BackTab => {
                guide.agent = (guide.agent + crate::guide::AGENTS.len() - 1) % crate::guide::AGENTS.len();
                guide.checked = None;
            }
            KeyCode::Char('c') => {
                let agent = &crate::guide::AGENTS[guide.agent];
                let withheld = self.config.withheld_from_agents();
                let Mode::Guide(guide) = &mut self.mode else { return };
                guide.checked = Some(crate::guide::check(
                    agent,
                    |command| crate::local::resolve_command(command).filter(|p| crate::local::can_run(p)),
                    &withheld,
                ));
            }
            KeyCode::Char('n') => {
                let command = crate::guide::AGENTS[guide.agent].command.to_string();
                self.mode = Mode::NewAgent(NewAgent { input: command, ..NewAgent::default() });
            }
            _ => {}
        }
    }

    /// A key in the list of bots. A job being typed takes the keys first.
    fn bots_key(&mut self, key: KeyEvent) {
        let all = self.engine.bots_shown().unwrap_or_default();
        let Mode::Bots(list) = &mut self.mode else { return };
        let Some(at) = all.iter().position(|b| b.bot.number == list.chosen) else {
            // Removed on the page meanwhile.
            self.mode = Mode::Normal;
            return self.refuse("That bot is not there any more. Nothing was changed.".to_string());
        };
        let sure = std::mem::take(&mut list.sure);
        let id = list.chosen.to_string();
        let plain = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        if let Some(job) = &mut list.job {
            match key.code {
                KeyCode::Esc => list.job = None,
                KeyCode::Backspace => {
                    job.pop();
                }
                KeyCode::Char(c) if plain => job.push(c),
                // Refused, the words stay where they were typed.
                KeyCode::Enter if !job.trim().is_empty() => {
                    match self.engine.bot_job(&id, job, SystemTime::now()) {
                        Ok(said) => {
                            list.job = None;
                            self.notice = Some(said);
                        }
                        Err(why) => self.refuse(format!("Not given: {why}. Nothing was changed.")),
                    }
                }
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            KeyCode::Down | KeyCode::Tab => list.chosen = all[(at + 1) % all.len()].bot.number,
            KeyCode::Up | KeyCode::BackTab => list.chosen = all[(at + all.len() - 1) % all.len()].bot.number,
            KeyCode::Enter => list.job = Some(String::new()),
            KeyCode::Char('x') if !sure => list.sure = true,
            KeyCode::Char('x') => {
                self.mode = Mode::Normal;
                match self.engine.bot_remove(&id) {
                    Ok(said) => self.notice = Some(said),
                    Err(why) => self.refuse(format!("Not removed: {why}. Nothing was changed.")),
                }
            }
            _ => {}
        }
    }

    /// The bots as their list shows them: each with its project and how it
    /// stands, and under the one chosen, its job and what it handed in last.
    pub fn bots_text(&self) -> Vec<String> {
        let Mode::Bots(list) = &self.mode else { return Vec::new() };
        let mut out = Vec::new();
        for b in self.engine.bots_shown().unwrap_or_default() {
            let chosen = b.bot.number == list.chosen;
            out.push(format!(
                "{} {}  {}  {}",
                if chosen { ">" } else { " " },
                b.label,
                b.bot.kind,
                b.words()
            ));
            if !chosen {
                continue;
            }
            let mut say = |what: &str, words: &str| {
                out.push(String::new());
                out.push(format!("    {what}"));
                let part: String = words.chars().take(BOT_WORDS_SHOWN).collect();
                let plain = |l: &str| l.chars().filter(|c| !c.is_control()).collect::<String>();
                out.extend(part.lines().take(BOT_LINES_SHOWN).map(|l| format!("    {}", plain(l))));
                if part.len() < words.len() || part.lines().count() > BOT_LINES_SHOWN {
                    out.push("    (The rest is on the page.)".to_string());
                }
            };
            if let Some(why) = &b.trouble {
                say("It did not start:", why);
            }
            for job in &b.bot.jobs {
                say(if job.given.is_some() { "Its job:" } else { "Waits for it:" }, &job.words);
            }
            if let Some(last) = b.bot.reports.last() {
                say(
                    if last.failed { "It could not do its last job:" } else { "Handed in last:" },
                    &last.words,
                );
            }
            if b.words() == "Not set up" {
                say("Connect it on the page:", "choose it in the list there, and follow the steps.");
            }
            out.push(String::new());
        }
        out
    }

    /// The guided setup's text, for the agent chosen, in the order to do it.
    pub fn guide_text(&self) -> Vec<String> {
        let Mode::Guide(guide) = &self.mode else { return Vec::new() };
        let agents = crate::guide::AGENTS;
        let a = &agents[guide.agent];
        let mut out = vec![
            "Set up an agent: from nothing to one working agent, on your own account. Lillignode never asks for \
             your keys or passwords; you sign in inside the agent's own program."
                .to_string(),
            String::new(),
            agents
                .iter()
                .enumerate()
                .map(|(i, x)| if i == guide.agent { format!("[{} {}]", (i + 1) % 10, x.name) } else { format!(" {} {} ", (i + 1) % 10, x.name) })
                .collect::<Vec<_>>()
                .join("  "),
            String::new(),
            format!("{} needs {}. Its own instructions: {}", a.name, a.account, a.docs),
            String::new(),
            "1. Install it. Leave Lillignode open; open a second terminal window and type there:".to_string(),
        ];
        let install = if cfg!(windows) { a.install_windows } else { a.install_unix };
        out.extend(install.iter().map(|l| format!("     {l}")));
        out.push(
            "   Then quit Lillignode (the menu key, then q), open a new terminal, start lillignode,".into(),
        );
        out.push("   and press g and this agent's number to come back here. Only a new terminal finds the program.".into());
        out.push(String::new());
        out.push("2. Sign in, in its own program:".into());
        out.extend(a.sign_in.iter().map(|l| format!("   {l}")));
        out.push(String::new());
        out.push(
            "3. Check it: press c. Lillignode looks for it and runs its own version command (and its sign-in"
                .into(),
        );
        out.push("   status, where it has one). Lillignode gives it no key and reads only the first line it prints.".into());
        match &guide.checked {
            None => {}
            Some(c) => {
                match &c.installed {
                    Ok((path, said)) => out.push(format!("   Found: {} ({said}).", path.display())),
                    Err(why) => out.push(format!("   Not yet: {why}.")),
                }
                match &c.signed_in {
                    Some(Ok(())) => out.push(format!("   OK: signed in, as {} itself reports. Now press n to start it.", a.name)),
                    Some(Err(why)) => out.push(format!("   Not signed in yet (it says: {why}). Do step 2, then press c again.")),
                    None if c.installed.is_ok() => out.push(format!(
                        "   {} did not say whether you are signed in: step 4 shows it. If it asks you to sign in there, do.",
                        a.name
                    )),
                    None => {}
                }
            }
        }
        out.push(String::new());
        out.push(format!(
            "4. Start it: press n. Lillignode asks which agent ({}), any options and the folder; it opens in a row of its own.",
            a.command
        ));
        out
    }

    /// The status report scrolls with the history keys. Any other key
    /// closes it and is not passed on. A report that fits does not move.
    fn report_key(&mut self, key: KeyEvent) {
        // Named in the bar while the agent has waiting parts, and only then.
        if key.code == KeyCode::Char('d') && key.modifiers.is_empty() && self.focused_waiting_parts() > 0 {
            self.mode = Mode::Confirm(Confirm::Parts);
            return;
        }
        // A report that fits closes on any key, as the bar says.
        let view = ui::report_view(&self.status_report_text(), self.window);
        let Some((lines, page)) =
            view.filter(|(lines, page)| lines.len() > *page && self.is_scroll_key(&key))
        else {
            self.mode = Mode::Normal;
            return;
        };
        let last = lines.len().saturating_sub(page);
        let top = self.report_top.min(last);
        self.report_top = match key.code {
            KeyCode::PageUp => top.saturating_sub(page),
            KeyCode::PageDown => (top + page).min(last),
            KeyCode::Up => top.saturating_sub(1),
            KeyCode::Down => (top + 1).min(last),
            _ => 0,
        };
    }

    /// How many parts of the agent in front are waiting for the user.
    fn focused_waiting_parts(&self) -> usize {
        self.engine.ws.focused().map_or(0, |e| e.track.waiting_parts().len())
    }

    /// The words in the status report's bar for the key that stops showing
    /// waiting parts. Empty when there are none.
    fn dismiss_hint(&self) -> String {
        match self.focused_waiting_parts() {
            0 => String::new(),
            _ => format!("   {}: stop showing its waiting parts", key("d")),
        }
    }

    /// The keys that move through history and the status report.
    fn is_scroll_key(&self, key: &KeyEvent) -> bool {
        key.modifiers.is_empty()
            && matches!(
                key.code,
                KeyCode::PageUp | KeyCode::PageDown | KeyCode::Up | KeyCode::Down | KeyCode::Home
            )
    }

    /// True while the status report is longer than its panel.
    fn report_scrolls(&self) -> bool {
        ui::report_view(&self.status_report_text(), self.window)
            .is_some_and(|(lines, page)| lines.len() > page)
    }

    /// Scroll the focused agent's history. Any key that is not a scroll key
    /// returns to the present and is not passed on.
    fn history_key(&mut self, key: KeyEvent) {
        let page = self.engine.ws.size().rows.saturating_sub(1).max(1) as isize;
        let label = self.focused_label();
        let Some(entry) = self.engine.ws.focused_mut() else {
            self.mode = Mode::Normal;
            return;
        };
        let back = match key.code {
            KeyCode::PageUp => Some(page),
            KeyCode::Up => Some(1),
            KeyCode::Home => Some(isize::MAX / 2),
            _ => None,
        };
        if let Some(rows) = back {
            let before = entry.term.scrolled_back();
            if rows == isize::MAX / 2 {
                entry.term.scroll_to_oldest();
            } else {
                entry.term.scroll(rows);
            }
            if entry.term.scrolled_back() == 0 {
                // There was nothing to scroll to. Say which of the two reasons.
                self.mode = Mode::Normal;
                self.notice = Some(if entry.term.full_screen() {
                    format!(
                        "{label} is using a full-screen display, which redraws in place and leaves no \
                         history for Lillignode to keep. Scroll with the agent's own keys instead. The \
                         mouse wheel is not passed to agents yet."
                    )
                } else {
                    format!("Nothing has scrolled off {label}'s screen yet.")
                });
            } else {
                self.mode = Mode::History;
                if entry.term.scrolled_back() == before {
                    self.notice = Some(format!(
                        "That is the oldest line kept for {label}. Lillignode keeps the last {HISTORY_ROWS} lines."
                    ));
                }
            }
            return;
        }
        match key.code {
            KeyCode::PageDown => entry.term.scroll(-page),
            KeyCode::Down => entry.term.scroll(-1),
            _ => entry.term.scroll_to_live(),
        }
        if entry.term.scrolled_back() == 0 {
            self.mode = Mode::Normal;
        }
    }

    /// Say that an agent was closed, and give the screen to the one left
    /// when two were side by side.
    fn closed(&mut self, label: &str, two_before: bool) {
        let mut said = format!("Closed {label} and removed it from your workspace.");
        if two_before && self.engine.ws.pair().is_none() {
            // Fewer than two agents are left to show side by side.
            self.engine.fit_agents();
            if let Some(left) = self.engine.ws.focused() {
                said += &format!(" {} has the whole screen again.", left.label());
            }
        }
        self.notice = Some(said);
        self.say_events();
    }

    /// The agent the engine's question about closing is about. While the
    /// question is open it is always there: nothing else can remove it.
    fn close_subject(&self, id: QuestionId) -> Option<&Entry> {
        let subject = self.engine.question().filter(|q| q.id == id).and_then(|q| match q.about {
            About::Close(agent) => self.engine.ws.by_key(agent),
            About::Quit | About::Paste(_) | About::View { .. } => None,
        });
        debug_assert!(subject.is_some(), "the face shows the engine's question, never one of its own");
        subject
    }

    /// The question before closing or removing an agent, and what follows
    /// it: what it would leave undone (the engine decides), what closing
    /// does, and that the others go on. Said the same in the window and on
    /// the page.
    fn closing_words(&self, agent: AgentKey) -> (String, String) {
        let Some(e) = self.engine.ws.by_key(agent) else { return (String::new(), String::new()) };
        let mut rest = self.engine.before_removing(agent);
        let asked = if e.is_running() {
            rest.push("It is running: closing stops it and removes it from your workspace.".to_string());
            format!("Close {}?", e.label())
        } else {
            rest.push(
                "It has stopped: removing it takes it and its conversation out of your workspace."
                    .to_string(),
            );
            format!("Remove {}?", e.label())
        };
        rest.push("The other agents go on.".to_string());
        (asked, rest.join(" "))
    }

    fn close_subject_label(&self, id: QuestionId) -> String {
        self.close_subject(id).map(Entry::label).unwrap_or_else(|| self.focused_label())
    }

    /// Why the engine did not do what was asked. `label` names the agent
    /// it was asked about, where the sentence names one. Each says nothing
    /// was changed.
    fn refusal(&self, why: Refused, label: &str) -> String {
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        match why {
            Refused::NoSuchQuestion => {
                format!("That question was no longer open, so nothing was done. To ask again: {menu}, then the key.")
            }
            Refused::QuestionOpen => {
                "Answer the question on the bottom line first. Nothing was changed.".to_string()
            }
            Refused::NoSuchAgent => {
                "That agent is no longer in your workspace. Nothing was changed.".to_string()
            }
            Refused::AlreadyRunning => {
                format!("{label} is already running, so it was not started again. Nothing was changed.")
            }
            Refused::AgentStopped => format!("{label} is not running, so nothing was sent to it."),
            Refused::AgentAsking => format!(
                "{label} is asking something on its screen. Answer it in its pane first; nothing was typed, and your words are kept."
            ),
            Refused::TooFewAgents(_) | Refused::TwoDoNotFit => self.view_refusal(why),
        }
    }

    /// The size of the window Lillignode last acted on.
    pub fn window(&self) -> Rect {
        self.window
    }

    /// Tell Lillignode the size of its window. The engine is told the room
    /// agents have: the whole agent area, or half of it each when two fit
    /// side by side. It decides what size agents are given.
    pub fn set_window(&mut self, window: Rect) {
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        self.window = window;
        let room = Room {
            one: ui::agent_size(window, false),
            two: ui::fits_two(window).then(|| ui::agent_size(window, true)),
        };
        let Some(pair) = self.engine.ws.pair() else {
            let _ = self.engine.set_room(room);
            return;
        };
        match self.engine.set_room(room) {
            // The user asked for two and still wants them: say why only
            // one is on screen, that the other was left alone, and the way
            // to stay with one.
            RoomChange::TwoGone => {
                let other =
                    if self.engine.ws.focused_index() == Some(pair.left) { pair.right } else { pair.left };
                let other = self.engine.ws.entries().get(other).map(Entry::label).unwrap_or_default();
                self.notice = Some(format!(
                    "Too narrow for two agents now, so only {} is shown. {other} was not stopped or closed. \
                     Widen to {} columns for both, or {menu} then v to stay with one.",
                    self.focused_label(),
                    ui::TWO_MIN_COLS
                ));
            }
            // Where typing goes is said by the headings and the bottom bar,
            // which follow every change. A notice stays up after it is true.
            RoomChange::TwoBack => {
                self.notice = Some("There is room again: two agents are side by side.".to_string());
            }
            RoomChange::Same => {}
        }
    }

    /// True while two agents are side by side on screen: the user asked
    /// for two and the window has room.
    pub fn two_shown(&self) -> bool {
        self.engine.two_shown()
    }

    /// Why two agents cannot be put side by side right now, said in full.
    fn can_show_two(&self) -> Result<(), String> {
        if self.too_small || ui::areas(self.window).is_none() {
            return Err(TOO_SMALL_FOR_VIEW.to_string());
        }
        self.engine.can_show_two().map_err(|why| self.view_refusal(why))
    }

    /// Why the view was not changed, in full. Each says nothing was changed.
    fn view_refusal(&self, why: Refused) -> String {
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        match why {
            // Not fitting because no agent fits at all is said as that,
            // wherever it is found: at the key or at the answer.
            Refused::TwoDoNotFit if self.too_small || ui::areas(self.window).is_none() => {
                TOO_SMALL_FOR_VIEW.to_string()
            }
            Refused::TwoDoNotFit => format!(
                "This window is too narrow for two agents side by side: it is {} columns wide and that \
                 takes {}. Nothing was changed. Widen the window, then {menu} then v.",
                self.window.width,
                ui::TWO_MIN_COLS
            ),
            Refused::TooFewAgents(0) => format!(
                "Two agents side by side takes two agents, and none is open. Nothing was changed. {menu} \
                 then n starts one."
            ),
            Refused::TooFewAgents(_) => format!(
                "Two agents side by side takes two agents, and one is open. Nothing was changed. {menu} \
                 then n starts another."
            ),
            other => self.refusal(other, ""),
        }
    }

    /// Say that an action was refused. The notice goes at the next menu
    /// action, unless something else has replaced it by then.
    fn refuse(&mut self, why: String) {
        self.refused = Some(why.clone());
        self.notice = Some(why);
    }

    /// Show what became of a request to change the view.
    fn view_outcome(&mut self, outcome: Result<ViewOutcome, Refused>) {
        match outcome {
            Ok(ViewOutcome::Done(viewed)) => self.viewed(viewed),
            Ok(ViewOutcome::Asked(q)) => self.mode = Mode::Confirm(Confirm::View(q.id)),
            Err(why) => self.refuse(self.view_refusal(why)),
        }
    }

    /// Say what a change of view did.
    fn viewed(&mut self, viewed: Viewed) {
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        self.notice = Some(match viewed {
            Viewed::One => {
                format!("One agent on screen: {}. Every agent was told its new size.", self.focused_label())
            }
            // Two were asked for and the window has no room, so one is on
            // screen already. Nothing is resized: this only stops two
            // coming back when the window is widened.
            Viewed::OneKept => "One agent on screen. Two side by side will not come back when the window is \
                                widened. No agent was resized."
                .to_string(),
            Viewed::Two(pair) => {
                let label = |i: usize| self.engine.ws.entries().get(i).map(Entry::label).unwrap_or_default();
                format!(
                    // Not where typing goes: that changes with Tab, and a
                    // notice stays up. The headings and the bar say it.
                    "{} and {} are side by side. Every agent was told its new size. If one draws badly, \
                     {menu} then v goes back to one.",
                    label(pair.left),
                    label(pair.right)
                )
            }
        });
    }

    /// With two agents side by side: which side typing goes to.
    fn side_in_front(&self) -> &'static str {
        match self.engine.ws.pair().filter(|_| self.two_shown()) {
            Some(pair) if self.engine.ws.focused_index() == Some(pair.right) => ", on the right",
            Some(_) => ", on the left",
            None => "",
        }
    }

    /// What Enter alone starts at "Agent to start": claude, unless it was
    /// looked for and not found while another agent Lillignode knows was;
    /// then that one. The first screen says the same.
    pub fn default_command(&self) -> &'static str {
        match self.found_agents.as_deref() {
            Some(found) if !found.iter().any(|(c, _)| *c == DEFAULT_COMMAND) => {
                found.first().map_or(DEFAULT_COMMAND, |(c, _)| *c)
            }
            _ => DEFAULT_COMMAND,
        }
    }

    fn new_agent_key(&mut self, key: KeyEvent) {
        let default = self.default_command();
        let Mode::NewAgent(form) = &mut self.mode else { return };
        let plain = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match (form.step, key.code) {
            (_, KeyCode::Esc) => {
                self.mode = Mode::Normal;
                self.notice = Some("Cancelled. Nothing was started.".to_string());
            }
            (Step::Check, KeyCode::Char('y')) if plain => {
                if self.check_problem().is_none() {
                    self.start_from_form();
                }
            }
            (Step::Check, KeyCode::Char('n')) if plain => {
                form.step = Step::Program;
                form.input = form.command.clone();
            }
            (Step::Check, KeyCode::Char('k')) if plain => form.next_kind(),
            (Step::Check, _) => {}
            (Step::Options, KeyCode::Tab) => form.next_kind(),
            (_, KeyCode::Backspace) => {
                form.input.pop();
            }
            (_, KeyCode::Char(c)) if plain => form.input.push(c),
            (Step::Program, KeyCode::Enter) => {
                let typed = form.input.trim().trim_matches('"');
                let command = if typed.is_empty() { default } else { typed }.to_string();
                if command != form.command {
                    // A kind chosen for another program does not carry over.
                    form.kind = None;
                    form.command = command;
                }
                form.step = Step::Options;
                form.input = form.options.clone();
            }
            (Step::Options, KeyCode::Enter) => {
                form.options = std::mem::take(&mut form.input);
                form.step = Step::Folder;
                form.input = form.folder.clone();
            }
            (Step::Folder, KeyCode::Enter) => {
                form.folder = form.input.trim().trim_matches('"').to_string();
                if form.needs_check() {
                    form.step = Step::Check;
                    form.input.clear();
                } else {
                    self.start_from_form();
                }
            }
            _ => {}
        }
    }

    /// Why the agent on the form's last line cannot be started as it
    /// stands, or None.
    fn check_problem(&self) -> Option<String> {
        let Mode::NewAgent(form) = &self.mode else { return None };
        self.engine.ws.start_problem(&form.command, &split_options(&form.options).args, form.kind())
    }

    fn start_from_form(&mut self) {
        let Mode::NewAgent(form) = &mut self.mode else { return };
        let folder = resolve_folder(&self.launch_dir, &form.folder);
        let args = split_options(&form.options).args;
        match self.engine.start_new(&form.command, args, form.kind(), folder.clone()) {
            Ok(()) => {
                self.mode = Mode::Normal;
                self.notice = self
                    .engine
                    .ws
                    .focused()
                    .map(|e| format!("Started {} in {}.", e.saved.name, folder.display()));
                self.say_events();
            }
            // Refused for what was typed, not the folder: to the last line,
            // whose n goes back to change it.
            Err(why @ StartError::Refused(_)) => {
                self.notice = Some(format!("Could not start {}: {why}. Nothing was started.", form.command));
                form.step = Step::Check;
                form.input.clear();
            }
            Err(why) => {
                // Back to the folder, with what was typed, so it can be corrected.
                self.notice = Some(format!(
                    "Could not start {}: {why}. Nothing was started. Correct the folder, or Esc to cancel.",
                    form.command
                ));
                form.step = Step::Folder;
                form.input = form.folder.clone();
            }
        }
    }

    /// The one line at the bottom: what can be done right now. Outside a
    /// question it always names the menu keys, so the way out is never hidden.
    pub fn bar(&self) -> String {
        unmarked(&self.bar_marked())
    }

    /// The bar in pieces, for drawing: which words are keys, which name the
    /// mode, and which say what a key does. Joined, they are `bar()`.
    pub fn bar_parts(&self) -> Vec<(BarPart, String)> {
        let mut parts: Vec<(BarPart, String)> = Vec::new();
        let mut now = BarPart::Label;
        for c in self.bar_marked().chars() {
            let next = match c {
                KEY => BarPart::Key,
                MODE => BarPart::Mode,
                END => BarPart::Label,
                _ => {
                    match parts.last_mut() {
                        Some((part, text)) if *part == now => text.push(c),
                        _ => parts.push((now, c.to_string())),
                    }
                    continue;
                }
            };
            now = next;
        }
        parts
    }

    fn bar_marked(&self) -> String {
        let menu = self.config.menu_keys.iter().map(|k| key(&k.label())).collect::<Vec<_>>().join(" or ");
        match &self.mode {
            // Outside a question the menu keys come first, so nothing put
            // before them (a long agent name or folder) can push them off.
            // The sidebar is not drawn here, so who needs you is said too.
            Mode::Normal if self.too_small => match self.needs_you_count() {
                0 => format!("{menu}: menu, then {} to quit", key("q")),
                n => format!(
                    "{menu}: menu, then {} goes to who needs you, {} quits.  {} you.",
                    key("Tab"),
                    key("q"),
                    plural(n, "agent needs", "agents need")
                ),
            },
            // The first screen with agents back: typing goes to none of them until Enter.
            Mode::Normal if self.on_home() && !self.engine.ws.entries().is_empty() => format!(
                "{menu}: Lillignode menu   {} your agents   {} new agent{}   {} quit",
                key("Enter"),
                key("n"),
                if self.page_address.is_some() {
                    format!("   {} open the page", key("o"))
                } else {
                    String::new()
                },
                key("q")
            ),
            Mode::Normal if self.focused_running() => format!(
                "{menu}: Lillignode menu   Typing goes to {}{}.",
                self.focused_label(),
                self.side_in_front()
            ),
            Mode::Normal if self.engine.ws.entries().is_empty() => {
                format!(
                    "{menu}: menu   {} new agent{}   {} quit",
                    key("n"),
                    if self.page_address.is_some() {
                        format!("   {} open the page", key("o"))
                    } else {
                        String::new()
                    },
                    key("q")
                )
            }
            // A key that cannot help is not offered.
            Mode::Normal if self.engine.ws.focused().is_some_and(Entry::start_again_cannot_help) => format!(
                "{menu}: menu, then {} remove   {} next agent   {} quit",
                key("x"),
                key("Tab"),
                key("q")
            ),
            Mode::Normal => format!(
                "{menu}: menu, then {} start again   {} remove   {} next agent   {} quit",
                key("r"),
                key("x"),
                key("Tab"),
                key("q")
            ),
            // The key for two agents side by side is named only where it
            // would do something: with two on screen, or room for two.
            Mode::Menu if self.engine.ws.pair().is_some() => self.fitted(&menu_tries(Some("one agent"))),
            Mode::Menu if self.can_show_two().is_ok() => self.fitted(&menu_tries(Some("two side by side"))),
            Mode::Menu => self.fitted(&menu_tries(None)),
            // The way back first, so a narrow window never cuts it off;
            // the agent's name, which may be long, last.
            Mode::StatusReport if self.report_scrolls() => format!(
                "{}  {}: back to the agent   {} scroll{}.  Of {}.",
                mode("STATUS REPORT"),
                key("Any other key"),
                ["PgUp", "PgDn", "Up", "Down", "Home"].map(key).join(" "),
                self.dismiss_hint(),
                self.focused_label(),
            ),
            // The key that stops showing waiting parts is named only while
            // there are some.
            Mode::StatusReport if self.focused_waiting_parts() > 0 => format!(
                "{}  {}: back to the agent{}.  Of {}.",
                mode("STATUS REPORT"),
                key("Any other key"),
                self.dismiss_hint(),
                self.focused_label(),
            ),
            Mode::StatusReport => format!(
                "{}  {}: back to the agent.  Of {}.",
                mode("STATUS REPORT"),
                key("Any key"),
                self.focused_label(),
            ),
            Mode::Guide(_) => format!(
                "{}  {} back  {} to {} choose the agent  {} check it  {} start it",
                mode("SETUP"),
                key("Esc"),
                key("1"),
                key(&(crate::guide::AGENTS.len() % 10).to_string()),
                key("c"),
                key("n"),
            ),
            Mode::History => {
                let back = self.engine.ws.focused().map(|e| e.term.scrolled_back()).unwrap_or(0);
                let scroll = ["PgUp", "PgDn", "Up", "Down", "Home"].map(key).join(" ");
                format!(
                    "{} of {}: {} back.  {scroll} scroll   {}: back to now",
                    mode("HISTORY"),
                    self.focused_label(),
                    plural(back, "line", "lines"),
                    key("any other key")
                )
            }
            // What is being typed comes first and the hint after it, so a
            // long folder path cannot push the typing off the screen.
            Mode::NewAgent(form @ NewAgent { step: Step::Program, .. }) => {
                format!(
                    "{AGENT_PROMPT}{}   (Enter alone: {}   Esc: cancel)",
                    form.input,
                    self.default_command()
                )
            }
            Mode::NewAgent(form @ NewAgent { step: Step::Options, .. }) => format!(
                "{}{}   (Enter alone: none   Esc: cancel   Tab: start it as {})",
                form.options_prompt(),
                form.input,
                kind_words(form.kind().next())
            ),
            // The question and its keys first, then what the kind means and
            // the options as split; the program and folder, which may be
            // long paths, last.
            Mode::NewAgent(form @ NewAgent { step: Step::Check, .. }) => match self.check_problem() {
                Some(why) => self.fitted(&refusal_tries(&why)),
                None => {
                    let kind = kind_words(form.kind());
                    let options = split_options(&form.options);
                    let shown = match options.args.as_slice() {
                        [] => "No options.".to_string(),
                        args => {
                            format!("Options {}.", args.iter().map(|a| format!("[{a}]")).collect::<String>())
                        }
                    };
                    let unclosed = if options.unclosed_quote {
                        " There is a \" with no partner; it was kept as part of the last option."
                    } else {
                        ""
                    };
                    format!(
                        "Start it as {kind}? y / n / k   As {kind}: {}. {shown}{unclosed} n: change it, k: \
                         another kind. Program: {}. Folder: {}.",
                        kind_means(form.kind()),
                        form.command,
                        resolve_folder(&self.launch_dir, &form.folder).display(),
                    )
                }
            },
            Mode::NewAgent(form) => {
                format!(
                    "{FOLDER_PROMPT}{}   (Esc: cancel   Enter alone: {})",
                    form.input,
                    self.launch_dir.display()
                )
            }
            // Every question puts the question and its keys first. The bar
            // is one line, and a question cut off before "y / n" cannot be
            // answered.
            Mode::Confirm(Confirm::Close(id)) => {
                let agent = self.close_subject(*id).map(Entry::key);
                match agent {
                    Some(agent) => {
                        let (asked, rest) = self.closing_words(agent);
                        format!("{asked} y / n   {rest}")
                    }
                    None => format!("Close {}? y / n", self.close_subject_label(*id)),
                }
            }
            Mode::Confirm(Confirm::Quit(id)) => {
                // The face shows the engine's question, never one of its own.
                debug_assert_eq!(self.engine.question().map(|q| q.id), Some(*id));
                self.quit_question()
            }
            Mode::Confirm(Confirm::Leave) => {
                let n = plural(self.engine.kept_on_quit(), "agent", "agents");
                self.fitted(&[
                    format!("Quit?   q quit, and leave {n} running in the background   o turn everything off   Esc go back"),
                    format!("Quit?   q leave {n} running   o turn everything off   Esc go back"),
                    "q leave running   o turn all off   Esc back".to_string(),
                ])
            }
            Mode::Confirm(Confirm::SaveTeam) => {
                let name = &self.team_asked;
                // Only running agents are saved, so only they are counted.
                let open = self.engine.ws.entries().iter().filter(|e| e.is_running()).count();
                format!(
                    "Save the {} open now as the team \"{name}\"? y / n   Each one's program, options and folder are \
                     kept; not its conversation.",
                    plural(open, "agent", "agents")
                )
            }
            Mode::Seat(seat) => {
                let name = self.engine.ws.by_key(seat.agent).map(Entry::name).unwrap_or_default();
                match seat.part {
                    SeatPart::Name => format!(
                        "Name of {name}: {}   Enter: rename   Esc: back   Tab: its instructions, removing it",
                        seat.input
                    ),
                    SeatPart::Instructions => format!(
                        "Instructions for {name}: {}   Enter: save   Esc: back   Tab: remove it   \
                         Sent as its first message each time it starts a new conversation.",
                        seat.input.replace(['\n', '\t'], " ")
                    ),
                    SeatPart::Remove => {
                        format!("Remove {name}?   Enter: asks first   Esc: back   Tab: its name   The other agents go on.")
                    }
                }
            }
            Mode::Bots(list) => {
                let all = self.engine.bots_shown().unwrap_or_default();
                let name = all.iter().find(|b| b.bot.number == list.chosen).map_or("", |b| &b.bot.name);
                match &list.job {
                    Some(job) => {
                        format!("A job for {name}: {}   Enter: give it   Esc: back", job.replace('\n', " "))
                    }
                    None if list.sure => {
                        format!(
                            "Remove {name}, and take back its jobs?   {}: remove   Any other key: back",
                            key("x")
                        )
                    }
                    None => format!(
                        "{}  {} back  {} choose  {} give {name} a job  {} remove it",
                        mode("BOTS"),
                        key("Esc"),
                        key("Up Down"),
                        key("Enter"),
                        key("x"),
                    ),
                }
            }
            Mode::TeamName(input) => {
                let saved = match crate::teams::read(self.board_folder.as_deref()) {
                    Ok(teams) if teams.is_empty() => "none saved yet".to_string(),
                    Ok(teams) => {
                        format!("saved: {}", teams.into_iter().map(|t| t.name).collect::<Vec<_>>().join(", "))
                    }
                    Err(_) => "the teams' file cannot be read".to_string(),
                };
                format!(
                    "Team: {input}   (Enter: go   Esc: cancel   a saved name starts that team; a new one saves the \
                     agents open now   {saved})"
                )
            }
            Mode::Confirm(Confirm::StartTeam) => {
                let name = &self.team_asked;
                let teams = crate::teams::read(self.board_folder.as_deref()).unwrap_or_default();
                let (runs, _) =
                    crate::teams::find(&teams, name).map(|t| self.team_runs(t)).unwrap_or_default();
                let running = self.engine.ws.entries().iter().filter(|e| e.is_running()).count();
                // What each key does is beside the keys, so the one key
                // that writes is never the one cut off at the edge. What
                // runs is in the notice above, which has two rows for it.
                let save =
                    format!("(s saves the {} running now over it)", plural(running, "agent", "agents"));
                if runs.is_empty() {
                    // Nothing would start: y is not offered.
                    format!("The team \"{name}\" is already running: nothing to start. n / s {save}")
                } else {
                    format!(
                        "Start the team \"{name}\": {}, in new conversations? y / n / s {save}   What runs is \
                         above.",
                        plural(runs.len(), "agent", "agents"),
                    )
                }
            }
            Mode::Confirm(Confirm::NewAddress) => "Give the page a new address? y / n   The address it has \
                                                   now stops working at once, for bookmarks and open pages \
                                                   too."
                .to_string(),
            Mode::Confirm(Confirm::Parts) => {
                let waiting = self.engine.ws.focused().map(|e| e.track.waiting_parts()).unwrap_or_default();
                let which = match waiting.as_slice() {
                    [one] => format!("{}, {}", one.name(), waiting_since(one.since)),
                    many => format!(
                        "the longest {}",
                        many.iter().map(|p| p.since).min().map(waiting_since).unwrap_or_default()
                    ),
                };
                format!(
                    "Stop showing {} of {}? y / n   {which}. Nothing is sent to the agent. A part that \
                     repeats itself stays hidden; one that says something new and waits is shown again.",
                    plural(waiting.len(), "waiting part", "waiting parts"),
                    self.focused_label()
                )
            }
            Mode::Confirm(Confirm::View(id)) => {
                // The face shows the engine's question, never one of its own.
                debug_assert_eq!(self.engine.question().map(|q| q.id), Some(*id));
                let waiting: Vec<String> = self
                    .engine
                    .ws
                    .entries()
                    .iter()
                    .filter(|e| e.needs_you().is_some())
                    .map(Entry::label)
                    .collect();
                format!(
                    "Resize every agent now? y / n   Waiting for you: {}. Changing the view makes every \
                     agent redraw at a new size.",
                    waiting.join(", ")
                )
            }
            Mode::Confirm(Confirm::Paste(id)) => {
                // The face shows the engine's question, never one of its own.
                debug_assert_eq!(self.engine.question().map(|q| q.id), Some(*id));
                let lines = self.engine.held_paste_lines().unwrap_or(0);
                let (question, why) = line_by_line_question(lines, &self.focused_label());
                format!("{question} y / n   {why}")
            }
        }
    }

    /// The quit question, fitted to the window's one line. Its keys come
    /// first, then which agents may be in the middle of something, which is
    /// why it is asked, those that need you named first. When the whole
    /// does not fit, what is given up, in this order: the words saying the
    /// agents come back (the line printed on closing says so again), then
    /// the names of agents that do not need you, counted instead (the
    /// first is kept when none needs you), then that an agent starts a new
    /// conversation next time, then everything but who needs you, by name
    /// alone, and last that too, leaving the question and its keys. A
    /// sentence is given up whole: the question is never cut in the middle
    /// of one.
    fn quit_question(&self) -> String {
        let running = self.engine.ws.running_labels().len();
        // Every agent but Claude Code begins afresh, so what it was doing
        // is not picked up when it comes back.
        let fresh = match self.engine.fresh_next_time().as_slice() {
            [] => String::new(),
            [one] => format!(" {one} starts a new conversation next time."),
            many => format!(" {} start new conversations next time.", many.join(", ")),
        };
        // Shortened, an agent that needs you is still named: it is the one
        // quitting would interrupt in the middle of asking you something.
        // Only the others are counted instead. The engine puts those that
        // need you first.
        let listed = self.engine.unfinished();
        let need = listed.iter().filter(|u| u.needs_you).count();
        let unfinished: Vec<String> = listed.iter().map(named).collect();
        let kept = if need == 0 { unfinished.len().min(1) } else { need };
        let question = format!("Quit and stop {}? y / n", plural(running, "running agent", "running agents"));
        let head = format!("{question}   Not finished or not known: ");
        let all = unfinished.join(", ");
        let first = match unfinished.len() - kept {
            0 => all.clone(),
            more => format!("{} and {more} more", unfinished[..kept].join(", ")),
        };
        let back = if running == 1 { "It comes back" } else { "They come back" };
        let waiting: Vec<&str> = listed.iter().filter(|u| u.needs_you).map(|u| u.label.as_str()).collect();
        let mut tries = vec![
            format!("{head}{all}. {back} next time you start Lillignode.{fresh}"),
            format!("{head}{all}. {back} next time.{fresh}"),
            format!("{head}{all}.{fresh}"),
            format!("{head}{first}.{fresh}"),
            format!("{head}{first}."),
        ];
        if !waiting.is_empty() {
            tries.push(format!("{question}   Needs you: {}.", waiting.join(", ")));
        }
        tries.push(question);
        self.fitted(&tries)
    }

    /// The first of these, longest first, that fits the window's width, or
    /// the last if none does.
    fn fitted(&self, tries: &[String]) -> String {
        // No window yet: nothing to fit to.
        let room = match self.window.width {
            0 => usize::MAX,
            width => width as usize,
        };
        tries.iter().find(|t| fit::width(&unmarked(t)) <= room).or(tries.last()).cloned().unwrap_or_default()
    }

    /// Call after each batch of events and ticks. The engine says what has
    /// become true and is said once: the Unknown notice, the first time the
    /// reporting of a program expected to report (Claude Code, Codex) is
    /// seen not to reach Lillignode; a cost that could not be read; a cost
    /// warning passed. Returns true if the bell should ring: an agent has
    /// just started needing you, and the bell is not switched off.
    pub fn after_events(&mut self) -> bool {
        self.engine.settle();
        self.poll_chosen();
        let began = self.say_events();
        // An agent started later than the restore, whose connector could
        // not be given: said, not left silent.
        for (seat, why) in std::mem::take(&mut self.engine.ws.kit_problems) {
            self.say_first(format!("{seat} was started without the connector: {why}."));
        }
        for (seat, why) in std::mem::take(&mut self.engine.ws.untied) {
            self.say_first(untied_words(&seat, &why));
        }
        for (seat, options) in std::mem::take(&mut self.engine.ws.other_options) {
            self.say_first(other_options_words(&seat, &options));
        }
        // A lead gnome stopped: said once; the page goes on without it.
        if let Some(why) = self.engine.lead_gnome_stopped() {
            self.say_first(format!("The lead gnomes: {why}. The page goes on without them; start Lillignode again to start them again."));
        }
        // The helper stopped: said once, so no one waits for guesses.
        if let (false, Some((command, Some(why)))) = (self.helper_stop_said, self.engine.helper_state()) {
            self.helper_stop_said = true;
            self.say_first(format!(
                "The helper ({}) has stopped: {}. No guesses are shown now; agents work as before. Start \
                 Lillignode again to start it again.",
                shown_command(&command),
                fit::clip(&why, 80)
            ));
        }
        began && self.config.bell
    }

    /// A warning that has stopped being true does not stay on screen. Once
    /// no agent of a kind shows Unknown for want of reports (it reported
    /// after all, or was closed), the engine says so, the notice about that
    /// kind is taken out, and whatever else the notice says is left. Seen
    /// with Claude Code: it reports nothing while it asks whether to trust
    /// a folder, and reports as usual once that is answered. If that kind's
    /// reporting fails again later, the notice is given again.
    fn take_back_unknown_notice(&mut self, kind: AgentKind) {
        let (gone, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.unknown_notice_up).into_iter().partition(|(up, _)| *up == kind);
        self.unknown_notice_up = kept;
        for (_, text) in gone {
            if let Some(notice) = self.notice.take() {
                let rest = notice.replace(&text, "");
                self.notice = Some(rest.trim().to_string()).filter(|rest| !rest.is_empty());
            }
        }
    }
    /// Why every Claude Code agent shows Unknown, said once per run. The
    /// most specific cause Lillignode can see comes first. Each fits the two
    /// notice rows of the narrowest window Lillignode draws in
    /// (`NOTICE_LIMIT`), so what to do, which comes last, is never cut off.
    /// The longer explanation is in the status report panel.
    fn unknown_notice(&self, who: &status::Reporter, why: status::Why) -> String {
        let fine = "Agents work as before; nothing was changed.";
        let claude_code = *who == status::CLAUDE_CODE;
        if claude_code && self.status_off_switch.is_some() {
            return format!(
                "Status shows Unknown: {} is set here. {fine} Lillignode leaves that setting alone.",
                status::OFF_SWITCH
            );
        }
        if why == status::Why::NotUnderstood {
            return format!(
                "Status shows Unknown: {} sent a status Lillignode does not understand. {fine} Look for a \
                 newer Lillignode.",
                who.name
            );
        }
        // Only a program that waits for an answer needs the two files.
        if who.asks_first && self.newer_pty_missing {
            // Agents run as before; the fix is for people who built it
            // themselves, as the release zip has both files.
            return "Status shows Unknown: conpty.dll and OpenConsole.exe are not beside lillignode.exe. \
                    Nothing was changed. Run scripts\\package-windows.ps1 -BesideBuild."
                .to_string();
        }
        if !who.asks_first {
            // The likeliest cause comes first: seen with Codex signed out.
            return format!(
                "Status shows Unknown: {} is not reporting it. If it is signed out it reports nothing: \
                 sign in and it will. {fine}",
                who.name
            );
        }
        format!(
            "Status shows Unknown: {} is not reporting it. {fine} Checked with {} {}; get a newer \
             Lillignode.",
            who.name, who.name, who.checked_with
        )
    }

    /// How many agents are waiting for the user, the one in front included.
    pub fn needs_you_count(&self) -> usize {
        self.engine.ws.entries().iter().filter(|e| e.needs_you().is_some()).count()
    }

    /// The sentence naming agents that need the user and are not in front.
    /// It stays until they stop needing you, and an ordinary notice cannot
    /// replace it.
    pub fn needs_you_notice(&self) -> Option<String> {
        let focused = self.engine.ws.focused_index()?;
        let count = self.engine.ws.entries().len();
        let waiting: Vec<(usize, &Entry)> = self
            .engine
            .ws
            .entries()
            .iter()
            .enumerate()
            .filter(|(i, e)| *i != focused && e.needs_you().is_some())
            .collect();
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        match waiting.as_slice() {
            [] => None,
            [(i, e)] => {
                let kind = |kind: Option<status::Kind>| kind.map(|k| format!(" ({})", k.word()));
                // A part of the program, not the program itself: said, with
                // the part's own name and how long it has waited.
                let what = match (e.waiting_parts().as_slice(), e.needs_you().flatten()) {
                    ([one], _) => {
                        let why = match &one.state {
                            status::PartState::Waiting(k) => kind(*k).unwrap_or_default(),
                            _ => String::new(),
                        };
                        format!(
                            "needs you: one of its parts is waiting{why}, {}, {}",
                            one.name(),
                            waiting_since(one.since)
                        )
                    }
                    (many @ [_, _, ..], _) => format!(
                        "needs you: {} of its parts are waiting, the longest {}",
                        many.len(),
                        many.iter().map(|p| p.since).min().map(waiting_since).unwrap_or_default()
                    ),
                    ([], Some(kind)) => format!("needs you: {}", kind.word()),
                    ([], None) => "needs you".to_string(),
                };
                // Tab moves to the next agent in sidebar order and wraps
                // (`Workspace::focus_next`); the menu stays open between presses.
                let tabs = (i + count - focused) % count;
                let presses = if tabs == 1 { "Tab".to_string() } else { format!("Tab {tabs} times") };
                Some(format!("{} {what}. {menu} then {presses} to go to it.", e.label()))
            }
            many => {
                let names: Vec<String> = many.iter().map(|(_, e)| e.label()).collect();
                Some(format!(
                    "{} agents need you: {}. {menu} then Tab to go through them.",
                    many.len(),
                    names.join(", ")
                ))
            }
        }
    }

    /// What the notice rows show: who needs you first, then the latest notice.
    pub fn notice_text(&self) -> Option<String> {
        self.notice_fitted(usize::MAX)
    }

    /// The same, made to fit `room` characters. Each message ends with what
    /// to do, so when there is too much to show, words are taken out of the
    /// middle of a message and never off its end.
    pub fn notice_fitted(&self, room: usize) -> Option<String> {
        let (waiting, notice) = self.notice_parts(room)?;
        Some(match (waiting.is_empty(), notice.is_empty()) {
            (false, false) => format!("{waiting}  {notice}"),
            _ => format!("{waiting}{notice}"),
        })
    }

    /// The same in its two parts, so they can be drawn differently: the
    /// sentence about who needs you, then the latest notice. Either may be
    /// empty. None when there is nothing to say.
    pub fn notice_parts(&self, room: usize) -> Option<(String, String)> {
        let standing = self.standing();
        let notice = match (&standing, &self.notice) {
            (Some(settings), Some(notice)) => Some(format!("{settings}  {notice}")),
            (settings, notice) => settings.clone().or_else(|| notice.clone()),
        };
        let (waiting, notice) = match (self.needs_you_notice(), notice) {
            (Some(waiting), Some(notice)) => (waiting, notice),
            (Some(waiting), None) => return Some((keep_end(&waiting, room), String::new())),
            (None, notice) => return notice.map(|_| (String::new(), self.notice_fit(room))),
        };
        let count = fit::width;
        if count(&waiting) + 2 + count(&notice) <= room {
            return Some((waiting, notice));
        }
        // Who needs you comes first and is shortened last. The notice after
        // it is promised room for its last sentence, up to half the rows.
        let reserve = (count(last_sentence(&notice)) + 2).min(count(&notice)).min(room / 2);
        // A settings problem is never cut before its fix, its first sentence.
        let fix = standing.as_deref().map_or(0, |s| count(first_sentence(s)) + 2);
        let reserve = reserve.max(fix).min(room);
        let waiting = keep_end(&waiting, room.saturating_sub(reserve + 2));
        let notice = self.notice_fit(room.saturating_sub(count(&waiting) + 2));
        Some((waiting, notice))
    }

    /// What stays before any other notice until the next menu action: what
    /// is wrong with the settings file, then a workspace that could not be
    /// saved.
    fn standing(&self) -> Option<String> {
        match (&self.settings_problem, &self.save_problem) {
            (Some(settings), Some(save)) => Some(format!("{settings}  {save}")),
            (settings, save) => settings.clone().or_else(|| save.clone()),
        }
    }

    /// The notice, with any settings problem before it, in `room`
    /// characters. A notice keeps its last sentence, which says what to do.
    /// The settings problem leads with its fix, so it keeps its start, and
    /// it is shortened only when nothing else is left to shorten.
    fn notice_fit(&self, room: usize) -> String {
        let count = fit::width;
        let standing = self.standing();
        match (&standing, &self.notice) {
            (None, Some(notice)) => keep_end(notice, room),
            (None, None) => String::new(),
            (Some(settings), None) => cut_end(settings, room),
            (Some(settings), Some(_)) if count(settings) + 3 >= room => cut_end(settings, room),
            (Some(settings), Some(notice)) => {
                format!("{settings}  {}", keep_end(notice, room - count(settings) - 2))
            }
        }
    }

    /// A figure for the sidebar: tokens, or for a user who has said they
    /// pay by key, the estimate in dollars. Without a price for every model
    /// there is no dollar figure, so tokens are shown.
    fn figure(&self, usage: &Usage) -> String {
        match (self.config.billing, usage.dollars()) {
            (Billing::Key, Ok(amount)) => {
                format!("est. {}", cost::dollars_text(amount).replace("under ", "<"))
            }
            // Tokens read from cache are left out of the count shown here;
            // the status report panel has them (`Tokens::headline`).
            _ => format!("{} tokens", cost::short(usage.total().headline())),
        }
    }

    /// True when the user has asked for the cost readout. Off, nothing
    /// about cost is drawn and none of Claude Code's records are read.
    pub fn cost_shown(&self) -> bool {
        self.engine.ws.cost_on()
    }

    /// The few words about an agent's cost on its row of the sidebar.
    /// Pending and unknown are said as such, never shown as a number. A
    /// conversation past the user's warning says PAST WARNING before its figure.
    pub fn cost_short(&self, entry: &Entry) -> String {
        self.cost_words(&entry.cost(), self.engine.ws.over_cost_warning(entry).is_some())
    }

    /// The same, from a cost and whether it is past the user's warning.
    pub fn cost_words(&self, cost: &Cost, past_warning: bool) -> String {
        match cost {
            Cost::Known(usage) if past_warning => format!("PAST WARNING {}", self.figure(usage)),
            Cost::Known(usage) => self.figure(usage),
            Cost::Pending(_) => "cost pending".to_string(),
            Cost::Unknown(_) => "cost unknown".to_string(),
        }
    }

    /// The foot of the sidebar: the total for all agents whose cost is
    /// known, and on a second line how many agents are not in it. Last,
    /// always, that the readout is experimental. Empty when there are no
    /// agents, and when the readout is off.
    pub fn cost_total(&self) -> Vec<String> {
        if !self.cost_shown() {
            return Vec::new();
        }
        let all = self.engine.ws.cost_summary();
        let mut foot = match (all.known, all.pending, all.unknown) {
            (0, 0, 0) => return Vec::new(),
            (0, 0, _) => vec![" ALL AGENTS  cost unknown".to_string()],
            (0, _, _) => vec![" ALL AGENTS  cost pending".to_string()],
            (_, 0, 0) => vec![format!(" ALL AGENTS  {}", self.figure(&all.usage))],
            (_, pending, unknown) => vec![
                format!(" ALL AGENTS  {}", self.figure(&all.usage)),
                format!("  not counted: {}", plural(pending + unknown, "agent", "agents")),
            ],
        };
        foot.push(EXPERIMENTAL.to_string());
        foot
    }

    /// "11,500 tokens, not counting 20,500 read from cache"
    fn counted(tokens: &cost::Tokens) -> String {
        format!(
            "{} tokens, not counting {} read from cache",
            cost::exact(tokens.headline()),
            cost::exact(tokens.cache_read)
        )
    }

    /// The cost part of the status report panel: the breakdown, what the
    /// figure is and is not, and for pending or unknown, the reason.
    fn cost_report(&self, e: &Entry) -> String {
        if !self.cost_shown() {
            return "Cost: off. To see what each Claude Code conversation has used, add \"cost\": true to \
                    the settings file (lillignode --where says where it is) and start Lillignode again.\n"
                .to_string();
        }
        let record = "Claude Code's record of this conversation";
        // A warning that cannot be checked is said, not left silently off.
        let unchecked = match self.engine.ws.cost_warning() {
            Some(_) => " Your cost warning cannot be checked for this agent until its cost is known.",
            None => "",
        };
        let usage = match e.cost() {
            Cost::Known(usage) => usage,
            Cost::Pending(waiting) => {
                return format!(
                    "Cost (experimental): pending. {}{unchecked}\n",
                    match waiting {
                        Waiting::NotLooked => "Lillignode has not finished reading yet.".to_string(),
                        Waiting::NoRecord { looked_in } => format!(
                            "Nothing to read yet: Claude Code records a conversation once something has \
                             been said in it. Lillignode looked in {}.",
                            looked_in.display()
                        ),
                        Waiting::NoReplies => format!("{record} has no reply in it yet."),
                    }
                );
            }
            Cost::Unknown(why) => {
                return format!(
                    "Cost (experimental): unknown. {}{unchecked}\n",
                    match why {
                        WhyNot::NotClaudeCode => "Lillignode reads cost only for Claude Code.".to_string(),
                        WhyNot::NoConversation => {
                            "This agent has no conversation id for Lillignode to find its record by."
                                .to_string()
                        }
                        WhyNot::NoFolder =>
                            "Lillignode could not tell where Claude Code keeps its records: no \
                                             home folder is set."
                                .to_string(),
                        WhyNot::CannotRead(why) => {
                            format!("{record} could not be read ({why}). Nothing was changed.")
                        }
                        WhyNot::NotUnderstood { line, why } => format!(
                            "Line {line} of {record} was not understood: {why}. Lillignode shows no total \
                             rather than part of one. Nothing was changed. Type /usage in the agent to see \
                             its cost. This Lillignode reads the records of Claude Code {}; look for a newer \
                             Lillignode.",
                            cost::WRITTEN_FOR
                        ),
                    }
                );
            }
        };
        let all = usage.total();
        let mut out = format!(
            "Cost (experimental) of this conversation so far, including before today: {}.\n  input {}, output {}, \
             written to cache {}, read from cache {}\n",
            Self::counted(&all),
            cost::exact(all.input),
            cost::exact(all.output),
            cost::exact(all.cache_write),
            cost::exact(all.cache_read)
        );
        if usage.by_model.len() > 1 {
            for (model, tokens) in &usage.by_model {
                out += &format!("  {model}: {}\n", Self::counted(tokens));
            }
        }
        out += &match e.cost_since_started() {
            Some(since) => {
                format!("Since Lillignode was started: {}.\n", Self::counted(&since.total()))
            }
            None => format!(
                "Since Lillignode was started: not known. {record} was replaced while Lillignode was \
                 open, or could not be read when Lillignode first looked, so there is nothing to count \
                 from.\n"
            ),
        };
        let everyone = self.engine.ws.cost_summary();
        let left_out = everyone.pending + everyone.unknown;
        let left_out = match left_out {
            0 => String::new(),
            n => format!(" Not counted: {}.", plural(n, "agent", "agents")),
        };
        out += &match &everyone.since_started {
            Some(since) => format!(
                "All agents open now, since Lillignode was started: {}.{left_out}\n",
                Self::counted(&since.total())
            ),
            None => format!("All agents open now, since Lillignode was started: not known.{left_out}\n"),
        };
        if let Some(limit) = self.engine.ws.cost_warning() {
            out += &match self.engine.ws.over_cost_warning(e) {
                Some(_) => format!(
                    "Past your cost warning of {} tokens a conversation, counted the same way. It is only \
                     a warning: nothing was stopped or held.\n",
                    cost::exact(limit)
                ),
                None => format!(
                    "Your cost warning is at {} tokens a conversation, counted the same way. It is only a \
                     warning: nothing is stopped.\n",
                    cost::exact(limit)
                ),
            };
        }
        out += &match usage.dollars() {
            Ok(amount) => format!(
                "At list prices that is about {} (est.: Lillignode's price list of {}, cache writes at the \
                 5-minute rate, so it may be low).{}\n",
                cost::dollars_text(amount),
                cost::PRICES_DATED,
                match self.config.billing {
                    Billing::Key => "",
                    Billing::Subscription => " You are on a subscription, so you are not billed this.",
                    Billing::Unsaid => {
                        " On a subscription you are not billed this. If you pay by API key, put \
                         \"billing\": \"key\" in the settings file to see dollars in the sidebar."
                    }
                }
            ),
            Err(model) => format!(
                "No estimate in dollars: this Lillignode's price list of {} has no price for {model}.\n",
                cost::PRICES_DATED
            ),
        };
        out += "Limits: Unknown. Lillignode cannot read your plan's limits without changing Claude Code's \
                settings. Type /usage in the agent to see them.\n";
        out += &format!(
            "Read from {record}, which last changed {}. Work by its helper agents may not be included; \
             /usage in the agent is the figure to trust. Lillignode changes nothing and saves none of this.\n",
            ago(e.cost_last_grew())
        );
        out += FIRST_REQUEST;
        out
    }

    /// The engine's unfinished agents as the quit question names them,
    /// each with what it last said.
    #[cfg(test)]
    fn unfinished(&self) -> Vec<String> {
        self.engine.unfinished().iter().map(named).collect()
    }

    /// What the status report panel says about the focused agent: what the
    /// sidebar shows and why, and the last report exactly as it arrived, so
    /// an Unknown can be traced to its cause.
    /// Where the page is, for the foot of the status report: the one place
    /// the address can be read again once its notice is gone.
    fn page_lines(&self) -> String {
        let Some(address) = &self.page_address else { return String::new() };
        let menu = self.config.menu_keys.first().map(|k| k.label()).unwrap_or_default();
        let types = if self.page_types {
            " They can also type to any agent from it: \"page_can_type\" is on in your settings file."
        } else {
            ""
        };
        let starts = if self.page_starts {
            " They can also start your saved teams from it: \"page_can_start\" is on in your settings file."
        } else {
            ""
        };
        let acts = if self.page_acts {
            " They can also act on the cards of your Board from it: \"page_can_act\" is on in your settings \
             file."
        } else {
            ""
        };
        let lasts = match &self.page_word_not_kept {
            // Kept nowhere on purpose: an address that has leaked must not
            // be enough to type to an agent later.
            None if self.page_starts => {
                let can: Vec<&str> =
                    [(self.page_types, "type"), (self.page_acts, "act"), (true, "start teams")]
                        .into_iter()
                        .filter_map(|(on, what)| on.then_some(what))
                        .collect();
                let can = match can.split_last() {
                    Some((last, [])) => last.to_string(),
                    Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
                    None => String::new(),
                };
                format!("While it can {can}, the address is new each time Lillignode starts.")
            }
            None if self.page_types && self.page_acts => {
                "While it can type or act, the address is new each time Lillignode starts.".to_string()
            }
            None if self.page_acts => {
                "While it can act on the Board, the address is new each time Lillignode starts.".to_string()
            }
            None if self.page_types => {
                "While it can type, the address is new each time Lillignode starts.".to_string()
            }
            None => "The address stays the same from one start to the next.".to_string(),
            Some(why) => format!("The address could not be kept ({why}), so the next start makes another."),
        };
        let keeper = match &self.board_adapter_named {
            Some(program) => format!(
                "\nThe Board comes from a program your settings name (\"board_adapter\"): {program}. It runs as \
                 you, and what you press on a card goes to it.\n"
            ),
            None => String::new(),
        };
        format!(
            "\nThe page: {address}\nAnyone with this address can see every agent's name, status and screen \
             while Lillignode is open.{types}{acts}{starts} {lasts} For a new address now: {menu}, then w.\n{keeper}"
        )
    }

    pub fn status_report_text(&self) -> String {
        let mut out = self.status_report_body();
        out += &self.page_lines();
        out
    }

    fn status_report_body(&self) -> String {
        let Some(e) = self.engine.ws.focused() else { return "No agent is open.\n".to_string() };
        let t = &e.track;
        let heard = t.trace();
        // Who the agent was started as, if that is a program known to
        // report, and who its latest report says it is.
        let expected = e.kind().reporter();
        let sender = heard.app.as_deref();
        let mut out = format!("Status report for {}\n\n", e.label());
        // The status in full, with its reason: the sidebar shows it short.
        match e.reported() {
            Some(shown) => {
                out += &format!("Status: {}", shown.text());
                if let AgentStatus::Unknown(why) = shown {
                    out += &format!(". {}", status::why_long(why, expected));
                }
                let guessed = self.engine.guess(e.key()).filter(|_| matches!(shown, AgentStatus::Unknown(_)));
                match guessed {
                    Some(guess) => {
                        out += &format!(
                            ". The sidebar shows it as Unknown ({}?): the question mark marks the guess.\n",
                            guess.word()
                        )
                    }
                    None => out += &format!(". The sidebar shows it as {}.\n", shown.short()),
                }
                if let (AgentStatus::Unknown(_), Some(guess)) = (&shown, guessed) {
                    out += &format!(
                        "The helper your settings name guesses it is {}, from the text on its screen. That is a \
                         guess, not the agent's own report: it ends when the screen changes or the agent \
                         reports.\n",
                        guess.word()
                    );
                }
                // Whenever a helper is named: who it is, and what it is sent.
                if let Some((command, stopped)) = self.engine.helper_state() {
                    out += &format!(
                        "Helper: {}. Lillignode sends it the name and screen text of any agent that reports \
                         nothing, once the text is still; what it does with them is up to that program.",
                        shown_command(&command)
                    );
                    out += &match stopped {
                        Some(why) => {
                            format!(" It has stopped ({}): no guesses are shown.\n", fit::clip(&why, 80))
                        }
                        None => " Take \"helper\" out of the settings file to stop it.\n".to_string(),
                    };
                }
                // Said when a part, not the program itself, is why.
                let (waiting, own) = (e.waiting_parts(), e.own_status());
                if let (false, Some(own)) = (waiting.is_empty(), own) {
                    out += &format!(
                        "Its own status: {}. {} waiting for you; they are listed below.\n",
                        own.text(),
                        match waiting.len() {
                            1 => "One of its parts is".to_string(),
                            n => format!("{n} of its parts are"),
                        }
                    );
                }
            }
            None => out += &format!("Status: {}. The program is not running.\n", e.status.text()),
        }
        // The status trace comes before cost, so the first page, in a short
        // window, still shows why a status is what it is.
        let claude_code = expected == Some(&status::CLAUDE_CODE);
        out += "\n";
        // Near the top, so a short window still shows it: when it is set,
        // nothing below can be other than empty.
        if let (true, Some(value)) = (claude_code, &self.status_off_switch) {
            out += &format!(
                "{} is set (to \"{}\") where Lillignode was started, and every agent inherits it. Claude \
                 Code does not report its status while it is switched on. Lillignode leaves it alone: it \
                 is your setting.\n",
                status::OFF_SWITCH,
                value.escape_debug()
            );
        }
        if e.is_running() {
            out += &match heard.asked_after {
                Some(after) => format!(
                    "Status question: asked {:.1} seconds after it started. Lillignode answered yes.\n",
                    after.as_secs_f32()
                ),
                None if expected.is_some_and(|who| who.asks_first) => format!(
                    "Status question: not asked in the {} since it started.\n",
                    plural(t.running_for(Instant::now()).as_secs() as usize, "second", "seconds")
                ),
                None => "Status question: not asked. A program may report without asking.\n".to_string(),
            };
        }
        out += &format!("Reports received since it started: {}", heard.reports);
        if heard.task_reports > 0 {
            out +=
                &format!(" ({} about parts of it, such as a session or a helper agent)", heard.task_reports);
        }
        out += ".\n";
        if !heard.parts.is_empty() || heard.parts_let_go > 0 {
            const LISTED: usize = 10;
            out += &format!("\nParts that have reported: {}.\n", heard.parts.len());
            // Newest first.
            for part in heard.parts.iter().rev().take(LISTED) {
                out += &part_line(part);
            }
            if let Some(more) = heard.parts.len().checked_sub(LISTED).filter(|more| *more > 0) {
                out += &format!("  and {more} more.\n");
            }
            if heard.parts_let_go > 0 {
                out += &format!(
                    "Let go, to keep no more than {}: {}. The one that reported longest ago and was \
                     not waiting goes first.\n",
                    status::PARTS_KEPT,
                    heard.parts_let_go
                );
            }
            if !t.waiting_parts().is_empty() {
                out += "A waiting part makes the agent Needs you until the part says otherwise, is \
                        withdrawn, or the program ends: it is not ended by a clock. d stops showing the \
                        parts that are waiting now, after asking. One that repeats itself stays hidden; \
                        one that says something new and waits is shown again.\n";
            }
        }
        if t.bells_held() > 0 {
            out += &format!(
                "Bells not rung: {}. It began to need you more often than Lillignode rings for one agent \
                 ({} in a row, then one every {} seconds). Its status was still shown each time.\n",
                t.bells_held(),
                status::BELLS,
                status::BELL_BACK.as_secs()
            );
        }
        out += "\n";
        match &heard.last {
            None if t.from_log() => {
                out += "No report has been received. Its status is read from its own log.\n"
            }
            None => out += "No report has been received.\n",
            Some(last) => {
                let ago = last.at.elapsed().unwrap_or(Duration::ZERO).as_secs();
                let raw = status::visible(&last.raw);
                const SHOWN: usize = 1500;
                let raw = match raw.chars().count().checked_sub(SHOWN) {
                    Some(more) if more > 0 => {
                        format!("{} … ({more} more characters)", raw.chars().take(SHOWN).collect::<String>())
                    }
                    _ => raw,
                };
                out += &format!(
                    "Last report, received {} ago, as it arrived (its ending is not shown):\n{raw}\n",
                    plural(ago as usize, "second", "seconds")
                );
                out += &format!("Read as: {}.\n", reading_text(&last.reading));
            }
        }
        // Who the reports say they are from. The name is the program's own
        // word for itself, in the few characters the format allows.
        match (sender, expected) {
            (Some(app), Some(who)) if app != who.app => {
                out += &format!(
                    "Sent by: {}. This agent was started as {}; its reports name another program, and \
                     the status shown is that program's.\n",
                    sender_name(app),
                    who.name
                );
            }
            (Some(app), _) => out += &format!("Sent by: {}.\n", sender_name(app)),
            (None, _) if heard.reports > heard.task_reports => {
                out += "Its reports do not say which program sent them.\n";
            }
            (None, _) => {}
        }
        if claude_code && self.status_off_switch.is_none() {
            out += &format!("\n{} is not set where Lillignode was started.\n", status::OFF_SWITCH);
        }
        // What the reading was checked against: the program the reports
        // name, or else the one the agent was started as.
        let checked = match sender {
            Some(app) => status::known(app),
            None => expected,
        };
        out += "\nRead as the open Program Status format says (OSC 7501, revision 0.4). ";
        out += &match checked {
            Some(who) => format!("Checked with {} {}.", who.name, who.checked_with),
            None => "Not checked with this program.".to_string(),
        };
        out += " Kept in memory only, never on disk, and started afresh whenever the agent is started.";
        if checked == Some(&status::CODEX) {
            out += "\n\nTwo things to know about Codex's reports. On some of its own set-up screens that \
                    are waiting for an answer it reports Idle, so Lillignode shows Idle there and does \
                    not say it needs you. And Done means its turn ended, not that the work succeeded.";
        }
        // Cost is read for Claude Code only. While it is off, how to turn it
        // on is said on a Claude Code agent's report and nowhere else.
        if self.cost_shown() || e.is_claude_code() {
            out += "\n\n";
            out += &self.cost_report(e);
        } else {
            out += "\n";
        }
        out
    }

    /// Where the typing cursor sits in the bar, counted in columns, while
    /// the bar is asking for text.
    pub fn bar_cursor(&self) -> Option<usize> {
        match &self.mode {
            Mode::NewAgent(form) => {
                let prompt = match form.step {
                    Step::Program => AGENT_PROMPT.to_string(),
                    Step::Options => form.options_prompt(),
                    Step::Folder => FOLDER_PROMPT.to_string(),
                    Step::Check => return None,
                };
                Some(fit::width(&prompt) + fit::width(&form.input))
            }
            Mode::Bots(BotList { chosen, job: Some(job), .. }) => {
                let all = self.engine.bots_shown()?;
                let name = &all.iter().find(|b| b.bot.number == *chosen)?.bot.name;
                Some(fit::width(&format!("A job for {name}: ")) + fit::width(&job.replace('\n', " ")))
            }
            Mode::Seat(seat) if seat.part != SeatPart::Remove => {
                let name = self.engine.ws.by_key(seat.agent).map(Entry::name).unwrap_or_default();
                let prompt = match seat.part {
                    SeatPart::Name => format!("Name of {name}: "),
                    _ => format!("Instructions for {name}: "),
                };
                Some(fit::width(&prompt) + fit::width(&seat.input.replace(['\n', '\t'], " ")))
            }
            _ => None,
        }
    }
}

/// True on Windows when `conpty.dll` and `OpenConsole.exe` are not both
/// beside the running program. portable-pty then uses the pseudo-terminal
/// built into Windows, which drops Lillignode's answer to Claude Code.
fn newer_pty_missing() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    dir.is_none_or(|d| !(d.join("conpty.dll").is_file() && d.join("OpenConsole.exe").is_file()))
}

/// The first sentence of a message.
fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |at| &text[..=at])
}

/// The last sentence of a message, which is where it says what to do.
fn last_sentence(text: &str) -> &str {
    let text = text.trim_end();
    text.rfind(". ").map_or(text, |at| text[at + 2..].trim_start())
}

/// `text` in at most `room` columns, cut at its end and the cut marked.
/// For a message that leads with what to do.
fn cut_end(text: &str, room: usize) -> String {
    fit::clip(text, room)
}

/// `text` in at most `room` columns. When it is too long its last
/// sentence is kept whole and the cut, marked with an ellipsis, is made
/// before it. Only a last sentence that is itself longer than the room loses
/// its end; then the start of the message is the most that can be shown.
pub(crate) fn keep_end(text: &str, room: usize) -> String {
    if fit::width(text) <= room {
        return text.to_string();
    }
    let tail = last_sentence(text);
    // Two more for the ellipsis and the space that join the two halves.
    let Some(head_cols) = room.checked_sub(fit::width(tail) + 2) else {
        return fit::clip(text, room);
    };
    let mut head = fit::take(text, head_cols).to_string();
    // The cut falls between words, not inside one.
    if text[head.len()..].chars().next().is_some_and(|c| c != ' ') {
        if let Some(space) = head.rfind(' ') {
            head.truncate(space);
        }
    }
    format!("{}… {tail}", head.trim_end())
}

fn reading_text(reading: &Reading) -> String {
    match reading {
        Reading::Status { status, message: Some(m), .. } => {
            format!("{}, with the message \"{m}\"", status.text())
        }
        Reading::Status { status, message: None, .. } => status.text(),
        Reading::Cleared => "the agent withdrew its status".to_string(),
        Reading::Task => "about one part of the program, not the program's own status".to_string(),
        Reading::NotUnderstood(why) => format!("not understood, because {why}"),
    }
}

/// How the sender of a report is named: by the name people use, for a
/// program Lillignode knows, and otherwise by its own word, in quotes.
fn sender_name(app: &str) -> String {
    match status::known(app) {
        Some(who) => who.name.to_string(),
        None => format!("\"{app}\""),
    }
}

/// Empty means the folder Lillignode was started in. A relative path is taken
/// from there too.
fn resolve_folder(launch_dir: &Path, typed: &str) -> PathBuf {
    if typed.is_empty() {
        launch_dir.to_path_buf()
    } else {
        launch_dir.join(typed)
    }
}

/// Renames and edits a saved setup: only agents it already has are kept
/// (at least one), the lead is one of them or none, and a new name is not
/// another setup's.
fn update_setup(folder: Option<&std::path::Path>, ask: &crate::page::SetupAsk) -> Result<String, String> {
    let teams = crate::teams::read(folder)?;
    let mut team = crate::teams::find(&teams, &ask.name)
        .cloned()
        .ok_or_else(|| format!("There is no setup called \"{}\"", ask.name))?;
    let new_name =
        crate::teams::check_name(if ask.new_name.trim().is_empty() { &ask.name } else { &ask.new_name })?;
    let renamed = !crate::teams::same_name(&new_name, &team.name);
    if renamed && teams.iter().any(|t| crate::teams::same_name(&t.name, &new_name)) {
        return Err(format!("There is already a setup called \"{new_name}\""));
    }
    team.agents.retain(|a| ask.keep.contains(&a.name));
    if team.agents.is_empty() {
        return Err("A setup needs at least one agent".to_string());
    }
    let lead = ask.lead.trim();
    team.lead = if lead.is_empty() {
        None
    } else if team.agents.iter().any(|a| a.name == lead) {
        Some(lead.to_string())
    } else {
        return Err(format!("\"{lead}\" is not one of its agents, so it cannot lead"));
    };
    team.first_message = ask.first_message;
    // A helper whose agent was taken out stays, as an agent of its own.
    let names: Vec<String> = team.agents.iter().map(|a| a.name.clone()).collect();
    for a in &mut team.agents {
        a.helper_of.take_if(|of| !names.contains(of));
    }
    let old = team.name.clone();
    team.name = new_name.clone();
    crate::teams::save(folder, team)?;
    if renamed {
        crate::teams::remove(folder, &old)?;
        return Ok(format!("Renamed \"{old}\" to \"{new_name}\", and saved its changes."));
    }
    Ok(format!("Saved the changes to \"{new_name}\"."))
}

/// The folder a crew works in, from the page: a full path on a local drive
/// (never a network or device path, which is not touched at all), to a
/// folder that is there. Checked as it resolves, links followed: refused if
/// it is a drive's root, a home folder, any folder that holds a home folder
/// (such as `C:\Users`), or the system's own folders. Handed on resolved.
/// Said back with `~` for a home folder.
pub(crate) fn check_crew_folder(typed: &str) -> Result<PathBuf, String> {
    check_crew_folder_making(typed, false).map(|(folder, _)| folder)
}

/// Where a new crew can be started from the page: a folder as typed, or a
/// new project in the projects folder. Nothing is made until Start.
#[derive(Clone, Debug)]
pub enum Place {
    /// A folder as typed; with `create`, made on Start if it is not there.
    Folder { typed: String, create: bool },
    /// A new project: the projects folder plus this name, made on Start.
    Project(String),
}

/// The folder typed, if it is a full path on a local drive that is not
/// there: what "There is no folder X. Create it?" names.
fn missing_folder(typed: &str) -> Option<PathBuf> {
    let typed = typed.trim();
    let path = match typed.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['\\', '/']) => {
            crate::agent_settings::home().join(rest.trim_start_matches(['\\', '/']))
        }
        _ => PathBuf::from(typed),
    };
    (!typed.is_empty()
        && path.is_absolute()
        && on_a_local_drive(&path)
        && std::fs::symlink_metadata(&path).is_err())
    .then_some(path)
}

/// Why a new project's name cannot be a folder's name, on any system: None
/// if it can (`projects::name_problem`).
fn project_name_problem(name: &str) -> Option<String> {
    crate::projects::name_problem(name)
}

/// `check_crew_folder`, and whether the folder is still to be made. With
/// `create`, a folder that is not there is checked as it would be once
/// made, under the nearest folder that is there; nothing is made here.
fn check_crew_folder_making(typed: &str, create: bool) -> Result<(PathBuf, bool), String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err("Say which folder the crew works in. Nothing was started.".to_string());
    }
    // "~" at the start is the home folder, as the page writes it.
    let path = match typed.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['\\', '/']) => {
            crate::agent_settings::home().join(rest.trim_start_matches(['\\', '/']))
        }
        _ => PathBuf::from(typed),
    };
    let said = crate::fit::clip(&crate::agent_settings::shown_path(&path), 120);
    if !path.is_absolute() || !on_a_local_drive(&path) {
        return Err(format!(
            "\"{said}\" is not a full path on a drive of this computer; give the whole path, from the drive letter. Nothing was started."
        ));
    }
    let found = std::fs::canonicalize(&path).ok().map(|f| plain_path(&f)).filter(|f| f.is_dir());
    let (found, to_make) = match found {
        Some(found) => (found, false),
        None if create && std::fs::symlink_metadata(&path).is_err() => {
            // The nearest folder that is there, resolved, and the plain names under it.
            let mut rest = Vec::new();
            let mut at = path.as_path();
            let base = loop {
                match std::fs::canonicalize(at).ok().map(|f| plain_path(&f)) {
                    Some(f) if f.is_dir() => break f,
                    Some(_) => {
                        return Err(format!("{said} is under a file, not a folder. Nothing was started."))
                    }
                    None => {}
                }
                let Some(name) = at.file_name() else {
                    return Err(format!("There is no drive for {said}. Nothing was started."));
                };
                rest.push(name.to_os_string());
                at = at
                    .parent()
                    .ok_or_else(|| format!("There is no drive for {said}. Nothing was started."))?;
            };
            let plain = |n: &std::ffi::OsString| {
                let n = n.to_string_lossy();
                n != "." && n != ".." && project_name_problem(&n).is_none()
            };
            if !rest.iter().all(plain) {
                return Err(format!("{said} has a part a folder's name cannot be. Nothing was started."));
            }
            (rest.iter().rev().fold(base, |p, n| p.join(n)), true)
        }
        None => return Err(format!("There is no folder {said}. Nothing was started.")),
    };
    let home = crate::agent_settings::home();
    let under = |f: &std::path::Path, root: &std::path::Path| {
        let low = |p: &std::path::Path| {
            p.to_string_lossy().to_lowercase().trim_end_matches(['\\', '/']).to_string()
        };
        let (f, root) = (low(f), low(root));
        !root.is_empty()
            && (f == root || f.starts_with(&format!("{root}\\")) || f.starts_with(&format!("{root}/")))
    };
    let system: Vec<PathBuf> = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    if found.parent().is_none()
        || crate::agent_settings::is_home_folder(&found)
        || under(&home, &found)
        || system.iter().any(|d| under(&found, d))
    {
        return Err(format!(
            "{said} is a drive's root, a home folder, a folder that holds one, or a system folder: an agent there would work on far more than one project. Pick the project's own folder. Nothing was started."
        ));
    }
    Ok((found, to_make))
}

/// Whether a full path is on a drive of this computer: on Windows a drive
/// letter (`C:\…`), never `\\server\…` or a device path; elsewhere, any.
fn on_a_local_drive(path: &std::path::Path) -> bool {
    if !cfg!(windows) {
        return true;
    }
    matches!(path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
}

/// A resolved path without Windows' `\\?\` prefix, where it is a drive's.
fn plain_path(found: &std::path::Path) -> PathBuf {
    let text = found.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => found.to_path_buf(),
    }
}

/// What is wrong with a name for a crew member, if anything: 1 to 32
/// characters, starting with a letter or digit, then letters, digits,
/// spaces, - _ and . only, so a name is never
/// read as anything but a name where Lillignode passes it on.
fn crew_name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Every agent needs a name.".to_string());
    }
    if name.chars().count() > 32 {
        return Some(format!("\"{}\" is longer than 32 characters.", crate::fit::clip(name, 32)));
    }
    if !name.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        return Some(format!("\"{}\" must start with a letter or a digit.", crate::fit::clip(name, 32)));
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')) {
        return Some(format!(
            "\"{}\" has a character a name cannot have: use the letters a to z, digits, spaces, - _ and . only.",
            crate::fit::clip(name, 32)
        ));
    }
    None
}

/// An agent taken back running that Lillignode would not have started that
/// way, said with what differs and what to do. The options come from outside
/// this window, so they are cut short and shown without control characters.
fn other_options_words(seat: &str, options: &[String]) -> String {
    let shown: String = options.join(" ").chars().filter(|c| !c.is_control()).collect();
    let which = if shown.is_empty() { String::new() } else { format!(" ({})", fit::clip(&shown, 80)) };
    format!(
        "{seat} was still running and was taken back, but it was started with other options than it would be now{which}. If you changed its options or Lillignode's settings since, that is why. If not, another program may have started it: close it and start it again."
    )
}

/// An agent whose proposals are not tied to its seat, said with why and
/// what to do.
fn untied_words(seat: &str, why: &crate::workspace::Untied) -> String {
    use crate::workspace::Untied;
    let not = format!("{seat}: its proposals are not tied to its seat");
    match why {
        Untied::Supervised => {
            format!("{not}, since it runs under Claude Code's own background service. They still wait for you.")
        }
        Untied::OldHost => format!(
            "{not}, since the background agents were started by an older Lillignode. They still wait for you. Quit and stop the background agents (Shift+Q) to start them tied."
        ),
        Untied::HostDesk(w) => format!("{not}: the background host's key pipe did not open ({w}). They still wait for you."),
        Untied::StartedWithout => format!(
            "{not}, since it was started before its seat had a key. They still wait for you. Start it again to tie its proposals."
        ),
        Untied::StillRunning => format!(
            "{not}: it is still running in the background host, and a second start of a running seat gets no key. They still wait for you. Close it, then start it again."
        ),
        Untied::Refused => format!(
            "{seat}: a program asked for its key from outside it and was refused. If its tools stop proposing, start it again; if this comes back, it may start its tools outside its own process (a launcher that exits, a container or WSL)."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{AgentId, AgentSpec, StartError};

    /// Each reason a seat is not tied is said in whole sentences, once spaced.
    #[test]
    fn untied_words_read_as_sentences() {
        use crate::workspace::Untied;
        for why in [
            Untied::Supervised,
            Untied::OldHost,
            Untied::HostDesk("no pipe".into()),
            Untied::StartedWithout,
            Untied::StillRunning,
            Untied::Refused,
        ] {
            let said = untied_words("tr (shop)", &why);
            assert!(said.starts_with("tr (shop)"), "{said}");
            assert!(!said.contains("  ") && said.ends_with('.'), "{why:?}: {said}");
        }
    }

    #[test]
    fn other_options_are_shown_short_and_without_control_characters() {
        let said = other_options_words("tr (shop)", &["--skip\u{1b}[2J".into(), "x".repeat(300)]);
        assert!(said.starts_with("tr (shop) was still running") && said.contains("(--skip[2J x"), "{said}");
        assert!(said.chars().count() < 450 && !said.chars().any(char::is_control), "{said}");
        assert!(other_options_words("tr (shop)", &[]).contains("would be now. If"));
    }

    use crate::workspace::Restored;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Starts anything, and records what each agent was sent.
    #[derive(Default)]
    struct Fake {
        next: u32,
        sent: Rc<RefCell<Vec<String>>>,
    }

    impl AgentBackend for Fake {
        fn start(&mut self, _: &AgentSpec, _: Size) -> Result<AgentId, StartError> {
            self.next += 1;
            Ok(AgentId(self.next))
        }
        fn send(&mut self, _: AgentId, bytes: &[u8]) -> std::io::Result<()> {
            self.sent.borrow_mut().push(String::from_utf8_lossy(bytes).into_owned());
            Ok(())
        }
        fn resize(&mut self, _: AgentId, _: Size) {}
        fn close(&mut self, _: AgentId) {}
    }

    fn app_with_agent() -> (App<Fake>, Rc<RefCell<Vec<String>>>) {
        let backend = Fake::default();
        let sent = backend.sent.clone();
        let here = std::env::temp_dir();
        let mut app = App::launch(
            backend,
            Size { rows: 5, cols: 40 },
            Err("tests save nothing".into()),
            here.clone(),
            Config::default(),
            None,
        );
        app.engine.ws.start_as_named("cmd", here).unwrap();
        (app, sent)
    }

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn output(app: &mut App<Fake>, bytes: &[u8]) {
        app.on_agent_event(AgentEvent::Output(AgentId(1), bytes.to_vec()));
    }

    #[test]
    fn restore_text_says_which_conversations_continue() {
        assert_eq!(restore_text(&RestoreReport::default()), None);
        let all = RestoreReport {
            restored: vec![
                Restored { label: "Claude Code (api)".into(), continuing: true, still_running: false },
                Restored { label: "cmd (web)".into(), continuing: false, still_running: false },
            ],
            not_restored: vec![],
        };
        assert_eq!(
            restore_text(&all).unwrap(),
            "Restored 2 agents: Claude Code (api) (continuing its conversation), cmd (web) (new conversation)."
        );
        let some = RestoreReport {
            restored: vec![Restored {
                label: "Claude Code (api)".into(),
                continuing: true,
                still_running: false,
            }],
            not_restored: vec![("codex (web)".into(), "\"codex\" is not installed or not on PATH".into())],
        };
        let text = restore_text(&some).unwrap();
        assert!(text.starts_with("Restored 1 of 2 agents (Claude Code (api) (continuing its conversation)). Not restored: codex (web): \"codex\" is not installed"), "{text}");
        assert!(
            text.ends_with("Switch to one, fix the cause, then r to try again or x to remove it."),
            "{text}"
        );
    }

    /// Found in a check by hand: with an agent refused for its saved entry,
    /// the screen and the bar no longer offered r, but the restore notice did.
    #[test]
    fn the_restore_notice_offers_r_only_where_starting_again_can_help() {
        let refused = format!("its name holds a control character. {}", crate::agent::FIX_IN_THE_FILE);
        let missing = "\"codex\" is not installed or not on PATH".to_string();
        let only_refused = RestoreReport {
            restored: vec![Restored {
                label: "Claude Code (api)".into(),
                continuing: true,
                still_running: false,
            }],
            not_restored: vec![("bell (web)".into(), refused.clone())],
        };
        let text = restore_text(&only_refused).unwrap();
        assert!(
            text.ends_with(
                "Each is still in your workspace. Switch to one, then x to remove it; r will not help."
            ),
            "{text}"
        );
        assert!(!text.contains("r to try again"), "{text}");

        let both = RestoreReport {
            restored: vec![],
            not_restored: vec![("bell (web)".into(), refused), ("codex (web)".into(), missing)],
        };
        let text = restore_text(&both).unwrap();
        assert!(
            text.ends_with(
                "Switch to one, then x to remove it, or fix the cause and r to try again where r can help."
            ),
            "{text}"
        );

        // From a saved workspace, as at launch, the same.
        let mut app = app_with_claude_agents(0);
        let bell = crate::state::SavedAgent {
            name: "bell\u{7}".into(),
            command: "cmd".into(),
            kind: Some("program".into()),
            args: vec![],
            folder: std::env::temp_dir(),
            conversation: None,
            other: Default::default(),
        };
        let report = app.engine.ws.restore(crate::state::SavedWorkspace {
            version: crate::state::VERSION,
            agents: vec![bell],
            focused: Some(0),
            other: Default::default(),
        });
        let text = restore_text(&report).unwrap();
        assert!(!text.contains("r to try again"), "{text}");
        assert!(text.ends_with("r will not help."), "{text}");
    }

    #[test]
    fn folder_defaults_to_where_lillignode_was_started() {
        let base = Path::new(if cfg!(windows) { "C:\\work" } else { "/work" });
        assert_eq!(resolve_folder(base, ""), base);
        assert_eq!(resolve_folder(base, "api"), base.join("api"));
        let other = if cfg!(windows) { "D:\\else" } else { "/else" };
        assert_eq!(resolve_folder(base, other), Path::new(other));
    }

    /// The menu's e opens the agent in front for editing, in the bar: its
    /// name, then (Tab) its standing instructions, then removing it, which
    /// asks first and leaves the other agents running.
    #[test]
    fn the_agent_in_front_is_renamed_given_instructions_and_removed_from_one_place() {
        let (mut app, sent) = app_with_agent();
        app.engine.ws.start_as_named("other", std::env::temp_dir()).unwrap();
        let a = app.engine.ws.entries()[0].key();
        while app.engine.ws.focused().unwrap().key() != a {
            app.engine.ws.focus_next();
        }
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('e')));
        assert!(app.bar().starts_with("Name of cmd: cmd"), "{}", app.bar());
        for _ in 0..3 {
            app.on_key(press(KeyCode::Backspace));
        }
        for c in "planner".chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.engine.ws.by_key(a).unwrap().name(), "planner");
        assert!(app.notice.as_deref().unwrap().starts_with("Renamed cmd to planner."), "{:?}", app.notice);

        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('e')));
        app.on_key(press(KeyCode::Tab));
        assert!(app.bar().starts_with("Instructions for planner: "), "{}", app.bar());
        app.on_paste(Pasted { text: "Answer in French.\nKeep it short.".into(), left_out: Vec::new() });
        app.on_key(press(KeyCode::Enter));
        assert_eq!(
            app.engine.ws.by_key(a).unwrap().instructions(),
            Some("Answer in French.\nKeep it short.")
        );
        // Opened again and left as it was: its line breaks are kept.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('e')));
        app.on_key(press(KeyCode::Tab));
        assert!(app.bar().contains("Answer in French. Keep it short."), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.notice.as_deref(), Some("Nothing was changed."));
        // Nor does a word typed after them join their lines.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('e')));
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Char('!')));
        app.on_key(press(KeyCode::Enter));
        assert_eq!(
            app.engine.ws.by_key(a).unwrap().instructions(),
            Some("Answer in French.\nKeep it short.!")
        );
        assert!(sent.borrow().is_empty(), "nothing typed into the agent");

        // Removing it asks first; the other agent goes on.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('e')));
        app.on_key(press(KeyCode::BackTab));
        assert!(app.bar().starts_with("Remove planner?"), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        assert!(
            app.bar().contains("? y / n") && app.bar().contains("The other agents go on."),
            "{}",
            app.bar()
        );
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.engine.ws.by_key(a).is_none());
        assert_eq!(app.engine.ws.entries().len(), 1);
        assert!(app.engine.ws.entries()[0].is_running(), "the other is still running");

        // A refused name changes nothing, and says why.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('e')));
        app.on_key(press(KeyCode::Char('(')));
        app.on_key(press(KeyCode::Enter));
        assert!(app.notice.as_deref().unwrap_or_default().contains("Not renamed"), "{:?}", app.notice);
        assert_eq!(app.engine.ws.entries()[0].name(), "other");
    }

    /// With `page_can_start` off, a card on the page starts no agent either; the rest of the card's
    /// answers are the engine's to judge.
    #[test]
    fn a_card_starts_no_agent_from_a_page_that_may_not_start_any() {
        let (mut app, _sent) = app_with_agent();
        let mut press = |can_start, action: &str| {
            app.config.page_can_start = can_start;
            app.handed_from_page(&crate::page::Handed {
                action: action.into(),
                id: "x".into(),
                check: "x".into(),
                to: String::new(),
                from: String::new(),
                words: String::new(),
                choice: None,
                asked: std::time::Instant::now(),
                answer: std::sync::mpsc::channel().0,
            })
        };
        for action in ["approve-all", "start-one"] {
            let (outcome, words) = press(false, action);
            assert_eq!(outcome, TypedOutcome::Refused);
            assert_eq!(words, "This page cannot start agents. Nothing was started.");
            assert!(!press(true, action).1.contains("cannot start agents"), "judged by the engine");
        }
        assert!(!press(false, "not-now").1.contains("cannot start agents"));
    }

    #[test]
    fn either_menu_key_opens_the_menu_and_the_bar_always_names_them() {
        let (mut app, sent) = app_with_agent();
        assert!(app.bar().contains("Ctrl+Q or F12"), "{}", app.bar());
        app.on_key(press(KeyCode::F(12)));
        assert!(matches!(app.mode, Mode::Menu));
        app.on_key(press(KeyCode::Esc));
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(matches!(app.mode, Mode::Menu));
        // Neither menu key was passed to the agent.
        assert!(sent.borrow().is_empty());

        // With no agent, and in a window too small to draw, they are still named.
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.bar().contains("Ctrl+Q or F12"), "{}", app.bar());
        app.too_small = true;
        assert!(app.bar().contains("Ctrl+Q or F12"), "{}", app.bar());
    }

    #[test]
    fn a_too_small_window_takes_no_typing_but_can_still_quit() {
        let (mut app, sent) = app_with_agent();
        app.too_small = true;
        app.on_key(press(KeyCode::Char('a')));
        app.on_paste("x\ny".into());
        assert!(sent.borrow().is_empty());
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.engine.closing());
    }

    #[test]
    fn a_paste_goes_as_one_marked_block_to_an_agent_that_takes_them() {
        let (mut app, sent) = app_with_agent();
        output(&mut app, b"\x1b[?2004h");
        app.on_paste("one\ntwo\nthree".into());
        assert_eq!(*sent.borrow(), vec!["\x1b[200~one\rtwo\rthree\x1b[201~".to_string()]);
        assert!(matches!(app.mode, Mode::Normal));
    }

    #[test]
    fn a_multi_line_paste_into_an_agent_that_does_not_is_held_until_the_user_agrees() {
        let (mut app, sent) = app_with_agent();
        app.on_paste("one\ntwo".into());
        assert!(sent.borrow().is_empty(), "nothing may be sent before the answer");
        assert!(app.bar().starts_with("Paste 2 lines into cmd"), "{}", app.bar());
        assert!(app.bar().contains("does not take a paste as one block"), "{}", app.bar());
        app.on_key(press(KeyCode::Char('n')));
        assert!(sent.borrow().is_empty());
        assert_eq!(app.notice.as_deref(), Some("Paste discarded. Nothing was sent."));

        app.on_paste("one\ntwo".into());
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(*sent.borrow(), vec!["one\rtwo".to_string()]);
    }

    #[test]
    fn a_yes_to_a_held_paste_whose_agent_stopped_says_nothing_was_sent() {
        let (mut app, sent) = app_with_agent();
        app.on_paste("one\ntwo".into());
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 0 }));
        app.on_key(press(KeyCode::Char('y')));
        assert!(sent.borrow().is_empty());
        // Not "Pasted into …": it was not.
        assert_eq!(app.notice.as_deref(), Some("Paste discarded. Nothing was sent."));
    }

    #[test]
    fn control_characters_never_reach_the_agent_and_the_user_is_told() {
        // As typed keys: Ctrl+C would interrupt the agent.
        let (mut app, sent) = app_with_agent();
        app.on_paste("make\x03 test\x04".into());
        assert_eq!(*sent.borrow(), vec!["make test".to_string()]);
        let label = app.engine.ws.focused().unwrap().label();
        assert_eq!(
            app.notice,
            Some(format!("Pasted into {label}. 2 control characters were left out (Ctrl+C, Ctrl+D)."))
        );

        // Inside paste markers too, and an escape cannot end the paste.
        let (mut app, sent) = app_with_agent();
        output(&mut app, b"\x1b[?2004h");
        app.on_paste("a\x1b[201~b\x1a".into());
        assert_eq!(*sent.borrow(), vec!["\x1b[200~a[201~b\x1b[201~".to_string()]);
        assert!(app
            .notice
            .as_deref()
            .unwrap()
            .ends_with("2 control characters were left out (Esc, Ctrl+Z)."));

        // Only control characters: nothing is sent, and that is said.
        let (mut app, sent) = app_with_agent();
        app.on_paste("\x03\x03".into());
        assert!(sent.borrow().is_empty());
        assert_eq!(
            app.notice.as_deref(),
            Some("Nothing was pasted: the text was only control characters (Ctrl+C). Nothing was sent.")
        );

        // More than three different ones: the first three are named.
        let (mut app, _) = app_with_agent();
        app.on_paste("x\x01\x02\x03\x04\x05".into());
        assert!(app.notice.as_deref().unwrap().ends_with("(Ctrl+A, Ctrl+B, Ctrl+C and 2 more)."));

        // A clean paste says nothing, as before.
        let (mut app, _) = app_with_agent();
        app.notice = None;
        app.on_paste("clean".into());
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_paste_sent_as_typed_keys_has_its_tabs_sent_as_spaces() {
        let (mut app, sent) = app_with_agent();
        app.on_paste("a\tb".into());
        assert_eq!(*sent.borrow(), vec!["a    b".to_string()]);
        assert!(app.notice.as_deref().unwrap().ends_with("so none was taken as a press of Tab."));

        // Line by line: the count is said after the answer, and the
        // question itself keeps its keys first.
        let (mut app, sent) = app_with_agent();
        app.on_paste("one\ttwo\x03\nthree".into());
        assert!(app.bar().starts_with("Paste 2 lines into cmd"), "{}", app.bar());
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(*sent.borrow(), vec!["one    two\rthree".to_string()]);
        let said = app.notice.clone().unwrap();
        assert!(said.contains("line by line. 1 control character was left out (Ctrl+C)."), "{said}");
        assert!(said.ends_with("press of Tab."), "{said}");

        // Inside paste markers a tab is text, and is kept.
        let (mut app, sent) = app_with_agent();
        output(&mut app, b"\x1b[?2004h");
        app.notice = None;
        app.on_paste("a\tb".into());
        assert_eq!(*sent.borrow(), vec!["\x1b[200~a\tb\x1b[201~".to_string()]);
        assert_eq!(app.notice, None);
    }

    #[test]
    fn t_saves_the_agents_open_now_as_a_team_and_starts_it_again_by_name() {
        let folder = std::env::temp_dir().join(format!("lillignode-app-teams-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = app_with_claude_agents(2);
        app.board_folder = Some(folder.clone());
        let menu = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        let type_name = |app: &mut App<Fake>, name: &str| {
            app.on_key(menu);
            app.on_key(press(KeyCode::Char('t')));
            for c in name.chars() {
                app.on_key(press(KeyCode::Char(c)));
            }
        };

        // A new name: asked first, keys first; then kept.
        type_name(&mut app, "web");
        assert!(
            app.bar().starts_with("Team: web   (Enter: go   Esc: cancel   a saved name starts that team"),
            "{}",
            app.bar()
        );
        assert!(app.bar().contains("none saved yet"), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        assert!(
            app.bar().starts_with("Save the 2 agents open now as the team \"web\"? y / n"),
            "{}",
            app.bar()
        );
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(
            app.notice.as_deref(),
            Some("Saved the team \"web\": 2 agents. Menu key, then t and its name, starts it again.")
        );
        let teams = crate::teams::read(Some(&folder)).unwrap();
        assert_eq!(teams[0].agents.len(), 2);

        // A saved name, in another case: asked first; both are open, so
        // neither is started twice.
        type_name(&mut app, "WEB");
        assert!(app.bar().contains("saved: web"), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        let bar = app.bar();
        assert!(
            bar.starts_with("The team \"web\" is already running: nothing to start. n / s (s saves the 2 agents running now over it)"),
            "{bar}"
        );
        assert!(
            app.notice
                .clone()
                .unwrap_or_default()
                .contains("Already open, left as they are: Claude Code (a), Claude Code (b)."),
            "{bar}"
        );
        app.on_key(press(KeyCode::Char('y')));
        let said = app.notice.clone().unwrap();
        assert!(said.starts_with("Started nothing from the team \"web\"."), "{said}");
        assert!(
            said.contains("Already open, left as they were: Claude Code (a), Claude Code (b)."),
            "{said}"
        );
        assert_eq!(app.engine.ws.entries().len(), 2);

        // A team whose agents are not open: started; one whose folder is
        // gone is not, and is named.
        let here = folder.join("here");
        std::fs::create_dir_all(&here).unwrap();
        let team = crate::teams::Team {
            name: "docs".into(),
            agents: vec![
                crate::teams::TeamAgent {
                    name: "Codex".into(),
                    command: "codex".into(),
                    kind: Some("codex".into()),
                    args: vec![],
                    folder: here.clone(),
                    helper_of: None,
                    instructions: None,
                },
                crate::teams::TeamAgent {
                    name: "Claude Code".into(),
                    command: "claude".into(),
                    kind: Some("claude-code".into()),
                    args: vec![],
                    folder: folder.join("gone"),
                    helper_of: None,
                    instructions: None,
                },
            ],
            lead: None,
            first_message: false,
        };
        crate::teams::save(Some(&folder), team).unwrap();
        type_name(&mut app, "docs");
        app.on_key(press(KeyCode::Enter));
        // What runs is said in full before y.
        let bar = app.bar();
        assert!(
            bar.starts_with("Start the team \"docs\": 2 agents, in new conversations? y / n / s"),
            "{bar}"
        );
        let bar = app.notice.clone().unwrap_or_default();
        assert!(
            bar.contains(&format!(
                "Runs: codex in {}; claude --session-id <new-id> in {}.",
                here.display(),
                folder.join("gone").display()
            )),
            "{bar}"
        );
        app.on_key(press(KeyCode::Char('y')));
        let said = app.notice.clone().unwrap();
        assert!(said.starts_with("Started the team \"docs\": Codex (here). In new conversations."), "{said}");
        assert!(said.contains("Not started: Claude Code (gone): its folder"), "{said}");
        assert_eq!(app.engine.ws.entries().len(), 3);

        // s saves over a team with the agents open now; n and Esc change nothing.
        type_name(&mut app, "docs");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('s')));
        assert!(
            app.notice.as_deref().unwrap().starts_with("Saved the team \"docs\": 3 agents."),
            "{:?}",
            app.notice
        );
        type_name(&mut app, "docs");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('n')));
        assert_eq!(app.notice.as_deref(), Some("No team was started."));
        type_name(&mut app, "x");
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.notice.as_deref(), Some("No team was saved or started."));
        assert_eq!(app.engine.ws.entries().len(), 3);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Where new projects go is changed from the page only when the page may
    /// start, only for the run it heard from, only to a full path that can
    /// be written; the settings file keeps it, and a start notes its folder
    /// in the list of projects.
    #[test]
    fn where_projects_go_is_changed_from_the_page_and_a_start_is_noted() {
        let base = std::env::temp_dir().join(format!("lillignode-app-projhome-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let state = base.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let mut app = app_with_claude_agents(0);
        app.board_folder = Some(state.clone());
        let run = app.engine.run().to_string();
        let new_home = base.join("Projects here");
        let typed = new_home.display().to_string();
        app.config.page_can_start = false; // on by default since 0.4: off here, to see it refused
        let (o, _) = app.projects_folder_from_page(&run, &typed);
        assert_eq!(o, TypedOutcome::Refused, "a page that may not start changes nothing");
        app.config.page_can_start = true;
        let (o, _) = app.projects_folder_from_page("old-run", &typed);
        assert_eq!(o, TypedOutcome::Refused, "a page from another run changes nothing");
        let (o, w) = app.projects_folder_from_page(&run, "relative\\path");
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        assert!(w.contains("full path"), "{w}");
        let file = base.join("a-file");
        std::fs::write(&file, b"x").unwrap();
        let (o, w) = app.projects_folder_from_page(&run, &file.join("under").display().to_string());
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        assert!(w.contains("is a file"), "{w}");
        assert_eq!(app.config.projects_folder, None, "nothing was changed by a refusal");
        let (o, w) = app.projects_folder_from_page(&run, &typed);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(w.contains("from now on") && w.contains("stay where they are"), "{w}");
        assert_eq!(app.config.projects_folder.as_deref(), Some(new_home.as_path()));
        assert!(!new_home.exists(), "nothing is made until a project is");
        let (kept, problem) = crate::config::load(&state);
        assert_eq!(problem, None);
        assert_eq!(kept.projects_folder.as_deref(), Some(new_home.as_path()), "the settings file keeps it");
        // A start notes its folder, so a project whose agents all close is still one.
        let work = base.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let members = vec![("Codex".to_string(), "planner".to_string())];
        let (o, w) = app.start_new_crew_from_page(&run, &work.display().to_string(), &members, false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        let known = crate::projects::read(Some(&state));
        assert_eq!(known.len(), 1, "{known:?}");
        let canon = |p: &std::path::Path| std::fs::canonicalize(p).map(|f| plain_path(&f)).unwrap();
        assert_eq!(canon(&known[0].folder), canon(&work));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A model picked on the page goes to that launch as its program's own
    /// `--model`, Codex's as well as Claude Code's (New project once dropped
    /// it), only by a name its program takes; nothing else keeps it.
    #[test]
    fn a_model_chosen_for_a_launch_goes_to_that_launch_only() {
        let base = std::env::temp_dir().join(format!("lillignode-app-model-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let work = base.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let mut app = app_with_claude_agents(0);
        app.config.page_can_start = true;
        let run = app.engine.run().to_string();
        let args_of = |app: &App<Fake>, name: &str| {
            app.engine.ws.entries().iter().find(|e| e.saved.name == name).map(|e| e.saved.args.clone())
        };
        let members = vec![
            ("Claude Code".to_string(), "picked".to_string()),
            ("Claude Code".to_string(), "plain".to_string()),
            ("Codex".to_string(), "other".to_string()),
        ];
        app.launch_models = vec!["opus".into(), String::new(), "gpt-6-luna".into()];
        let (o, w) = app.start_new_crew_from_page(&run, &work.display().to_string(), &members, false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert_eq!(args_of(&app, "picked"), Some(vec!["--model".to_string(), "opus".to_string()]));
        assert_eq!(args_of(&app, "plain"), Some(vec![]), "its default: nothing passed");
        assert_eq!(
            args_of(&app, "other"),
            Some(vec!["--model".to_string(), "gpt-6-luna".to_string()]),
            "Codex's own --model, as New project picked it"
        );
        // A name it does not know is refused, and nothing starts.
        app.launch_models = vec!["opus; rm".into()];
        let one = vec![("Claude Code".to_string(), "odd".to_string())];
        let (o, w) = app.start_new_crew_from_page(&run, &work.display().to_string(), &one, true);
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        assert!(args_of(&app, "odd").is_none());
        // Added beside an agent: the same.
        app.launch_models = vec!["haiku".into()];
        let beside =
            app.engine.ws.entries().iter().find(|e| e.saved.name == "picked").unwrap().key().number();
        let added = vec![("Claude Code".to_string(), "added".to_string())];
        app.add_to_crew(beside, &added, false, "").unwrap();
        assert_eq!(args_of(&app, "added"), Some(vec!["--model".to_string(), "haiku".to_string()]));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// An agent Duet is to reach is started with the options for it, by the
    /// name it has here. Only Claude Code has them.
    #[test]
    fn an_agent_duet_is_to_reach_is_started_by_its_name_here() {
        let base = std::env::temp_dir().join(format!("lillignode-app-duet-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let mut app = app_with_claude_agents(0);
        app.config.page_can_start = true;
        let (run, folder) = (app.engine.run().to_string(), base.display().to_string());
        let one = |kind: &str| vec![(kind.to_string(), "scout".to_string())];
        app.launch_duet = vec![true];
        let (o, w) = app.start_new_crew_from_page(&run, &folder, &one("Codex"), false);
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        let (o, w) = app.start_new_crew_from_page(&run, &folder, &one("Claude Code"), false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        let args = app.engine.ws.entries()[0].saved.args.clone();
        assert_eq!(args, ["--name", "scout", "--remote-control", "scout"]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// What the page does with a bot, and what it is told where it cannot.
    #[test]
    fn a_bot_is_added_and_given_a_job_from_the_page() {
        let base = std::env::temp_dir().join(format!("lillignode-app-bot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut app = app_with_claude_agents(1);
        app.engine.allow_handoffs(base.clone());
        app.engine.use_connector(base.clone(), "/opt/lillignode".into());
        let act = |app: &mut App<Fake>, action: &str, id: &str, from: &str, to: &str, words: &str| {
            let (answer, _) = std::sync::mpsc::channel();
            app.handed_from_page(&crate::page::Handed {
                action: action.into(),
                id: id.into(),
                check: String::new(),
                to: to.into(),
                from: from.into(),
                words: words.into(),
                choice: None,
                asked: std::time::Instant::now(),
                answer,
            })
        };
        let here = crate::agent_settings::shown_path(&app.engine.ws.entries()[0].saved.folder);
        // Where the page may start nothing, it adds no bot that Lillignode would start.
        app.config.page_can_start = false;
        for kind in crate::bots::KINDS.iter().filter(|k| !k.starts.is_empty()) {
            let (o, w) = act(&mut app, "bot-add", "", kind.name, &here, "Runner");
            assert!(o == TypedOutcome::Refused && w.contains("cannot start agents"), "{}: {w}", kind.name);
        }
        let (o, w) = act(&mut app, "bot-add", "", "Grok Bot", &here, "Scout");
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        app.config.page_can_start = true;
        let (o, w) = act(&mut app, "bot-add", "", "Hermes", &here, "Runner");
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        let runner = app.engine.copy(std::time::SystemTime::now()).bots.unwrap()[1].bot.number.to_string();
        act(&mut app, "bot-remove", &runner, "", "", "");
        let id = app.engine.copy(std::time::SystemTime::now()).bots.unwrap()[0].bot.number.to_string();
        let (_, how) = act(&mut app, "bot-connect", &id, "", "", "");
        let how: serde_json::Value = serde_json::from_str(&how).unwrap();
        assert_eq!(how["command"], "/opt/lillignode");
        assert_eq!(act(&mut app, "bot-job", &id, "", "", "Find three venues.").0, TypedOutcome::Sent);
        let (o, w) = act(&mut app, "bot-job", "7", "", "", "Find three venues.");
        assert!(o == TypedOutcome::Refused && w.starts_with("Nothing was changed: "), "{w}");
        assert_eq!(act(&mut app, "bot-remove", &id, "", "", "").0, TypedOutcome::Sent);
        assert!(app.engine.copy(std::time::SystemTime::now()).bots.unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// In the window, a bot stands under the agents, and its list gives it a job, shows what it handed in, and removes
    /// it only when asked twice.
    #[test]
    fn a_bot_is_seen_given_a_job_and_removed_in_the_window() {
        let base = std::env::temp_dir().join(format!("lillignode-app-bots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut app = app_with_claude_agents(1);
        let menu_b = |app: &mut App<Fake>| {
            app.on_key(press(KeyCode::F(12)));
            app.on_key(press(KeyCode::Char('b')));
        };
        menu_b(&mut app);
        assert!(
            app.notice.as_deref().is_some_and(|n| n.contains("Bots need hand-offs and the connector")),
            "{:?}",
            app.notice
        );
        app.engine.allow_handoffs(base.clone());
        app.engine.use_connector(base.clone(), "/opt/lillignode".into());
        menu_b(&mut app);
        assert!(app.notice.as_deref().is_some_and(|n| n.contains("There is no bot yet")), "{:?}", app.notice);
        let here = crate::agent_settings::shown_path(&app.engine.ws.entries()[0].saved.folder);
        app.engine.bot_add(&here, "Scout", "Grok Bot").unwrap();
        app.engine.bot_add(&here, "Echo", "Another bot").unwrap();
        let screen = |app: &App<Fake>| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24)).unwrap();
            term.draw(|f| crate::ui::draw(f, app)).unwrap();
            let buf = term.backend().buffer();
            (0..24)
                .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect::<String>() + "\n")
                .collect::<String>()
        };
        let seen = screen(&app);
        assert!(seen.contains(" Bots") && seen.contains("Scout  Not set up"), "{seen}");
        menu_b(&mut app);
        assert_names_the_way_out(&app);
        app.on_key(press(KeyCode::Down));
        app.on_key(press(KeyCode::Up));
        app.on_key(press(KeyCode::Enter));
        for c in "Find three venues.".chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        assert!(app.bar().contains("A job for Scout: Find three venues."), "{}", app.bar());
        assert_names_the_way_out(&app);
        app.on_key(press(KeyCode::Enter));
        let seen = screen(&app);
        assert!(seen.contains("Waits for it:") && seen.contains("Find three venues."), "{seen}");
        let id = app.engine.bots_shown().unwrap()[0].bot.number.to_string();
        app.engine.bot_answer(&id, "Ash Hall\nOak Hall", SystemTime::now()).unwrap();
        let seen = screen(&app);
        assert!(seen.contains("Handed in last:") && seen.contains("Oak Hall"), "{seen}");
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('n')));
        assert_eq!(app.engine.bots_shown().unwrap().len(), 2, "one press removes nothing");
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('x')));
        let left = app.engine.bots_shown().unwrap();
        assert!(left.len() == 1 && left[0].bot.name == "Echo", "{left:?}");
        assert!(app.notice.as_deref().is_some_and(|n| n.contains("Removed Scout")), "{:?}", app.notice);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A saved crew started in another project is the same crew: each agent
    /// has its options, its model unless another was picked, its instructions
    /// and the agent it helps, by the name that one has there.
    #[test]
    fn a_saved_crew_keeps_all_it_has_in_a_new_project() {
        let base = std::env::temp_dir().join(format!("lillignode-app-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (old, new) = (base.join("old"), base.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        let mut app = app_with_claude_agents(0);
        app.config.page_can_start = true;
        app.board_folder = Some(base.clone());
        let run = app.engine.run().to_string();
        let agent = |name: &str, command: &str, args: &[&str], of: Option<&str>| crate::teams::TeamAgent {
            name: name.into(),
            command: command.into(),
            kind: Some(if command == "claude" { "claude-code" } else { "codex" }.into()),
            args: args.iter().map(|a| a.to_string()).collect(),
            folder: old.clone(),
            helper_of: of.map(str::to_string),
            instructions: Some(format!("You are the {name}.")),
        };
        let team = crate::teams::Team {
            name: "factory".into(),
            agents: vec![
                agent("builder", "codex", &["--search", "--model", "gpt-6-luna"], Some("lead")),
                agent("lead", "claude", &["--model", "opus"], None),
                agent("checker", "claude", &["--model", "haiku"], Some("lead")),
                agent("improver", "claude", &["--model", "opus"], Some("checker")),
            ],
            lead: Some("lead".into()),
            first_message: false,
        };
        let shown = crate::teams::digest(&team);
        crate::teams::save(Some(&base), team).unwrap();
        // The checker is left out, the lead has a new name, and the improver its program's own model.
        let members: Vec<(String, String)> =
            [("Claude Code", "chief"), ("Codex", "builder"), ("Claude Code", "improver"), ("Codex", "fresh")]
                .map(|(k, n)| (k.to_string(), n.to_string()))
                .to_vec();
        app.launch_models = vec!["opus".into(), "gpt-6-luna".into(), String::new(), String::new()];
        let from = |shown: &str| SavedCrew {
            name: "factory".into(),
            shown: shown.into(),
            agents: vec![Some(1), Some(0), Some(3), None],
        };
        let place = Place::Folder { typed: new.display().to_string(), create: true };
        app.launch_saved = Some(from("another"));
        let (o, w) = app.start_crew_at_from_page(&run, &place, &members, false);
        assert!(o == TypedOutcome::Refused && w.contains("has changed since"), "{w}");
        assert!(!new.exists() && app.engine.ws.entries().is_empty(), "nothing made or started");
        app.launch_saved = Some(from(&shown));
        let (o, w) = app.start_crew_at_from_page(&run, &place, &members, false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        let there = app.engine.team_of_open("x");
        let has = |name: &str| {
            let a = there.agents.iter().find(|a| a.name == name).unwrap();
            (
                a.args.join(" "),
                a.helper_of.clone().unwrap_or_default(),
                a.instructions.clone().unwrap_or_default(),
            )
        };
        let is = |args: &str, of: &str, told: &str| (args.to_string(), of.to_string(), told.to_string());
        assert_eq!(has("chief"), is("--model opus", "", "You are the lead."));
        assert_eq!(has("builder"), is("--search --model gpt-6-luna", "chief", "You are the builder."));
        assert_eq!(has("improver"), is("", "", "You are the improver."), "the one it helped is not here");
        assert_eq!(has("fresh"), is("", "", ""));
        let lead = app.engine.ws.lead_of(&there.agents[0].folder).and_then(|k| app.engine.ws.by_key(k));
        assert_eq!(lead.map(|e| e.name()).as_deref(), Some("chief"));
        assert!(there.agents.iter().all(|a| a.folder.ends_with("new")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_project_is_its_full_folder_and_has_one_lead_however_an_agent_arrives() {
        let base = std::env::temp_dir().join(format!("lillignode-app-onelead-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (one, two) = (base.join("a").join("work"), base.join("b").join("work"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        let mut app = app_with_claude_agents(1);
        app.config.page_can_start = true;
        let run = app.engine.run().to_string();
        let m =
            |v: &[(&str, &str)]| v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
        // Every folder with agents has at most one lead, and every lead is in its own folder.
        let check = |app: &App<_>, when: &str| {
            let folders: Vec<PathBuf> = app
                .engine
                .ws
                .leads()
                .iter()
                .filter_map(|k| app.engine.ws.by_key(*k))
                .map(|e| e.saved.folder.clone())
                .collect();
            let mut seen = folders.clone();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), folders.len(), "{when}: two leads in one folder: {folders:?}");
        };
        let lead_in = |app: &App<_>, f: &std::path::Path| {
            let f = std::fs::canonicalize(f).map(|f| plain_path(&f)).unwrap();
            app.engine.ws.lead_of(&f).and_then(|k| app.engine.ws.by_key(k)).map(|e| e.name())
        };
        let (o, w) = app.start_new_crew_from_page(
            &run,
            &one.display().to_string(),
            &m(&[("Codex", "planner")]),
            false,
        );
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        check(&app, "the first crew");
        // Another folder with the same last name is another project, with its own lead.
        let (o, w) =
            app.start_new_crew_from_page(&run, &two.display().to_string(), &m(&[("Codex", "scout")]), false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        check(&app, "a second folder of the same name");
        assert_eq!(lead_in(&app, &one).as_deref(), Some("planner"));
        assert_eq!(lead_in(&app, &two).as_deref(), Some("scout"));
        let folder_of = |app: &App<_>, n: &str| {
            app.engine.ws.entries().iter().find(|e| e.name() == n).map(|e| e.saved.folder.clone()).unwrap()
        };
        assert_ne!(folder_of(&app, "planner"), folder_of(&app, "scout"));
        // A new crew in a folder that already has a crew, spelled another way: it joins that
        // project, and the project keeps its lead.
        let mut again = one.display().to_string();
        again.push(std::path::MAIN_SEPARATOR);
        if cfg!(windows) {
            again = again.to_uppercase();
        }
        let (o, w) = app.start_new_crew_from_page(&run, &again, &m(&[("Codex", "late")]), true);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        check(&app, "a new crew in a folder with a lead");
        assert_eq!(folder_of(&app, "late"), folder_of(&app, "planner"), "the same folder, however spelled");
        assert_eq!(lead_in(&app, &one).as_deref(), Some("planner"), "the project keeps its lead");
        // Added to a crew: the lead does not change.
        let scout = app.engine.ws.entries().iter().find(|e| e.name() == "scout").unwrap().key().number();
        let (o, w) = app.add_to_crew_from_page(&run, scout, &m(&[("Codex", "aide")]), true, "");
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        check(&app, "an agent added to a crew");
        assert_eq!(lead_in(&app, &two).as_deref(), Some("scout"));
        // Made the lead by hand: the old lead of that project steps down; the other project's stays.
        let late = app.engine.ws.entries().iter().find(|e| e.name() == "late").unwrap().key();
        app.engine.ws.toggle_lead(late);
        check(&app, "a lead chosen by hand");
        assert_eq!(lead_in(&app, &one).as_deref(), Some("late"));
        assert_eq!(lead_in(&app, &two).as_deref(), Some("scout"));
        // Saved and read back: still one each.
        let saved = app.engine.ws.to_saved();
        assert_eq!(saved.other["leads"].as_array().map(Vec::len), Some(2), "{:?}", saved.other);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_crew_or_setup_in_a_running_projects_folder_starts_nothing_unless_joining_was_chosen() {
        // A person never lands inside a running project without choosing to: a new crew, a
        // setup or a crew picked on the page, in a folder where a crew runs, starts nothing
        // until the page says the person chose to add to it. The words name the folder and lead.
        let base = std::env::temp_dir().join(format!("lillignode-app-join-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let here = base.join("work");
        std::fs::create_dir_all(&here).unwrap();
        let mut app = app_with_claude_agents(0);
        app.board_folder = Some(base.clone());
        app.config.page_can_start = true;
        let run = app.engine.run().to_string();
        let m =
            |v: &[(&str, &str)]| v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
        let (o, w) = app.start_new_crew_from_page(
            &run,
            &here.display().to_string(),
            &m(&[("Codex", "planner")]),
            false,
        );
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        let count = |app: &App<_>| app.engine.ws.entries().len();
        let before = count(&app);
        // The same folder, spelled another way.
        let mut again = here.display().to_string();
        again.push(std::path::MAIN_SEPARATOR);
        if cfg!(windows) {
            again = again.to_uppercase();
        }
        let (o, w) = app.start_new_crew_from_page(&run, &again, &m(&[("Codex", "late")]), false);
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        assert!(
            w.ends_with(
                "already has a crew running, led by planner. Nothing was started. Add these agents to that crew, \
                 or pick another folder."
            ),
            "{w}"
        );
        assert_eq!(count(&app), before, "nothing started");
        // A saved setup whose folder is that project's.
        let a = crate::teams::TeamAgent {
            name: "helper".into(),
            command: "claude".into(),
            kind: Some("claude-code".into()),
            args: Vec::new(),
            folder: std::fs::canonicalize(&here).map(|f| plain_path(&f)).unwrap(),
            helper_of: None,
            instructions: None,
        };
        let team =
            crate::teams::Team { name: "web".into(), agents: vec![a], lead: None, first_message: false };
        crate::teams::save(Some(&base), team.clone()).unwrap();
        let shown = crate::teams::digest(&team);
        let (o, w) = app.start_team_from_page(&run, "web", &shown, false);
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        assert!(w.contains("already has a crew running, led by planner"), "{w}");
        assert_eq!(count(&app), before, "nothing started from the setup");
        // Chosen: it joins, and the project keeps its lead.
        let (o, w) = app.start_new_crew_from_page(&run, &again, &m(&[("Codex", "late")]), true);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        let (o, w) = app.start_team_from_page(&run, "web", &shown, true);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert_eq!(count(&app), before + 2);
        let f = std::fs::canonicalize(&here).map(|f| plain_path(&f)).unwrap();
        let lead = app.engine.ws.lead_of(&f).and_then(|k| app.engine.ws.by_key(k)).map(|e| e.name());
        assert_eq!(lead.as_deref(), Some("planner"), "the project keeps its lead");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A folder that is not there is made only when the person asked for it
    /// and pressed Start, and only once everything else is right. A new
    /// project named N is the projects folder plus N, made the same way.
    #[test]
    fn a_missing_folder_is_made_only_on_start_and_a_new_project_goes_in_the_projects_folder() {
        let base = std::env::temp_dir().join(format!("lillignode-app-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut app = app_with_claude_agents(1);
        app.config.page_can_start = true;
        let run = app.engine.run().to_string();
        let m =
            |v: &[(&str, &str)]| v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
        let made = base.join("one").join("work");
        let at = |typed: &std::path::Path| Place::Folder { typed: typed.display().to_string(), create: true };
        // Something else wrong: nothing is made.
        let (o, w) = app.start_crew_at_from_page(&run, &at(&made), &m(&[("Codex", "a\"b")]), false);
        assert_eq!(o, TypedOutcome::Refused, "{w}");
        assert!(!base.join("one").exists(), "nothing made when the start is refused: {w}");
        if cfg!(windows) {
            let (o, w) = app.start_crew_at_from_page(
                &run,
                &at(std::path::Path::new(r"C:\Windows\lillignode-never-made")),
                &m(&[("Codex", "x")]),
                false,
            );
            assert_eq!(o, TypedOutcome::Refused, "{w}");
            assert!(!std::path::Path::new(r"C:\Windows\lillignode-never-made").exists());
        }
        // Asked for, and everything right: made, and the crew starts in it.
        let (o, w) = app.start_crew_at_from_page(&run, &at(&made), &m(&[("Codex", "maker")]), false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(made.is_dir(), "made on Start");
        assert!(w.contains("(a new folder)"), "said: {w}");

        // A new project: the projects folder (made too, if it is not there) plus its name.
        let home = base.join("Lillignode");
        app.config.projects_folder = Some(home.clone());
        let project = |n: &str| Place::Project(n.to_string());
        for bad in ["", "..", "a/b", r"a\b", "con", "x:", "trailing."] {
            let (o, w) = app.start_crew_at_from_page(&run, &project(bad), &m(&[("Codex", "p")]), false);
            assert_eq!(o, TypedOutcome::Refused, "{bad}: {w}");
        }
        assert!(!home.exists(), "nothing made for a name refused");
        let (o, w) = app.start_crew_at_from_page(&run, &project("Shop"), &m(&[("Codex", "shopper")]), false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(home.join("Shop").is_dir());
        let shopper = app.engine.ws.entries().iter().find(|e| e.name() == "shopper").unwrap();
        assert!(shopper.saved.folder.ends_with("Shop"), "{:?}", shopper.saved.folder);
        // A project whose folder is already there is not made again over it; on Windows,
        // where a folder's name is the same in any case, not by another case either.
        let names: &[&str] = if cfg!(windows) { &["Shop", "shop"] } else { &["Shop"] };
        for name in names {
            let (o, w) = app.start_crew_at_from_page(&run, &project(name), &m(&[("Codex", "again")]), false);
            assert_eq!(o, TypedOutcome::Refused, "{name}: {w}");
            assert!(w.contains("already a folder"), "{w}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_a_folder_made_empty_in_this_start_is_trusted_for_claude_code_and_the_switch_turns_it_off() {
        let base = std::env::temp_dir().join(format!("lillignode-app-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("had")).unwrap();
        let mut app = app_with_claude_agents(1);
        app.config.page_can_start = true;
        app.config.projects_folder = Some(base.join("Lillignode"));
        assert!(app.config.trust_new_folders, "on unless the person turns it off");
        let run = app.engine.run().to_string();
        let m =
            |v: &[(&str, &str)]| v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
        let key_of =
            |app: &App<Fake>, n: &str| app.engine.ws.entries().iter().find(|e| e.name() == n).unwrap().key();
        // A new project: made empty now, so Claude Code's trust question for it is answered, and said so.
        let (o, w) = app.start_crew_at_from_page(
            &run,
            &Place::Project("fresh".into()),
            &m(&[("Claude Code", "cc1"), ("Codex", "cx1")]),
            false,
        );
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(w.starts_with("Started cc1 and cx1 in fresh (a new folder)."), "one short line: {w}");
        assert!(app.engine.trusting(key_of(&app, "cc1")));
        assert!(!app.engine.trusting(key_of(&app, "cx1")), "only Claude Code's question");
        // A folder that was already there: never.
        let had = Place::Folder { typed: base.join("had").display().to_string(), create: false };
        let (o, w) = app.start_crew_at_from_page(&run, &had, &m(&[("Claude Code", "cc2")]), false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(!w.contains("Trusts"), "{w}");
        assert!(!app.engine.trusting(key_of(&app, "cc2")));
        // The switch off: a new folder is asked about on its card like any other, and it is kept.
        let state = base.join("state");
        std::fs::create_dir_all(&state).unwrap();
        app.board_folder = Some(state.clone());
        let (o, w) = app.trust_new_folders_from_page(&run, false);
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(!crate::config::load(&state).0.trust_new_folders, "kept in the settings file");
        let (o, w) = app.start_crew_at_from_page(
            &run,
            &Place::Project("fresh-2".into()),
            &m(&[("Claude Code", "cc3")]),
            false,
        );
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert!(!w.contains("Trusts"), "{w}");
        assert!(!app.engine.trusting(key_of(&app, "cc3")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_new_crew_from_the_page_is_checked_whole_before_anything_starts() {
        let folder = std::env::temp_dir().join(format!("lillignode-app-newcrew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = app_with_claude_agents(1);
        let run = app.engine.run().to_string();
        let f = folder.display().to_string();
        let m =
            |v: &[(&str, &str)]| v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
        let two = m(&[("Claude Code", "planner"), ("Claude Code", "writer")]);
        app.config.page_can_start = false; // on by default since 0.4: off here, to see it refused
        let (outcome, words) = app.start_new_crew_from_page(&run, &f, &two, false);
        assert!(outcome == TypedOutcome::Refused && words.contains("cannot start crews"), "{words}");
        app.config.page_can_start = true;
        let refused = |app: &mut App<_>, folder: &str, members: &[(String, String)], says: &str| {
            let before = app.engine.ws.entries().len();
            let (outcome, words) = app.start_new_crew_from_page(&run, folder, members, false);
            assert_eq!(outcome, TypedOutcome::Refused, "{words}");
            assert!(words.contains(says) && words.ends_with("Nothing was started."), "{says}: {words}");
            assert_eq!(app.engine.ws.entries().len(), before, "nothing started: {words}");
        };
        refused(&mut app, "", &two, "Say which folder");
        refused(&mut app, "relative\\path", &two, "is not a full path");
        // A folder that is not there is offered, not refused: nothing is made until the person says so.
        let gone = folder.join("gone");
        let (outcome, words) = app.start_new_crew_from_page(&run, &gone.display().to_string(), &two, false);
        assert_eq!(outcome, TypedOutcome::Ask, "{words}");
        assert_eq!(
            words,
            format!("There is no folder {}. Create it?", crate::agent_settings::shown_path(&gone))
        );
        assert!(!gone.exists(), "nothing made before the person says so");
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
        let held = "a home folder, a folder that holds one, or a system folder";
        refused(&mut app, &home.to_string_lossy(), &two, held);
        // "~" is the home folder, as the page writes it: refused as the home folder, and looked for under it.
        refused(&mut app, "~", &two, held);
        let (outcome, words) = app.start_new_crew_from_page(
            &run,
            &format!("~{}no-such-folder-here", std::path::MAIN_SEPARATOR),
            &two,
            false,
        );
        assert!(outcome == TypedOutcome::Ask && words.starts_with("There is no folder"), "{words}");
        if cfg!(windows) {
            // The home folder by another spelling, the folder that holds every home folder,
            // a drive's root, a system folder, and network or device paths (never touched).
            let h = home.to_string_lossy().to_string();
            refused(&mut app, &format!(r"{h}\."), &two, held);
            refused(&mut app, &format!(r"{h}\AppData\.."), &two, held);
            refused(&mut app, r"C:\Users", &two, held);
            refused(&mut app, r"C:\", &two, held);
            refused(&mut app, r"C:\Windows", &two, held);
            refused(&mut app, r"\\server\share\x", &two, "not a full path on a drive of this computer");
            refused(&mut app, r"\\?\C:\x", &two, "not a full path on a drive of this computer");
        }
        // A letter that only looks like a.
        refused(&mut app, &f, &m(&[("Codex", "pl\u{430}nner")]), "a character a name cannot have");
        refused(&mut app, &f, &m(&[("calc.exe", "x")]), "is not an agent Lillignode knows");
        refused(&mut app, &f, &m(&[("Codex", "a\"b")]), "a character a name cannot have");
        refused(&mut app, &f, &m(&[("Codex", "--seat")]), "must start with a letter or a digit");
        refused(&mut app, &f, &m(&[("Codex", " ")]), "Every agent needs a name.");
        refused(&mut app, &f, &m(&[("Codex", "same"), ("Claude Code", "Same")]), "Two agents are named");
        refused(&mut app, &f, &[], "1 to 12 agents");
        // Two of one kind, each its own name, the first the lead.
        let (outcome, words) = app.start_new_crew_from_page(&run, &f, &two, false);
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        let names: Vec<String> = app.engine.ws.entries().iter().map(|e| e.name()).collect();
        assert!(names.contains(&"planner".to_string()) && names.contains(&"writer".to_string()), "{names:?}");
        let lead = app.engine.ws.lead().and_then(|k| app.engine.ws.by_key(k)).map(|e| e.name());
        assert_eq!(lead.as_deref(), Some("planner"));
        let named = folder.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(
            words,
            format!("Started planner and writer in {named}."),
            "one short line, the folder once"
        );

        // A second crew, in another folder, has its own lead; the first crew's lead stays.
        let other = folder.join("second");
        std::fs::create_dir_all(&other).unwrap();
        let (outcome, words) = app.start_new_crew_from_page(
            &run,
            &other.display().to_string(),
            &m(&[("Codex", "scout"), ("Claude Code", "aide")]),
            false,
        );
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        let leads: Vec<String> =
            app.engine.ws.leads().iter().filter_map(|k| app.engine.ws.by_key(*k)).map(|e| e.name()).collect();
        assert!(leads.contains(&"planner".to_string()) && leads.contains(&"scout".to_string()), "{leads:?}");
        assert_eq!(app.engine.ws.lead(), None, "two crews: no single workspace lead");
        // "lead" in a hand-off means the sender's crew's lead.
        assert!(app.engine.lead_meant("lead", Some("aide")).starts_with("scout ("));
        assert!(app.engine.lead_meant("lead", Some("writer")).starts_with("planner ("));
        assert_eq!(app.engine.lead_meant("writer", None), "writer");
        // Saved and read again, both leads are kept.
        let saved = app.engine.ws.to_saved();
        assert_eq!(saved.other["leads"].as_array().map(Vec::len), Some(2), "{:?}", saved.other);

        // Adding to that running crew: one agent, its own name, as a helper of the one it is added to.
        let add = |app: &mut App<_>, beside: u64, members: &[(String, String)], helper: bool| {
            app.add_to_crew_from_page(&run, beside, members, helper, if helper { "Advise." } else { "" })
        };
        // Beside the writer: its crew, in its folder.
        let writer = app.engine.ws.entries().iter().find(|e| e.name() == "writer").unwrap().key().number();
        let before = app.engine.ws.entries().len();
        let (outcome, words) = add(&mut app, 9999, &m(&[("Codex", "docs")]), true);
        assert!(outcome == TypedOutcome::Refused && words.contains("no longer running"), "{words}");
        let (outcome, words) = add(&mut app, writer, &m(&[("Codex", "writer")]), false);
        assert!(outcome == TypedOutcome::Refused && words.contains("already named"), "{words}");
        let (outcome, words) = add(&mut app, writer, &two, false);
        assert!(outcome == TypedOutcome::Refused && words.contains("one agent at a time"), "{words}");
        assert_eq!(app.engine.ws.entries().len(), before, "nothing started");
        let (outcome, words) = add(&mut app, writer, &m(&[("Claude Code", "docs")]), true);
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        assert!(words.contains("as a helper of writer"), "{words}");
        let docs = app.engine.ws.entries().iter().find(|e| e.name() == "docs").unwrap();
        assert_eq!(
            docs.saved.other.get(crate::workspace::HELPER_OF).and_then(|v| v.as_str()),
            Some("writer")
        );
        assert_eq!(docs.instructions(), Some("Advise."));
        // A setup saved from them keeps both.
        let kept = app.engine.team_of_open("x").agents.into_iter().find(|a| a.name == "docs").unwrap();
        assert_eq!(
            (kept.helper_of.as_deref(), kept.instructions.as_deref()),
            (Some("writer"), Some("Advise."))
        );
        let docs = docs.key().number();
        let (outcome, words) = add(&mut app, docs, &m(&[("Codex", "more")]), true);
        assert!(outcome == TypedOutcome::Refused && words.contains("docs is a helper of writer"), "{words}");
        let docs_folder =
            &app.engine.ws.entries().iter().find(|e| e.name() == "docs").unwrap().saved.folder.clone();
        let lead = app.engine.ws.lead_of(docs_folder).and_then(|k| app.engine.ws.by_key(k)).map(|e| e.name());
        assert_eq!(lead.as_deref(), Some("planner"), "the lead does not change");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_crew_is_saved_as_a_setup_then_renamed_and_edited_from_the_page() {
        let folder = std::env::temp_dir().join(format!("lillignode-app-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = app_with_claude_agents(2);
        app.board_folder = Some(folder.clone());
        let run = app.engine.run().to_string();
        let first = app.engine.ws.entries()[0].key();
        app.engine.ws.toggle_lead(first);
        let beside = Some(first.number());
        let ask = |action: &str, name: &str| crate::page::SetupAsk {
            action: action.into(),
            name: name.into(),
            ..Default::default()
        };
        app.config.page_can_start = false; // on by default since 0.4: off here, to see it refused
        let (outcome, words) = app.setup_from_page(&run, &ask("save", "Checkout crew"), beside);
        assert!(outcome == TypedOutcome::Refused && words.contains("cannot save setups"), "{words}");
        app.config.page_can_start = true;
        let (outcome, words) = app.setup_from_page(&run, &ask("save", "Checkout crew"), beside);
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        let saved = crate::teams::read(Some(&folder)).unwrap();
        assert_eq!(saved[0].lead.as_deref(), Some(app.engine.ws.entries()[0].saved.name.as_str()));
        // Never over another of the same name.
        let (outcome, words) = app.setup_from_page(&run, &ask("save", "checkout CREW"), beside);
        assert!(outcome == TypedOutcome::Refused && words.contains("already a setup"), "{words}");
        // Undo takes it back.
        let (outcome, _) = app.setup_from_page(&run, &ask("remove", "Checkout crew"), None);
        assert_eq!(outcome, TypedOutcome::Sent);
        assert!(crate::teams::read(Some(&folder)).unwrap().is_empty());
        // Saved again, then renamed and edited: one agent kept, no lead, a first message each run.
        app.setup_from_page(&run, &ask("save", "Checkout crew"), beside);
        let kept = saved[0].agents[0].name.clone();
        let edit = crate::page::SetupAsk {
            action: "update".into(),
            name: "Checkout crew".into(),
            new_name: "Shop".into(),
            keep: vec![kept.clone()],
            lead: String::new(),
            first_message: true,
        };
        let (outcome, words) = app.setup_from_page(&run, &edit, None);
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        let now = crate::teams::read(Some(&folder)).unwrap();
        assert_eq!(now.len(), 1);
        assert_eq!(
            (now[0].name.as_str(), now[0].agents.len(), now[0].lead.clone(), now[0].first_message),
            ("Shop", 1, None, true)
        );
        // A lead that is not one of its agents, or keeping none, is refused.
        let bad = crate::page::SetupAsk { lead: "nobody".into(), name: "Shop".into(), ..edit.clone() };
        assert_eq!(app.setup_from_page(&run, &bad, None).0, TypedOutcome::Refused);
        let none = crate::page::SetupAsk { keep: vec![], name: "Shop".into(), ..edit };
        assert_eq!(app.setup_from_page(&run, &none, None).0, TypedOutcome::Refused);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_team_is_started_from_the_page_only_when_the_settings_allow_it() {
        let folder = std::env::temp_dir().join(format!("lillignode-app-teams-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = app_with_claude_agents(1);
        app.board_folder = Some(folder.clone());
        crate::teams::save(Some(&folder), app.engine.team_of_open("web")).unwrap();
        let run = app.engine.run().to_string();
        let shown = crate::teams::digest(&crate::teams::read(Some(&folder)).unwrap()[0]);
        app.config.page_can_start = false; // on by default since 0.4: off here, to see it refused
        let (outcome, words) = app.start_team_from_page(&run, "web", &shown, true);
        assert!(
            outcome == TypedOutcome::Refused && words == "This page cannot start teams. Nothing was started."
        );
        app.config.page_can_start = true;
        let (outcome, words) = app.start_team_from_page("0", "web", &shown, true);
        assert!(outcome == TypedOutcome::Refused && words.contains("started again"), "{words}");
        let (outcome, words) = app.start_team_from_page(&run, "nope", &shown, true);
        assert!(outcome == TypedOutcome::Refused && words.contains("no team called \"nope\""), "{words}");
        // Shown one way, changed since: nothing is started.
        let (outcome, words) = app.start_team_from_page(&run, "web", "0000000000000000", true);
        assert!(
            outcome == TypedOutcome::Refused && words.contains("has changed since it was shown"),
            "{words}"
        );
        // Whatever Lillignode's window is showing, the page's action is done, and
        // the window is left as it was: its typing, its report, its question.
        for mode in [Mode::TeamName("we".into()), Mode::StatusReport, Mode::Menu, Mode::History] {
            app.mode = mode;
            let (outcome, words) = app.start_team_from_page(&run, "web", &shown, true);
            assert!(outcome == TypedOutcome::Sent && words.contains("Already open"), "{words}");
            assert!(!words.contains("Lillignode's window"), "{words}");
        }
        assert!(matches!(&app.mode, Mode::History), "the window is left as it was");
        app.mode = Mode::TeamName("we".into());
        let _ = app.start_team_from_page(&run, "web", &shown, true);
        assert!(matches!(&app.mode, Mode::TeamName(typed) if typed == "we"), "the typing is left as it was");
        app.mode = Mode::Normal;
        let (outcome, words) = app.start_team_from_page(&run, "web", &shown, true);
        assert!(outcome == TypedOutcome::Sent && words.contains("Already open"), "{words}");
        assert!(
            app.notice.as_deref().unwrap().starts_with("From the page: Started nothing"),
            "{:?}",
            app.notice
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_team_started_from_the_page_leaves_the_agent_in_front_and_two_alike_are_matched_one_to_one() {
        let folder = std::env::temp_dir().join(format!("lillignode-app-teams-alike-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = app_with_claude_agents(2);
        app.board_folder = Some(folder.clone());
        app.config.page_can_start = true;
        // An agent working in a folder that is there.
        std::fs::create_dir_all(folder.join("w")).unwrap();
        app.engine.ws.start_as_named("claude", folder.join("w")).unwrap();
        let a = app.engine.team_of_open("x").agents[2].clone();
        // Two alike, one of them open: one is already open, one is started.
        let team = crate::teams::Team {
            name: "pair".into(),
            agents: vec![a.clone(), a.clone()],
            lead: None,
            first_message: false,
        };
        crate::teams::save(Some(&folder), team.clone()).unwrap();
        app.act(Action::ShowTwo);
        let before = (app.engine.ws.focused().unwrap().label(), app.engine.ws.pair());
        let run = app.engine.run().to_string();
        let (outcome, words) = app.start_team_from_page(&run, "pair", &crate::teams::digest(&team), true);
        assert!(outcome == TypedOutcome::Sent, "{words}");
        assert!(
            words.contains("Started the team \"pair\": Claude Code (w).") && words.contains("Already open"),
            "{words}"
        );
        assert_eq!(app.engine.ws.entries().len(), 4);
        assert_eq!((app.engine.ws.focused().unwrap().label(), app.engine.ws.pair()), before, "nothing moved");
        // Started again: both are open now.
        let (_, words) = app.start_team_from_page(&run, "pair", &crate::teams::digest(&team), true);
        assert!(words.starts_with("Started nothing"), "{words}");
        assert_eq!(app.engine.ws.entries().len(), 4);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn t_says_a_teams_file_it_cannot_read_before_asking_for_a_name() {
        let folder = std::env::temp_dir().join(format!("lillignode-app-teams-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(crate::teams::FILE), "{ not json").unwrap();
        let mut app = app_with_claude_agents(1);
        app.board_folder = Some(folder.clone());
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        app.on_key(press(KeyCode::Char('t')));
        assert!(matches!(app.mode, Mode::Normal), "no name is asked for");
        let said = app.notice.clone().unwrap_or_default();
        assert!(
            said.contains("is not what Lillignode wrote") && said.contains("has not changed it"),
            "{said}"
        );
        assert!(said.contains("lillignode --where") && !said.contains("delete"), "{said}");
        assert_eq!(std::fs::read_to_string(folder.join(crate::teams::FILE)).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn every_question_fits_its_keys_into_a_narrow_bar() {
        // Found by the end-to-end run: with four agents the quit question
        // was cut off before "y / n".
        let (mut app, _) = app_with_agent();
        for i in 0..6 {
            app.engine
                .ws
                .start_as_named("cmd", std::env::temp_dir().join(format!("a-rather-long-folder-name-{i}")))
                .ok();
        }
        let narrow =
            |app: &App<Fake>| app.bar().chars().take(crate::ui::MIN_COLS as usize).collect::<String>();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(narrow(&app).contains("? y / n"), "{}", narrow(&app));
        app.on_key(press(KeyCode::Char('n')));
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('x')));
        assert!(narrow(&app).contains("? y / n"), "{}", narrow(&app));
        app.on_key(press(KeyCode::Char('n')));
        app.on_paste("a\nb".into());
        assert!(narrow(&app).contains("? y / n"), "{}", narrow(&app));
    }

    #[test]
    fn a_single_line_paste_needs_no_question_and_a_paste_cannot_answer_one() {
        let (mut app, sent) = app_with_agent();
        app.on_paste("just text".into());
        assert_eq!(*sent.borrow(), vec!["just text".to_string()]);

        // "y" arriving as a paste must not confirm a quit.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::Quit(_))));
        app.on_paste("y".into());
        assert!(!app.engine.closing());
        assert!(matches!(app.mode, Mode::Confirm(Confirm::Quit(_))));
    }

    /// The page's button: everything stops and Lillignode closes with nothing
    /// more asked, whatever question is open in the terminal; not for a page
    /// of an earlier run, and not where the setting is off.
    #[test]
    fn the_page_turns_lillignode_off() {
        let (mut app, _sent) = app_with_agent();
        let run = app.engine.run().to_string();
        let (o, w) = app.turn_off_from_page("another run");
        assert!(
            o == TypedOutcome::Refused && w.contains("Nothing was stopped") && !app.engine.closing(),
            "{w}"
        );
        app.config.page_can_turn_off = false;
        assert_eq!(app.turn_off_from_page(&run).0, TypedOutcome::Refused);
        assert!(!app.engine.closing());
        app.config.page_can_turn_off = true;
        // Shift+Q asks too where no agent would go on by itself, since one is at work.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('Q')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::Quit(_))));
        app.on_key(press(KeyCode::Char('n')));
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::Quit(_))));
        assert_eq!(app.turn_off_from_page(&run).0, TypedOutcome::Sent);
        assert!(app.engine.closing() && app.engine.stops_everything_on_quit());
    }

    #[test]
    fn history_scrolls_and_any_other_key_returns_without_reaching_the_agent() {
        let (mut app, sent) = app_with_agent();
        let lines: String = (1..=30).map(|i| format!("line {i}\r\n")).collect();
        output(&mut app, lines.as_bytes());

        app.on_key(KeyEvent::new(KeyCode::PageUp, KeyModifiers::SHIFT));
        assert!(matches!(app.mode, Mode::History));
        assert!(app.bar().starts_with("HISTORY of cmd"), "{}", app.bar());
        assert!(app.engine.ws.focused().unwrap().term.scrolled_back() > 0);

        app.on_key(press(KeyCode::Home));
        assert_eq!(app.engine.ws.focused().unwrap().term.screen().rows(0, 40).next().unwrap(), "line 1");

        app.on_key(press(KeyCode::Char('z')));
        assert!(matches!(app.mode, Mode::Normal));
        assert_eq!(app.engine.ws.focused().unwrap().term.scrolled_back(), 0);
        assert!(sent.borrow().is_empty(), "the key that left history must not be typed into the agent");
    }

    #[test]
    fn scrolling_says_plainly_when_there_is_no_history_and_why() {
        let (mut app, _) = app_with_agent();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::PageUp));
        assert_eq!(
            app.notice.as_deref(),
            Some(&*format!("Nothing has scrolled off {}'s screen yet.", app.focused_label()))
        );
        assert!(matches!(app.mode, Mode::Normal));

        output(&mut app, b"\x1b[?1049h");
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::PageUp));
        let notice = app.notice.clone().unwrap();
        assert!(notice.contains("full-screen display"), "{notice}");
        assert!(notice.contains("Scroll with the agent's own keys"), "{notice}");
        assert!(notice.contains("mouse wheel is not passed"), "{notice}");
    }
    #[test]
    fn s_shows_the_status_report_and_the_next_key_only_closes_it() {
        let (mut app, sent) = app_with_agent();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('s')));
        assert!(matches!(app.mode, Mode::StatusReport));
        assert!(app.bar().starts_with("STATUS REPORT  Any key: back to the agent.  Of cmd"), "{}", app.bar());
        let text = app.status_report_text();
        assert!(text.contains("Status: Unknown: no report."), "{text}");
        app.on_key(press(KeyCode::Char('z')));
        assert!(matches!(app.mode, Mode::Normal));
        assert!(sent.borrow().is_empty(), "the closing key reached the agent: {:?}", sent.borrow());
    }

    #[test]
    fn a_status_report_longer_than_its_panel_scrolls_with_the_history_keys() {
        let (mut app, sent) = app_with_agent();
        let small = Rect::new(0, 0, crate::ui::MIN_COLS, crate::ui::MIN_ROWS);
        app.set_window(small);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('s')));
        let (lines, page) = crate::ui::report_view(&app.status_report_text(), small).unwrap();
        assert!(lines.len() > page, "the test needs a report that does not fit");
        assert!(
            app.bar().starts_with(
                "STATUS REPORT  Any other key: back to the agent   PgUp PgDn Up Down Home scroll.  Of cmd"
            ),
            "{}",
            app.bar()
        );
        let foot = |app: &App<Fake>| screen(app, small.width, small.height)[8].trim().to_string();
        assert_eq!(foot(&app), format!("│  lines 1 to {page} of {}", lines.len()));

        app.on_key(press(KeyCode::Down));
        assert_eq!(app.report_top, 1);
        app.on_key(press(KeyCode::PageDown));
        assert_eq!(app.report_top, (1 + page).min(lines.len() - page));
        for _ in 0..lines.len() {
            app.on_key(press(KeyCode::PageDown));
        }
        assert_eq!(app.report_top, lines.len() - page, "it stops at the last page");
        assert!(foot(&app).ends_with(&format!("to {n} of {n}", n = lines.len())), "{}", foot(&app));
        app.on_key(press(KeyCode::Up));
        assert_eq!(app.report_top, lines.len() - page - 1);
        app.on_key(press(KeyCode::Home));
        assert_eq!(app.report_top, 0);
        app.on_key(press(KeyCode::PageUp));
        assert_eq!(app.report_top, 0, "it stops at the top");
        assert!(matches!(app.mode, Mode::StatusReport), "scroll keys never close it");

        // Any other key closes it and goes nowhere; opened again, it starts at the top.
        app.on_key(press(KeyCode::PageDown));
        app.on_key(press(KeyCode::End));
        assert!(matches!(app.mode, Mode::Normal));
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('s')));
        assert_eq!(app.report_top, 0);

        // A report that fits: any key closes it, the scroll keys too, as the
        // bar says.
        app.set_window(Rect::new(0, 0, 200, 80));
        assert!(app.bar().starts_with("STATUS REPORT  Any key: back to the agent.  Of cmd"), "{}", app.bar());
        app.on_key(press(KeyCode::PageDown));
        assert!(matches!(app.mode, Mode::Normal));
        assert!(sent.borrow().is_empty(), "the closing key reached the agent");
    }

    #[test]
    fn s_with_no_agent_says_so() {
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 5, cols: 40 },
            Err("tests save nothing".into()),
            std::env::temp_dir(),
            Config::default(),
            None,
        );
        app.on_key(press(KeyCode::Char('s')));
        assert!(matches!(app.mode, Mode::Normal));
        assert_eq!(app.notice.as_deref(), Some("There is no agent to show a status report for."));
    }

    #[test]
    fn the_status_report_shows_a_long_report_cut_and_says_how_it_was_read() {
        let (mut app, _) = app_with_agent();
        app.engine.ws.start_as_named("claude", std::env::temp_dir()).unwrap();
        let report =
            format!("\x1b]7501;?\x07\x1b]7501;state=working:app=claude-code:msg={}\x07", "QUJD".repeat(600));
        app.on_agent_event(AgentEvent::Output(AgentId(2), report.into_bytes()));
        let text = app.status_report_text();
        assert!(text.starts_with("Status report for Claude Code"), "{text}");
        assert!(text.contains("Status: Working. The sidebar shows it as Working."), "{text}");
        // The trace comes before cost.
        let trace = text.find("Lillignode answered yes.").unwrap();
        let cost = text
            .find(
                "
Cost",
            )
            .unwrap_or(text.len());
        assert!(trace < cost, "{text}");
        assert!(text.contains("Lillignode answered yes."), "{text}");
        assert!(text.contains("more characters)"), "{text}");
        assert!(text.contains("Read as: Working, with the message \"ABCABC"), "{text}");
    }

    /// An app with `n` Claude Code agents, ids 1 to n, in folders a, b, c.
    /// Each has asked the status question, so its reports are used.
    fn app_with_claude_agents(n: u8) -> App<Fake> {
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 5, cols: 40 },
            Err("tests save nothing".into()),
            std::env::temp_dir(),
            Config::default(),
            None,
        );
        app.status_off_switch = None;
        app.newer_pty_missing = false;
        for i in 0..n {
            let folder = std::env::temp_dir().join(char::from(b'a' + i).to_string());
            app.engine.ws.start_as_named("claude", folder).unwrap();
            report(&mut app, u32::from(i) + 1, "?");
        }
        app
    }

    fn report(app: &mut App<Fake>, id: u32, body: &str) {
        app.on_agent_event(AgentEvent::Output(AgentId(id), format!("\x1b]7501;{body}\x07").into_bytes()));
    }

    const PERMISSION: &str = "state=blocked:app=claude-code:kind=permission";

    #[test]
    fn a_sidebar_too_short_for_every_agent_says_how_many_are_where_and_who_needs_you() {
        let mut app = app_with_claude_agents(6);
        for id in 1..=6 {
            report(&mut app, id, "state=idle:app=claude-code");
        }
        report(&mut app, 1, PERMISSION);
        let side = |app: &App<Fake>| -> Vec<String> {
            screen(app, crate::ui::MIN_COLS, crate::ui::MIN_ROWS)
                .iter()
                .take(9)
                .map(|r| r.chars().take(27).collect::<String>().trim_end().to_string())
                .collect()
        };
        // The last one started, f, is in front, at the foot: a is hidden
        // above and needs you, so it is named.
        let rows = side(&app);
        assert_eq!(rows[0], " Lillignode  1 NEEDS YOU");
        assert_eq!(rows[1], " 3 more above");
        assert_eq!(rows[2], "  Claude Code (a) NEEDS YOU");
        assert!(rows[7].starts_with(">/\\z Claude Code"), "{rows:#?}");
        assert_eq!(rows[8], "  f  Idle");
        // Tab round to a: the list follows it, and says what is below.
        app.engine.ws.focus_next();
        let rows = side(&app);
        assert!(rows[1].starts_with(">/\\! Claude Code"), "{rows:#?}");
        assert_eq!(rows[7], " 3 more below");
        assert_eq!(rows[8], "", "nothing below the pointer: nobody hidden needs you");
        // Next, and next: the list does not move while the front is on screen.
        app.engine.ws.focus_next();
        app.engine.ws.focus_next();
        assert_eq!(side(&app)[1], " /\\! Claude Code", "a is still the first row shown");
        // A window with room for all: no pointer.
        let all = screen(&app, 100, 20);
        assert!(!all.iter().any(|r| r.contains("more above") || r.contains("more below")), "{all:#?}");
    }

    #[test]
    fn an_agent_behind_that_needs_you_is_named_with_the_keys_to_reach_it() {
        let mut app = app_with_claude_agents(3);
        // The last one started is in front: c. Go round to a.
        app.engine.ws.focus_next();
        assert_eq!(app.engine.ws.focused().unwrap().label(), "Claude Code (a)");
        assert_eq!(app.needs_you_notice(), None);
        report(&mut app, 3, PERMISSION);
        assert_eq!(
            app.needs_you_notice().as_deref(),
            Some("Claude Code (c) needs you: permission. Ctrl+Q then Tab 2 times to go to it.")
        );
        assert_eq!(app.needs_you_count(), 1);
        // An ordinary notice cannot replace it, and comes after it.
        app.notice = Some("Started something.".into());
        let shown = app.notice_text().unwrap();
        assert!(shown.starts_with("Claude Code (c) needs you"), "{shown}");
        assert!(shown.ends_with("Started something."), "{shown}");

        report(&mut app, 2, "state=blocked:app=claude-code");
        assert_eq!(
            app.needs_you_notice().as_deref(),
            Some("2 agents need you: Claude Code (b), Claude Code (c). Ctrl+Q then Tab to go through them.")
        );
        // In front, b has its block; the notice names only the others.
        app.engine.ws.focus_next();
        assert_eq!(
            app.needs_you_notice().as_deref(),
            Some("Claude Code (c) needs you: permission. Ctrl+Q then Tab to go to it.")
        );
        assert_eq!(app.needs_you_count(), 2, "the heading counts the one in front too");
        // It clears only when the agent says so, not on a key press.
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(app.needs_you_count(), 2);
        report(&mut app, 3, "state=working:app=claude-code");
        report(&mut app, 2, "state=working:app=claude-code");
        assert_eq!(app.needs_you_notice(), None);
        assert_eq!(app.notice_text().as_deref(), Some("Started something."));
    }

    #[test]
    fn the_bell_rings_once_per_change_into_needs_you_and_can_be_switched_off() {
        let mut app = app_with_claude_agents(2);
        assert!(!app.after_events());
        report(&mut app, 1, PERMISSION);
        assert!(app.after_events());
        assert!(!app.after_events(), "once, not on every redraw");
        report(&mut app, 1, "state=blocked:app=claude-code:kind=question");
        assert!(!app.after_events(), "still waiting: no new bell");
        report(&mut app, 2, PERMISSION);
        assert!(app.after_events(), "a second agent rings its own");

        app.config.bell = false;
        report(&mut app, 1, "state=working:app=claude-code");
        report(&mut app, 1, PERMISSION);
        assert!(!app.after_events());
    }

    #[test]
    fn a_usage_limit_rings_no_bell_says_what_to_do_and_its_notice_goes_when_it_ends() {
        let mut app = app_with_claude_agents(2);
        let soon =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 7500;
        report(&mut app, 1, &format!("state=blocked:app=claude-code:limit=usage:resets={soon}"));
        assert!(!app.after_events(), "no bell: it waits on time, not on you");
        let said = app.notice.clone().unwrap_or_default();
        assert!(
            said.starts_with("Claude Code (a) says it has reached a usage limit and cannot work until it resets (resets in 2 h 5 min).")
                && said.contains("Wait for it, or switch it to another account or plan."),
            "{said}"
        );
        assert_eq!(app.needs_you_count(), 0);
        // No time given now: said again, so nothing stale stays up.
        report(&mut app, 1, "state=blocked:app=claude-code:limit=usage");
        app.after_events();
        assert!(
            app.notice.clone().unwrap_or_default().contains("(reset time not given)"),
            "{:?}",
            app.notice
        );
        // Another agent's notice is not taken down by this one's end.
        report(&mut app, 1, "state=idle:app=claude-code");
        app.after_events();
        assert_eq!(app.notice, None, "its end takes the notice down");
        app.notice = Some("something else".into());
        report(&mut app, 1, "state=blocked:app=claude-code:limit=usage");
        app.after_events();
        app.notice = Some("something else".into());
        report(&mut app, 1, "state=idle:app=claude-code");
        app.after_events();
        assert_eq!(app.notice.as_deref(), Some("something else"), "a later notice is left");
    }

    #[test]
    fn quit_asks_only_while_an_agent_may_be_mid_request_and_names_only_those() {
        let mut app = app_with_claude_agents(2);
        report(&mut app, 1, "state=done:app=claude-code");
        report(&mut app, 2, "state=working:app=claude-code");
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::Quit(_))));
        let bar = app.bar();
        assert!(bar.starts_with("Quit and stop 2 running agents? y / n"), "{bar}");
        assert!(bar.contains("Not finished or not known: Claude Code (b) (Working)."), "{bar}");
        assert!(!bar.contains("Claude Code (a)"), "{bar}");
        app.on_key(press(KeyCode::Char('n')));
        assert!(!app.engine.closing());

        // Done, Idle and Error: nothing is in progress, so it quits at once.
        report(&mut app, 2, "state=error:app=claude-code");
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(app.engine.closing());
    }

    #[test]
    fn quit_always_asks_for_starting_unknown_needs_you_and_other_agents() {
        for body in [None, Some("state=pondering:app=claude-code"), Some(PERMISSION)] {
            let mut app = app_with_claude_agents(1);
            if let Some(body) = body {
                report(&mut app, 1, body);
            }
            app.on_key(press(KeyCode::F(12)));
            app.on_key(press(KeyCode::Char('q')));
            assert!(matches!(app.mode, Mode::Confirm(Confirm::Quit(_))), "{body:?}");
        }
        let (mut app, _) = app_with_agent();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(app.bar().contains("(Unknown: no report)"), "{}", app.bar());
    }

    #[test]
    fn the_unknown_notice_is_given_once_and_names_the_cause_it_can_see() {
        let mut app = app_with_claude_agents(2);
        app.notice = None;
        report(&mut app, 1, "state=pondering:app=claude-code");
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert!(
            notice.starts_with(
                "Status shows Unknown: Claude Code sent a status Lillignode does not understand"
            ),
            "{notice}"
        );
        assert!(notice.contains("Agents work as before; nothing was changed."), "{notice}");
        assert!(notice.ends_with("Look for a newer Lillignode."), "{notice}");
        app.notice = Some("later".into());
        report(&mut app, 2, "state=pondering:app=claude-code");
        app.after_events();
        assert_eq!(app.notice.as_deref(), Some("later"), "once per run");

        // It never replaces a message already up, which may be a failure.
        let mut app = app_with_claude_agents(1);
        app.notice = Some("Could not save your workspace (disk full).".into());
        report(&mut app, 1, "state=pondering:app=claude-code");
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Status shows Unknown: Claude Code sent a status"), "{notice}");
        assert!(notice.ends_with("Could not save your workspace (disk full)."), "{notice}");

        // A withdrawal is about one agent, not about the reporting.
        let mut app = app_with_claude_agents(1);
        app.notice = None;
        report(&mut app, 1, "state=clear");
        app.after_events();
        assert_eq!(app.notice, None);

        // Causes Lillignode can see for itself come first.
        let mut app = app_with_claude_agents(0);
        app.newer_pty_missing = true;
        let text = app.unknown_notice(&status::CLAUDE_CODE, status::Why::NoReport);
        assert!(text.contains("conpty.dll and OpenConsole.exe are not beside lillignode.exe"), "{text}");
        assert!(
            text.ends_with(r"Nothing was changed. Run scripts\package-windows.ps1 -BesideBuild."),
            "{text}"
        );
        app.status_off_switch = Some("1".into());
        let text = app.unknown_notice(&status::CLAUDE_CODE, status::Why::NoReport);
        assert!(
            text.starts_with("Status shows Unknown: CLAUDE_CODE_DISABLE_TERMINAL_TITLE is set here."),
            "{text}"
        );
        app.status_off_switch = None;
        app.newer_pty_missing = false;
        let text = app.unknown_notice(&status::CLAUDE_CODE, status::Why::NotAsked);
        assert!(text.starts_with("Status shows Unknown: Claude Code is not reporting it."), "{text}");
    }

    /// Found in a check by hand: Claude Code sat at its folder trust
    /// question past the deadline, then reported Idle, and the notice
    /// saying it was not reporting stayed for the rest of the run.
    #[test]
    fn an_unknown_notice_that_stops_being_true_is_taken_back() {
        let mut app = app_with_claude_agents(1);
        app.notice = None;
        app.engine.ws.tick(Instant::now() + status::STARTING_DEADLINE);
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Status shows Unknown: Claude Code is not reporting it."), "{notice}");
        // Still true: it stays.
        app.after_events();
        assert_eq!(app.notice.as_deref(), Some(notice.as_str()));
        // It reports after all: the warning goes.
        report(&mut app, 1, "state=idle:app=claude-code");
        app.after_events();
        assert_eq!(app.notice, None);

        // Only its own words go: a notice it was joined to is left.
        let mut app = app_with_claude_agents(1);
        app.notice = Some("Could not save your workspace (disk full).".into());
        app.engine.ws.tick(Instant::now() + status::STARTING_DEADLINE);
        app.after_events();
        report(&mut app, 1, "state=idle:app=claude-code");
        app.after_events();
        assert_eq!(app.notice.as_deref(), Some("Could not save your workspace (disk full)."));

        // A later notice that replaced it is not touched.
        let mut app = app_with_claude_agents(1);
        app.notice = None;
        app.engine.ws.tick(Instant::now() + status::STARTING_DEADLINE);
        app.after_events();
        app.notice = Some("later".into());
        report(&mut app, 1, "state=idle:app=claude-code");
        app.after_events();
        assert_eq!(app.notice.as_deref(), Some("later"));

        // If the reporting fails again, it is said again.
        report(&mut app, 1, "state=pondering:app=claude-code");
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Status shows Unknown: Claude Code sent a status"), "{notice}");
    }

    /// Found in a check by hand, in a wide window: the question ran past
    /// the edge and its end was lost.
    #[test]
    fn the_quit_question_is_shortened_to_fit_and_keeps_its_keys_and_its_reason() {
        let mut app = app_with_claude_and_codex();
        report(&mut app, 1, PERMISSION);
        codex_reports(&mut app, 2, "state=working:app=codex");
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        let reason =
            "Not finished or not known: Claude Code (a) (Needs you: permission), Codex (web) (Working).";
        let fresh = " Codex (web) starts a new conversation next time.";
        let count = |s: &str| s.chars().count();
        let whole = app.bar();
        assert!(
            whole.ends_with(&format!("They come back next time you start Lillignode.{fresh}")),
            "{whole}"
        );
        let mut seen = vec![whole.clone()];
        for width in (30..=count(&whole) as u16).rev() {
            app.set_window(Rect::new(0, 0, width, 30));
            let bar = app.bar();
            // The question and its keys come first at every width.
            assert!(bar.starts_with("Quit and stop 2 running agents? y / n"), "{width}: {bar}");
            // Never cut in the middle of a sentence: it ends with a whole
            // sentence, or with the keys. In any window Lillignode draws
            // in, it fits.
            assert!(bar.ends_with('.') || bar.ends_with("y / n"), "{width}: {bar}");
            assert!(!bar.contains('…'), "{width}: {bar}");
            if width >= crate::ui::MIN_COLS {
                assert!(count(&bar) <= width as usize, "{width}: {bar}");
            }
            if bar.ends_with(fresh) && count(&bar) <= width as usize {
                // Whenever every name fits, every name is there.
                let names = bar.contains(reason);
                assert!(
                    names
                        || count(&bar.replace("Claude Code (a) (Needs you: permission) and 1 more", ""))
                            < count(&bar)
                );
            }
            if seen.last() != Some(&bar) {
                seen.push(bar);
            }
        }
        // Each step gives up one thing, in this order.
        assert_eq!(seen.len(), 7, "{seen:#?}");
        // Then that an agent starts a new conversation, whole.
        assert!(
            seen[4].ends_with("or not known: Claude Code (a) (Needs you: permission) and 1 more."),
            "{}",
            seen[4]
        );
        // Then only who needs you, by name.
        assert_eq!(seen[5], "Quit and stop 2 running agents? y / n   Needs you: Claude Code (a).");
        assert!(count(&seen[5]) <= usize::from(crate::ui::MIN_COLS), "named in the narrowest window");
        // Last, the question and its keys alone.
        assert_eq!(seen[6], "Quit and stop 2 running agents? y / n");
        assert!(seen[1].contains(&format!("{reason} They come back next time.{fresh}")), "{}", seen[1]);
        assert!(seen[2].ends_with(&format!("{reason}{fresh}")), "{}", seen[2]);
        assert!(
            seen[3].ends_with(&format!("Claude Code (a) (Needs you: permission) and 1 more.{fresh}")),
            "{}",
            seen[3]
        );
    }

    fn b64(text: &str) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in text.as_bytes().chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
            for i in 0..=chunk.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        out
    }

    #[test]
    fn a_waiting_part_is_named_in_the_notice_the_report_and_the_quit_question() {
        let mut app = app_with_claude_agents(2);
        app.notice = None;
        report(&mut app, 1, "state=done:app=claude-code");
        report(&mut app, 2, "state=idle:app=claude-code");
        // The title is the program's own text: what would draw or reorder
        // becomes spaces, and it is shown in quotes.
        let title = b64("subagent:\x1b[2J tests\u{202e}");
        report(&mut app, 1, &format!("state=blocked:kind=permission:id=sub/1:title={title}"));
        assert!(app.after_events(), "the bell rings for a part as for the program");
        assert_eq!(app.needs_you_count(), 1);
        // Its own record says Done while a part waits: the agent needs you.
        assert_eq!(app.engine.ws.entries()[0].own_status(), Some(AgentStatus::Done));
        assert_eq!(
            app.needs_you_notice().as_deref(),
            Some(
                "Claude Code (a) needs you: one of its parts is waiting (permission), \"subagent: [2J tests\", \
                 waiting since less than a minute ago. F12 then Tab to go to it."
            )
            .map(|s| s.replace("F12", &app.config.menu_keys[0].label()))
            .as_deref()
        );
        // A second, with no name: counted, and the oldest's age said.
        report(&mut app, 1, "state=blocked:id=sub/2");
        assert!(!app.after_events(), "already needing you: no second bell");
        let notice = app.needs_you_notice().unwrap();
        assert!(
            notice.starts_with(
                "Claude Code (a) needs you: 2 of its parts are waiting, the longest waiting since less than"
            ),
            "{notice}"
        );

        // Quit asks about it.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        let bar = app.bar();
        assert!(bar.contains("Not finished or not known: Claude Code (a) (Needs you)."), "{bar}");
        app.on_key(press(KeyCode::Char('n')));

        // The status report: why, the program's own status, and each part.
        app.engine.ws.focus_previous();
        let text = app.status_report_text();
        assert!(text.contains("Status: Needs you. The sidebar shows it as Needs you.\n"), "{text}");
        assert!(text.contains("Its own status: Done. 2 of its parts are waiting for you"), "{text}");
        assert!(text.contains("(2 about parts of it, such as a session or a helper agent)"), "{text}");
        let newest = text.find("  a part with no name (id sub/2): waiting for you, waiting since").unwrap();
        let older = text
            .find("  \"subagent: [2J tests\" (id sub/1): waiting for you (permission), waiting since")
            .unwrap();
        assert!(newest < older, "newest first: {text}");
        assert!(text.contains("it is not ended by a clock. d stops showing"), "{text}");
    }

    #[test]
    fn waiting_parts_are_dismissed_from_the_status_report_only_after_asking() {
        let (mut app, sent) = app_with_agent();
        report(&mut app, 1, "state=done:app=deploy");
        report(&mut app, 1, "state=blocked:id=a");
        report(&mut app, 1, "state=working:id=b");
        app.after_events();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('s')));
        let bar = app.bar();
        assert!(
            bar.starts_with("STATUS REPORT  Any other key: back to the agent   d: stop showing"),
            "{bar}"
        );
        app.on_key(press(KeyCode::Char('d')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::Parts)));
        let bar = app.bar();
        assert!(bar.starts_with("Stop showing 1 waiting part of cmd ("), "{bar}");
        assert!(
            bar.contains("? y / n   a part with no name, waiting since less than a minute ago."),
            "{bar}"
        );
        // No: nothing changes.
        app.on_key(press(KeyCode::Char('n')));
        assert_eq!(app.needs_you_count(), 1);
        assert!(app.notice.as_deref().unwrap().starts_with("Left as it was"), "{:?}", app.notice);
        // Yes: it is no longer shown, and is still listed.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('s')));
        app.on_key(press(KeyCode::Char('d')));
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(app.needs_you_count(), 0);
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Stopped showing 1 waiting part of cmd ("), "{notice}");
        assert!(
            notice.ends_with("A part that repeats itself stays hidden; one that says something new and waits is shown again."),
            "{notice}"
        );
        let text = app.status_report_text();
        assert!(text.contains("Status: Done."), "{text}");
        assert!(text.contains("(id a): waiting for you, waiting since"), "{text}");
        assert!(text.contains("no longer shown at your word"), "{text}");
        // With none waiting, d is any key again: it closes the report.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('s')));
        assert!(app.bar().starts_with("STATUS REPORT  Any key: back to the agent."), "{}", app.bar());
        app.on_key(press(KeyCode::Char('d')));
        assert!(matches!(app.mode, Mode::Normal));
        // It repeats itself: still hidden, and no bell.
        report(&mut app, 1, "state=blocked:id=a");
        assert!(!app.after_events());
        assert_eq!(app.needs_you_count(), 0);
        // It says something else, then waits again: shown again, with its
        // own bell.
        report(&mut app, 1, "state=working:id=a");
        report(&mut app, 1, "state=blocked:id=a");
        assert!(app.after_events());
        assert_eq!(app.needs_you_count(), 1);
        assert!(sent.borrow().is_empty(), "no key reached the agent: {:?}", sent.borrow());
    }

    #[test]
    fn the_status_report_lists_ten_parts_and_counts_the_rest_and_those_let_go() {
        let (mut app, _) = app_with_agent();
        for n in 0..70 {
            report(&mut app, 1, &format!("state=working:id=p{n}"));
        }
        // A part waiting, and a part not understood, as the report words them.
        report(&mut app, 1, "state=pondering:id=odd");
        report(&mut app, 1, "state=blocked:id=");
        let text = app.status_report_text();
        assert!(text.contains("Parts that have reported: 64.\n"), "{text}");
        assert!(
            text.contains(
                "  a part with no name (an id the format does not allow): waiting for you, waiting"
            ),
            "{text}"
        );
        assert!(
            text.contains("  a part with no name (id odd): not understood, less than a minute ago\n"),
            "{text}"
        );
        assert!(text.contains("  a part with no name (id p62): Working, less than a minute ago\n"), "{text}");
        assert!(!text.contains("(id p61)"), "{text}");
        assert!(text.contains("  and 54 more.\n"), "{text}");
        assert!(text.contains("Let go, to keep no more than 64: 8."), "{text}");
        // A part not understood leaves the program's status alone.
        assert!(text.contains("Status: Needs you."), "{text}");
        assert_eq!(
            app.engine.ws.entries()[0].own_status(),
            Some(AgentStatus::Unknown(status::Why::NothingSent))
        );
    }

    /// An agent that needs you is named first, and is never one of the
    /// "and 1 more" when the question is shortened, even when it comes
    /// after another in the sidebar.
    #[test]
    fn the_quit_question_names_agents_that_need_you_first_and_never_folds_them_away() {
        let mut app = app_with_claude_and_codex();
        report(&mut app, 1, "state=working:app=claude-code");
        codex_reports(&mut app, 2, "state=blocked:app=codex:kind=permission");
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        let needs = "Codex (web) (Needs you: permission)";
        let whole = app.bar();
        assert!(
            whole.contains(&format!("Not finished or not known: {needs}, Claude Code (a) (Working).")),
            "{whole}"
        );
        // Narrow enough that only the shortest form fits, which is where
        // names are given up.
        let mut shortened = false;
        for width in (crate::ui::MIN_COLS..=whole.chars().count() as u16).rev() {
            app.set_window(Rect::new(0, 0, width, 30));
            let bar = app.bar();
            assert!(bar.starts_with("Quit and stop 2 running agents? y / n"), "{width}: {bar}");
            // Named in every window Lillignode draws in: with what it said
            // while that fits, by name alone after.
            assert!(
                bar.contains(needs) || bar.ends_with("y / n   Needs you: Codex (web)."),
                "{width}: {bar}"
            );
            assert!(bar.chars().count() <= width as usize, "{width}: {bar}");
            if bar.contains("and 1 more") {
                shortened = true;
                assert!(bar.contains(&format!("{needs} and 1 more.")), "{width}: {bar}");
                assert!(!bar.contains("Claude Code (a) (Working)"), "{width}: {bar}");
            }
        }
        assert!(shortened, "the test never reached the shortened form");

        // Both need you: both are named, in sidebar order, and neither is
        // counted away, while a whole sentence naming them fits.
        report(&mut app, 1, PERMISSION);
        app.set_window(Rect::new(0, 0, 150, 30));
        let bar = app.bar();
        assert!(bar.ends_with(&format!("Claude Code (a) (Needs you: permission), {needs}.")), "{bar}");
        assert!(!bar.contains("more"), "{bar}");
        app.set_window(Rect::new(0, 0, crate::ui::MIN_COLS, 30));
        assert!(app.bar().ends_with("y / n   Needs you: Claude Code (a), Codex (web)."), "{}", app.bar());
        // Narrower than any sentence naming both: the question and its
        // keys, whole, and nothing cut.
        app.set_window(Rect::new(0, 0, 79, 30));
        assert_eq!(app.bar(), "Quit and stop 2 running agents? y / n");
    }

    /// Found in a check by hand: the screen said r would not help and the
    /// bar offered r.
    #[test]
    fn an_agent_refused_for_its_saved_entry_is_not_offered_start_again() {
        let mut app = app_with_claude_agents(0);
        let refused = state::SavedAgent {
            name: "bell\u{7}".into(),
            command: "claude".into(),
            kind: None,
            args: vec![],
            folder: std::env::temp_dir(),
            conversation: None,
            other: Default::default(),
        };
        let stops = state::SavedAgent { name: "Claude Code".into(), ..refused.clone() };
        app.engine.ws.restore(state::SavedWorkspace {
            version: state::VERSION,
            agents: vec![refused, stops],
            focused: Some(0),
            other: Default::default(),
        });
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 0 }));
        assert!(app.engine.ws.focused().unwrap().start_again_cannot_help());
        let bar = app.bar();
        assert!(bar.starts_with("Ctrl+Q or F12: menu, then x remove"), "{bar}");
        assert!(!bar.contains("start again"), "{bar}");
        // One that only needs its cause fixed still is.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Esc));
        assert!(!app.engine.ws.focused().unwrap().start_again_cannot_help());
        assert!(app.bar().starts_with("Ctrl+Q or F12: menu, then r start again"), "{}", app.bar());
    }

    /// Found in a check by hand: Codex, Grok Build and a plain program each
    /// showed the paragraph about turning on Claude Code's cost.
    #[test]
    fn how_to_turn_cost_on_is_said_only_on_a_claude_code_agent() {
        let mut app = app_with_claude_and_codex();
        let text = app.status_report_text();
        assert!(text.starts_with("Status report for Codex (web)"), "{text}");
        assert!(!text.contains("Cost"), "{text}");
        assert!(!text.contains("Claude Code"), "{text}");
        assert!(text.ends_with(".\n") && !text.ends_with("\n\n"), "{text:?}");
        app.engine.ws.focus_previous();
        let text = app.status_report_text();
        assert!(text.starts_with("Status report for Claude Code (a)"), "{text}");
        assert!(text.contains("Cost: off."), "{text}");
    }

    #[test]
    fn every_unknown_notice_fits_two_rows_of_the_narrowest_window() {
        // Found in a check by hand: the missing-files notice was cut
        // before its last instruction. Two notice rows at the narrowest width
        // Lillignode draws in hold this many characters.
        let room = 2 * usize::from(crate::ui::MIN_COLS);
        let mut app = app_with_claude_agents(0);
        for (off, missing) in [(true, false), (false, true), (false, false)] {
            app.status_off_switch = off.then(|| "1".to_string());
            app.newer_pty_missing = missing;
            for who in [&status::CLAUDE_CODE, &status::CODEX] {
                for why in [status::Why::NotAsked, status::Why::NoReport, status::Why::NotUnderstood] {
                    let text = app.unknown_notice(who, why);
                    assert!(text.chars().count() <= room, "{} characters: {text}", text.chars().count());
                }
            }
        }
    }

    #[test]
    fn a_notice_after_the_needs_you_sentence_keeps_its_last_instruction() {
        // Found before release: with the needs-you sentence first, a
        // long notice after it lost its end, which is where it says what to do.
        let room = 2 * usize::from(crate::ui::MIN_COLS);
        let mut app = app_with_claude_agents(3);
        app.engine.ws.focus_next();
        report(&mut app, 3, PERMISSION);
        let waiting = app.needs_you_notice().unwrap();
        let unknown = app.unknown_notice(&status::CLAUDE_CODE, status::Why::NoReport);
        let notices = [
            "Claude Code 2 (api) could not continue its earlier conversation (there may have been nothing \
             in it yet), so it started a new conversation. If there was an earlier one, the agent's own \
             resume command may still find it."
                .to_string(),
            "Restored 1 of 3 agents (Claude Code (api) (continuing its conversation)). Not restored: codex \
             (web): \"codex\" is not installed or not on PATH; Claude Code (gone): folder /work/gone does \
             not exist. Each is still in your workspace. Switch to one, fix the cause, then r to try again \
             or x to remove it."
                .to_string(),
            "Could not start claude: folder /a/long/path/that/goes/on/and/on/and/on/for/a/while/api does \
             not exist. Nothing was started. Correct the folder, or Esc to cancel."
                .to_string(),
            format!("{unknown}  Could not save your workspace (disk full). The last saved one is unchanged."),
        ];
        for notice in notices {
            let end = last_sentence(&notice).to_string();
            app.notice = Some(notice);
            assert!(app.notice_text().unwrap().chars().count() > room, "this test needs a notice too long");
            let shown = app.notice_fitted(room).unwrap();
            assert!(shown.chars().count() <= room, "{} characters: {shown}", shown.chars().count());
            assert!(shown.starts_with(&waiting), "who needs you is still whole and first: {shown}");
            assert!(shown.ends_with(&end), "the last instruction was lost: {shown}");
            assert!(shown.contains('…'), "the cut is marked: {shown}");
        }

        // Many agents waiting: that sentence is the one shortened, and it
        // keeps its own instruction too.
        let mut app = app_with_claude_agents(8);
        for id in 1..=7 {
            report(&mut app, id, PERMISSION);
        }
        app.notice = Some(
            "Claude Code (h) stopped with an error (exit code 3). It is still in your workspace. Switch to \
             it, then r to start it again or x to remove it."
                .into(),
        );
        let shown = app.notice_fitted(room).unwrap();
        assert!(shown.chars().count() <= room, "{shown}");
        assert!(shown.starts_with("7 agents need you: Claude Code (a)"), "{shown}");
        assert!(shown.contains("Ctrl+Q then Tab to go through them.  "), "{shown}");
        assert!(shown.ends_with("Switch to it, then r to start it again or x to remove it."), "{shown}");

        // One notice alone is cut the same way, and a short one is untouched.
        for id in 1..=7 {
            report(&mut app, id, "state=idle:app=claude-code");
        }
        app.notice = Some(format!("{}. Then press r.", "word ".repeat(60).trim_end()));
        let shown = app.notice_fitted(room).unwrap();
        assert!(shown.chars().count() <= room && shown.ends_with("… Then press r."), "{shown}");
        app.notice = Some("Short.".into());
        assert_eq!(app.notice_fitted(room).as_deref(), Some("Short."));
        // A last sentence longer than the rows: its start is all there is room for.
        assert_eq!(keep_end(&"x".repeat(50), 10), format!("{}…", "x".repeat(9)));
        assert_eq!(keep_end("anything", 0), "");
    }

    #[test]
    fn the_notice_rows_of_the_narrowest_window_end_with_what_to_do() {
        use ratatui::backend::TestBackend;
        let mut app = app_with_claude_agents(2);
        app.engine.ws.focus_next();
        report(&mut app, 2, PERMISSION);
        app.notice = Some(app.unknown_notice(&status::CLAUDE_CODE, status::Why::NoReport));
        let (cols, rows) = (crate::ui::MIN_COLS, crate::ui::MIN_ROWS);
        let mut term = ratatui::Terminal::new(TestBackend::new(cols, rows)).unwrap();
        term.draw(|f| crate::ui::draw(f, &app)).unwrap();
        let buf = term.backend().buffer();
        let drawn: String = (rows - 3..rows - 1)
            .flat_map(|y| (0..cols).map(move |x| (x, y)))
            .map(|at| buf[at].symbol())
            .collect();
        assert!(
            drawn.starts_with("Claude Code (b) needs you: permission. Ctrl+Q then Tab to go to it."),
            "{drawn}"
        );
        assert!(drawn.trim_end().ends_with("get a newer Lillignode."), "{drawn}");
    }

    /// A throwaway stand-in for Claude Code's folder. Never the real one.
    fn claude_folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lillignode-test-app-cost-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("projects").join("p")).unwrap();
        dir
    }

    /// Record one reply in the conversation of the agent at `index`.
    fn record_reply(app: &App<Fake>, folder: &Path, index: usize, model: &str, line: &str) {
        use std::io::Write;
        let id = app.engine.ws.entries()[index].saved.conversation.clone().unwrap();
        let path = folder.join("projects").join("p").join(format!("{id}.jsonl"));
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        let line = line.replace("MODEL", model);
        writeln!(file, "{line}").unwrap();
    }

    const REPLY: &str =
        "{\"type\":\"assistant\",\"message\":{\"id\":\"msg_1\",\"model\":\"MODEL\",\"usage\":{\
        \"input_tokens\":1000,\"output_tokens\":500,\"cache_creation_input_tokens\":10000,\
        \"cache_read_input_tokens\":20500}}}";

    /// Take a fresh look at every agent's cost.
    fn look(app: &mut App<Fake>, nth: u32) {
        app.engine.ws.tick(Instant::now() + cost::LOOK_EVERY * nth);
    }

    #[test]
    fn cost_is_a_number_pending_or_unknown_and_the_total_says_what_it_leaves_out() {
        let folder = claude_folder("states");
        let mut app = app_with_claude_agents(2);
        app.engine.ws.start_as_named("cmd", std::env::temp_dir()).unwrap();
        // Off unless asked for: nothing is said about cost, and nothing read.
        assert!(!app.cost_shown());
        look(&mut app, 0);
        assert!(app.cost_total().is_empty());
        // Said on a Claude Code agent's report; the plain program is in front.
        app.engine.ws.focus_previous();
        assert!(app.status_report_text().contains("Cost: off. To see what each"));
        assert!(app.status_report_text().contains("add \"cost\": true to the settings file"));
        assert!(app.status_report_text().contains("and start Lillignode again."));
        app.engine.ws.focus_next();
        app.engine.ws.read_cost_from(Some(folder.clone()));
        assert_eq!(
            app.cost_total(),
            vec![" ALL AGENTS  cost pending", EXPERIMENTAL],
            "nothing has been looked at"
        );
        look(&mut app, 1);
        let shown =
            |app: &App<Fake>| app.engine.ws.entries().iter().map(|e| app.cost_short(e)).collect::<Vec<_>>();
        assert_eq!(shown(&app), ["cost pending", "cost pending", "cost unknown"]);
        assert_eq!(app.cost_total(), vec![" ALL AGENTS  cost pending", EXPERIMENTAL]);

        // The count shown leaves out the 20,500 tokens read from cache.
        record_reply(&app, &folder, 0, "claude-opus-5-5", REPLY);
        look(&mut app, 2);
        assert_eq!(shown(&app), ["11.5k tokens", "cost pending", "cost unknown"]);
        assert_eq!(
            app.cost_total(),
            vec![" ALL AGENTS  11.5k tokens", "  not counted: 2 agents", EXPERIMENTAL]
        );

        record_reply(&app, &folder, 1, "claude-opus-5-5", REPLY);
        look(&mut app, 3);
        assert_eq!(
            app.cost_total(),
            vec![" ALL AGENTS  23.0k tokens", "  not counted: 1 agent", EXPERIMENTAL]
        );

        // A reply that is not understood: unknown, and out of the total.
        record_reply(&app, &folder, 1, "claude-opus-5-5", "{\"type\":\"assistant\",\"message\":{}}");
        look(&mut app, 4);
        assert_eq!(shown(&app), ["11.5k tokens", "cost unknown", "cost unknown"]);
        assert_eq!(
            app.cost_total(),
            vec![" ALL AGENTS  11.5k tokens", "  not counted: 2 agents", EXPERIMENTAL]
        );
        for line in app.cost_total() {
            assert!(line.chars().count() <= 27, "does not fit the sidebar: {line}");
        }

        // No agents: nothing is said, rather than a total of zero.
        let empty = app_with_claude_agents(0);
        assert!(empty.cost_total().is_empty());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn dollars_are_shown_only_to_a_user_who_pays_by_key_and_only_as_an_estimate() {
        let folder = claude_folder("dollars");
        let mut app = app_with_claude_agents(2);
        app.engine.ws.read_cost_from(Some(folder.clone()));
        record_reply(&app, &folder, 0, "claude-opus-5-5", REPLY);
        record_reply(&app, &folder, 1, "claude-opus-5-5", REPLY);
        look(&mut app, 1);
        let first = |app: &App<Fake>| app.cost_short(&app.engine.ws.entries()[0]);
        assert_eq!(first(&app), "11.5k tokens");
        app.config.billing = Billing::Subscription;
        assert_eq!(first(&app), "11.5k tokens");
        app.config.billing = Billing::Key;
        assert_eq!(first(&app), "est. $0.07");
        assert_eq!(app.cost_total(), vec![" ALL AGENTS  est. $0.14", EXPERIMENTAL]);

        // One agent on a model with no price: tokens for it, and tokens for
        // the total, never dollars that leave it out.
        record_reply(&app, &folder, 1, "claude-new-9", &REPLY.replace("msg_1", "msg_2"));
        look(&mut app, 2);
        assert_eq!(app.cost_short(&app.engine.ws.entries()[1]), "23.0k tokens");
        assert_eq!(app.cost_total(), vec![" ALL AGENTS  34.5k tokens", EXPERIMENTAL]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_status_report_explains_the_cost_in_every_state() {
        let folder = claude_folder("panel");
        let mut app = app_with_claude_agents(1);
        app.engine.ws.read_cost_from(Some(folder.clone()));
        look(&mut app, 1);
        let text = app.status_report_text();
        assert!(text.contains("Cost (experimental): pending. Nothing to read yet"), "{text}");
        assert!(text.contains("once something has been said in it"), "{text}");

        record_reply(&app, &folder, 0, "claude-opus-5-5", REPLY);
        look(&mut app, 2);
        let text = app.status_report_text();
        assert!(
            text.contains(
                "Cost (experimental) of this conversation so far, including before today: 11,500 tokens, not counting \
                 20,500 read from cache."
            ),
            "{text}"
        );
        // The conversation began after Lillignode did, so all of it counts.
        assert!(
            text.contains(
                "Since Lillignode was started: 11,500 tokens, not counting 20,500 read from cache."
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "All agents open now, since Lillignode was started: 11,500 tokens, not counting 20,500 \
                 read from cache.\n"
            ),
            "{text}"
        );
        assert!(!text.contains("Your cost warning"), "no warning is set, so none is spoken of: {text}");
        assert!(text.ends_with(FIRST_REQUEST), "the first request is explained: {text}");
        assert!(
            text.contains("input 1,000, output 500, written to cache 10,000, read from cache 20,500"),
            "{text}"
        );
        assert!(text.contains("about $0.07 (est.: Lillignode's price list of 2026-11-15"), "{text}");
        assert!(text.contains("On a subscription you are not billed this."), "{text}");
        assert!(text.contains("Limits: Unknown."), "{text}");
        assert!(text.contains("which last changed less than a minute ago"), "{text}");
        assert!(text.contains("helper agents may not be included"), "{text}");
        app.config.billing = Billing::Subscription;
        assert!(app.status_report_text().contains("You are on a subscription, so you are not billed this."));

        record_reply(&app, &folder, 0, "claude-new-9", &REPLY.replace("msg_1", "msg_2"));
        look(&mut app, 3);
        let text = app.status_report_text();
        assert!(
            text.contains("  claude-new-9: 11,500 tokens, not counting 20,500 read from cache"),
            "by model once there is more than one: {text}"
        );
        assert!(text.contains("No estimate in dollars"), "{text}");
        assert!(text.contains("has no price for claude-new-9"), "{text}");
        assert!(!text.contains('$'), "no dollar figure without a price for every model: {text}");

        record_reply(&app, &folder, 0, "x", "{\"type\":\"assistant\",\"message\":{\"model\":\"m\"}}");
        look(&mut app, 4);
        let text = app.status_report_text();
        assert!(text.contains("Cost (experimental): unknown. Line 3 of Claude Code's record of this conversation was not understood: the reply has no id."), "{text}");
        assert!(
            text.contains("Lillignode shows no total rather than part of one. Nothing was changed."),
            "{text}"
        );
        assert!(text.contains("Type /usage in the agent"), "{text}");

        // Said once, in the notice rows, with where the reason is; and it
        // never replaces a notice already up.
        app.notice = Some("Earlier.".into());
        app.engine.status_already_said(&[AgentKind::ClaudeCode]);
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert!(
            notice.starts_with(
                "Cost shows unknown for Claude Code (a): Lillignode could not read Claude Code's record of it."
            ),
            "{notice}"
        );
        assert!(notice.contains("nothing was changed. Ctrl+Q then s says why.  Earlier."), "{notice}");
        app.notice = None;
        app.after_events();
        assert_eq!(app.notice, None, "once per run");

        // Any other agent: one plain line, and no notice. Nothing failed.
        let (mut app, _) = app_with_agent();
        app.engine.ws.read_cost_from(Some(folder.clone()));
        app.notice = None;
        look(&mut app, 1);
        app.after_events();
        assert_eq!(app.notice, None);
        assert!(app
            .status_report_text()
            .contains("Cost (experimental): unknown. Lillignode reads cost only for Claude Code."));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_sidebar_draws_each_agents_cost_beside_its_folder_and_the_total_at_the_foot() {
        use ratatui::backend::TestBackend;
        let folder = claude_folder("drawn");
        let mut app = app_with_claude_agents(2);
        let drawn = |app: &App<Fake>| {
            let mut term = ratatui::Terminal::new(TestBackend::new(100, 20)).unwrap();
            term.draw(|f| crate::ui::draw(f, app)).unwrap();
            let buf = term.backend().buffer().clone();
            (0..20u16)
                .map(|y| (0..27).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
                .collect::<Vec<_>>()
        };
        // Off unless asked for: two lines an agent, and no total.
        let rows = drawn(&app);
        assert_eq!(rows[1].trim_end(), " /\\. Claude Code");
        assert_eq!(rows[2].trim_end(), "  a  Starting");
        assert_eq!(rows[3].trim_end(), ">/\\. Claude Code", "the agent in front is marked");
        assert_eq!(rows[4].trim_end(), "  b  Starting");
        assert!(!rows.iter().any(|r| r.contains("cost") || r.contains("ALL AGENTS")), "{rows:?}");

        // On: a third line under each agent.
        app.engine.ws.read_cost_from(Some(folder.clone()));
        record_reply(&app, &folder, 0, "claude-opus-5-5", REPLY);
        look(&mut app, 1);
        let rows = drawn(&app);
        assert_eq!(rows[2].trim_end(), "  a  Starting");
        assert_eq!(rows[3].trim_end(), "  11.5k tokens");
        assert_eq!(rows[5].trim_end(), "  b  Starting");
        assert_eq!(rows[6].trim_end(), "  cost pending");
        // The sidebar is 17 rows tall here: the total is on its last three.
        assert_eq!(rows[14].trim_end(), " ALL AGENTS  11.5k tokens");
        assert_eq!(rows[15].trim_end(), "  not counted: 1 agent");
        assert_eq!(rows[16].trim_end(), EXPERIMENTAL);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_notice_about_an_unreadable_workspace_keeps_its_reason_however_deep_the_folder() {
        let deep: PathBuf = std::iter::repeat_n("a-rather-long-folder-name", 12)
            .collect::<PathBuf>()
            .join("workspace.unreadable-1.json");
        let why = "line 1: expected a value".to_string();
        let outcome =
            LoadOutcome::Lost { unreadable_kept_as: deep.clone(), why: why.clone(), earlier_kept_as: None };
        let text = load_problem_text(&outcome).unwrap();
        assert_eq!(
            text,
            "Your saved workspace could not be read: line 1: expected a value. There is no earlier copy, \
             so the workspace starts empty. The unreadable file was kept beside it, as \
             workspace.unreadable-1.json."
        );
        // Short enough that two rows of a 100-column notice hold it whole.
        assert!(text.chars().count() < 200, "{text}");

        // There was an earlier copy, damaged too: it is not called missing.
        let earlier = deep.with_file_name("workspace.unreadable-1.earlier.json");
        let both = LoadOutcome::Lost {
            unreadable_kept_as: deep,
            why: why.clone(),
            earlier_kept_as: Some(earlier.clone()),
        };
        let text = load_problem_text(&both).unwrap();
        assert_eq!(
            text,
            "Your saved workspace and its earlier copy were damaged: line 1: expected a value. Both were \
             set aside, as workspace.unreadable-1.json and its earlier copy, so the workspace starts empty."
        );
        assert!(text.chars().count() < 200, "{text}");

        // Only the earlier copy was there, and it was damaged.
        let text = load_problem_text(&LoadOutcome::EarlierLost { kept_as: earlier, why }).unwrap();
        assert_eq!(
            text,
            "Your saved workspace's earlier copy, the only one there, was damaged: line 1: expected a \
             value. It was set aside, as workspace.unreadable-1.earlier.json, so the workspace starts empty."
        );
        assert!(text.chars().count() < 200, "{text}");
    }

    #[test]
    fn a_refused_agent_says_what_to_do_once_and_a_failed_one_gets_the_general_way_out() {
        let mut app = app_with_claude_agents(0);
        let agent = |name: &str, command: &str| crate::state::SavedAgent {
            name: name.into(),
            command: command.into(),
            kind: Some("program".into()),
            args: vec![],
            folder: std::env::temp_dir(),
            conversation: None,
            other: Default::default(),
        };
        app.engine.ws.restore(crate::state::SavedWorkspace {
            version: crate::state::VERSION,
            agents: vec![agent("bell\u{7}", "cmd")],
            focused: Some(0),
            other: Default::default(),
        });
        let shown = screen(&app, 140, 30).join("\n");
        assert!(shown.contains("r will not help"), "{shown}");
        assert!(!shown.contains("then r starts it again"), "no second way out that contradicts it: {shown}");
        assert!(shown.contains("It is still in your workspace."), "{shown}");
        assert!(crate::agent::FIX_IN_THE_FILE.starts_with(crate::agent::NOTHING_RUN));
    }

    #[test]
    fn with_no_room_for_the_cost_total_the_sidebar_says_where_it_is() {
        let folder = claude_folder("pointer");
        let mut app = app_with_claude_agents(4);
        app.engine.ws.read_cost_from(Some(folder.clone()));
        record_reply(&app, &folder, 0, "claude-opus-5-5", REPLY);
        look(&mut app, 1);
        // 12 rows: 9 for the sidebar below its heading, too few for four
        // agents of three rows and the total.
        let rows = screen(&app, 100, 12);
        let side: Vec<String> = rows.iter().map(|r| r.chars().take(27).collect::<String>()).collect();
        assert_eq!(side[side.len() - 4].trim_end(), " Total: menu key, then s", "{side:#?}");
        assert!(!side.iter().any(|r| r.contains("ALL AGENTS")), "{side:#?}");
        // The agent in front is still shown.
        assert!(side.iter().any(|r| r.starts_with(">/\\")), "{side:#?}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn passing_the_cost_warning_marks_the_row_and_says_so_once_and_nothing_else() {
        let folder = claude_folder("warning");
        let (mut app, sent) = app_with_agent();
        app.engine.ws.start_as_named("claude", std::env::temp_dir().join("a")).unwrap();
        app.engine.ws.read_cost_from(Some(folder.clone()));
        app.engine.ws.set_cost_warning(Some(20_000));
        record_reply(&app, &folder, 1, "claude-opus-5-5", REPLY);
        look(&mut app, 1);
        app.notice = None;
        assert!(!app.after_events(), "no bell");
        assert_eq!(app.notice, None, "11,500 is under 20,000");
        assert_eq!(app.cost_short(&app.engine.ws.entries()[1]), "11.5k tokens");
        assert!(app.status_report_text().contains("Your cost warning is at 20,000 tokens"));

        record_reply(&app, &folder, 1, "claude-opus-5-5", &REPLY.replace("msg_1", "msg_2"));
        look(&mut app, 2);
        app.notice = Some("Earlier.".into());
        assert!(!app.after_events(), "a warning rings no bell");
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "Warning only, nothing stopped: Claude Code (a) is past your cost warning (23.0k tokens; \
                 warning at 20.0k a conversation). Ctrl+Q then s shows the detail.  Earlier."
            )
        );
        assert_eq!(app.cost_short(&app.engine.ws.entries()[1]), "PAST WARNING 23.0k tokens");
        let text = app.status_report_text();
        assert!(text.contains("Past your cost warning of 20,000 tokens a conversation"), "{text}");
        assert!(text.contains("nothing was stopped or held"), "{text}");
        // Once: the row stays marked, the notice does not come back.
        app.notice = None;
        app.after_events();
        assert_eq!(app.notice, None);
        // Nothing is interrupted: no question is asked, the agent still
        // runs, and typing still reaches it.
        assert!(matches!(app.mode, Mode::Normal));
        assert!(app.engine.ws.entries()[1].is_running());
        app.on_key(press(KeyCode::Char('k')));
        assert_eq!(*sent.borrow(), vec!["k".to_string()]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_menu_line_fits_the_narrowest_window_with_both_ways_out_first() {
        let (mut app, _) = app_with_agent();
        app.on_key(press(KeyCode::F(12)));
        for (width, named) in [(crate::ui::MIN_COLS, ""), (100, "r start"), (200, "j next that needs you")] {
            app.set_window(Rect::new(0, 0, width, 30));
            let bar = app.bar();
            assert!(bar.chars().count() <= usize::from(width), "cut at {width}: {bar}");
            assert!(bar.starts_with("MENU Esc back  q quit  "), "{bar}");
            for key in ["Tab next", "n new", "e edit", "s status", "PgUp history", "t team", named] {
                assert!(bar.contains(key), "{key} is not named at {width}: {bar}");
            }
        }
    }

    #[test]
    fn every_question_that_is_typed_into_names_its_way_out_in_the_narrowest_window() {
        let (mut app, _) = app_with_agent();
        app.set_window(Rect::new(0, 0, crate::ui::MIN_COLS, 30));
        let agent = app.engine.ws.focused().unwrap().key();
        let form = |step| Mode::NewAgent(NewAgent { command: "claude".into(), step, ..NewAgent::default() });
        app.launch_dir = "/a/folder/with/a/long/path".repeat(4).into();
        for mode in [
            form(Step::Program),
            form(Step::Options),
            form(Step::Folder),
            Mode::TeamName(String::new()),
            Mode::Guide(Guide { agent: 0, checked: None }),
        ] {
            app.mode = mode;
            assert_names_the_way_out(&app);
        }
        for part in [SeatPart::Name, SeatPart::Instructions, SeatPart::Remove] {
            app.edit_seat(agent, part);
            assert_names_the_way_out(&app);
        }
    }

    fn assert_names_the_way_out(app: &App<Fake>) {
        let shown: String = app.bar().chars().take(usize::from(crate::ui::MIN_COLS)).collect();
        assert!(
            shown.contains("Esc: cancel") || shown.contains("Esc: back") || shown.contains("Esc back"),
            "{shown}"
        );
    }

    #[test]
    fn needs_you_is_the_only_solid_block_in_the_sidebar_and_the_heading_counts_it() {
        use ratatui::backend::TestBackend;
        use ratatui::style::Color;
        let mut app = app_with_claude_agents(2);
        report(&mut app, 1, PERMISSION);
        report(&mut app, 2, "state=working:app=claude-code");
        let mut term = ratatui::Terminal::new(TestBackend::new(100, 20)).unwrap();
        term.draw(|f| crate::ui::draw(f, &app)).unwrap();
        let buf = term.backend().buffer();
        let row = |y: u16| (0..27).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>();
        assert_eq!(row(0).trim_end(), " Lillignode  1 NEEDS YOU");
        // Its mark carries the sign, its second line is the block.
        assert_eq!(row(1).trim_end(), " /\\! Claude Code");
        let block = (0..20).find(|&y| row(y).trim_end() == "  a  NEEDS YOU").expect("block drawn");
        assert_eq!(block, 2);
        // Across the full sidebar width, black on yellow.
        for x in 0..27 {
            assert_eq!(buf[(x, block)].bg, Color::Yellow, "column {x}");
            assert_eq!(buf[(x, block)].fg, Color::Black, "column {x}");
        }
        let yellow_rows = (1..20).filter(|&y| buf[(0, y)].bg == Color::Yellow).count();
        assert_eq!(yellow_rows, 1, "no other sidebar row is a block");
        assert_eq!(row(3).trim_end(), ">/\\+ Claude Code");
        assert_eq!(row(4).trim_end(), "  b  Working");
        // Yellow is used for nothing else Lillignode draws: not the bar, not
        // an ordinary notice, not the menu.
        app.notice = Some("Started something.".into());
        app.on_key(press(KeyCode::F(12)));
        let mut term = ratatui::Terminal::new(TestBackend::new(100, 20)).unwrap();
        term.draw(|f| crate::ui::draw(f, &app)).unwrap();
        let buf = term.backend().buffer();
        for y in 0..20u16 {
            for x in 0..100u16 {
                let cell = &buf[(x, y)];
                let yellow = cell.bg == Color::Yellow || cell.fg == Color::Yellow;
                // The heading's count, the sign, the block, and the sentence
                // in the notice that names who needs you.
                let sentence = app.needs_you_notice().map_or(0, |s| s.chars().count());
                let in_sidebar = x < 28;
                let about_needs_you =
                    (in_sidebar && (y <= 1 || y == block)) || (y == 17 && usize::from(x) < sentence);
                assert!(!yellow || about_needs_you, "yellow at {x},{y}: {:?}", cell.symbol());
            }
        }
    }

    /// Columns `from` to `to` of a drawn row, without the spaces at its end.
    fn part(row: &str, from: usize, to: usize) -> String {
        row.chars().skip(from).take(to - from).collect::<String>().trim_end().to_string()
    }

    /// Everything on screen, row by row.
    fn screen(app: &App<Fake>, cols: u16, rows: u16) -> Vec<String> {
        use ratatui::backend::TestBackend;
        let mut term = ratatui::Terminal::new(TestBackend::new(cols, rows)).unwrap();
        term.draw(|f| crate::ui::draw(f, app)).unwrap();
        let buf = term.backend().buffer().clone();
        (0..rows).map(|y| (0..cols).map(|x| buf[(x, y)].symbol().to_string()).collect()).collect()
    }

    #[test]
    fn each_status_draws_its_own_sign_and_word_under_a_hat() {
        let mut app = app_with_claude_agents(6);
        app.engine.ws.start_as_named("cmd", std::env::temp_dir().join("g")).unwrap();
        report(&mut app, 1, "state=working:app=claude-code");
        report(&mut app, 2, PERMISSION);
        report(&mut app, 3, "state=done:app=claude-code");
        report(&mut app, 4, "state=idle:app=claude-code");
        report(&mut app, 5, "state=error:app=claude-code");
        app.on_agent_event(AgentEvent::Exited(AgentId(6), crate::agent::Exit { code: 0 }));
        let rows = screen(&app, 100, 30);
        let sidebar: Vec<String> = rows.iter().map(|r| part(r, 0, 27)).collect();
        let expected = [
            (" /\\+ Claude Code", "  a  Working"),
            (" /\\! Claude Code", "  b  NEEDS YOU"),
            (" /\\= Claude Code", "  c  Done"),
            (" /\\z Claude Code", "  d  Idle"),
            (" /\\x Claude Code", "  e  Error"),
            (" /\\- Claude Code", "  f  Exited"),
            (">/\\? cmd", "  g  Unknown"),
        ];
        for (i, (first, second)) in expected.iter().enumerate() {
            assert_eq!(sidebar[1 + 2 * i], *first);
            assert_eq!(sidebar[2 + 2 * i], *second);
        }
        // Working moves, one frame a second; nothing else does.
        app.clock = 1;
        let later = screen(&app, 100, 30);
        assert_eq!(part(&later[1], 0, 27), " /\\* Claude Code");
        for y in 2..30 {
            assert_eq!(part(&later[y], 0, 27), part(&rows[y], 0, 27), "row {y} changed with the clock");
        }
    }

    #[test]
    fn a_long_folder_keeps_the_short_status_whole_and_marks_what_it_cut() {
        let mut app = app_with_claude_agents(0);
        app.engine.ws.start_as_named("cmd", std::env::temp_dir().join("a-long-folder-name")).unwrap();
        let rows = screen(&app, 100, 20);
        assert_eq!(part(&rows[2], 0, 27), "  a-long-folder-n…  Unknown");
    }

    #[test]
    fn the_agent_in_front_is_copper_and_the_sidebar_never_colours_the_agents_screen() {
        use ratatui::backend::TestBackend;
        use ratatui::style::Color;
        let copper = Color::Rgb(0xC1, 0x7B, 0x3E);
        let mut app = app_with_claude_agents(2);
        output(&mut app, b"plain text from the agent");
        report(&mut app, 2, "state=working:app=claude-code");
        app.on_agent_event(AgentEvent::Output(AgentId(2), b"words the agent printed".to_vec()));
        let draw = |app: &App<Fake>| {
            let mut term = ratatui::Terminal::new(TestBackend::new(100, 20)).unwrap();
            term.draw(|f| crate::ui::draw(f, app)).unwrap();
            term.backend().buffer().clone()
        };
        let buf = draw(&app);
        // The wordmark, both hats, and the name of the agent in front.
        assert_eq!(buf[(1, 0)].fg, copper, "wordmark");
        assert_eq!((buf[(1, 1)].fg, buf[(2, 1)].fg), (copper, copper), "hat");
        assert_eq!((buf[(1, 3)].fg, buf[(2, 3)].fg), (copper, copper), "hat");
        assert_eq!(buf[(5, 3)].fg, copper, "the agent in front");
        assert_ne!(buf[(5, 1)].fg, copper, "an agent behind");
        // The sidebar has a background of its own; the agent's screen has
        // none of Lillignode's colours at all.
        assert_ne!(buf[(0, 5)].bg, Color::Reset);
        for y in 0..17u16 {
            for x in 28..100u16 {
                let cell = &buf[(x, y)];
                assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset), "at {x},{y}");
            }
        }
        // With fewer colours: no background, no copper, and the same words.
        let words = screen(&app, 100, 20);
        for depth in [Depth::Indexed, Depth::Basic, Depth::None] {
            app.colors = depth;
            assert_eq!(screen(&app, 100, 20), words, "{depth:?} changed what is written");
        }
        app.colors = Depth::None;
        let buf = draw(&app);
        for y in 0..20u16 {
            for x in 0..100u16 {
                let cell = &buf[(x, y)];
                assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset), "colour at {x},{y}");
            }
        }
    }

    #[test]
    fn the_bar_emphasises_keys_and_its_pieces_say_what_the_bar_says() {
        let (mut app, _) = app_with_agent();
        let joined = |app: &App<Fake>| app.bar_parts().into_iter().map(|(_, t)| t).collect::<String>();
        assert_eq!(joined(&app), app.bar());
        let keys = |app: &App<Fake>| {
            app.bar_parts()
                .into_iter()
                .filter(|(p, _)| *p == BarPart::Key)
                .map(|(_, t)| t)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&app), ["Ctrl+Q", "F12"]);
        app.on_key(press(KeyCode::F(12)));
        assert_eq!(joined(&app), app.bar());
        assert_eq!(app.bar_parts()[0], (BarPart::Mode, "MENU".to_string()));
        assert_eq!(
            keys(&app),
            ["Esc", "q", "Tab", "n", "e", "r", "s", "PgUp", "t", "j", "x", "l", "b", "g", "w", "Q"]
        );
        // No mark is ever shown.
        assert!(app.bar().chars().all(|c| !c.is_control()), "{:?}", app.bar());
    }

    #[test]
    fn a_pasted_folder_keeps_nothing_that_draws_no_character() {
        let (mut app, _) = app_with_agent();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('n')));
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Enter));
        app.on_paste("C:\\work\u{1}\tapi\u{3}\nsecond line".into());
        assert!(
            app.bar().starts_with("Folder to work in: C:\\workapi   (Esc: cancel   Enter alone"),
            "{}",
            app.bar()
        );
        // The cursor sits where the typing is, not past it.
        assert_eq!(app.bar_cursor(), Some("Folder to work in: C:\\workapi".chars().count()));
    }

    #[test]
    fn the_first_screen_says_how_to_start_an_agent_which_are_here_and_that_no_settings_is_fine() {
        let words = |app: &App<Fake>| -> String {
            let rows = screen(app, 160, 30);
            rows.iter().map(|r| part(r, 30, 160).trim().to_string()).collect::<Vec<_>>().join(" ")
        };
        let mut app = app_with_claude_agents(0);
        let text = words(&app);
        // n says what it asks, with what Enter alone gives, the folder named, and the way out.
        let folder = app.launch_dir().display().to_string();
        assert!(
            text.contains("n asks the agent (Enter alone: claude), its options and its folder"),
            "{text}"
        );
        assert!(text.contains(&folder) && text.contains("). Esc stops."), "{text}");
        assert!(text.contains("g sets up Claude Code, Codex or another agent, step by step."), "{text}");
        assert!(!text.contains("Found on this machine"), "not looked for: nothing said: {text}");
        assert!(!text.contains("No settings file"), "{text}");
        app.found_agents = Some(vec![("claude", "Claude Code"), ("codex", "Codex")]);
        app.no_settings_file = true;
        let text = words(&app);
        assert!(text.contains("Found on this machine: claude (Claude Code), codex (Codex)."), "{text}");
        assert!(text.contains("No settings file: none is needed"), "{text}");
        // None found: one way forward, and how to get a known agent.
        app.found_agents = Some(vec![]);
        let text = words(&app);
        assert!(
            text.contains("No coding agent Lillignode knows was found. n starts any program by its name."),
            "{text}"
        );
        // The guided setup is offered in the same words whether an agent was found or not.
        assert!(text.contains("g sets up Claude Code, Codex or another agent, step by step."), "{text}");
        assert!(!text.contains("n asks the agent"), "{text}");
        app.found_agents = Some(vec![("codex", "Codex")]);
        let text = words(&app);
        assert!(text.contains("n asks the agent (Enter alone: codex)"), "{text}");
        assert!(!text.contains("Enter alone: claude"), "{text}");
        // And n then offers what the screen said.
        app.on_key(press(KeyCode::Char('n')));
        assert!(app.bar().starts_with("Agent to start:    (Enter alone: codex"), "{}", app.bar());
        app.on_key(press(KeyCode::Esc));

        // The narrowest window: the way forward, whole.
        app.found_agents = Some(vec![("claude", "Claude Code")]);
        let rows = screen(&app, crate::ui::MIN_COLS, crate::ui::MIN_ROWS);
        let text: String =
            rows.iter().map(|r| part(r, 30, 80).trim().to_string()).collect::<Vec<_>>().join(" ");
        assert!(text.contains("start an agent here"), "{text}");
        assert!(rows[1].contains("No agents yet. Press n."), "{}", rows[1]);
        // The menu keys: on the bar, at all times.
        let bar = &rows[crate::ui::MIN_ROWS as usize - 1];
        assert!(bar.starts_with("Ctrl+Q or F12: menu"), "{bar}");
    }

    #[test]
    fn the_first_screen_has_the_gnome_at_the_top_then_its_keys_near_the_middle_then_a_line_then_the_rest() {
        let mut app = app_with_claude_agents(0);
        app.found_agents = Some(vec![("claude", "Claude Code")]);
        let find = |rows: &[String], what: &str| -> Option<(usize, usize)> {
            rows.iter().enumerate().find_map(|(y, r)| r.find(what).map(|x| (y, r[..x].chars().count())))
        };
        let gnome_hat = crate::look::GNOME[0].trim();
        // Without the page: the gnome at the top, then n alone, lower, near the middle.
        let rows = screen(&app, 140, 40);
        let all = rows.join("\n");
        let hat = find(&rows, gnome_hat).unwrap_or_else(|| panic!("no gnome\n{all}"));
        assert!(hat.0 <= 2, "the gnome at the top\n{all}");
        let n = find(&rows, "   n     start an agent here").unwrap_or_else(|| panic!("no n key\n{all}"));
        assert!(n.0 > hat.0 + crate::look::GNOME.len(), "the keys under the gnome\n{all}");
        assert!((12..=20).contains(&n.0), "near the middle of 40 rows: {}\n{all}", n.0);
        assert!(!all.contains("open the page"), "no page, no o\n{all}");
        // With the page: o beside n, on the same row.
        let (served, _page) = page_in("first-screen-keys");
        let address = served.url();
        app.page_serving(served);
        for cols in [100u16, 140, 180] {
            let rows = screen(&app, cols, 40);
            let all = rows.join("\n");
            let n =
                find(&rows, "   n     start an agent here").unwrap_or_else(|| panic!("{cols}: no n\n{all}"));
            let o = find(&rows, "   o     open the page").unwrap_or_else(|| panic!("{cols}: no o\n{all}"));
            assert_eq!(n.0, o.0, "{cols}: side by side\n{all}");
            assert!(o.1 > n.1, "{cols}: n first\n{all}");
            // Each key three rows: the rows over and under the letter are the key too.
            assert_eq!(part(&rows[n.0 - 1], n.1, n.1 + 7), "", "{cols}: nothing written over the key\n{all}");
            // The line under them, then the rest at the normal size: the address first.
            let rule =
                find(&rows, "\u{2500}\u{2500}\u{2500}").unwrap_or_else(|| panic!("{cols}: no line\n{all}"));
            assert_eq!(rule.0, n.0 + 3, "{cols}: the line under the keys\n{all}");
            let at = find(&rows, &address).unwrap_or_else(|| panic!("{cols}: no address\n{all}"));
            assert!(at.0 > rule.0, "{cols}\n{all}");
            let small = find(&rows, "Lillignode runs AI coding agents side by side.")
                .unwrap_or_else(|| panic!("{cols}: no small text\n{all}"));
            assert!(small.0 > at.0, "{cols}\n{all}");
            for line in
                ["Found on this machine: claude (Claude Code).", "opens Lillignode's menu.", "never asks"]
            {
                assert!(all.contains(line), "{cols}: {line}\n{all}");
            }
            // No large name.
            assert!(!all.contains('\u{2588}'), "{cols}\n{all}");
        }
        // The gnome where there is room, above the keys; a short window gives it up first.
        let rows = screen(&app, 180, 40);
        assert!(find(&rows, gnome_hat).is_some(), "{}", rows.join("\n"));
        let rows = screen(&app, 100, 14);
        assert!(find(&rows, gnome_hat).is_none(), "{}", rows.join("\n"));
        // Every size from the smallest up: both keys whole.
        for cols in (80u16..=100).step_by(4) {
            for height in (12u16..=40).step_by(2) {
                let rows = screen(&app, cols, height);
                let all = rows.join("\n");
                assert!(
                    find(&rows, "   n     start an agent here").is_some(),
                    "{cols}x{height}: no n\n{all}"
                );
                assert!(find(&rows, "   o     open the page").is_some(), "{cols}x{height}: no o\n{all}");
            }
        }
        // o opens the page from the first screen.
        OPENED.with(|o| o.borrow_mut().clear());
        app.open_page = |a| {
            OPENED.with(|o| o.borrow_mut().push(a.to_string()));
            Ok(())
        };
        app.on_key(press(KeyCode::Char('o')));
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec![address.clone()]);
        // The sidebar says the way forward at every size.
        let rows = screen(&app, 100, 20);
        assert_eq!(part(&rows[1], 0, 27), " No agents yet. Press n.");
    }

    #[test]
    fn a_start_with_agents_back_lands_on_the_first_screen_and_enter_goes_to_them() {
        let dir = std::env::temp_dir().join(format!("lillignode-test-home-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Where new projects go is asked first where the page may start them; not here.
        let config = Config { page: true, page_can_start: false, ..Config::default() };
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 30, cols: 140 },
            Ok(dir.clone()),
            dir.clone(),
            config,
            None,
        );
        app.open_page = |_| Ok(());
        app.engine.ws.start_new("w", Vec::new(), crate::kind::AgentKind::Program, dir.clone()).unwrap();
        // As after a restore: the first screen counts the agents that are back.
        app.home = true;
        app.home_count = app.engine.ws.entries().len();
        let (served, _page) = page_in("home-back");
        let address = served.url();
        app.page_serving(served);
        let rows = screen(&app, 140, 30);
        let all = rows.join("\n");
        assert!(all.contains("open the page"), "{all}");
        assert!(all.contains(&address), "{all}");
        assert!(all.contains("Enter goes to your agents: w"), "{all}");
        // Not in the agent's pane: typing there sends nothing.
        app.on_key(press(KeyCode::Char('x')));
        assert_eq!(app.engine.ws.entries().len(), 1, "x refused on the first screen");
        assert!(
            app.notice.as_deref().unwrap_or("").contains("Enter goes to your agent first."),
            "{:?}",
            app.notice
        );
        assert!(
            app.bar().contains("Enter your agents   n new agent   o open the page   q quit"),
            "{}",
            app.bar()
        );
        // Enter: the agent, one key away.
        app.on_key(press(KeyCode::Enter));
        assert!(!app.on_home());
        let rows = screen(&app, 140, 30);
        assert!(!rows.join("\n").contains("open the page"), "{}", rows.join("\n"));
        // A new start lands on the first screen again; a new agent leaves it.
        app.home = true;
        app.home_count = 1;
        app.engine.ws.start_new("v", Vec::new(), crate::kind::AgentKind::Program, dir.clone()).unwrap();
        app.settle_home();
        assert!(!app.on_home(), "a new agent leaves the first screen for it");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A window wide enough for two agents side by side.
    const WIDE: Rect = Rect { x: 0, y: 0, width: 130, height: 30 };

    #[test]
    fn a_settings_mistake_leads_with_its_fix_and_is_never_cut_before_it() {
        let dir = std::env::temp_dir().join(format!("lillignode-test-settings-fix-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::config::FILE), r#"{"cost": false, "cost_warning_tokens": 500000}"#)
            .unwrap();
        let (config, problem) = crate::config::load(&dir);
        std::fs::remove_dir_all(&dir).ok();
        let fix = "Settings not used; to fix: add \"cost\": true, or take out \"cost_warning_tokens\", which needs it.";
        assert!(problem.as_deref().unwrap().starts_with(fix), "{problem:?}");
        // It says what the defaults leave on and off, as they are.
        let said = problem.as_deref().unwrap();
        let defaults = "the page is on, at port 7501, the agent hub is on, and tokens are read";
        assert!(said.contains(defaults), "{said}");
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 5, cols: 40 },
            Err("tests save nothing".into()),
            std::env::temp_dir(),
            config,
            problem,
        );
        // Another notice after it, and someone needing you before it, in the
        // narrowest window: the fix is still whole.
        app.engine.ws.start_as_named("claude", std::env::temp_dir()).unwrap();
        app.engine.ws.start_as_named("claude", std::env::temp_dir()).unwrap();
        report(&mut app, 1, "?");
        report(&mut app, 2, "?");
        let behind = 1 - app.engine.ws.focused_index().unwrap() as u32;
        report(&mut app, behind + 1, PERMISSION);
        app.notice = Some(
            "Claude Code (b) stopped with an error (exit code 3). It is still in your workspace. Switch to \
             it, then r to start it again or x to remove it."
                .into(),
        );
        let rows = screen(&app, crate::ui::MIN_COLS, crate::ui::MIN_ROWS);
        let text = rows.iter().map(|r| r.trim().to_string()).collect::<Vec<_>>().join(" ");
        assert!(text.contains(fix), "{text}");
        let waiting = app.engine.ws.entries()[behind as usize].label();
        let (who, at_fix) = (text.find(waiting.as_str()), text.find(fix));
        assert!(who.is_some() && who < at_fix, "who needs you is still first: {text}");
        assert!(text.contains("Ctrl+Q then Tab to go to it."), "{text}");

        // It has been seen once a menu key is used; it is still said on the way out.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Esc));
        assert!(!app.notice_text().unwrap_or_default().contains("settings file"));
        assert!(app.start_problems[0].starts_with(fix));
        // The page is told for the whole run: it has no menu key to see it go.
        let copied = app.engine.copy(std::time::SystemTime::now()).settings_problem;
        assert!(copied.as_deref().is_some_and(|p| p.starts_with(fix)), "{copied:?}");
    }

    #[test]
    fn the_menu_key_pressed_twice_closes_the_menu_and_never_quits() {
        let mut app = app_with_claude_agents(2);
        for id in 1..=2 {
            report(&mut app, id, "state=idle:app=claude-code");
        }
        for menu_key in [KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL), press(KeyCode::F(12))] {
            app.on_key(menu_key);
            assert!(matches!(app.mode, Mode::Menu));
            app.on_key(menu_key);
            assert!(matches!(app.mode, Mode::Normal), "the menu key again closes the menu");
            assert!(!app.engine.closing(), "and does not quit");
        }
        // A key held with Ctrl or Alt is not a command.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
        assert!(matches!(app.mode, Mode::Normal));
        assert_eq!(app.engine.ws.entries().len(), 2);
    }

    /// Menu, n, then each answer typed and Enter pressed after it.
    fn answer_form(app: &mut App<Fake>, answers: &[&str]) {
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('n')));
        for answer in answers {
            for c in answer.chars() {
                app.on_key(press(KeyCode::Char(c)));
            }
            app.on_key(press(KeyCode::Enter));
        }
    }

    #[test]
    fn with_no_options_and_the_kind_its_name_suggests_an_agent_starts_without_a_last_question() {
        let mut app = app_with_claude_agents(0);
        answer_form(&mut app, &["", "", ""]);
        assert!(matches!(app.mode, Mode::Normal));
        assert_eq!(app.engine.ws.entries().len(), 1);
        assert_eq!(app.engine.ws.entries()[0].kind(), AgentKind::ClaudeCode);
        assert!(app.notice.clone().unwrap().starts_with("Started Claude Code in "));
    }

    #[test]
    fn a_workspace_that_cannot_be_saved_is_said_after_each_change_and_the_change_stands() {
        // A file where the folder should be: nothing can be saved in it.
        let not_a_folder =
            std::env::temp_dir().join(format!("lillignode-app-no-save-{}", std::process::id()));
        std::fs::write(&not_a_folder, "x").unwrap();
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 30, cols: 120 },
            Ok(not_a_folder.clone()),
            std::env::temp_dir(),
            Config::default(),
            None,
        );
        let failed = |app: &App<Fake>| {
            let said = app.notice_text().unwrap_or_default();
            assert!(said.starts_with("Could not save your workspace (could not create the folder"), "{said}");
            assert!(
                said.contains(
                    "The last saved workspace is unchanged; changes since then will not be restored."
                ),
                "{said}"
            );
        };
        failed(&app);
        app.notice = None;
        answer_form(&mut app, &["", "", ""]);
        assert_eq!(app.engine.ws.entries().len(), 1, "the agent started all the same");
        failed(&app);
        app.notice = None;
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.engine.ws.entries().is_empty());
        failed(&app);
        // The same words on the way out, for the terminal.
        assert_eq!(app.save().err(), app.save_problem);
        let _ = std::fs::remove_file(&not_a_folder);
    }

    #[test]
    fn the_page_being_on_or_not_is_said_once_with_where_it_is_or_what_to_do() {
        let room = 2 * usize::from(crate::ui::MIN_COLS);
        let mut app = app_with_claude_agents(1);
        let word = "abcdefghijkmnpqr";
        app.notice = Some("Earlier notice.".into());
        assert!(!app.status_report_text().contains("The page"), "nothing said of a page not started");
        app.page_started(Ok(format!("http://127.0.0.1:7501/{word}/")));
        let said = app.notice.clone().unwrap();
        assert!(
            said.ends_with(&format!(
                "The page is on: http://127.0.0.1:7501/{word}/  Anyone with this address can see your agents. \
                 Ctrl+Q then s shows it again."
            )),
            "{said}"
        );
        assert!(said.starts_with("Earlier notice."), "what was up stays, before it");
        // Alone, it fits the two notice rows of the narrowest window whole,
        // with the longest address there is.
        app.notice = None;
        app.page_started(Ok(format!("http://127.0.0.1:65535/{word}/")));
        let said = app.notice.clone().unwrap();
        assert!(said.chars().count() <= room, "{} characters: {said}", said.chars().count());
        assert!(said.ends_with("Ctrl+Q then s shows it again."), "{said}");
        // Found by a review: started with a notice already up (an agent
        // that could not continue), the address and the way to see it
        // again were both cut from the two rows of a narrow window. Now
        // the way to see it again is kept, whatever was up before.
        let mut busy = app_with_claude_agents(1);
        busy.notice = Some(
            "Claude Code (api) could not continue its earlier conversation (there may have been nothing in \
             it yet), so it started a new conversation. If there was an earlier one, the agent's own resume \
             command may still find it."
                .into(),
        );
        busy.page_started(Ok(format!("http://127.0.0.1:65535/{word}/")));
        let fitted = busy.notice_fitted(room).unwrap();
        assert!(fitted.chars().count() <= room, "{fitted}");
        assert!(fitted.ends_with("Ctrl+Q then s shows it again."), "{fitted}");
        // And the address is never shown in part: whole, or not at all.
        assert!(!fitted.contains("127.0.0.1") || fitted.contains(&format!("/{word}/")), "{fitted}");
        // The status report has the address whole, at its foot, with or
        // without an agent open.
        let report = app.status_report_text();
        assert!(report.contains(&format!("\nThe page: http://127.0.0.1:65535/{word}/\n")), "{report}");
        assert!(
            report.trim_end().ends_with(
                "screen while Lillignode is open. The address stays the same from one start to the next. \
                 For a new address now: Ctrl+Q, then w."
            ),
            "{report}"
        );
        assert!(!report.contains("type"), "a page that is read only is not said to type: {report}");
        let mut empty = app_with_claude_agents(0);
        empty.page_started(Ok(format!("http://127.0.0.1:7501/{word}/")));
        let report = empty.status_report_text();
        assert!(report.starts_with("No agent is open.\n"), "{report}");
        assert!(report.contains(&format!("The page: http://127.0.0.1:7501/{word}/")), "{report}");

        // Not started: the port, the system's reason, that agents are not
        // affected, and what to do, which is kept however long the reason.
        app.notice = None;
        app.config.page_port = 65535;
        let reason = "Only one usage of each socket address (protocol/network address/port) is normally \
                      permitted. (os error 10048)";
        app.page_started(Err(reason.into()));
        let said = app.notice.clone().unwrap();
        assert!(said.starts_with("The page was not started on port 65535 (Only one usage"), "{said}");
        assert!(said.contains("Agents work as before."), "{said}");
        let fitted = app.notice_fitted(room).unwrap();
        assert!(fitted.chars().count() <= room, "{fitted}");
        assert!(fitted.ends_with("or take \"page\" out."), "{fitted}");
    }

    #[test]
    fn a_page_that_can_type_is_said_to_wherever_its_address_is_shown() {
        let room = 2 * usize::from(crate::ui::MIN_COLS);
        let mut app = app_with_claude_agents(1);
        let word = "abcdefghijkmnpqr";
        app.page_types = true;
        app.notice = None;
        app.page_started(Ok(format!("http://127.0.0.1:65535/{word}/")));
        let said = app.notice.clone().unwrap();
        assert_eq!(
            said,
            format!(
                "The page is on: http://127.0.0.1:65535/{word}/  Anyone with this address can see your \
                 agents and type to them. Ctrl+Q then s shows it again."
            )
        );
        // Whole, in the two notice rows of the narrowest window, with the
        // longest address there is.
        assert!(said.chars().count() <= room, "{} characters: {said}", said.chars().count());
        let report = app.status_report_text();
        assert!(
            report.contains(
                "They can also type to any agent from it: \"page_can_type\" is on in your settings file. \
                 While it can type, the address is new each time Lillignode starts. For a new address now: \
                 Ctrl+Q, then w."
            ),
            "{report}"
        );
    }

    /// A page being served for a test, on any free port, its word kept in
    /// a folder of the test's own.
    fn page_in(name: &str) -> (page::Served, crate::Scratch) {
        let folder = crate::Scratch::new(&format!("lillignode-app-{name}"));
        let (_publisher, reader) = crate::snapshot::channel();
        (page::serve(reader, 0, Some(&folder), None).unwrap(), folder)
    }

    thread_local! {
        static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// The first start with nothing running: the page's address large, one offer to open it, then
    /// where new projects go. Each asked once; any other key closes the ask and does what it does.
    #[test]
    fn every_start_offers_the_page_and_the_first_asks_where_projects_go() {
        use ratatui::backend::TestBackend;
        use ratatui::style::Modifier;
        let launch = |dir: &PathBuf| {
            let config = Config { page: true, page_can_start: true, ..Config::default() };
            let mut app = App::launch(
                Fake::default(),
                Size { rows: 30, cols: 100 },
                Ok(dir.clone()),
                dir.clone(),
                config,
                None,
            );
            // Never a real browser or dialog in a test.
            app.open_page = |url| {
                OPENED.with(|o| o.borrow_mut().push(url.to_string()));
                Ok(())
            };
            app.choose_folder = |_, _| Ok(None);
            app
        };
        let drawn = |app: &App<Fake>| {
            let mut term = ratatui::Terminal::new(TestBackend::new(100, 30)).unwrap();
            term.draw(|f| crate::ui::draw(f, app)).unwrap();
            let buf = term.backend().buffer().clone();
            (0..30u16)
                .map(|y| {
                    let row: String = (0..100u16).map(|x| buf[(x, y)].symbol().to_string()).collect();
                    let bold = (0..100u16).any(|x| {
                        buf[(x, y)].symbol() != " " && buf[(x, y)].modifier.contains(Modifier::BOLD)
                    });
                    (row.trim().trim_start_matches('│').trim().to_string(), bold)
                })
                .collect::<Vec<_>>()
        };
        let dir = std::env::temp_dir().join(format!("lillignode-first-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut app = launch(&dir);
        let (served, _page) = page_in("first-run");
        let address = served.url();
        app.page_serving(served);
        let rows = drawn(&app);
        assert!(
            rows.iter().any(|(r, bold)| r == &address && *bold),
            "the address on its own row, bold: {rows:?}"
        );
        let at = rows.iter().position(|(r, _)| r == &address).unwrap();
        // With nothing running the offer is on the welcome screen, and the bar keeps the start's notice.
        assert!(
            rows.iter().any(|(r, _)| r.starts_with("The page is on:")),
            "the notice in the bar: {rows:?}"
        );
        assert_eq!(
            rows[at + 1].0,
            "Anyone with this address can see your agents.",
            "who can read it, under the address: {rows:?}"
        );
        // The offer is the o key, at the top beside n.
        assert!(rows.iter().any(|(r, _)| r.contains("o     open the page")), "{rows:?}");
        app.on_key(press(KeyCode::Char('o')));
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec![address.clone()]);
        // Then where new projects go, with the path shown.
        let home = crate::config::default_projects_folder();
        let rows = drawn(&app);
        let asked = "Where do new projects go?  Enter in this folder · c choose another".to_string();
        assert!(rows.iter().any(|(r, _)| r.starts_with(&asked)), "{asked} in {rows:?}");
        assert!(rows.iter().any(|(r, _)| r == &home.display().to_string()), "the folder shown: {rows:?}");
        // c with nothing chosen keeps the question.
        app.on_key(press(KeyCode::Char('c')));
        assert!(drawn(&app).iter().any(|(r, _)| r.starts_with(&asked)));
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.config.projects_folder.as_deref(), Some(home.as_path()));
        let file = std::fs::read_to_string(dir.join(crate::config::FILE)).unwrap();
        assert!(file.contains("\"projects_folder\""), "{file}");
        assert!(!drawn(&app).iter().any(|(r, _)| r.starts_with("Where do new projects")));
        // Started again: the address large and the offer again, every start; where projects go is not asked.
        let mut again = launch(&dir);
        again.config.projects_folder = Some(home.clone());
        let (served, _page) = page_in("first-run-2");
        let address = served.url();
        again.page_serving(served);
        let rows = drawn(&again);
        assert!(rows.iter().any(|(r, bold)| r == &address && *bold), "{rows:?}");
        assert!(rows.iter().any(|(r, _)| r.contains("o     open the page")), "{rows:?}");
        assert!(!rows.iter().any(|(r, _)| r.starts_with("Where do new projects")), "{rows:?}");
        again.on_key(press(KeyCode::Enter));
        // The menu key puts the offer away too and opens the menu: what is done from the menu is said in the bar.
        let mut menu = launch(&dir);
        menu.config.projects_folder = Some(home.clone());
        let (served, _page) = page_in("first-run-menu");
        menu.page_serving(served);
        assert_eq!(menu.first_ask(), Some(FirstAsk::OpenPage));
        menu.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert_eq!(menu.first_ask(), None, "the offer put away");
        assert!(matches!(menu.mode, Mode::Menu), "and the menu open");
        // Something done from the page puts the offer away too: the page is open, and the bar says what it did.
        let mut used = launch(&dir);
        used.config.projects_folder = Some(home.clone());
        used.engine.ws.start_new("u", Vec::new(), crate::kind::AgentKind::Program, dir.clone()).unwrap();
        let (served, _page) = page_in("first-run-used");
        used.page_serving(served);
        assert_eq!(used.first_ask(), Some(FirstAsk::OpenPage));
        used.said_from_page("Started the team \"web\".");
        assert_eq!(used.first_ask(), None, "the offer put away");
        let rows = drawn(&used);
        assert!(rows.iter().any(|(r, _)| r.starts_with("From the page: Started the team")), "{rows:?}");
        // Started again with an agent back from the last run: the first screen, with o and the address;
        // o opens the page, and Enter goes to the agent.
        let mut with = launch(&dir);
        with.config.projects_folder = Some(home.clone());
        with.engine.ws.start_new("w", Vec::new(), crate::kind::AgentKind::Program, dir.clone()).unwrap();
        // As a restore does: the agent is back before the first screen is shown.
        (with.home, with.home_count) = (true, 1);
        let (served, _page) = page_in("first-run-5");
        let address = served.url();
        with.page_serving(served);
        let rows = drawn(&with);
        assert!(rows.iter().any(|(r, _)| r.contains("o     open the page")), "{rows:?}");
        assert!(rows.iter().any(|(r, bold)| r == &address && *bold), "{rows:?}");
        let at = rows.iter().position(|(r, _)| r == &address).unwrap();
        assert_eq!(rows[at + 1].0, "Anyone with this address can see your agents.", "{rows:?}");
        let opened = OPENED.with(|o| o.borrow().len());
        with.on_key(press(KeyCode::Char('o')));
        assert_eq!(OPENED.with(|o| o.borrow().len()), opened + 1);
        assert!(with.on_home(), "still on the first screen");
        with.on_key(press(KeyCode::Enter));
        assert!(!drawn(&with).iter().any(|(r, _)| r.contains("open the page")), "at the agent");

        // Another first start: a key that is not an answer closes the offer and does what it does.
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let mut app = launch(&other);
        let (served, _page) = page_in("first-run-3");
        app.page_serving(served);
        app.on_key(press(KeyCode::Char('n')));
        assert!(matches!(app.mode, Mode::NewAgent(_)), "n still starts an agent");
        let mut again = launch(&other);
        let (served, _page) = page_in("first-run-4");
        again.page_serving(served);
        assert_eq!(again.first_ask(), Some(FirstAsk::OpenPage), "offered again on the next start");
        assert_eq!(OPENED.with(|o| o.borrow().len()), 2, "opened only on o");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A first start for the folder dialog's tests: the page served, its offer answered, and
    /// "Where do new projects go?" asked. Never a real browser or dialog.
    fn at_projects_ask(name: &str, choose: fn(Option<&Path>, &str) -> Chosen) -> (App<Fake>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("lillignode-chooser-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = Config { page: true, page_can_start: true, ..Config::default() };
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 30, cols: 100 },
            Ok(dir.clone()),
            dir.clone(),
            config,
            None,
        );
        app.open_page = |_| Ok(());
        app.choose_folder = choose;
        let (served, _page) = page_in(&format!("chooser-{name}"));
        app.page_serving(served);
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.first_ask(), Some(FirstAsk::ProjectsFolder));
        (app, dir)
    }

    /// Where new projects go is asked at every start until it is answered,
    /// even with an agent open; putting it away is not an answer.
    #[test]
    fn where_new_projects_go_is_asked_until_answered_even_with_an_agent_open() {
        let dir = std::env::temp_dir().join(format!("lillignode-ask-agent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let start = |dir: &PathBuf| {
            let config = Config { page: true, page_can_start: true, ..Config::default() };
            let mut app = App::launch(
                Fake::default(),
                Size { rows: 30, cols: 100 },
                Ok(dir.clone()),
                dir.clone(),
                config,
                None,
            );
            app.open_page = |_| Ok(());
            app.engine.ws.start_as_named("claude", std::env::temp_dir()).unwrap();
            // As if it came back with the start.
            app.home_count = 1;
            let (served, _page) = page_in("ask-agent");
            app.page_serving(served);
            app.on_key(press(KeyCode::Enter));
            app
        };
        let mut app = start(&dir);
        assert_eq!(app.first_ask(), Some(FirstAsk::ProjectsFolder), "asked with an agent open");
        let shown = screen(&app, 100, 30).join("\n");
        assert!(shown.contains("Where do new projects go?"), "{shown}");
        app.on_key(press(KeyCode::Char('x')));
        assert_eq!(app.first_ask(), None, "put away");
        let app = start(&dir);
        assert_eq!(app.first_ask(), Some(FirstAsk::ProjectsFolder), "not answered: asked again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Setting where new projects go on the page answers the question: it
    /// is put away, a later Enter changes nothing, and no agent starts.
    #[test]
    fn setting_the_folder_on_the_page_answers_the_question_and_starts_nothing() {
        let (mut app, dir) = at_projects_ask("page-sets", |_, _| Ok(None));
        let run = app.engine.run().to_string();
        let home = dir.join("Projects here");
        let (o, w) = app.projects_folder_from_page(&run, &home.display().to_string());
        assert_eq!(o, TypedOutcome::Sent, "{w}");
        assert_eq!(app.first_ask(), None, "answered");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.config.projects_folder.as_deref(), Some(home.as_path()), "Enter changed nothing");
        assert!(app.engine.ws.entries().is_empty(), "no agent started");
        assert!(!home.exists(), "nothing made");
        let _ = std::fs::remove_dir_all(&dir);
    }

    static SLOW_RELEASE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static SLOW_PICKS: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

    /// A dialog the person takes their time over: open until released (four seconds at most).
    fn slow_chooser(_from: Option<&Path>, _title: &str) -> Result<Option<PathBuf>, String> {
        let began = Instant::now();
        while !SLOW_RELEASE.load(std::sync::atomic::Ordering::SeqCst)
            && began.elapsed() < Duration::from_secs(4)
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(SLOW_PICKS.lock().unwrap().clone())
    }

    /// While the folder dialog is open, Lillignode goes on: keys, agents and the page are
    /// answered, and the folder picked is taken when the dialog closes.
    #[test]
    fn lillignode_keeps_answering_while_the_folder_dialog_is_open() {
        let (mut app, dir) = at_projects_ask("open", slow_chooser);
        let picked = dir.join("picked");
        *SLOW_PICKS.lock().unwrap() = Some(picked.clone());
        let began = Instant::now();
        app.on_key(press(KeyCode::Char('c')));
        assert!(began.elapsed() < Duration::from_secs(1), "c waited {:?} on the dialog", began.elapsed());
        app.after_events();
        let said = app.notice.clone().unwrap_or_default();
        assert!(said.contains("The folder dialog is open"), "{said}");
        assert_eq!(app.config.projects_folder, None, "nothing until a folder is picked");
        SLOW_RELEASE.store(true, std::sync::atomic::Ordering::SeqCst);
        let until = Instant::now() + Duration::from_secs(5);
        while app.config.projects_folder.is_none() && Instant::now() < until {
            app.after_events();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(app.config.projects_folder.as_deref(), Some(picked.as_path()));
        assert_eq!(app.first_ask(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    static TITLES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    fn titled_chooser(_from: Option<&Path>, title: &str) -> Result<Option<PathBuf>, String> {
        TITLES.lock().unwrap().push(title.to_string());
        Ok(None)
    }

    /// The dialog's title fits the question asked: where new projects go, not a crew's folder.
    #[test]
    fn the_folder_dialog_for_new_projects_says_so_in_its_title() {
        let (mut app, dir) = at_projects_ask("title", titled_chooser);
        app.on_key(press(KeyCode::Char('c')));
        let until = Instant::now() + Duration::from_secs(5);
        while TITLES.lock().unwrap().is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let titles = TITLES.lock().unwrap().clone();
        assert_eq!(titles, vec![crate::desktop::TITLE_PROJECTS_HOME.to_string()]);
        assert!(titles[0].contains("new projects") && !titles[0].contains("crew"), "{titles:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    static FROMS: std::sync::Mutex<Vec<Option<PathBuf>>> = std::sync::Mutex::new(Vec::new());

    fn from_chooser(from: Option<&Path>, _title: &str) -> Result<Option<PathBuf>, String> {
        FROMS.lock().unwrap().push(from.map(Path::to_path_buf));
        Ok(None)
    }

    /// The dialog opens where new projects would go now (or the nearest folder of it that
    /// exists), never left to the system's own starting place.
    #[test]
    fn the_folder_dialog_opens_at_the_current_projects_folder() {
        let (mut app, dir) = at_projects_ask("from", from_chooser);
        app.on_key(press(KeyCode::Char('c')));
        let until = Instant::now() + Duration::from_secs(5);
        while FROMS.lock().unwrap().is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let froms = FROMS.lock().unwrap().clone();
        let current = app.config.projects_folder();
        let nearest = current.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf);
        assert!(nearest.is_some(), "some folder of {current:?} exists");
        assert_eq!(froms, vec![nearest], "opened at the projects folder {current:?}");
        // A projects folder whose parents are not made yet opens at the nearest one that is.
        let deep = dir.join("not-yet").join("made").join("Lillignode");
        assert_eq!(dialog_start(&deep), Some(dir.clone()));
        assert_eq!(dialog_start(&dir), Some(dir.clone()), "an existing folder opens at itself");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A dialog that cannot be shown (Lillignode started in a hidden window, say).
    fn unshown_chooser(_from: Option<&Path>, _title: &str) -> Result<Option<PathBuf>, String> {
        Err("The folder dialog could not be shown on this screen.".to_string())
    }

    /// When the dialog cannot be shown, that is said, and the folder is typed instead.
    #[test]
    fn a_folder_dialog_that_cannot_be_shown_falls_back_to_typing_the_path() {
        let (mut app, dir) = at_projects_ask("unshown", unshown_chooser);
        app.on_key(press(KeyCode::Char('c')));
        let until = Instant::now() + Duration::from_secs(5);
        while !app.notice.clone().unwrap_or_default().contains("could not be shown") && Instant::now() < until
        {
            app.after_events();
            std::thread::sleep(Duration::from_millis(20));
        }
        let said = app.notice.clone().unwrap_or_default();
        assert!(
            said.contains("could not be shown") && said.contains("Type the folder's full path"),
            "{said}"
        );
        let typed = dir.join("typed here");
        for c in typed.display().to_string().chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.config.projects_folder.as_deref(), Some(typed.as_path()), "{:?}", app.notice);
        assert_eq!(app.first_ask(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn w_in_the_menu_gives_the_page_a_new_address_and_says_so() {
        let room = 2 * usize::from(crate::ui::MIN_COLS);
        let menu = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        // No page: said, and nothing changed.
        let mut app = app_with_claude_agents(1);
        app.on_key(menu);
        app.on_key(press(KeyCode::Char('w')));
        assert_eq!(
            app.notice.as_deref(),
            Some("The page is not on, so it has no address to change. Nothing was changed.")
        );

        let (served, folder) = page_in("w");
        let before = served.url();
        app.page_serving(served);
        assert!(app.notice.as_deref().unwrap().contains(&format!("The page is on: {before}")));
        // Asked first, keys first; anything but y leaves it as it was.
        for no in [press(KeyCode::Char('n')), press(KeyCode::Esc), press(KeyCode::Enter)] {
            app.on_key(menu);
            app.on_key(press(KeyCode::Char('w')));
            assert!(matches!(app.mode, Mode::Confirm(Confirm::NewAddress)));
            assert!(
                app.bar().starts_with(
                    "Give the page a new address? y / n   The address it has now stops working at once"
                ),
                "{}",
                app.bar()
            );
            app.on_key(no);
            assert!(matches!(app.mode, Mode::Normal));
            assert_eq!(app.page_address.as_deref(), Some(before.as_str()), "left as it was");
            assert_eq!(app.notice.as_deref(), Some("The page's address was left as it was."));
        }
        let kept = std::fs::read_to_string(folder.join(page::WORD_FILE)).unwrap();
        assert!(before.ends_with(&format!("/{}/", kept.trim())), "the file too");
        let yes = |app: &mut App<Fake>| {
            app.on_key(menu);
            app.on_key(press(KeyCode::Char('w')));
            app.on_key(press(KeyCode::Char('y')));
        };
        yes(&mut app);
        let after = app.page_address.clone().unwrap();
        assert_ne!(after, before);
        assert_eq!(after.len(), before.len(), "the same address but for its word");
        let said = app.notice.clone().unwrap();
        assert_eq!(
            said,
            format!(
                "New page address: {after}  The old one has stopped working, for open pages too. Ctrl+Q then \
                 s shows it again."
            )
        );
        // It fits the two notice rows whole even at the longest address:
        // this one's port may be a digit or two shorter.
        assert!(said.chars().count() + 2 <= room, "{said}");
        assert!(matches!(app.mode, Mode::Normal), "back at the agent");
        // The status report has the new one, and the file keeps it.
        assert!(app.status_report_text().contains(&format!("The page: {after}\n")));
        let kept = std::fs::read_to_string(folder.join(page::WORD_FILE)).unwrap();
        assert!(after.ends_with(&format!("/{}/", kept.trim())), "{after} {kept}");

        // It cannot be kept: the new address is still the one in use, and
        // the notice says the next start will make another.
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::write(&folder, "a file where the folder was").unwrap();
        yes(&mut app);
        let third = app.page_address.clone().unwrap();
        assert_ne!(third, after);
        let said = app.notice.clone().unwrap();
        assert!(
            said.starts_with(&format!("New page address: {third}  The old one has stopped working")),
            "{said}"
        );
        assert!(said.contains("It could not be kept ("), "{said}");
        assert!(said.ends_with("so the next start makes another. Ctrl+Q then s shows it again."), "{said}");
        assert!(app.status_report_text().contains("The address could not be kept ("));
        let _ = std::fs::remove_file(&folder);
    }

    fn typing_app(agents: &[&str]) -> (App<Fake>, Rc<RefCell<Vec<String>>>, String) {
        let backend = Fake::default();
        let sent = backend.sent.clone();
        let config = Config { page: true, page_can_type: true, ..Config::default() };
        let mut app = App::launch(
            backend,
            Size { rows: 5, cols: 40 },
            Err("tests save nothing".into()),
            std::env::temp_dir(),
            config,
            None,
        );
        for name in agents {
            app.engine.ws.start_as_named(name, std::env::temp_dir().join("work")).unwrap();
        }
        app.notice = None;
        let run = app.engine.run().to_string();
        (app, sent, run)
    }

    #[test]
    fn text_from_the_page_goes_to_the_agent_named_then_enter_and_the_terminal_says_so() {
        let (mut app, sent, run) = typing_app(&["first", "second"]);
        let second = app.engine.ws.entries()[0].key().number();
        // The other agent is in front; the text is for this one.
        assert_eq!(app.engine.ws.focused().unwrap().label(), "second (work)");
        let (outcome, words) = app.typed_from_page(&run, second, "run the tests\r\n", false);
        assert_eq!((outcome, words.as_str()), (TypedOutcome::Sent, "Sent to first (work), then Enter."));
        assert_eq!(*sent.borrow(), ["run the tests", "\r"], "as typed, then Enter");
        assert_eq!(app.notice.as_deref(), Some("The page typed to first (work), then Enter."));
        // What a paste has taken out of it is taken out here, and said.
        sent.borrow_mut().clear();
        let (outcome, words) = app.typed_from_page(&run, second, "a\tb\x1b[31m\x03", false);
        assert_eq!(outcome, TypedOutcome::Sent);
        assert_eq!(
            words,
            "Sent to first (work), then Enter. 2 control characters were left out (Esc, Ctrl+C). Its tabs \
             were sent as spaces, so none was taken as a press of Tab."
        );
        assert_eq!(*sent.borrow(), ["a    b[31m", "\r"], "no escape reaches the agent");
        // An agent that takes a paste whole: text that holds the mark that
        // ends a paste cannot end it early, because its Escape is gone.
        app.on_agent_event(AgentEvent::Output(AgentId(1), b"\x1b[?2004h".to_vec()));
        sent.borrow_mut().clear();
        let (outcome, _) = app.typed_from_page(&run, second, "safe\x1b[201~rm -rf x\nmore", false);
        assert_eq!(outcome, TypedOutcome::Sent);
        assert_eq!(*sent.borrow(), ["\x1b[200~safe[201~rm -rf x\rmore\x1b[201~", "\r"], "one paste, whole");
    }

    /// An app whose settings let the page act, saving in a folder of the
    /// test's own that holds the stand-in Board.
    fn acting_app(name: &str) -> (App<Fake>, PathBuf) {
        let folder = std::env::temp_dir().join(format!("lillignode-app-act-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(board::FILE), include_str!("../examples/board-standin.json")).unwrap();
        let config = Config { page: true, page_can_act: true, ..Config::default() };
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 5, cols: 40 },
            Ok(folder.clone()),
            std::env::temp_dir(),
            config,
            None,
        );
        app.notice = None;
        (app, folder)
    }

    /// A card as the page would have shown it: as the Board's file has it.
    fn seen_card(folder: &std::path::Path, id: &str) -> board::Seen {
        let shown = board::read(Some(folder));
        shown
            .decide
            .iter()
            .chain(&shown.yours)
            .chain(&shown.know)
            .find(|c| c.id == id)
            .map(|c| board::Seen { title: c.title.clone(), recommendation: c.recommendation.clone() })
            .unwrap_or_default()
    }

    fn outbox_lines(folder: &std::path::Path) -> Vec<serde_json::Value> {
        std::fs::read_to_string(folder.join(board::OUTBOX))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn acting_on_a_card_from_the_page_writes_the_outbox_and_is_said_in_the_terminal() {
        let (mut app, folder) = acting_app("act");
        let board_before = std::fs::read(folder.join(board::FILE)).unwrap();
        let (outcome, words) = app.acted_from_page("c1", "approve", "", &seen_card(&folder, "c1"), false);
        assert_eq!(
            (outcome, words.as_str()),
            (TypedOutcome::Sent, "Sent: Approve. It waits until the Board no longer lists the card.")
        );
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "From the page's Board: Approve, for \"Keep the old sign-in endpoint for one m…\". It waits in \
                 the Board's outbox until it is picked up."
            )
        );
        let lines = outbox_lines(&folder);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            (&lines[0]["card"], &lines[0]["action"], &lines[0]["note"]),
            (&"c1".into(), &"approve".into(), &"".into())
        );
        assert!(board::parse_time(lines[0]["at"].as_str().unwrap()).is_some(), "with its time");
        assert_eq!(
            std::fs::read(folder.join(board::FILE)).unwrap(),
            board_before,
            "the Board's file is not written"
        );
        // An engine event each time, naming the card.
        let said = app.engine.events_after(0).events;
        let acted: Vec<_> =
            said.iter().map(|(n, e)| e.plain(*n)).filter(|p| p.what == "card-acted").collect();
        assert_eq!(acted.len(), 1);
        assert_eq!(acted[0].label.as_deref(), Some("c1"));
        // Undone within ten seconds: the line is out, and that is said too.
        let (outcome, words) = app.acted_from_page("c1", "approve", "", &board::Seen::default(), true);
        assert_eq!(
            (outcome, words.as_str()),
            (TypedOutcome::Sent, "Undone: Approve. Nothing is waiting for that card.")
        );
        assert!(outbox_lines(&folder).is_empty());
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "From the page's Board: Approve was undone for \"Keep the old sign-in endpoint for one m…\". \
                 Its line was taken out of the outbox."
            )
        );
        let undone = app
            .engine
            .events_after(0)
            .events
            .iter()
            .filter(|(n, e)| e.plain(*n).what == "card-action-undone")
            .count();
        assert_eq!(undone, 1);
        // A Revise carries its note.
        let (outcome, _) =
            app.acted_from_page("c1", "revise", "Say when it goes.", &seen_card(&folder, "c1"), false);
        assert_eq!(outcome, TypedOutcome::Sent);
        assert_eq!(outbox_lines(&folder)[0]["note"], "Say when it goes.");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn acting_on_a_card_is_refused_with_why_and_then_nothing_is_written_or_said() {
        let (mut app, folder) = acting_app("refused");
        let refused = |app: &mut App<Fake>, card: &str, action: &str, note: &str, undo: bool| {
            let (outcome, words) = app.acted_from_page(card, action, note, &seen_card(&folder, card), undo);
            assert_eq!(outcome, TypedOutcome::Refused, "{words}");
            words
        };
        assert_eq!(
            refused(&mut app, "nobody", "approve", "", false),
            "That card is no longer open on the Board. Nothing was sent."
        );
        assert_eq!(
            refused(&mut app, "c5", "approve", "", false),
            "That cannot be done to this card. Nothing was sent."
        );
        assert_eq!(
            refused(&mut app, "c1", "revise", "", false),
            "Revise needs a short note saying what to change. Nothing was sent."
        );
        assert_eq!(
            refused(&mut app, "c1", "approve", "", true),
            "There is nothing to undo for that card. Nothing was changed."
        );
        assert!(outbox_lines(&folder).is_empty());
        assert_eq!(app.notice, None, "nothing happened, so nothing is said");
        assert!(app
            .engine
            .events_after(0)
            .events
            .iter()
            .all(|(n, e)| !e.plain(*n).what.starts_with("card-")));
        // The card was rewritten under its id after the page showed it.
        let shown = seen_card(&folder, "c1");
        let rewritten = include_str!("../examples/board-standin.json").replace(
            "Keep the old sign-in endpoint for one more release?",
            "Remove the old sign-in endpoint today?",
        );
        std::fs::write(folder.join(board::FILE), rewritten).unwrap();
        let (outcome, words) = app.acted_from_page("c1", "approve", "", &shown, false);
        assert_eq!(
            (outcome, words.as_str()),
            (
                TypedOutcome::Refused,
                "That card has changed since the page showed it. Read it again, then decide. Nothing was sent."
            )
        );
        assert!(outbox_lines(&folder).is_empty());
        // Off in the settings: nothing, whatever is asked.
        app.config.page_can_act = false;
        assert_eq!(
            refused(&mut app, "c1", "approve", "", false),
            "This page cannot act on the Board. Nothing was sent."
        );
        assert!(outbox_lines(&folder).is_empty());
        // Nowhere to save: said.
        let (mut nowhere, _, _) = typing_app(&[]);
        nowhere.config.page_can_act = true;
        assert!(
            refused(&mut nowhere, "c1", "approve", "", false).starts_with("Lillignode has nowhere to save")
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_cards_title_in_a_notice_is_only_what_can_be_seen_and_never_long() {
        assert_eq!(shown_title("Keep it?"), "Keep it?");
        // Nothing that draws no character, clears the screen or turns the
        // text after it around.
        assert_eq!(shown_title("a\u{1b}[2J\u{200b}b\u{202e}c\u{7}\nd"), "a[2Jbcd");
        // A title of a great many characters that take no room is not
        // carried into a notice whole.
        assert_eq!(shown_title(&"\u{200b}".repeat(300_000)), "");
        assert_eq!(shown_title(&"x".repeat(5_000)).chars().count(), 60);
        // In the notice it is cut to forty columns, in quotes.
        let (mut app, folder) = acting_app("title");
        let long = include_str!("../examples/board-standin.json").replace(
            "Keep the old sign-in endpoint for one more release?",
            &format!("Fine\\u202e\\u200b. Its line was taken out{}", "!".repeat(400)),
        );
        std::fs::write(folder.join(board::FILE), long).unwrap();
        let (outcome, words) = app.acted_from_page("c1", "hold", "", &seen_card(&folder, "c1"), false);
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        let said = app.notice.clone().unwrap();
        assert!(
            said.starts_with("From the page's Board: Hold, for \"Fine. Its line was taken out!!!"),
            "{said}"
        );
        assert!(said.ends_with("…\". It waits in the Board's outbox until it is picked up."), "{said}");
        assert!(said.chars().count() < 140, "{said}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_page_that_can_act_is_said_to_wherever_its_address_is_shown() {
        let room = 2 * usize::from(crate::ui::MIN_COLS);
        let word = "abcdefghijkmnpqr";
        let address = format!("http://127.0.0.1:65535/{word}/");
        for (types, acts, who, lasts) in [
            (
                false,
                true,
                "Anyone with this address can see your agents and act on your Board.",
                "While it can act on the Board, the address is new each time Lillignode starts.",
            ),
            (
                true,
                true,
                "Anyone with it can see your agents, type to them and act on your Board.",
                "While it can type or act, the address is new each time Lillignode starts.",
            ),
        ] {
            let mut app = app_with_claude_agents(1);
            (app.page_types, app.page_acts) = (types, acts);
            app.notice = None;
            app.page_started(Ok(address.clone()));
            let said = app.notice.clone().unwrap();
            assert_eq!(said, format!("The page is on: {address}  {who} Ctrl+Q then s shows it again."));
            assert!(said.chars().count() <= room, "{} characters: {said}", said.chars().count());
            let report = app.status_report_text();
            assert!(
                report.contains(
                    "They can also act on the cards of your Board from it: \"page_can_act\" is on in your \
                     settings file."
                ),
                "{report}"
            );
            assert!(report.contains(lasts), "{report}");
        }
    }

    #[test]
    fn enter_from_the_page_goes_to_the_agent_named_alone_and_the_terminal_says_so() {
        let (mut app, sent, run) = typing_app(&["first", "second"]);
        let first = app.engine.ws.entries()[0].key().number();
        // The other agent is in front.
        assert_eq!(app.engine.ws.focused().unwrap().label(), "second (work)");
        let (outcome, words) = app.enter_from_page(&run, first);
        assert_eq!((outcome, words.as_str()), (TypedOutcome::Sent, "Pressed Enter in first (work)."));
        assert_eq!(*sent.borrow(), ["\r"], "Enter and nothing else");
        assert_eq!(app.notice.as_deref(), Some("The page pressed Enter in first (work)."));
        // Refused in the terminal's words.
        assert_eq!(
            app.enter_from_page(&run, 999).1,
            "That agent is no longer in your workspace. Nothing was changed."
        );
        assert!(app.enter_from_page("12345", first).1.starts_with("Lillignode was started again"));
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 0 }));
        assert_eq!(
            app.enter_from_page(&run, first),
            (TypedOutcome::Refused, "first (work) is not running, so nothing was sent to it.".to_string())
        );
        app.config.page_can_type = false;
        let second = app.engine.ws.entries()[1].key().number();
        assert_eq!(app.enter_from_page(&run, second).1, "This page is read only. Nothing was sent.");
        assert_eq!(sent.borrow().len(), 1, "nothing more was sent");
    }

    #[test]
    fn start_again_from_the_page_starts_only_a_stopped_agent_and_both_places_say_so() {
        let (mut app, _sent, run) = typing_app(&["first", "second"]);
        let first = app.engine.ws.entries()[0].key().number();
        // Running: nothing to start.
        let (outcome, words) = app.again_from_page(&run, first);
        assert_eq!(outcome, TypedOutcome::Refused, "{words}");
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 1 }));
        assert!(!app.engine.ws.entries()[0].is_running());
        let (outcome, words) = app.again_from_page(&run, first);
        assert_eq!((outcome, words.as_str()), (TypedOutcome::Sent, "Started first (work) again."));
        assert!(app.engine.ws.entries()[0].is_running());
        assert_eq!(app.notice.as_deref(), Some("Started first (work) again."));
        // An old page, and a read-only one: nothing started.
        app.on_agent_event(AgentEvent::Exited(AgentId(3), crate::agent::Exit { code: 1 }));
        assert!(app.again_from_page("12345", first).1.starts_with("Lillignode was started again"));
        app.config.page_can_type = false;
        assert_eq!(app.again_from_page(&run, first).1, "This page is read only. Nothing was started.");
        assert!(!app.engine.ws.entries()[0].is_running());
    }

    #[test]
    fn several_lines_from_the_page_ask_first_in_the_terminals_words() {
        let (mut app, sent, run) = typing_app(&["first"]);
        let first = app.engine.ws.entries()[0].key().number();
        let (outcome, words) = app.typed_from_page(&run, first, "one\ntwo\nthree\n\n", false);
        assert_eq!(outcome, TypedOutcome::Ask);
        assert!(sent.borrow().is_empty(), "nothing is sent before the reader agrees");
        assert!(matches!(app.mode, Mode::Normal), "the terminal is not asked: the page asks its reader");
        assert_eq!(app.notice, None);
        // The same words the terminal asks with, but for its keys.
        app.on_paste(Pasted::from("one\ntwo\nthree"));
        let asked = app.bar();
        app.on_key(press(KeyCode::Char('n')));
        assert_eq!(asked.replace(" y / n  ", ""), words, "the terminal's own question");
        assert!(words.starts_with("Paste 3 lines into first (work) one line at a time? It does not take"));
        // Agreed: line by line, then Enter.
        sent.borrow_mut().clear();
        let (outcome, words) = app.typed_from_page(&run, first, "one\ntwo\nthree", true);
        assert_eq!(
            (outcome, words.as_str()),
            (TypedOutcome::Sent, "Sent to first (work) line by line, then Enter.")
        );
        assert_eq!(*sent.borrow(), ["one\rtwo\rthree", "\r"]);
    }

    #[test]
    fn text_from_the_page_is_refused_in_the_terminals_words_and_nothing_is_sent() {
        let (mut app, sent, run) = typing_app(&["first", "second"]);
        let (first, second) =
            (app.engine.ws.entries()[0].key().number(), app.engine.ws.entries()[1].key().number());
        let refused = |app: &mut App<Fake>, run: &str, agent: u64, text: &str| {
            let (outcome, words) = app.typed_from_page(run, agent, text, true);
            assert_eq!(outcome, TypedOutcome::Refused, "{words}");
            words
        };
        // An agent that is not there.
        assert_eq!(
            refused(&mut app, &run, 999, "x"),
            "That agent is no longer in your workspace. Nothing was changed."
        );
        // A key from another run of Lillignode names another agent.
        let said = refused(&mut app, "12345", first, "x");
        assert!(
            said.starts_with("Lillignode was started again") && said.contains("Nothing was sent."),
            "{said}"
        );
        // Nothing to send, and only control characters.
        assert!(refused(&mut app, &run, first, "\n\n").starts_with("There is nothing to send"));
        assert_eq!(
            refused(&mut app, &run, first, "\x03"),
            "Nothing was pasted: the text was only control characters (Ctrl+C). Nothing was sent."
        );
        // A question open in the window does not hold the page up, and stays open.
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        app.on_key(press(KeyCode::Char('x')));
        assert!(matches!(app.mode, Mode::Confirm(_)));
        let (outcome, words) = app.typed_from_page(&run, second, "x", true);
        assert_eq!(outcome, TypedOutcome::Sent, "{words}");
        assert!(matches!(app.mode, Mode::Confirm(_)), "the window's question is left open");
        app.on_key(press(KeyCode::Char('n')));
        sent.borrow_mut().clear();
        // A stopped agent: the words a paste into it gets.
        app.on_agent_event(AgentEvent::Exited(AgentId(2), crate::agent::Exit { code: 0 }));
        assert_eq!(
            refused(&mut app, &run, second, "x"),
            "second (work) is not running, so nothing was sent to it."
        );
        assert!(sent.borrow().is_empty(), "to nobody: not to it, and not to the agent in front");
        // Off in the settings: nothing, whatever is asked, even if a page
        // were somehow handed the way in.
        app.config.page_can_type = false;
        assert_eq!(refused(&mut app, &run, first, "x"), "This page is read only. Nothing was sent.");
        assert!(sent.borrow().is_empty());
    }

    /// Found by a review: an agent that could not continue its conversation
    /// was given a new one, the workspace could not be saved with it, and
    /// the sentence about the conversation replaced the one about the save
    /// in the same instant. The save failure was never seen.
    #[test]
    fn a_save_failure_goes_first_and_stays_until_a_menu_key_or_a_save_that_works() {
        use crate::state::{SavedAgent, SavedWorkspace};
        let not_a_folder =
            std::env::temp_dir().join(format!("lillignode-app-save-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&not_a_folder);
        std::fs::write(&not_a_folder, "x").unwrap();
        let mut app = App::launch(
            Fake::default(),
            Size { rows: 30, cols: 120 },
            Ok(not_a_folder.clone()),
            std::env::temp_dir(),
            Config::default(),
            None,
        );
        let claude = SavedAgent {
            name: "Claude Code".into(),
            command: "claude".into(),
            kind: Some("claude-code".into()),
            args: vec![],
            folder: std::env::temp_dir(),
            conversation: Some("11111111-2222-4333-8444-555555555555".into()),
            other: Default::default(),
        };
        let _ = app.engine.restore(SavedWorkspace { agents: vec![claude], ..Default::default() });
        app.after_events();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.save_problem, None, "a menu key: it has been seen");

        // It cannot continue, starts a new conversation, and that cannot be
        // saved: both are said, the save first.
        let id = app.engine.ws.entries().len() as u32;
        app.on_agent_event(AgentEvent::Exited(AgentId(id), crate::agent::Exit { code: 1 }));
        let said = app.notice_text().unwrap();
        let save = "Could not save your workspace (";
        let conversation = "could not continue its earlier conversation";
        assert!(said.starts_with(save), "{said}");
        assert!(said.contains(conversation), "{said}");
        assert!(said.find(save) < said.find(conversation), "{said}");

        // Whatever is said next, it stays, and stays first.
        app.notice = Some("Something else happened.".into());
        let said = app.notice_text().unwrap();
        assert!(said.starts_with(save) && said.ends_with("Something else happened."), "{said}");
        // In two rows of the narrowest window its start is kept: what could
        // not be done.
        let narrow = app.notice_fitted(2 * usize::from(crate::ui::MIN_COLS)).unwrap();
        assert!(narrow.starts_with(save), "{narrow}");

        // A key that is not a menu action leaves it.
        app.on_key(press(KeyCode::Char('a')));
        assert!(app.notice_text().unwrap().starts_with(save));
        // The next menu action: seen, so it goes. The other notice stays.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Tab));
        assert!(!app.notice_text().unwrap_or_default().contains(save));

        // It fails again at the next change, and is said again.
        app.on_key(press(KeyCode::Esc));
        answer_form(&mut app, &["", "", ""]);
        assert!(app.notice_text().unwrap().starts_with(save));
        // Once a save works, it is no longer true and no longer said.
        std::fs::remove_file(&not_a_folder).unwrap();
        answer_form(&mut app, &["", "", ""]);
        assert_eq!(app.save_problem, None);
        assert!(!app.notice_text().unwrap_or_default().contains(save));
        let _ = std::fs::remove_dir_all(&not_a_folder);
    }

    #[test]
    fn options_are_asked_for_after_the_program_and_shown_back_before_anything_starts() {
        let mut app = app_with_claude_agents(0);
        answer_form(&mut app, &["codex"]);
        assert!(
            app.bar().starts_with(
                "Options for codex as Codex:    (Enter alone: none   Esc: cancel   Tab: start it as a plain program"
            ),
            "{}",
            app.bar()
        );
        assert_eq!(app.bar_cursor(), Some("Options for codex as Codex: ".chars().count()));
        for c in r#"-a on-request -c "x y""#.chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Enter));
        let bar = app.bar();
        assert!(
            bar.starts_with(
                "Start it as Codex? y / n / k   As Codex: a new conversation each time. Options \
                 [-a][on-request][-c][x y]. n: change it, k: another kind. Program: codex. Folder: "
            ),
            "{bar}"
        );
        assert_eq!(app.bar_cursor(), None);
        assert!(app.engine.ws.entries().is_empty(), "nothing starts before y");
        app.on_key(press(KeyCode::Char('y')));
        assert!(matches!(app.mode, Mode::Normal));
        assert_eq!(app.engine.ws.entries()[0].saved.args, ["-a", "on-request", "-c", "x y"]);
        assert_eq!(app.engine.ws.entries()[0].kind(), AgentKind::Codex);
    }

    #[test]
    fn the_kind_can_be_changed_before_it_starts_and_n_goes_back_with_nothing_lost() {
        let mut app = app_with_claude_agents(0);
        answer_form(&mut app, &["claude"]);
        // Tab at the options: another kind, said on the same line.
        app.on_key(press(KeyCode::Tab));
        assert!(app.bar().starts_with("Options for claude as Codex: "), "{}", app.bar());
        app.on_key(press(KeyCode::Tab));
        assert!(app.bar().starts_with("Options for claude as a plain program: "), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Enter));
        // No options, but not the kind the name suggests: asked.
        let bar = app.bar();
        assert!(
            bar.starts_with(
                "Start it as a plain program? y / n / k   As a plain program: status only if it reports one. \
                 No options. n: change it, k: another kind. Program: claude. Folder: "
            ),
            "{bar}"
        );
        assert!(bar.contains("As a plain program: status only if it reports one."), "{bar}");
        app.on_key(press(KeyCode::Char('k')));
        assert!(app.bar().starts_with("Start it as Claude Code? y / n / k"), "{}", app.bar());
        assert!(app.bar().contains("As Claude Code: it continues its conversation next time."));
        app.on_key(press(KeyCode::Char('k')));
        app.on_key(press(KeyCode::Char('k')));
        // n: back to the start, with the program as typed.
        app.on_key(press(KeyCode::Char('n')));
        assert!(app.bar().starts_with("Agent to start: claude   (Enter alone"), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        assert!(app.bar().starts_with("Options for claude as a plain program: "), "{}", app.bar());
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('y')));
        let e = &app.engine.ws.entries()[0];
        assert_eq!(e.kind(), AgentKind::Program);
        assert_eq!(e.saved.conversation, None, "not given a conversation");
    }

    #[test]
    fn a_kind_chosen_for_one_program_does_not_carry_over_to_another() {
        let mut app = app_with_claude_agents(0);
        answer_form(&mut app, &["claude"]);
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('n')));
        for _ in 0.."claude".len() {
            app.on_key(press(KeyCode::Backspace));
        }
        for c in "aider".chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        app.on_key(press(KeyCode::Enter));
        assert!(app.bar().starts_with("Options for aider as a plain program: "), "{}", app.bar());
    }

    #[test]
    fn options_that_would_give_claude_code_a_second_conversation_cannot_be_started() {
        let mut app = app_with_claude_agents(0);
        answer_form(&mut app, &["claude", "--resume abc", ""]);
        let bar = app.bar();
        assert_eq!(
            bar,
            "Cannot start it as typed. n: change it, k: another kind, Esc: cancel   Take out --resume: \
             Lillignode sets the conversation itself. Or start it as a plain program."
        );
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.engine.ws.entries().is_empty(), "y does nothing while it cannot start");
        // As a plain program it can.
        app.on_key(press(KeyCode::Char('k')));
        app.on_key(press(KeyCode::Char('k')));
        assert!(app.bar().starts_with("Start it as a plain program? y / n / k"), "{}", app.bar());
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.notice.as_deref(), Some("Cancelled. Nothing was started."));
        assert!(app.engine.ws.entries().is_empty());
    }

    #[test]
    fn a_refusal_keeps_what_to_take_out_and_why_in_a_narrow_window() {
        let reason = "Take out --resume: Lillignode sets the conversation itself";
        for width in [60, 95, 120, 150, 200] {
            let mut app = app_with_claude_agents(0);
            app.set_window(Rect::new(0, 0, width, 30));
            answer_form(&mut app, &["claude", "--resume abc", ""]);
            let bar = app.bar();
            assert!(bar.contains(reason), "{width}: {bar}");
            // The keys come first at every width.
            assert!(
                bar.starts_with("Cannot start it as typed. n")
                    || bar.starts_with("n change, k kind, Esc cancel   ")
                    || bar.starts_with("n / k / Esc   "),
                "{bar}"
            );
            if width >= 80 {
                assert!(bar.chars().count() <= width as usize, "{width}: {bar}");
            }
            // What the keys do goes only after the other way out has.
            if width >= 130 {
                assert!(bar.contains("n: change it, k: another kind, Esc: cancel"), "{bar}");
            }
            if width >= 200 {
                assert!(bar.ends_with("Or start it as a plain program."), "{bar}");
            }
        }
    }

    #[test]
    fn a_refusal_names_what_its_keys_do_in_a_word_each_wherever_that_fits() {
        let reason = "Take out --resume: Lillignode sets the conversation itself.";
        let at = |width, options: &str| {
            let mut app = app_with_claude_agents(0);
            app.set_window(Rect::new(0, 0, width, 30));
            answer_form(&mut app, &["claude", options, ""]);
            app.bar()
        };
        let long = "Cannot start it as typed. n: change it, k: another kind, Esc: cancel   ";
        assert_eq!(at(130, "--resume abc"), format!("{long}{reason}"));
        // One column less: a word for each key, and the opening words stay.
        let worded = "n change, k kind, Esc cancel   ";
        assert_eq!(at(129, "--resume abc"), format!("Cannot start it as typed. {worded}{reason}"));
        assert_eq!(at(116, "--resume abc"), format!("Cannot start it as typed. {worded}{reason}"));
        // Then the opening words go, and the keys keep their words.
        assert_eq!(at(115, "--resume abc"), format!("{worded}{reason}"));
        // At 95 columns, where a check by hand found bare keys, the keys
        // keep their words, for the longest option that is refused too, and
        // however long a value is joined to it.
        assert_eq!(at(95, "--resume abc"), format!("{worded}{reason}"));
        let longest = "Take out --session-id: Lillignode sets the conversation itself.";
        assert_eq!(at(95, "--session-id abc"), format!("{worded}{longest}"));
        assert_eq!(
            at(95, "--session-id=0123456789012345678901234567890123456789"),
            format!("{worded}{longest}")
        );
        assert_eq!(at(90, "--resume abc"), format!("{worded}{reason}"));
        // Bare keys only when even a word each does not fit.
        assert_eq!(at(89, "--resume abc"), format!("n / k / Esc   {reason}"));
        assert_eq!(at(80, "--resume abc"), format!("n / k / Esc   {reason}"));
    }

    /// Width is what a line takes on screen, not how many characters it
    /// has: a letter of Chinese, Japanese or Korean takes two columns. A
    /// form counted as fitting in characters ran past the edge and lost its
    /// end.
    #[test]
    fn a_line_with_double_width_letters_is_fitted_by_the_columns_it_takes() {
        // A launcher refuses an option that holds "&"; the reason names
        // the option as typed. Here the folder typed is in Japanese.
        let tries =
            refusal_tries("Take out 設定ファイル: Lillignode sets the conversation itself. Or start it");
        let mut app = app_with_claude_agents(0);
        for width in 60..=170u16 {
            app.set_window(Rect::new(0, 0, width, 30));
            let bar = app.fitted(&tries);
            let fits = fit::width(&bar) <= width as usize;
            // The last form is the shortest there is; every other form
            // shown fits on screen.
            assert!(fits || bar == tries[4], "{width}: {bar}");
            // And the longest that fits is the one shown.
            let longest = tries.iter().find(|t| fit::width(t) <= width as usize).unwrap_or(&tries[4]);
            assert_eq!(&bar, longest, "{width}");
        }
        // Counted in characters, the worded form would be taken to fit
        // here; it is six columns wider than that.
        let worded = &tries[3];
        assert_eq!(fit::width(worded), worded.chars().count() + 6);
        app.set_window(Rect::new(0, 0, worded.chars().count() as u16 + 2, 30));
        assert_eq!(app.fitted(&tries), tries[4], "the worded form does not fit: bare keys");

        // What is cut to fit is cut by columns too, and never through a letter.
        assert_eq!(cut_end("設定ファイルを直す", 9), "設定ファ…");
        let notice = "設定ファイルが壊れています. 壊れています. Then press r.";
        for room in 15..fit::width(notice) {
            let shown = keep_end(notice, room);
            assert!(fit::width(&shown) <= room, "{room}: {shown}");
            assert!(shown.ends_with("Then press r."), "{room}: {shown}");
        }
        // The typing cursor is where the text ends on screen.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('n')));
        for c in "設定".chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        assert_eq!(app.bar_cursor(), Some(fit::width(AGENT_PROMPT) + 4));
    }

    #[test]
    fn an_open_quote_is_said_on_the_last_line() {
        let mut app = app_with_claude_agents(0);
        answer_form(&mut app, &["codex", r#"-m "two words"#, ""]);
        let bar = app.bar();
        assert!(
            bar.contains(r#"Options [-m]["two words]. There is a " with no partner; it was kept as part of the last option. n:"#),
            "{bar}"
        );
    }

    #[test]
    fn a_start_refused_for_another_reason_than_the_folder_does_not_send_you_to_the_folder() {
        let mut app = app_with_claude_agents(0);
        for i in 0..crate::state::MOST_AGENTS {
            app.engine.ws.start_as_named("cmd", std::env::temp_dir().join(format!("f{i}"))).unwrap();
        }
        answer_form(&mut app, &["cmd", "", ""]);
        let notice = app.notice.clone().unwrap();
        assert!(notice.contains("keeps at most 64 agents"), "{notice}");
        assert!(!notice.contains("Correct the folder"), "{notice}");
        assert!(app.bar().starts_with("Start it as a plain program? y / n / k"), "{}", app.bar());
    }

    #[test]
    fn an_opencode_that_ends_with_an_error_says_which_version_is_needed() {
        let mut app = app_with_claude_agents(0);
        app.engine.ws.start_new("opencode", vec![], AgentKind::Program, std::env::temp_dir()).unwrap();
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 1 }));
        assert!(app.notice.clone().unwrap().ends_with(crate::abilities::NEEDS_OPENCODE_2));
    }

    #[test]
    fn an_agent_started_as_a_kind_its_name_does_not_suggest_says_so_when_it_fails() {
        let mut app = app_with_claude_agents(0);
        app.engine.ws.start_new("wrapper", vec![], AgentKind::ClaudeCode, std::env::temp_dir()).unwrap();
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 2 }));
        let notice = app.notice.clone().unwrap();
        assert!(
            notice.ends_with(
                "It was started as Claude Code: if it is not Claude Code, x removes it, then start it again as \
                 a plain program."
            ),
            "{notice}"
        );
        // Started as what its name says, nothing more is said.
        app.engine.ws.start_as_named("claude", std::env::temp_dir()).unwrap();
        app.on_agent_event(AgentEvent::Exited(AgentId(2), crate::agent::Exit { code: 2 }));
        assert!(app.notice.clone().unwrap().ends_with("x to remove it."), "{:?}", app.notice);
    }

    #[test]
    fn typing_at_a_stopped_agent_goes_nowhere_and_never_removes_or_quits() {
        let mut app = app_with_claude_agents(2);
        report(&mut app, 2, "state=idle:app=claude-code");
        let front = app.engine.ws.focused_index().unwrap() as u32 + 1;
        app.on_agent_event(AgentEvent::Exited(AgentId(front), crate::agent::Exit { code: 0 }));
        app.notice = None;
        // Shell habits: "exit", "quit", Enter.
        for c in "exit quit".chars() {
            app.on_key(press(KeyCode::Char(c)));
        }
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.engine.ws.entries().len(), 2, "nothing was removed");
        assert!(!app.engine.closing(), "nothing quit");
        assert!(matches!(app.mode, Mode::Normal), "no question was opened");
        let notice = app.notice.clone().unwrap();
        // One line: no line break and no run of spaces inside it.
        assert_eq!(
            notice,
            "Claude Code (a) has stopped, so what you typed was not sent. Ctrl+Q then r starts it again, \
             or Ctrl+Q then x removes it."
                .replace("Claude Code (a)", &app.focused_label())
        );
        assert!(app.bar().starts_with("Ctrl+Q or F12: menu, then r start again"), "{}", app.bar());

        // Removing it is asked, even though it has stopped.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('x')));
        assert!(app.bar().starts_with("Remove "), "{}", app.bar());
        // The sentence is one line, with no run of spaces
        // inside it but the gap after the keys.
        let bar = app.bar();
        assert!(!bar.contains('\n'), "{bar:?}");
        let (keys, rest) = bar.split_once("? y / n   ").expect("keys first");
        assert!(!keys.contains("  ") && !rest.contains("  "), "{bar:?}");
        assert!(rest.ends_with("out of your workspace. The other agents go on."), "{bar:?}");
        assert!(app.bar().contains("? y / n"), "{}", app.bar());
        app.on_key(press(KeyCode::Char('n')));
        assert_eq!(app.engine.ws.entries().len(), 2);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(app.engine.ws.entries().len(), 1);
    }

    #[test]
    fn no_notice_says_where_typing_goes_so_none_goes_stale_after_tab() {
        // Found in the hand check: after Tab to the right, the notice still
        // said typing went to the left. Where typing goes is for the
        // headings and the bar, which follow every change.
        let mut app = app_with_claude_agents(3);
        app.set_window(WIDE);
        let says_where = |app: &App<Fake>| {
            app.notice_text().unwrap_or_default().to_lowercase().contains("typing goes")
                || app.notice_text().unwrap_or_default().contains(", on the ")
        };
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(app.two_shown());
        assert!(!says_where(&app), "{:?}", app.notice_text());
        assert!(app.bar().ends_with(", on the left."), "{}", app.bar());

        // Tab to the right: the bar follows, and no notice is left saying left.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Esc));
        assert!(app.bar().ends_with(", on the right."), "{}", app.bar());
        assert!(!says_where(&app), "{:?}", app.notice_text());

        // Narrowed and widened again: the notice says two are back, not where typing goes.
        app.set_window(Rect::new(0, 0, 100, 30));
        app.set_window(WIDE);
        assert_eq!(app.notice.as_deref(), Some("There is room again: two agents are side by side."));
        assert!(app.bar().ends_with(", on the right."), "{}", app.bar());
    }

    #[test]
    fn a_refusal_goes_at_the_next_menu_action_and_stops_crowding_who_needs_you() {
        let mut app = app_with_claude_agents(2);
        app.set_window(Rect::new(0, 0, 108, 30));
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(app.notice.clone().unwrap().starts_with("This window is too narrow"));
        let behind = 1 - app.engine.ws.focused_index().unwrap() as u32;
        report(&mut app, behind + 1, PERMISSION);
        assert!(app.notice_text().unwrap().contains("This window is too narrow"), "still up until a key");

        // The next menu action takes the refusal away; who needs you stays.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.notice, None);
        let shown = app.notice_text().unwrap();
        assert!(shown.contains("needs you: permission"), "{shown}");
        assert!(!shown.contains("too narrow"), "{shown}");

        // A notice that replaced the refusal is not taken away with it.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        app.notice = Some("Could not save your workspace (disk full).".into());
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.notice.as_deref(), Some("Could not save your workspace (disk full)."));
    }

    #[test]
    fn two_side_by_side_is_refused_with_the_reason_when_it_cannot_be_shown() {
        // One agent.
        let (mut app, _) = app_with_agent();
        app.set_window(WIDE);
        let size = app.engine.ws.size();
        app.on_key(press(KeyCode::F(12)));
        assert!(!app.bar().contains("v "), "the key is not offered where it would be refused: {}", app.bar());
        app.on_key(press(KeyCode::Char('v')));
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Two agents side by side takes two agents, and one is open."), "{notice}");
        assert!(notice.contains("Nothing was changed."), "{notice}");
        assert!(notice.ends_with("Ctrl+Q then n starts another."), "{notice}");
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, size));

        // Two agents, a window too narrow.
        let mut app = app_with_claude_agents(2);
        app.set_window(Rect::new(0, 0, 108, 30));
        let size = app.engine.ws.size();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        let notice = app.notice.clone().unwrap();
        assert!(
            notice.starts_with(
                "This window is too narrow for two agents side by side: it is 108 columns wide and that \
                 takes 109."
            ),
            "{notice}"
        );
        assert!(notice.ends_with("Widen the window, then Ctrl+Q then v."), "{notice}");
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, size));
        assert!(matches!(app.mode, Mode::Normal));

        // A window too small to show agents at all.
        app.set_window(Rect::new(0, 0, 60, 10));
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(app.notice.clone().unwrap().starts_with("This window is too small to show agents"));
        assert_eq!(app.engine.ws.pair(), None);
    }

    #[test]
    fn v_puts_two_side_by_side_each_sized_to_its_half_and_v_again_goes_back() {
        let mut app = app_with_claude_agents(3);
        app.set_window(WIDE);
        let whole = app.engine.ws.size();
        assert_eq!(whole, Size { rows: 27, cols: 102 });
        app.on_key(press(KeyCode::F(12)));
        assert!(app.bar().ends_with("v two side by side  t team"), "{}", app.bar());
        app.on_key(press(KeyCode::Char('v')));
        // The agent in front (c) on the left, the next (a) beside it.
        assert_eq!(app.engine.ws.pair(), Some(crate::workspace::Pair { left: 2, right: 0 }));
        // Half the width less the rule between them, and a row for the heading.
        assert_eq!(app.engine.ws.size(), Size { rows: 26, cols: 50 });
        for entry in app.engine.ws.entries() {
            let (rows, cols) = entry.term.screen().size();
            assert_eq!((rows.get(), cols.get()), (26, 50), "every agent's terminal is the new size");
        }
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Claude Code (c) and Claude Code (a) are side by side"), "{notice}");
        assert!(
            !notice.to_lowercase().contains("typing"),
            "where typing goes is not a notice's to say: {notice}"
        );
        assert!(notice.ends_with("If one draws badly, Ctrl+Q then v goes back to one."), "{notice}");
        assert!(app.bar().ends_with("Typing goes to Claude Code (c), on the left."), "{}", app.bar());

        // Tab to the one beside it: the keyboard moves, nothing is resized.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Esc));
        assert!(app.bar().ends_with("Typing goes to Claude Code (a), on the right."), "{}", app.bar());
        assert_eq!(app.engine.ws.size(), Size { rows: 26, cols: 50 });

        app.on_key(press(KeyCode::F(12)));
        assert!(app.bar().ends_with("v one agent  t team"), "{}", app.bar());
        app.on_key(press(KeyCode::Char('v')));
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, whole));
        assert_eq!(
            app.notice.as_deref(),
            Some("One agent on screen: Claude Code (a). Every agent was told its new size.")
        );
        assert!(app.bar().ends_with("Typing goes to Claude Code (a)."), "{}", app.bar());
    }

    #[test]
    fn a_window_made_too_narrow_shows_one_agent_says_why_and_comes_back_when_widened() {
        let mut app = app_with_claude_agents(2);
        app.set_window(WIDE);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(app.two_shown());
        app.set_window(Rect::new(0, 0, 100, 30));
        assert!(!app.two_shown());
        // The user's choice is kept; the agents have the whole area for now.
        assert!(app.engine.ws.pair().is_some());
        assert_eq!(app.engine.ws.size(), Size { rows: 27, cols: 72 });
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "Too narrow for two agents now, so only Claude Code (b) is shown. Claude Code (a) was not \
                 stopped or closed. Widen to 109 columns for both, or Ctrl+Q then v to stay with one."
            )
        );
        assert!(app.bar().ends_with("Typing goes to Claude Code (b)."), "no side is named: {}", app.bar());
        // Narrower still says nothing new.
        app.notice = None;
        app.set_window(Rect::new(0, 0, 90, 30));
        assert_eq!(app.notice, None);
        app.set_window(WIDE);
        assert!(app.two_shown());
        assert_eq!(app.engine.ws.size(), Size { rows: 26, cols: 50 });
        assert_eq!(app.notice.as_deref(), Some("There is room again: two agents are side by side."));
        // Narrow again, and this time choose to stay with one: nothing is
        // resized, no question is asked, and widening brings nothing back.
        app.set_window(Rect::new(0, 0, 100, 30));
        let size = app.engine.ws.size();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(matches!(app.mode, Mode::Normal));
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "One agent on screen. Two side by side will not come back when the window is widened. \
                 No agent was resized."
            )
        );
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, size));
        app.set_window(WIDE);
        assert!(!app.two_shown());
    }

    #[test]
    fn a_yes_to_two_after_the_window_became_too_small_says_too_small() {
        let mut app = app_with_claude_agents(2);
        app.set_window(WIDE);
        report(&mut app, 1, PERMISSION);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::View(_))));
        app.set_window(Rect::new(0, 0, 200, 5));
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(app.notice.as_deref(), Some(TOO_SMALL_FOR_VIEW));
        assert_eq!(app.engine.ws.pair(), None);
    }

    #[test]
    fn changing_the_view_while_an_agent_needs_you_asks_first() {
        let mut app = app_with_claude_agents(2);
        app.set_window(WIDE);
        let whole = app.engine.ws.size();
        report(&mut app, 1, PERMISSION);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::View(_))));
        let narrow = app.bar().chars().take(usize::from(crate::ui::MIN_COLS)).collect::<String>();
        assert!(
            narrow.starts_with("Resize every agent now? y / n   Waiting for you: Claude Code (a)."),
            "{narrow}"
        );
        assert_eq!(
            (app.engine.ws.pair(), app.engine.ws.size()),
            (None, whole),
            "nothing happens before the answer"
        );
        app.on_key(press(KeyCode::Char('n')));
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, whole));
        assert_eq!(app.notice.as_deref(), Some("The view was left as it was. No agent was resized."));

        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.two_shown());
        // Going back is asked about too: it is the same resize.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(matches!(app.mode, Mode::Confirm(Confirm::View(_))));
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, whole));

        // A change that would be refused anyway is refused without a question.
        app.set_window(Rect::new(0, 0, 100, 30));
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert!(matches!(app.mode, Mode::Normal));
        assert!(app.notice.clone().unwrap().starts_with("This window is too narrow"));
    }

    #[test]
    fn two_side_by_side_are_drawn_with_a_heading_saying_where_typing_goes() {
        use ratatui::style::Color;
        let mut app = app_with_claude_agents(2);
        let sent = app.engine.ws.entries().len();
        assert_eq!(sent, 2);
        app.set_window(WIDE);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        app.on_agent_event(AgentEvent::Output(AgentId(2), b"words from b".to_vec()));
        app.on_agent_event(AgentEvent::Output(AgentId(1), b"words from a".to_vec()));
        let rows = screen(&app, 130, 30);
        // b is in front, on the left; a is beside it. 28 columns of
        // sidebar, 50 for each agent, one for the rule between them.
        assert_eq!(part(&rows[0], 28, 78), " > TYPING GOES HERE  Claude Code (b)");
        assert_eq!(part(&rows[0], 79, 129), " - not typing here  Claude Code (a)");
        // It says so only while it is true. With the menu open, keys are
        // Lillignode's, and the heading stops claiming them for the agent.
        app.on_key(press(KeyCode::F(12)));
        let menu_open = screen(&app, 130, 30);
        assert_eq!(part(&menu_open[0], 28, 78), " > IN FRONT - keys are Lillignode's now  Claude C…");
        app.on_key(press(KeyCode::Esc));
        // The narrowest each side can be: the words about typing are whole,
        // and it is the name that gives way.
        let narrowest = screen(&app, 109, 30);
        assert_eq!(part(&narrowest[0], 28, 68), " > TYPING GOES HERE  Claude Code (b)");
        assert_eq!(part(&narrowest[0], 69, 109), " - not typing here  Claude Code (a)");
        assert_eq!(part(&rows[1], 28, 78), "words from b");
        assert_eq!(part(&rows[1], 79, 129), "words from a");
        assert!(rows.iter().take(27).all(|r| part(r, 78, 79) == "│"), "a rule between them");

        // The agent beside the one in front starts needing you. Its
        // heading becomes the block and says typing is not going there.
        report(&mut app, 1, PERMISSION);
        let rows = screen(&app, 130, 30);
        assert_eq!(part(&rows[0], 79, 129), " ! NEEDS YOU - you are NOT typing here  Claude Co…");
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(130, 30)).unwrap();
        term.draw(|f| crate::ui::draw(f, &app)).unwrap();
        let buf = term.backend().buffer();
        assert_eq!(buf[(100, 0)].bg, Color::Yellow);
        assert_ne!(buf[(40, 0)].bg, Color::Yellow, "the heading of the agent in front is not the block");
        // The notice still names it and how to reach it, and typing still
        // goes where the bar says: nothing is held.
        assert!(app
            .notice_text()
            .unwrap()
            .starts_with("Claude Code (a) needs you: permission. Ctrl+Q then Tab"));
        assert!(app.bar().ends_with("Typing goes to Claude Code (b), on the left."), "{}", app.bar());
        // In front and needing you: the block says typing goes here.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Esc));
        let rows = screen(&app, 130, 30);
        assert_eq!(part(&rows[0], 79, 129), " > NEEDS YOU - you are typing here  Claude Code (…");
        assert_eq!(part(&rows[0], 28, 78), " - not typing here  Claude Code (b)");
        // The agent in front stops. Its heading no longer says typing goes
        // there: with nothing running in front, keys are Lillignode's, and
        // x would remove it.
        report(&mut app, 1, "state=idle:app=claude-code");
        app.on_agent_event(AgentEvent::Exited(AgentId(1), crate::agent::Exit { code: 0 }));
        let rows = screen(&app, 130, 30);
        assert_eq!(part(&rows[0], 79, 129), " > STOPPED - menu, then r start again, x remove  …");
        // And beside the one in front, a stopped agent's last screen is
        // not left looking live.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Tab));
        app.on_key(press(KeyCode::Esc));
        let rows = screen(&app, 130, 30);
        assert_eq!(part(&rows[0], 79, 129), " - stopped, its last screen  Claude Code (a)");
        assert_eq!(part(&rows[0], 28, 78), " > TYPING GOES HERE  Claude Code (b)");
        // r on an agent that is running says so, and does nothing.
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('r')));
        assert_eq!(
            app.notice.as_deref(),
            Some("Claude Code (b) is already running, so it was not started again. Nothing was changed.")
        );
    }

    #[test]
    fn closing_one_of_two_gives_the_other_the_whole_screen_and_says_so() {
        let mut app = app_with_claude_agents(2);
        app.set_window(WIDE);
        let whole = app.engine.ws.size();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        assert_ne!(app.engine.ws.size(), whole);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('y')));
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "Closed Claude Code (b) and removed it from your workspace. Claude Code (a) has the whole \
                 screen again."
            )
        );
        assert_eq!((app.engine.ws.pair(), app.engine.ws.size()), (None, whole));
    }

    #[test]
    fn everything_lillignode_draws_is_ascii_or_one_of_two_listed_characters() {
        // What Lillignode draws must exist in the fonts Windows terminals
        // use. An agent's own screen is not Lillignode's and is left out.
        let check = |rows: Vec<String>, what: &str| {
            for (y, row) in rows.iter().enumerate() {
                for c in row.chars() {
                    assert!(
                        c.is_ascii() || crate::look::NOT_ASCII.contains(&c),
                        "{what}, row {y}: {c:?} in {row}"
                    );
                }
            }
        };
        let mut app = app_with_claude_agents(0);
        check(screen(&app, 100, 20), "welcome");
        check(screen(&app, 40, 8), "too small");
        app = app_with_claude_agents(6);
        app.engine.ws.start_as_named("cmd", std::env::temp_dir().join("a-folder-with-a-long-name")).unwrap();
        app.engine.ws.start_as_named("nosuch", std::env::temp_dir()).unwrap();
        report(&mut app, 1, "state=working:app=claude-code");
        report(&mut app, 2, PERMISSION);
        report(&mut app, 3, "state=done:app=claude-code");
        report(&mut app, 4, "state=idle:app=claude-code");
        report(&mut app, 5, "state=error:app=claude-code:msg=Ym9vbQ==");
        app.on_agent_event(AgentEvent::Exited(AgentId(6), crate::agent::Exit { code: 3 }));
        app.engine.ws.read_cost_from(None);
        app.notice = Some(format!("{}. Then press r.", "word ".repeat(80).trim_end()));
        for clock in 0..2 {
            app.clock = clock;
            check(screen(&app, 80, 30), "sidebar");
        }
        // Two side by side, one of them needing you.
        app.set_window(WIDE);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('v')));
        app.on_key(press(KeyCode::Char('y')));
        assert!(app.two_shown());
        check(screen(&app, 130, 30), "two side by side");
        app.set_window(Rect::new(0, 0, 80, 30));
        for key in ['s', 'q', 'x', 'n'] {
            app.on_key(press(KeyCode::F(12)));
            check(screen(&app, 80, 30), "menu");
            app.on_key(press(KeyCode::Char(key)));
            check(screen(&app, 80, 30), &format!("after {key}"));
            app.on_key(press(KeyCode::Esc));
        }
    }

    #[test]
    fn a_too_small_window_names_the_menu_keys_first_and_still_says_who_needs_you() {
        let mut app = app_with_claude_agents(2);
        app.too_small = true;
        assert_eq!(app.bar(), "Ctrl+Q or F12: menu, then q to quit");
        report(&mut app, 1, PERMISSION);
        assert!(
            app.bar().starts_with("Ctrl+Q or F12: menu, then Tab goes to who needs you"),
            "{}",
            app.bar()
        );
        assert!(app.bar().ends_with("1 agent needs you."), "{}", app.bar());
        report(&mut app, 2, PERMISSION);
        assert!(app.bar().ends_with("2 agents need you."), "{}", app.bar());
    }

    #[test]
    fn the_status_report_for_any_program_names_its_sender_and_says_what_was_not_checked() {
        let (mut app, _) = app_with_agent();
        app.notice = None;
        let text = app.status_report_text();
        assert!(
            text.contains("Status: Unknown: no report. This program has sent no status report."),
            "{text}"
        );
        assert!(text.contains("No report has been received."), "{text}");
        assert!(!app.after_events(), "nothing was expected of it, so no bell and no notice");
        assert_eq!(app.notice, None);

        report(&mut app, 1, "state=blocked:app=deploy:kind=coffee");
        assert!(app.after_events(), "any program that needs you rings");
        let text = app.status_report_text();
        assert!(text.contains("Status: Needs you. The sidebar shows it as Needs you."), "{text}");
        assert!(text.contains("Sent by: \"deploy\".\n"), "{text}");
        assert!(text.contains("(OSC 7501, revision 0.4). Not checked with this program."), "{text}");
        assert!(!text.contains("Codex"), "{text}");

        report(&mut app, 1, "state=idle");
        let text = app.status_report_text();
        assert!(text.contains("Its reports do not say which program sent them."), "{text}");
        // Not understood, from a program never known to work: no notice.
        report(&mut app, 1, "state=pondering");
        assert!(!app.after_events());
        assert_eq!(app.notice, None);
        assert!(app.status_report_text().contains("Status: Unknown: not understood."));
    }

    #[test]
    fn the_status_report_says_when_reports_name_another_program_than_the_agent_was_started_as() {
        let mut app = app_with_claude_and_codex();
        codex_reports(&mut app, 2, "state=working:app=claude-code");
        let text = app.status_report_text();
        assert!(text.contains("Status: Working."), "{text}");
        assert!(text.contains("Sent by: Claude Code. This agent was started as Codex;"), "{text}");
        assert!(text.contains("Checked with Claude Code 2.1.325."), "{text}");
        assert!(!text.contains("Two things to know about Codex's reports"), "{text}");
    }

    #[test]
    fn the_status_report_says_how_many_bells_were_not_rung() {
        let (mut app, _) = app_with_agent();
        let mut rung = 0;
        for _ in 0..10 {
            report(&mut app, 1, "state=working");
            report(&mut app, 1, "state=blocked");
            rung += u32::from(app.after_events());
        }
        assert_eq!(rung, u32::from(status::BELLS));
        let text = app.status_report_text();
        assert!(text.contains("Bells not rung: 7. It began to need you more often"), "{text}");
        assert!(text.contains("(3 in a row, then one every 20 seconds)"), "{text}");
    }

    /// One Claude Code agent (id 1, asked and answered) and one Codex agent
    /// (id 2), which is in front.
    fn app_with_claude_and_codex() -> App<Fake> {
        let mut app = app_with_claude_agents(1);
        app.engine.ws.start_as_named("codex", std::env::temp_dir().join("web")).unwrap();
        app.notice = None;
        app
    }

    fn codex_reports(app: &mut App<Fake>, id: u32, body: &str) {
        app.on_agent_event(AgentEvent::Output(AgentId(id), format!("\x1b]7501;{body}\x1b\\").into_bytes()));
    }

    #[test]
    fn the_quit_question_names_every_agent_that_does_not_keep_its_conversation() {
        let mut app = app_with_claude_and_codex();
        report(&mut app, 1, "state=working:app=claude-code");
        app.engine.ws.start_as_named("aider", std::env::temp_dir().join("tools")).unwrap();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        let bar = app.bar();
        assert!(bar.ends_with("Codex (web), aider (tools) start new conversations next time."), "{bar}");
        assert!(!bar.contains("Claude Code (a) start"), "{bar}");
    }

    #[test]
    fn the_quit_question_says_a_codex_agent_starts_a_new_conversation_next_time() {
        let mut app = app_with_claude_and_codex();
        report(&mut app, 1, "state=working:app=claude-code");
        codex_reports(&mut app, 2, "state=idle:app=codex");
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        let bar = app.bar();
        assert!(bar.starts_with("Quit and stop 2 running agents? y / n"), "{bar}");
        assert!(bar.ends_with("They come back next time you start Lillignode. Codex (web) starts a new conversation next time."), "{bar}");
        // Said of Codex only: Claude Code continues its conversation.
        assert!(!bar.contains("Claude Code (a) starts"), "{bar}");

        // Two Codex agents: both named, in one sentence.
        app.on_key(press(KeyCode::Char('n')));
        app.engine.ws.start_as_named("codex", std::env::temp_dir().join("api")).unwrap();
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(
            app.bar().ends_with("Codex (web), Codex (api) start new conversations next time."),
            "{}",
            app.bar()
        );

        // None running: nothing said about it.
        let mut app = app_with_claude_agents(1);
        app.on_key(press(KeyCode::F(12)));
        app.on_key(press(KeyCode::Char('q')));
        assert!(app.bar().ends_with("It comes back next time you start Lillignode."), "{}", app.bar());
    }

    #[test]
    fn a_codex_agent_that_needs_you_is_counted_named_and_rings_like_any_other() {
        let mut app = app_with_claude_and_codex();
        assert_eq!(app.engine.ws.focused().unwrap().label(), "Codex (web)");
        report(&mut app, 1, "state=idle:app=claude-code");
        codex_reports(&mut app, 2, "state=working:app=codex");
        assert!(!app.after_events());
        assert_eq!(app.unfinished(), ["Codex (web) (Working)"]);

        codex_reports(&mut app, 2, "state=blocked:app=codex:kind=permission");
        assert!(app.after_events(), "the bell rings for it");
        assert!(!app.after_events(), "once");
        assert_eq!(app.needs_you_count(), 1);
        // From behind another agent, the notice names it.
        app.engine.ws.focus_next();
        let notice = app.needs_you_notice().unwrap();
        assert!(notice.contains("Codex (web)"), "{notice}");

        // Done is settled: quitting would not ask about it.
        codex_reports(&mut app, 2, "state=done:app=codex");
        assert_eq!(app.needs_you_count(), 0);
        assert!(app.unfinished().is_empty(), "{:?}", app.unfinished());
    }

    #[test]
    fn the_status_report_for_codex_says_what_is_true_of_codex() {
        let mut app = app_with_claude_and_codex();
        // Set where Lillignode was started, but it is Claude Code's switch.
        app.status_off_switch = Some("1".into());
        codex_reports(&mut app, 2, "state=blocked:app=codex:kind=permission");
        let text = app.status_report_text();
        assert!(
            text.starts_with("Status report for Codex (web)\n\nStatus: Needs you: permission."),
            "{text}"
        );
        assert!(text.contains("Status question: not asked. A program may report without asking."), "{text}");
        assert!(text.contains("Reports received since it started: 1."), "{text}");
        assert!(text.contains("7501;state=blocked:app=codex:kind=permission"), "{text}");
        assert!(text.contains("Read as: "), "{text}");
        assert!(text.contains("Sent by: Codex.\n"), "{text}");
        assert!(text.contains("(OSC 7501, revision 0.4). Checked with Codex 0.169.0."), "{text}");
        // What Codex does not say, said plainly.
        assert!(text.contains("it reports Idle, so Lillignode shows Idle there"), "{text}");
        assert!(text.contains("Done means its turn ended, not that the work succeeded."), "{text}");
        // Nothing that is only true of Claude Code.
        for wrong in ["CLAUDE_CODE_DISABLE_TERMINAL_TITLE", "Status question: asked", "2.1.325"] {
            assert!(!text.contains(wrong), "{wrong} in: {text}");
        }
        assert!(!text.contains("Checked with Claude Code"), "{text}");

        // The Claude Code agent's report is as it was.
        app.engine.ws.focus_next();
        let text = app.status_report_text();
        assert!(text.starts_with("Status report for Claude Code (a)"), "{text}");
        assert!(text.contains("CLAUDE_CODE_DISABLE_TERMINAL_TITLE is set"), "{text}");
        assert!(text.contains("Status question: asked"), "{text}");
        assert!(text.contains("Checked with Claude Code 2.1.325."), "{text}");
        assert!(!text.contains("Codex"), "{text}");
    }

    #[test]
    fn a_codex_agent_that_reports_nothing_gets_its_own_notice_once_and_its_own_reason() {
        let mut app = app_with_claude_and_codex();
        // Neither applies to Codex: it needs no answer, so no files, and the
        // switch is Claude Code's.
        app.newer_pty_missing = true;
        app.status_off_switch = Some("1".into());
        report(&mut app, 1, "state=idle:app=claude-code");
        app.engine.ws.tick(Instant::now() + status::STARTING_DEADLINE);
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert_eq!(
            notice,
            "Status shows Unknown: Codex is not reporting it. If it is signed out it reports nothing: \
             sign in and it will. Agents work as before; nothing was changed."
        );
        let text = app.status_report_text();
        assert!(
            text.contains("Status: Unknown: no report. Codex sent no status report within 15 seconds"),
            "{text}"
        );
        assert!(text.contains("If it is signed out, sign in and it reports."), "{text}");

        // Once for Codex: a second silent Codex agent says nothing more.
        app.notice = None;
        app.engine.ws.start_as_named("codex", std::env::temp_dir().join("docs")).unwrap();
        app.engine.ws.tick(Instant::now() + status::STARTING_DEADLINE + status::STARTING_DEADLINE);
        app.after_events();
        // Not said again for Codex: only the start itself is said.
        assert_eq!(app.notice.as_deref(), Some("Started Codex (docs)."));

        // Claude Code's reporting failing is a different matter, said once too.
        report(&mut app, 1, "state=pondering:app=claude-code");
        app.after_events();
        let notice = app.notice.clone().unwrap();
        assert!(
            notice.starts_with("Status shows Unknown: CLAUDE_CODE_DISABLE_TERMINAL_TITLE is set here."),
            "{notice}"
        );
    }

    #[test]
    fn a_plain_program_and_codex_never_have_a_cost_and_say_so() {
        let mut app = app_with_claude_and_codex();
        app.engine.ws.read_cost_from(None);
        app.config.cost = true;
        let text = app.status_report_text();
        assert!(text.contains("Lillignode reads cost only for Claude Code."), "{text}");
        assert_eq!(app.engine.ws.focused().unwrap().cost(), Cost::Unknown(WhyNot::NotClaudeCode));
    }

    #[test]
    fn a_phone_let_in_or_kept_out_is_said_in_the_window() {
        use crate::phone_door::Told;
        let mut app = app_with_claude_agents(1);
        app.phone_told(Told::LetIn);
        assert!(app.notice.as_deref().unwrap().starts_with("A phone was let in with your PIN."));
        app.phone_told(Told::Shut(15));
        assert!(app.notice.as_deref().unwrap().contains("for 15 minutes"));
    }
}
