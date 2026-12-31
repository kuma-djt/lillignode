//! The workspace: the agents the user has open, and what became of each.
//!
//! Every saved agent always has an entry here, whether or not it could be
//! started. An agent that could not be restored is shown with the reason and
//! stays in the workspace until the user removes it; nothing is dropped
//! silently.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Exit, Size, StartError, FIX_IN_THE_FILE};
use crate::cost::{self, Cost};
use crate::kind::AgentKind;
use crate::state::{SavedAgent, SavedWorkspace, VERSION};
use crate::status::{self, AgentStatus, Kind, Report, Track, Why};
use crate::terminal::{StatusMessage, Terminal};

/// A resumed agent that stops with an error this soon, before the user has
/// typed anything to it, is taken to have failed to resume.
const RESUME_WINDOW: Duration = Duration::from_secs(15);

/// What Lillignode knows for certain about an agent's program: running, ended,
/// or never started. What a running Claude Code agent is doing is in
/// `Entry::track`, and comes only from the agent's own report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    /// The process ended. It was running, and now it is not.
    Exited(Exit),
    /// It was never started, and why.
    NotStarted(String),
}

impl Status {
    /// The words shown for the program itself.
    pub fn text(&self) -> String {
        match self {
            Status::Running => "Running".into(),
            Status::Exited(e) if e.clean() => "Exited".into(),
            Status::Exited(e) => format!("Exited (error {})", e.code),
            Status::NotStarted(_) => "Not started".into(),
        }
    }
}

/// Names one agent for as long as Lillignode runs. Its place in the list
/// changes when another agent is closed, and its `AgentId` changes each time
/// it is started; its key does neither, and is never given to another agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AgentKey(u64);

impl AgentKey {
    /// The key as a number, for a face that writes it out. It means
    /// nothing but which agent, and only in this run.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// How long an unfinished line holds a hand-off back, at most.
pub const DRAFT_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

pub struct Entry {
    key: AgentKey,
    pub saved: SavedAgent,
    pub status: Status,
    pub term: Terminal,
    /// What the agent has said about its status since it was last started.
    pub track: Track,
    /// Reads what the agent's conversation has used. None for an agent
    /// whose cost Lillignode cannot read at all.
    usage: Option<cost::Reader>,
    id: Option<AgentId>,
    /// How many times anything has been sent to it: typing, a paste, Enter.
    sends: u64,
    /// Since when the person has an unfinished line typed into it in the
    /// window (no Enter since): hand-offs wait for it (the draft wait).
    typed_since: Option<Instant>,
    /// Set while a resume is unproven: when it was started.
    resuming_since: Option<Instant>,
    /// The user has been told this conversation passed their cost warning.
    cost_warned: bool,
    /// Whether its conversation is known to have begun: it was opened to
    /// continue one, or it has reported Working since it started. One that
    /// never got past its start (its folder trust question, say) has no
    /// conversation to continue, so it is started again with a new one.
    begun: bool,
}

impl Entry {
    /// The running program's own id: a new one after each start.
    pub fn process(&self) -> Option<AgentId> {
        self.id
    }

    /// How many times anything has been sent to it.
    pub fn sends(&self) -> u64 {
        self.sends
    }

    pub fn key(&self) -> AgentKey {
        self.key
    }

    /// "Claude Code (api-refactor)": the name plus the folder's last part.
    pub fn label(&self) -> String {
        format!("{} ({})", self.name(), self.folder_name())
    }

    /// The name as it is shown. A saved name is outside data: any control
    /// character in it is shown as a space, so it cannot act on the screen.
    pub fn name(&self) -> String {
        printable(&self.saved.name)
    }

    pub fn folder_name(&self) -> String {
        printable(&folder_name(&self.saved.folder))
    }

    pub fn is_running(&self) -> bool {
        self.status == Status::Running
    }

    /// Whether its conversation is known to have begun (see `begun`). Just
    /// after a start, true only when it was asked to continue one.
    pub fn begun(&self) -> bool {
        self.begun
    }

    /// Its standing instructions: words the person gave it, which
    /// Lillignode keeps and sends as its first message when it starts a new
    /// conversation. Nothing is written into the agent's own files.
    pub fn instructions(&self) -> Option<&str> {
        self.saved.other.get(INSTRUCTIONS).and_then(|v| v.as_str()).filter(|w| !w.trim().is_empty())
    }

    /// The first message kept with it because it had not been sent yet.
    pub fn first_message(&self) -> Option<&str> {
        self.saved.other.get(FIRST_MESSAGE).and_then(|v| v.as_str())
    }

    /// True for an agent Lillignode refused to start because of what its
    /// saved entry holds. Starting it again reads the same entry, so the
    /// key for that is not offered.
    pub fn start_again_cannot_help(&self) -> bool {
        matches!(&self.status, Status::NotStarted(why) if start_again_cannot_help(why))
    }

    /// Its row in the table of abilities.
    pub fn row(&self) -> &'static crate::abilities::Kind {
        row_of(&self.saved)
    }

    pub fn kind(&self) -> AgentKind {
        kind_of(&self.saved)
    }

    /// Whether its kind is the one its program's name suggests.
    pub fn kind_by_name(&self) -> bool {
        self.kind() == AgentKind::of_command(&self.saved.command)
    }

    pub fn is_claude_code(&self) -> bool {
        self.kind() == AgentKind::ClaudeCode
    }

    /// What the sidebar shows a running agent doing: what Claude Code
    /// reported, or Unknown for any other agent. None once its program
    /// is not running: then the program state is all there is to show.
    pub fn reported(&self) -> Option<AgentStatus> {
        self.is_running().then(|| self.track.status())
    }

    /// What the program's own record says, apart from its parts. None once
    /// its program is not running.
    pub fn own_status(&self) -> Option<AgentStatus> {
        self.is_running().then(|| self.track.shown.clone())
    }

    /// What its status last was, whether or not it still runs.
    pub fn last_status(&self) -> String {
        self.track.shown.text()
    }

    /// The parts of the program that are waiting for the user. None while
    /// the program itself says it is waiting, or is not running: then the
    /// parts are not why it needs you.
    pub fn waiting_parts(&self) -> Vec<&status::Part> {
        match self.own_status() {
            Some(AgentStatus::NeedsYou(_)) | None => Vec::new(),
            Some(_) => self.track.waiting_parts(),
        }
    }

    /// The model that wrote the latest reply in the agent's conversation
    /// record, while that record is read (cost on). None otherwise.
    pub fn record_model(&self) -> Option<&str> {
        self.usage.as_ref().and_then(cost::Reader::last_model)
    }

    /// What the agent's conversation has used so far, or why that is not
    /// known. Read only for Claude Code, running or not: the cost
    /// belongs to the conversation, which outlives the program.
    pub fn cost(&self) -> Cost {
        if !self.is_claude_code() {
            return Cost::Unknown(cost::WhyNot::NotClaudeCode);
        }
        match &self.usage {
            Some(reader) => reader.cost().clone(),
            None => Cost::Unknown(cost::WhyNot::NoConversation),
        }
    }

    /// What the conversation has used since Lillignode was started. None
    /// while its cost is not known, or when that cannot be told.
    pub fn cost_since_started(&self) -> Option<cost::Usage> {
        self.usage.as_ref().and_then(cost::Reader::since_started)
    }

    /// When Claude Code's record of the conversation last changed.
    pub fn cost_last_grew(&self) -> Option<SystemTime> {
        self.usage.as_ref().and_then(|reader| reader.last_grew)
    }

    /// A running agent that is finished, so stopping it loses nothing in
    /// progress: Done, Idle, or Error. Anything else, Unknown included, may be
    /// in the middle of something.
    pub fn is_settled(&self) -> bool {
        matches!(self.reported(), Some(AgentStatus::Done | AgentStatus::Idle | AgentStatus::Error(_)))
    }

    /// Some(kind) while the agent needs you; the kind is None when Claude
    /// Code did not say what for.
    pub fn needs_you(&self) -> Option<Option<Kind>> {
        match self.reported() {
            Some(AgentStatus::NeedsYou(kind)) => Some(kind),
            _ => None,
        }
    }
}

/// Why a name cannot be an agent's, or None. A name is a word or a few on
/// one line: the crew and hand-offs address agents by it.
pub fn bad_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("a name needs at least one letter or digit".into());
    }
    if name.chars().count() > NAME_MAX {
        return Some(format!("a name is at most {NAME_MAX} characters"));
    }
    if name.chars().any(|c| c.is_control() || c == '(' || c == ')') {
        return Some("a name cannot have brackets or line breaks".into());
    }
    if !name.chars().any(char::is_alphanumeric) {
        return Some("a name needs at least one letter or digit".into());
    }
    if ["lead", crate::connector::TO_YOU].iter().any(|w| name.eq_ignore_ascii_case(w)) {
        return Some(format!("\"{name}\" already means something to the crew"));
    }
    None
}

/// The longest name an agent may be given.
pub const NAME_MAX: usize = 40;

/// `text` with every control character shown as a space.
pub fn printable(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// What in a saved agent Lillignode would never have written itself, said
/// as the reason it is not started. None when the entry is as Lillignode
/// writes it. A saved entry is outside data: someone else may have written it.
fn not_as_written(saved: &SavedAgent) -> Option<String> {
    let control = |text: &str| text.chars().any(char::is_control);
    let what = if control(&saved.name) {
        "name holds"
    } else if control(&saved.command) {
        "command holds"
    } else if saved.args.iter().any(|a| control(a)) {
        "arguments hold"
    } else if control(&saved.folder.to_string_lossy()) {
        "folder holds"
    } else {
        return saved.conversation.as_deref().filter(|id| !is_conversation_id(id)).map(|_| {
            format!(
                "its saved conversation id is not one Lillignode writes. It was left as written, and no new \
                 conversation was begun in its place. {FIX_IN_THE_FILE}"
            )
        });
    };
    Some(format!("its saved {what} a control character, which Lillignode never writes. {FIX_IN_THE_FILE}"))
}

/// A conversation id as Lillignode writes one: a UUID in its usual form.
pub fn is_conversation_id(id: &str) -> bool {
    uuid::Uuid::try_parse(id).is_ok_and(|u| u.hyphenated().to_string() == id)
}

/// The last part of a folder's path, which is what the user is shown.
fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.display().to_string())
}

/// The kind of a saved agent: what was saved with it, or, for one saved
/// before kinds were recorded, what its command says.
/// The Claude Code session a saved agent runs in under Claude Code's own
/// supervisor, if it does.
fn session_of(saved: &SavedAgent) -> Option<&str> {
    saved
        .other
        .get(crate::supervisor::SESSION)
        .and_then(serde_json::Value::as_str)
        .filter(|s| crate::supervisor::good_id(s) && kind_of(saved) == AgentKind::ClaudeCode)
}

/// The name an agent's seat goes by in Lillignode's kit: its name and its folder's name.
pub fn seat_of(saved: &SavedAgent) -> String {
    let folder_name = saved.folder.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    format!("{} ({folder_name})", saved.name)
}

fn kind_of(saved: &SavedAgent) -> AgentKind {
    AgentKind::of_saved(saved.kind.as_deref(), &saved.command)
}

/// False for an agent saved with a kind this Lillignode does not know. It
/// runs as a plain program, and says why.
fn kind_is_known(saved: &SavedAgent) -> bool {
    match saved.kind.as_deref() {
        Some(word) => AgentKind::from_saved(word).is_some(),
        None => true,
    }
}

/// True for an option by which Claude Code, Pi, Antigravity, OpenCode, Copilot CLI, Qwen
/// Code or Kimi Code would be told which conversation to use. Lillignode tells it that itself.
fn names_a_conversation(arg: &str) -> bool {
    let flag = arg.split('=').next().unwrap_or(arg);
    [
        "--session-id",
        "--resume",
        "-r",
        "--continue",
        "-c",
        "--session",
        "-S",
        "--fork",
        "--no-session",
        "--conversation",
        "--connect",
    ]
    .contains(&flag)
}

/// Whether any of `others` is of the same program as `saved`, in the same folder.
fn shares_folder<'a>(saved: &SavedAgent, mut others: impl Iterator<Item = &'a SavedAgent>) -> bool {
    others.any(|o| o.folder == saved.folder && row_of(o).name == row_of(saved).name)
}

/// Options typed at the new-agent form, split into the arguments a program
/// is given.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub args: Vec<String>,
    /// A `"` was left open. It was kept, as text, in the last option.
    pub unclosed_quote: bool,
}

/// Split typed options on spaces. Double quotes keep spaces inside one
/// option and are not passed on; `""` is an empty option. A quote with no
/// partner is kept as text, so nothing typed is lost or guessed at.
pub fn split_options(typed: &str) -> Options {
    let mut out = Options::default();
    let mut word = String::new();
    let mut in_word = false;
    // Where the open quote was in `word`, while one is open.
    let mut open: Option<usize> = None;
    for c in typed.chars() {
        match c {
            '"' => {
                in_word = true;
                open = match open {
                    Some(_) => None,
                    None => Some(word.len()),
                };
            }
            c if c.is_whitespace() && open.is_none() => {
                if in_word {
                    out.args.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if let Some(at) = open {
        word.insert(at, '"');
        out.unclosed_quote = true;
    }
    if in_word {
        out.args.push(word);
    }
    out
}

/// Whether to begin a conversation or continue the saved one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Conversation {
    New,
    Continue,
}

/// The arguments to start an agent with. An agent of a kind that keeps
/// conversations is told which one to use; anything else gets only what
/// was saved.
fn launch_args(saved: &SavedAgent, conversation: Conversation) -> Vec<String> {
    let Some(id) = &saved.conversation else { return saved.args.clone() };
    let (before, after) = row_of(saved).conversation_args(id, conversation == Conversation::Continue);
    before.into_iter().chain(saved.args.iter().cloned()).chain(after).collect()
}

/// Codex's option to start its tools itself, not from its shared background program.
const NO_DAEMON: &str = "--no-daemon";

/// Whether this Codex takes `--no-daemon`, read from its own help, which is
/// asked for without the variables named in `withheld`. An older Codex that
/// does not would refuse to start with it. None: it did not say in time.
fn takes_no_daemon(command: &str, withheld: &[String]) -> Option<bool> {
    let program = crate::local::resolve_command(command)?;
    match crate::guide::ask(&program, &["--help"], withheld, Duration::from_secs(5)) {
        Ok((true, help)) => Some(help.contains(NO_DAEMON)),
        _ => None,
    }
}

/// A saved agent's row in the table of abilities.
fn row_of(saved: &SavedAgent) -> &'static crate::abilities::Kind {
    crate::abilities::of(kind_of(saved), &saved.command)
}

/// The terminal a saved agent runs in and the tracker of its status, both
/// new. Every agent's status is read from its own reports; its kind decides
/// what is shown while it has sent none. An agent saved with a kind this
/// Lillignode does not know says that is why, until it reports.
fn terminal_and_track(saved: &SavedAgent, size: Size) -> (Terminal, Track) {
    let source = if kind_is_known(saved) {
        kind_of(saved).status_source()
    } else {
        Box::new(Report::unexpected(Why::KindNotKnown))
    };
    (Terminal::new(size.rows, size.cols), Track::new(Instant::now(), source))
}

/// The reader of a saved agent's cost, for an agent that has one to read.
fn usage_reader(saved: &SavedAgent) -> Option<cost::Reader> {
    // The id names a file to read, so one Lillignode did not write is not used.
    let id = saved.conversation.as_deref().filter(|id| {
        row_of(saved).tokens == Some(crate::abilities::Reader::ClaudeRecord) && is_conversation_id(id)
    })?;
    Some(cost::Reader::new(id))
}

fn new_conversation_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// How one agent came back when the workspace was restored.
#[derive(Debug, PartialEq, Eq)]
pub struct Restored {
    pub label: String,
    /// True if it was asked to continue its earlier conversation.
    pub continuing: bool,
    /// True if it was still running, kept by the background host, and was
    /// taken back rather than started.
    pub still_running: bool,
}

/// True when the reason an agent was not started is its saved entry, so
/// starting it again cannot help.
/// Where an agent's saved record keeps the name of the agent it helps.
pub const HELPER_OF: &str = "helper_of";

/// The projects, by folder, whose hand-offs the person approves one by one.
const ASK_FIRST: &str = "ask_first";
/// Where the record keeps an agent's standing instructions.
pub const INSTRUCTIONS: &str = "instructions";
/// Where the record keeps the names a running agent had before, oldest
/// first, until it is started again.
const WAS_CALLED: &str = "was_called";
/// Where the record keeps a first message that waits for its agent to be
/// ready, until it is sent.
const FIRST_MESSAGE: &str = "first_message";
/// The longest standing instructions may be, in characters.
pub const INSTRUCTIONS_MAX: usize = 4000;
/// Where the record keeps when its program was last started (seconds since
/// 1970), for a program whose own files do not say which seat they are for.
/// One given back still running keeps the time it was started.
pub const STARTED_AT: &str = "started_at";

/// When this agent's program was last started, where that is kept.
pub fn started_at(saved: &SavedAgent) -> Option<u64> {
    saved.other.get(STARTED_AT)?.as_u64()
}

pub fn start_again_cannot_help(why: &str) -> bool {
    why.contains(FIX_IN_THE_FILE)
}

/// What restoring did, for the message shown at launch.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub restored: Vec<Restored>,
    /// (label, reason)
    pub not_restored: Vec<(String, String)>,
}

/// Something that happened to an agent that the user should be told.
#[derive(Debug, PartialEq, Eq)]
pub enum Happened {
    Exited {
        agent: AgentKey,
        label: String,
        exit: Exit,
    },
    /// It could not continue its earlier conversation and was started again
    /// with a new one.
    StartedNewConversation {
        agent: AgentKey,
        label: String,
    },
    /// As above, but the fresh start failed too.
    CouldNotContinue {
        agent: AgentKey,
        label: String,
        why: String,
    },
}

/// Two agents side by side. The agent in front is always one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub left: usize,
    pub right: usize,
}

/// Why two agents cannot be put side by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPair {
    /// How many agents are open: fewer than two.
    TooFewAgents(usize),
}

pub struct Workspace<B: AgentBackend> {
    backend: B,
    entries: Vec<Entry>,
    /// The key the next agent gets. Only ever counts up.
    next_key: u64,
    focused: usize,
    /// Set while the user has asked for two agents side by side. Whether
    /// the window has room for them is the caller's to decide.
    pair: Option<Pair>,
    size: Size,
    /// Cost is read only once the program says to. Until then no record is
    /// looked for or opened.
    cost_on: bool,
    /// Where Claude Code keeps its records, for reading cost. None until
    /// the program says, so nothing built for a test ever looks at a real one.
    claude_folder: Option<PathBuf>,
    /// The count at which a conversation's cost is marked and the user is
    /// told. A warning only: nothing is stopped or held.
    cost_warning: Option<u64>,
    /// Lines of the saved workspace this Lillignode does not know, saved
    /// back as they were read, and `ASK_FIRST`, read where it stands.
    saved_other: serde_json::Map<String, serde_json::Value>,
    /// Each crew's lead: a crew is the agents working in one folder, and
    /// each has at most one lead, by its name and folder, which together
    /// name one agent. Saved as `"leads"` beside the agents (and the first
    /// as `"lead"`, which older versions read). One no agent has is no lead.
    leads: Vec<(String, std::path::PathBuf)>,
    /// Claude Code under its own supervisor, when the settings ask.
    supervisor: Option<crate::supervisor::Supervisor>,
    /// The connector's kit: Lillignode's own program, and the folder its kit
    /// files are kept in. Some when the settings ask for the connector.
    kit: Option<(PathBuf, PathBuf)>,
    /// Where the add-on each Pi is started with is kept.
    add_ons: Option<PathBuf>,
    /// Where conversations are looked for instead of a program's own folder, in a test.
    home_read: Option<PathBuf>,
    /// Lillignode's program and kit folder, when each Claude Code it starts
    /// is given the hub's status line for that run.
    status_line: Option<(PathBuf, PathBuf)>,
    /// Why the kit could not be attached to an agent, by its label.
    pub kit_problems: Vec<(String, String)>,
    /// Agents given back running that were started with other options than
    /// they would be now, by label, with the options that differ; to be said.
    pub other_options: Vec<(String, Vec<String>)>,
    /// Seats whose proposals are not tied to them, and why, to be said.
    pub untied: Vec<(String, Untied)>,
    /// Each seat's launch mark: a card proven with that launch's key carries
    /// it, and a card is tied while its mark is its seat's. A mark proves
    /// nothing on its own; the key stays where the agent was started.
    seat_marks: std::collections::HashMap<String, String>,
    /// Names agents had before they were renamed, newest last: (agent, old
    /// label, old name). A running agent's connector keeps the name it was
    /// started under until the agent is started again, so the names go with
    /// its saved record (`WAS_CALLED`) and come back with it if it kept running.
    former: Vec<(AgentKey, String, String)>,
    /// In window mode, this window's key desk (see `seat_key`), each seat's
    /// key for its current launch, given only to that seat's connector, and
    /// each seat's ticket there. Under the background host, the host holds
    /// all three and this window asks it (`AgentBackend::ticket`, `prove`).
    key_desk: Option<std::sync::Arc<crate::seat_key::KeyDesk>>,
    seat_keys: std::collections::HashMap<String, String>,
    seat_tickets: std::collections::HashMap<String, String>,
    /// The ticket of the launch being started here, bound to its process
    /// once the agent runs.
    starting_ticket: Option<String>,
    /// Seats given a connector that asks for its key in this window, whose
    /// connector has not asked yet, with when the seat was first seen Idle
    /// at its prompt (its folder trusted, its start done).
    key_waits: std::collections::HashMap<String, Option<Instant>>,
    /// Whether each Codex command takes `--no-daemon`, asked once a run.
    own_tools: std::collections::HashMap<String, bool>,
    /// The variables no agent is given, nor a program asked about itself.
    pub withheld: Vec<String>,
    /// The seat being started under the background host with a ticket.
    starting_seat: Option<String>,
}

/// Why a seat's proposals are not tied to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Untied {
    /// Claude Code under its own background service: Lillignode does not start it.
    Supervised,
    /// The background host was started by a Lillignode from before ties.
    OldHost,
    /// The background host's key pipe did not open, with why.
    HostDesk(String),
    /// Given back running, started before its seat had a key.
    StartedWithout,
    /// Asked for while still running under its seat in the background host.
    StillRunning,
    /// Its connector asked for its key and was refused.
    Refused,
}

impl<B: AgentBackend> Workspace<B> {
    pub fn new(backend: B, size: Size) -> Self {
        Self {
            backend,
            entries: Vec::new(),
            next_key: 0,
            focused: 0,
            pair: None,
            size,
            cost_on: false,
            claude_folder: None,
            cost_warning: None,
            saved_other: serde_json::Map::new(),
            leads: Vec::new(),
            supervisor: None,
            kit: None,
            add_ons: None,
            home_read: None,
            status_line: None,
            kit_problems: Vec::new(),
            untied: Vec::new(),
            other_options: Vec::new(),
            seat_marks: std::collections::HashMap::new(),
            former: Vec::new(),
            key_desk: None,
            seat_keys: std::collections::HashMap::new(),
            seat_tickets: std::collections::HashMap::new(),
            starting_ticket: None,
            starting_seat: None,
            key_waits: std::collections::HashMap::new(),
            own_tools: std::collections::HashMap::new(),
            withheld: Vec::new(),
        }
    }

    /// Claude Code agents are started under Claude Code's own supervisor
    /// from now on (`claude --bg`), and shown with `claude attach`.
    /// Each agent started from now on is given the connector for its run.
    /// Whether a card from `seat` carries that seat's mark for its current
    /// launch: only then is it known to have come through that seat.
    pub fn seat_tied(&self, seat: &str, mark: Option<&str>) -> bool {
        mark.is_some_and(|m| self.seat_marks.get(seat).is_some_and(|mine| mine == m))
    }

    /// Whether an agent can call Lillignode's tools and be known by it: it was
    /// given the connector at its start, and its calls are tied to its seat.
    pub fn can_answer(&self, label: &str) -> bool {
        self.seat_marks.contains_key(label)
    }

    pub fn attach_kit(&mut self, exe: PathBuf, kit: PathBuf) {
        self.kit = Some((exe, kit));
    }

    /// Each Pi started from now on is given its add-on, kept in `dir`.
    pub fn keep_add_ons_in(&mut self, dir: PathBuf) {
        self.add_ons = Some(dir);
    }

    /// Whether the Codex `command` names can start its tools itself. Kept
    /// only once it answered: one slow to start is asked again next time.
    fn starts_own_tools(&mut self, command: &str) -> bool {
        if let Some(known) = self.own_tools.get(command) {
            return *known;
        }
        let said = takes_no_daemon(command, &self.withheld);
        if let Some(takes_it) = said {
            self.own_tools.insert(command.to_string(), takes_it);
        }
        said == Some(true)
    }

    /// Where each connector started from now on asks for its seat's key.
    pub fn use_key_desk(&mut self, desk: std::sync::Arc<crate::seat_key::KeyDesk>) {
        self.key_desk = Some(desk);
    }

    /// Whether `proof` over `text` (proposal `id`) was made with `seat`'s
    /// key for its current launch: checked here in window mode, by the
    /// background host under it, which also refuses a proposal proven before.
    pub fn key_proven(&mut self, seat: &str, id: &str, text: &str, proof: &str) -> crate::seat_key::Proven {
        use crate::seat_key::Proven;
        if self.backend.keeps_running() {
            return self.backend.prove(seat, id, text, proof);
        }
        match (self.seat_keys.get(seat), self.seat_marks.get(seat)) {
            (Some(key), Some(mark)) if crate::seat_key::proves(key, text, proof) => {
                Proven::Mark(mark.clone())
            }
            _ => Proven::No,
        }
    }

    /// Seats whose connector asked for its key, since last asked, wherever
    /// the desk is: none waits on its connector any longer, and each one
    /// refused is to be said.
    pub fn take_key_asks(&mut self) {
        let mut asks = self.backend.key_asks();
        asks.extend(self.key_desk.iter().flat_map(|d| d.take_asks()));
        for (seat, refused) in asks {
            // A seat renamed since its start still asks under the name it had.
            let seat = self.renamed_from(&seat).map_or(seat, |(_, now)| now);
            self.key_waits.remove(&seat);
            if refused {
                self.untied.push((seat, Untied::Refused));
            }
        }
    }

    /// Codex seats whose connector has not asked for its key `within` after
    /// Codex was first Idle or Done at its prompt (it starts its connector
    /// once its folder is trusted): Codex did not start it, so the seat has
    /// no crew tools. Each once a launch.
    pub fn without_connector(&mut self, within: Duration) -> Vec<(AgentKey, String)> {
        let mut late = Vec::new();
        self.key_waits.retain(|seat, ready| {
            let Some(e) = self.entries.iter().find(|e| seat_of(&e.saved) == *seat) else { return false };
            if !e.is_running() || e.kind() != AgentKind::Codex {
                return false;
            }
            if matches!(e.own_status(), Some(AgentStatus::Idle | AgentStatus::Done)) {
                ready.get_or_insert_with(Instant::now);
            }
            let due = ready.is_some_and(|at| at.elapsed() >= within);
            if due {
                late.push((e.key(), e.label()));
            }
            !due
        });
        late
    }

    /// Whether this start gave back an agent that was already running.
    pub fn gave_back(&self, id: AgentId) -> bool {
        self.backend.was_running(id)
    }

    /// Hands a program to the backend, and keeps what its start says.
    fn start_spec(&mut self, saved: &mut SavedAgent, spec: &AgentSpec) -> Result<AgentId, StartError> {
        use crate::abilities::Reader;
        // Taken before the start: nothing it writes is older.
        let at =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let started = self.backend.start(spec, self.size);
        self.after_start(saved, spec, started.as_ref().ok().copied());
        let dated = matches!(
            row_of(saved).model_runs,
            Some(
                Reader::CodexSessions | Reader::GrokLog | Reader::AntigravityTranscript | Reader::KimiRecord
            )
        );
        if started.as_ref().is_ok_and(|id| !self.backend.was_running(*id)) {
            // Its connector starts under the name it has now.
            saved.other.remove(WAS_CALLED);
            if dated {
                saved.other.insert(STARTED_AT.into(), at.into());
            }
        }
        started
    }

    /// After a start: the launch started here gets its ticket bound to its
    /// process (one that did not start, or whose process is not known,
    /// answers no one); one under the host that did not start, or was given
    /// back holding no key its ticket stands for, keeps no mark.
    fn after_start(&mut self, saved: &SavedAgent, spec: &AgentSpec, started: Option<AgentId>) {
        // Another program may have started it under this seat's name while no
        // window was open.
        if let Some(running) = started.and_then(|id| self.backend.back_options(id)) {
            let row = row_of(saved);
            let (running, now) = (row.without_resuming(running), row.without_resuming(&spec.args));
            if running != now {
                let its_own = running.into_iter().filter(|a| !now.contains(a)).collect();
                self.other_options.push((seat_of(saved), its_own));
            }
        }
        if let Some(seat) = self.starting_seat.take() {
            match started {
                Some(id) if self.backend.back_untied(id) => {
                    self.seat_marks.remove(&seat);
                    self.untied.push((seat, Untied::StartedWithout));
                }
                Some(_) => {}
                None => {
                    self.seat_marks.remove(&seat);
                }
            }
        }
        let (Some(ticket), Some(desk)) = (self.starting_ticket.take(), self.key_desk.as_ref()) else {
            return;
        };
        match started.and_then(|id| self.backend.pid(id)) {
            Some(pid) => desk.bind(&ticket, pid),
            None => desk.forget(&ticket),
        }
    }

    /// Gives each Claude Code started from now on the hub's status line.
    pub fn give_status_line(&mut self, exe: PathBuf, kit: PathBuf) {
        self.status_line = Some((exe, kit));
    }

    pub fn supervise_claude(&mut self, supervisor: crate::supervisor::Supervisor) {
        self.supervisor = Some(supervisor);
    }

    /// The ids of the Claude Code sessions Lillignode started under Claude
    /// Code's supervisor, for every agent in the workspace.
    pub fn supervised_ids(&self) -> Vec<String> {
        self.entries.iter().filter_map(|e| session_of(&e.saved).map(str::to_string)).collect()
    }

    /// Whether Claude Code agents are started under its own supervisor.
    pub fn supervising(&self) -> bool {
        self.supervisor.is_some()
    }

    /// Whether this agent runs under Claude Code's supervisor, so quitting
    /// Lillignode leaves it running.
    pub fn is_supervised(&self, key: AgentKey) -> bool {
        self.supervisor.is_some() && self.by_key(key).is_some_and(|e| session_of(&e.saved).is_some())
    }

    /// Running agents that go on after Lillignode quits, by label: every
    /// running one under the background host, else those under Claude
    /// Code's supervisor.
    pub fn kept_on_quit(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.is_running() && (self.backend.keeps_running() || self.is_supervised(e.key)))
            .map(Entry::label)
            .collect()
    }

    /// What to start for this saved agent: itself, or, for Claude Code
    /// under its supervisor, `claude attach` to its session, started with
    /// `--bg` first if it has none (or it has gone). Also whether it was
    /// already running.
    fn spec_for(
        &mut self,
        saved: &mut SavedAgent,
        conversation: Conversation,
    ) -> Result<(AgentSpec, bool), String> {
        let mut plain = AgentSpec {
            command: saved.command.clone(),
            args: launch_args(saved, conversation),
            folder: saved.folder.clone(),
            env: Vec::new(),
        };
        let seat = seat_of(saved);
        if let (Some((exe, kit)), AgentKind::ClaudeCode) = (&self.status_line, kind_of(saved)) {
            // The hub's status line, for this run only, never in the agent's own settings.
            match crate::hub::status_line_settings(exe, kit, &seat) {
                Ok(file) => plain.args.extend(["--settings".into(), file.display().to_string()]),
                Err(why) => {
                    self.kit_problems.push((seat.clone(), format!("its status line for the hub: {why}")))
                }
            }
        }
        if self.kit.is_some() && kind_of(saved) == AgentKind::Codex {
            // Codex otherwise starts its tools from a background program it
            // shares between its sessions. A connector started there is not
            // inside this seat's agent, so it is refused its key and every
            // hand-off the seat proposes waits for the person.
            // A test's agent is asked nothing: the program may be a real one.
            let asked = !cfg!(test) || self.own_tools.contains_key(&saved.command);
            if asked && self.starts_own_tools(&saved.command) {
                plain.args.push(NO_DAEMON.into());
            }
        }
        let mut crew = None;
        if let Some((exe, kit)) = self.kit.clone() {
            // The connector for this run only, never in the agent's own settings.
            // Its key is asked for through the key pipe, and given only where
            // whoever starts the agent can check that the asker runs inside it:
            // this window, or the background host.
            let desk = self.key_desk.clone();
            if let Some(old) = self.seat_tickets.remove(&seat) {
                desk.iter().for_each(|d| d.forget(&old));
            }
            self.seat_keys.remove(&seat);
            self.seat_marks.remove(&seat);
            let supervised = self.supervisor.is_some() && kind_of(saved) == AgentKind::ClaudeCode;
            // Whether its connector's ask for its key will be told here.
            let mut asks_told = true;
            let key_from: Option<(String, String)> = if supervised {
                self.untied.push((seat.clone(), Untied::Supervised));
                None
            } else if self.backend.keeps_running() {
                use crate::seat_key::HostTicket;
                match self.backend.ticket(&seat, &saved.command, &saved.folder) {
                    HostTicket::Given { pipe, ticket, mark, asks } => {
                        asks_told = asks;
                        self.seat_marks.insert(seat.clone(), mark);
                        self.starting_seat = Some(seat.clone());
                        Some((pipe, ticket))
                    }
                    HostTicket::NoTies(why) => {
                        self.untied.push((seat.clone(), why.map_or(Untied::OldHost, Untied::HostDesk)));
                        None
                    }
                    HostTicket::StillRunning => {
                        self.untied.push((seat.clone(), Untied::StillRunning));
                        None
                    }
                }
            } else if let Some(desk) = &desk {
                let key = uuid::Uuid::new_v4().simple().to_string();
                let ticket = desk.issue(&seat, &key);
                self.seat_keys.insert(seat.clone(), key);
                self.seat_marks.insert(seat.clone(), uuid::Uuid::new_v4().simple().to_string());
                self.seat_tickets.insert(seat.clone(), ticket.clone());
                self.starting_ticket = Some(ticket.clone());
                Some((desk.name().to_string(), ticket))
            } else {
                None
            };
            let key_from = key_from.as_ref().map(|(pipe, ticket)| crate::connector::KeyFrom { pipe, ticket });
            let attached = match crate::connector::attach(
                kind_of(saved).saved_word(),
                &saved.command,
                &saved.folder,
                &seat,
                key_from.as_ref(),
                &exe,
                &kit,
            ) {
                Ok(crate::connector::Attach::Args(more)) => {
                    plain.args.extend(more);
                    true
                }
                Ok(crate::connector::Attach::ProjectFile { path, text }) => {
                    crate::connector::write_project_file(&path, &text)
                        .map_err(|why| self.kit_problems.push((seat.clone(), why)))
                        .is_ok()
                }
                Ok(crate::connector::Attach::AddOn { command, args }) => {
                    crew = Some((command, args));
                    true
                }
                Ok(crate::connector::Attach::None) => false,
                Err(why) => {
                    self.kit_problems.push((seat.clone(), why));
                    false
                }
            };
            // With no connector there is nothing the mark could tie.
            if !attached {
                self.seat_marks.remove(&seat);
            }
            // Only a connector it was given, that can ask for its key, is waited on.
            if attached && key_from.is_some() && asks_told {
                self.key_waits.insert(seat.clone(), None);
            }
        }
        if let Some(dir) = &self.add_ons {
            let given = match row_of(saved).name {
                "Pi" => crate::connector::pi_add_on(&saved.command, &seat, crew, dir)
                    .map(|more| plain.args.extend(more)),
                "OpenCode" => {
                    let theirs = std::env::var(crate::connector::OPENCODE_SETTINGS).ok();
                    crate::connector::opencode_add_on(saved, &seat, crew, dir, theirs).map(|settings| {
                        // Its own server for this run: one shared with others would not be given these.
                        if !plain.args.iter().any(|a| a == "--standalone") {
                            plain.args.push("--standalone".into());
                        }
                        plain.env.push(settings);
                    })
                }
                _ => Ok(()),
            };
            if let Err(why) = given {
                self.kit_problems.push((
                    seat,
                    format!(
                        "{why}, so it does not ask before it deletes, pushes, publishes or deploys either"
                    ),
                ));
            }
        }
        let Some(supervisor) = self.supervisor.clone().filter(|_| kind_of(saved) == AgentKind::ClaudeCode)
        else {
            return Ok((plain, false));
        };
        let attach = |id: &str| AgentSpec {
            command: saved.command.clone(),
            args: vec!["attach".into(), id.to_string()],
            folder: saved.folder.clone(),
            env: Vec::new(),
        };
        if let Some(id) = session_of(saved).map(str::to_string) {
            match supervisor.still_there(&id) {
                Some(true) => return Ok((attach(&id), true)),
                // The list could not be read: attached all the same, and not
                // said to have kept running.
                None => return Ok((attach(&id), false)),
                Some(false) => {}
            }
            // Gone from Claude Code's list: started again, continuing its
            // conversation where it has one.
            saved.other.remove(crate::supervisor::SESSION);
        }
        let name = crate::supervisor::new_name();
        let id = supervisor.start(&saved.command, &plain.args, &saved.folder, &name)?;
        saved.other.insert(crate::supervisor::SESSION.into(), serde_json::Value::String(id.clone()));
        Ok((attach(&id), false))
    }

    /// The lead, where there is exactly one in the workspace: what a
    /// sentence's "the lead" means when nothing says which crew.
    pub fn lead(&self) -> Option<AgentKey> {
        let all: Vec<AgentKey> = self.leads();
        (all.len() == 1).then(|| all[0])
    }

    /// Every crew's lead that is an agent here.
    pub fn leads(&self) -> Vec<AgentKey> {
        self.leads
            .iter()
            .filter_map(|(name, folder)| {
                self.entries.iter().find(|e| e.name() == *name && e.saved.folder == *folder).map(Entry::key)
            })
            .collect()
    }

    /// The lead of the crew working in `folder`, if it has one.
    pub fn lead_of(&self, folder: &std::path::Path) -> Option<AgentKey> {
        let (name, folder) = self.leads.iter().find(|(_, f)| f == folder)?;
        self.entries.iter().find(|e| e.name() == *name && e.saved.folder == *folder).map(Entry::key)
    }

    /// Whether the person approves each hand-off in this project first.
    pub fn asks_first(&self, folder: &Path) -> bool {
        self.ask_first_folders().any(|f| f == folder)
    }

    /// Sets or clears that; it is saved with the workspace.
    pub fn ask_first(&mut self, folder: &Path, ask: bool) {
        let mut all: Vec<PathBuf> = self.ask_first_folders().filter(|f| f != folder).collect();
        all.extend(ask.then(|| folder.to_path_buf()));
        let all: Vec<_> = all.iter().map(|f| f.to_string_lossy()).collect();
        self.saved_other.insert(ASK_FIRST.into(), serde_json::json!(all));
    }

    /// Every project where they do.
    pub fn ask_first_folders(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let all = self.saved_other.get(ASK_FIRST).and_then(|v| v.as_array());
        all.into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from)
    }

    /// Whether this agent leads its crew.
    pub fn is_lead(&self, agent: AgentKey) -> bool {
        self.by_key(agent).is_some_and(|e| self.lead_of(&e.saved.folder) == Some(agent))
    }

    /// Makes this agent the lead, or, if it is already, no agent. Returns
    /// whether it is the lead now, and its label; None if there is no such
    /// agent.
    pub fn toggle_lead(&mut self, agent: AgentKey) -> Option<(bool, String)> {
        let entry = self.by_key(agent)?;
        let (name, folder, label) = (entry.name(), entry.saved.folder.clone(), entry.label());
        let was = self.is_lead(agent);
        // Its crew's lead only: another crew's lead stays.
        self.leads.retain(|(_, f)| *f != folder);
        if was {
            Some((false, label))
        } else {
            self.leads.push((name, folder));
            Some((true, label))
        }
    }

    /// Switch the cost readout on and say where Claude Code keeps its
    /// records. With no folder, every cost is Unknown and says why. Until
    /// this is called nothing of Claude Code's is read.
    pub fn read_cost_from(&mut self, folder: Option<PathBuf>) {
        self.cost_on = true;
        self.claude_folder = folder;
    }

    pub fn cost_on(&self) -> bool {
        self.cost_on
    }

    /// The count at which a conversation is marked as over the user's
    /// warning. None for no warning.
    pub fn set_cost_warning(&mut self, at: Option<u64>) {
        self.cost_warning = at;
    }

    pub fn cost_warning(&self) -> Option<u64> {
        self.cost_warning
    }

    /// The count that put this agent over the warning, if it is over.
    pub fn over_cost_warning(&self, entry: &Entry) -> Option<u64> {
        cost::over(&entry.cost(), self.cost_warning)
    }

    /// Agents that have passed the warning since the last call, with the
    /// count each had reached. Each is named once for its conversation.
    pub fn take_passed_cost_warning(&mut self) -> Vec<(AgentKey, String, u64)> {
        let warn_at = self.cost_warning;
        let mut passed = Vec::new();
        for entry in self.entries.iter_mut().filter(|e| !e.cost_warned) {
            if let Some(count) = cost::over(&entry.cost(), warn_at) {
                entry.cost_warned = true;
                passed.push((entry.key(), entry.label(), count));
            }
        }
        passed
    }

    /// Every open agent's cost, added up, and how many are left out.
    pub fn cost_summary(&self) -> cost::Summary {
        let mut all = cost::Summary::new();
        for entry in &self.entries {
            all.count(&entry.cost(), entry.cost_since_started());
        }
        all
    }

    pub fn claude_folder(&self) -> Option<&Path> {
        self.claude_folder.as_deref()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Each open agent, to read its terminal where reading moves it (its history).
    pub fn entries_mut(&mut self) -> impl Iterator<Item = &mut Entry> {
        self.entries.iter_mut()
    }

    /// Where the agent with this key is in the list now. None once it has
    /// been closed.
    pub fn index_of(&self, key: AgentKey) -> Option<usize> {
        self.entries.iter().position(|e| e.key == key)
    }

    /// Renames an agent. The new name is shown wherever the old one was: it
    /// is saved, its crew's lead and its helpers follow it, and the old name
    /// is kept for this run, so what its connector (started under the old
    /// name) sends is still known as it. Its old label and name; Err says why
    /// the name was refused, and nothing changed.
    pub fn rename(&mut self, agent: AgentKey, new: &str) -> Result<(String, String), String> {
        let new = new.trim();
        let entry = self.by_key(agent).ok_or("that agent is not open any more")?;
        if let Some(why) = bad_name(new) {
            return Err(why);
        }
        let (old_label, old_name, folder) = (entry.label(), entry.name(), entry.saved.folder.clone());
        if new == old_name {
            return Err(format!("it is already called {new}"));
        }
        let shown = entry.folder_name();
        if self
            .entries
            .iter()
            .any(|e| e.key != agent && e.folder_name() == shown && e.name().eq_ignore_ascii_case(new))
        {
            return Err(format!("another agent in {shown} is called {new}"));
        }
        if self.was_called(new, &shown, Some(agent)) {
            return Err(format!(
                "another agent open in {shown} was called {new} before, and its messages still come under that name"
            ));
        }
        for (name, f) in &mut self.leads {
            if *name == old_name && *f == folder {
                *name = new.to_string();
            }
        }
        for e in &mut self.entries {
            if e.saved.folder == folder
                && e.saved.other.get(HELPER_OF).and_then(|v| v.as_str()) == Some(old_name.as_str())
            {
                e.saved.other.insert(HELPER_OF.into(), serde_json::Value::String(new.to_string()));
            }
        }
        let entry = self.entries.iter_mut().find(|e| e.key == agent).expect("found above");
        entry.saved.name = new.to_string();
        let was = entry.saved.other.entry(WAS_CALLED).or_insert_with(|| serde_json::json!([]));
        if let Some(names) = was.as_array_mut() {
            names.push(old_name.clone().into());
        }
        let new_label = entry.label();
        self.tie_as(&old_label, &new_label);
        if let Some(ready) = self.key_waits.remove(&old_label) {
            self.key_waits.insert(new_label.clone(), ready);
        }
        self.backend.renamed(&old_label, &new_label);
        self.former.push((agent, old_label.clone(), old_name.clone()));
        Ok((old_label, old_name))
    }

    /// A card tied to one label of an agent is tied to its other one too: its
    /// connector proves cards under the name it was started with.
    fn tie_as(&mut self, one: &str, other: &str) {
        if let Some(mark) = self.seat_marks.get(one).cloned() {
            self.seat_marks.insert(other.to_string(), mark);
        }
    }

    /// The names an agent given back still running had before: its connector
    /// goes by one of them still.
    fn take_back_names(&mut self, entry: &Entry) {
        let names = entry.saved.other.get(WAS_CALLED).and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for name in names.iter().filter_map(|n| n.as_str()).map(printable) {
            let label = format!("{name} ({})", entry.folder_name());
            self.tie_as(&entry.label(), &label);
            self.former.push((entry.key, label, name));
        }
    }

    /// Whether an open agent but `not` had this name before, in a folder shown
    /// as `shown`: its connector still signs with it, so no other may take it.
    fn was_called(&self, name: &str, shown: &str, not: Option<AgentKey>) -> bool {
        self.former.iter().any(|(key, _, old)| {
            Some(*key) != not
                && old.eq_ignore_ascii_case(name)
                && self.by_key(*key).is_some_and(|e| e.folder_name() == shown)
        })
    }

    /// The open agent a former label or name means, for a name no open agent
    /// has now: Some((agent, its current label or name, as `old` was one)).
    pub fn renamed_from(&self, old: &str) -> Option<(AgentKey, String)> {
        let old = old.trim();
        let now_taken = self
            .entries
            .iter()
            .any(|e| e.label().eq_ignore_ascii_case(old) || e.name().eq_ignore_ascii_case(old));
        if now_taken {
            return None;
        }
        self.former.iter().rev().find_map(|(key, label, name)| {
            let entry = self.by_key(*key)?;
            if label.eq_ignore_ascii_case(old) {
                Some((*key, entry.label()))
            } else if name.eq_ignore_ascii_case(old) {
                Some((*key, entry.name()))
            } else {
                None
            }
        })
    }

    /// The labels an agent had before, under which its connector may know it.
    pub fn former_labels(&self, agent: AgentKey) -> Vec<String> {
        self.former.iter().filter(|(key, _, _)| *key == agent).map(|(_, label, _)| label.clone()).collect()
    }

    /// Sets or, with nothing but spaces, clears an agent's standing
    /// instructions. Line breaks and tabs are kept; other control
    /// characters are taken out. Err when there is no such agent or the
    /// words are too long; nothing changed then.
    pub fn set_instructions(&mut self, agent: AgentKey, words: &str) -> Result<(), String> {
        let words: String = words.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect();
        let words = words.replace("\r\n", "\n");
        if words.chars().count() > INSTRUCTIONS_MAX {
            return Err(format!("instructions are at most {INSTRUCTIONS_MAX} characters"));
        }
        let entry =
            self.entries.iter_mut().find(|e| e.key == agent).ok_or("that agent is not open any more")?;
        if words.trim().is_empty() {
            entry.saved.other.remove(INSTRUCTIONS);
        } else {
            entry
                .saved
                .other
                .insert(INSTRUCTIONS.into(), serde_json::Value::String(words.trim().to_string()));
        }
        Ok(())
    }

    /// Keeps with each agent's saved record the first message that waits for
    /// it, by agent, and no other. True when a record changed.
    pub fn keep_first_messages(&mut self, waiting: &[(AgentKey, &str)]) -> bool {
        let mut changed = false;
        for e in &mut self.entries {
            let words = waiting.iter().find(|(a, _)| *a == e.key).map(|(_, w)| *w);
            if e.first_message() == words {
                continue;
            }
            match words {
                Some(w) => e.saved.other.insert(FIRST_MESSAGE.into(), w.into()),
                None => e.saved.other.remove(FIRST_MESSAGE),
            };
            changed = true;
        }
        changed
    }

    /// Marks an agent as a helper of another, by that one's name, or as no
    /// one's helper. Kept with its saved record, so it is there after a restart.
    pub fn set_helper_of(&mut self, agent: AgentKey, of: Option<&str>) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.key() == agent) {
            match of {
                Some(name) => {
                    e.saved.other.insert(HELPER_OF.into(), serde_json::Value::String(name.to_string()));
                }
                None => {
                    e.saved.other.remove(HELPER_OF);
                }
            }
        }
    }

    pub fn by_key(&self, key: AgentKey) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }

    fn new_key(&mut self) -> AgentKey {
        let key = AgentKey(self.next_key);
        self.next_key += 1;
        key
    }

    pub fn focused_index(&self) -> Option<usize> {
        (!self.entries.is_empty()).then_some(self.focused)
    }

    pub fn focused(&self) -> Option<&Entry> {
        self.entries.get(self.focused)
    }

    pub fn focused_mut(&mut self) -> Option<&mut Entry> {
        self.entries.get_mut(self.focused)
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn running_labels(&self) -> Vec<String> {
        self.entries.iter().filter(|e| e.is_running()).map(Entry::label).collect()
    }

    /// A name that no agent already open shares for a folder shown the same
    /// way: "Claude Code", then "Claude Code 2", "Claude Code 3". The number
    /// is part of the saved name, so it does not change when another agent
    /// is closed.
    fn distinct_name(&self, name: &str, folder: &Path) -> String {
        let shown = folder_name(folder);
        let taken = |candidate: &str| {
            self.entries.iter().any(|e| e.saved.name == candidate && e.folder_name() == shown)
                || self.was_called(candidate, &shown, None)
        };
        if !taken(name) {
            return name.to_string();
        }
        (2..).map(|n| format!("{name} {n}")).find(|c| !taken(c)).expect("some number is free")
    }

    fn try_start(&mut self, saved: &mut SavedAgent, conversation: Conversation) -> (Status, Option<AgentId>) {
        // Checked before the backend sees it: a saved entry is outside data.
        if let Some(why) = not_as_written(saved) {
            return (Status::NotStarted(why), None);
        }
        if saved.command.trim().is_empty() {
            return (Status::NotStarted("its saved entry has no command".into()), None);
        }
        if !saved.folder.is_absolute() {
            return (
                Status::NotStarted(format!(
                    "its saved folder \"{}\" is not a full path",
                    saved.folder.display()
                )),
                None,
            );
        }
        let (spec, _) = match self.spec_for(saved, conversation) {
            Ok(spec) => spec,
            Err(why) => return (Status::NotStarted(why), None),
        };
        match self.start_spec(saved, &spec) {
            Ok(id) => (Status::Running, Some(id)),
            Err(e) => (Status::NotStarted(e.to_string()), None),
        }
    }

    /// Start a saved agent, continuing its conversation if it has one.
    /// Returns the entry and whether it was asked to continue.
    fn open(&mut self, key: AgentKey, mut saved: SavedAgent) -> (Entry, bool) {
        if saved.kind.is_none() {
            // Saved before kinds were recorded: work it out once. From now
            // on it is saved with the agent.
            let kind = AgentKind::of_command(&saved.command);
            saved.kind = Some(kind.saved_word().to_string());
            // Then, an agent that was not known by name was named as it
            // was typed ("codex", "codex 2"). It gets the name a new one of
            // its kind would, keeping its number. A plain program keeps
            // the name it was saved with: a saved name is not changed.
            let number = match kind {
                AgentKind::Program => None,
                _ => saved.name.strip_prefix(&saved.command).filter(|rest| {
                    rest.strip_prefix(' ').map_or(rest.is_empty(), |n| n.parse::<u32>().is_ok())
                }),
            };
            if let Some(number) = number {
                saved.name = format!("{}{number}", kind.name(&saved.command));
            }
        }
        let row = row_of(&saved);
        let keeps_conversations = row.keeps_conversations();
        let continuing = row.resume != crate::abilities::Resume::Never && saved.conversation.is_some();
        // An entry that will be refused is not given a conversation either.
        // Nor is one whose own options name a conversation (a Grok Build saved by an older Lillignode).
        if keeps_conversations
            && saved.conversation.is_none()
            && not_as_written(&saved).is_none()
            && !saved.args.iter().any(|a| names_a_conversation(a))
        {
            // Saved before conversations were tracked: begin tracking now.
            saved.conversation = Some(new_conversation_id());
        }
        let how = if continuing { Conversation::Continue } else { Conversation::New };
        let (status, id) = self.try_start(&mut saved, how);
        let resuming_since = (continuing && id.is_some()).then(Instant::now);
        let (term, track) = terminal_and_track(&saved, self.size);
        let entry = Entry {
            key,
            usage: usage_reader(&saved),
            saved,
            status,
            term,
            track,
            id,
            resuming_since,
            cost_warned: false,
            sends: 0,
            typed_since: None,
            begun: continuing,
        };
        (entry, continuing)
    }

    /// Whether agents go on running after this window closes.
    pub fn keeps_running(&self) -> bool {
        self.backend.keeps_running()
    }

    /// Whether another agent of the same program has `entry`'s folder.
    pub fn shares_folder(&self, entry: &Entry) -> bool {
        let others = self.entries.iter().filter(|o| o.key != entry.key).map(|o| &o.saved);
        shares_folder(&entry.saved, others)
    }

    /// Whether an agent will be asked to go on with its conversation when it
    /// is started again.
    pub fn goes_on_next_time(&self, entry: &Entry) -> bool {
        entry.row().keeps_conversations()
            || self.conversation_of(&entry.saved, self.shares_folder(entry)).is_some()
    }

    /// The conversation a saved agent is on. Antigravity and Kimi Code cannot
    /// be given its id, so it is looked for in their own files.
    fn conversation_of(&self, saved: &SavedAgent, shared: bool) -> Option<String> {
        let row = row_of(saved);
        if ![crate::abilities::ANTIGRAVITY.name, crate::abilities::KIMI_CODE.name].contains(&row.name) {
            return saved.conversation.clone();
        }
        let home = self.home_read.clone().or_else(|| row.home())?;
        crate::hub::found_conversation(&home, row.name, saved, shared).ok()
    }

    /// Reopen every saved agent. Each one ends up Running or NotStarted with
    /// its reason; none is skipped.
    pub fn restore(&mut self, saved: SavedWorkspace) -> RestoreReport {
        let mut report = RestoreReport::default();
        let found: Vec<_> = saved
            .agents
            .iter()
            .enumerate()
            .map(|(n, a)| {
                let others = saved.agents.iter().enumerate().filter(|(o, _)| *o != n).map(|(_, o)| o);
                self.conversation_of(a, shares_folder(a, others))
            })
            .collect();
        for (mut agent, conversation) in saved.agents.into_iter().zip(found) {
            agent.conversation = conversation;
            // A workspace saved before names were numbered may hold twins.
            agent.name = self.distinct_name(&agent.name, &agent.folder);
            let key = self.new_key();
            let session_before = session_of(&agent).map(str::to_string).filter(|_| self.supervisor.is_some());
            let (entry, continuing) = self.open(key, agent);
            // Under Claude Code's supervisor: the same session, attached again.
            let reattached =
                session_before.is_some() && session_before.as_deref() == session_of(&entry.saved);
            match &entry.status {
                Status::NotStarted(why) => report.not_restored.push((entry.label(), why.clone())),
                _ => {
                    let still_running = entry.id.is_some_and(|id| self.backend.was_running(id)) || reattached;
                    report.restored.push(Restored { label: entry.label(), continuing, still_running })
                }
            }
            if entry.id.is_some_and(|id| self.backend.was_running(id)) {
                self.take_back_names(&entry);
            }
            self.entries.push(entry);
        }
        // A focus index pointing past the list is stale, not fatal.
        self.focused = saved.focused.filter(|&i| i < self.entries.len()).unwrap_or(0);
        self.saved_other = saved.other;
        let one = |v: &serde_json::Value| match (v["name"].as_str(), v["folder"].as_str()) {
            (Some(name), Some(folder)) => Some((name.to_string(), std::path::PathBuf::from(folder))),
            _ => None,
        };
        let old = self.saved_other.remove("lead");
        self.leads = match self.saved_other.remove("leads") {
            Some(serde_json::Value::Array(all)) => all.iter().filter_map(one).collect(),
            _ => old.as_ref().and_then(one).into_iter().collect(),
        };
        // One per folder, the first kept.
        let mut seen = Vec::new();
        self.leads.retain(|(_, f)| {
            if seen.contains(f) {
                false
            } else {
                seen.push(f.clone());
                true
            }
        });
        report
    }

    /// Why a new agent would not be started with these options as this
    /// kind, worded for someone who has just typed them, or None. Nothing is
    /// started. `start_new` refuses for the same reasons.
    pub fn start_problem(&self, command: &str, args: &[String], kind: AgentKind) -> Option<String> {
        if crate::abilities::of(kind, command).conversation_is_an_option() {
            let opencode = crate::abilities::of(kind, command).name == "OpenCode";
            if let Some(arg) = args.iter().find(|a| names_a_conversation(a) || (opencode && *a == "-s")) {
                // The option's name, without a value joined to it: the
                // sentence is short enough to fit a narrow window whole.
                let arg = arg.split_once('=').map_or(arg.as_str(), |(name, _)| name);
                return Some(format!(
                    "Take out {arg}: Lillignode sets the conversation itself. Or start it as a plain program"
                ));
            }
        }
        self.backend.would_refuse(command, args)
    }

    /// Start a new agent with no options, as the kind its name suggests.
    pub fn start_as_named(&mut self, command: &str, folder: PathBuf) -> Result<(), StartError> {
        self.start_new(command, Vec::new(), AgentKind::of_command(command), folder)
    }

    /// Start a new agent and put it in front. On failure nothing is added.
    pub fn start_new(
        &mut self,
        command: &str,
        args: Vec<String>,
        kind: AgentKind,
        folder: PathBuf,
    ) -> Result<(), StartError> {
        self.start_placed(command, args, kind, folder, true)
    }

    /// Start a new agent, put in front or not. Not in front, the agent in
    /// front and any two side by side stay as they were: the new one is
    /// added at the end of the list. On failure nothing is added.
    pub fn start_placed(
        &mut self,
        command: &str,
        args: Vec<String>,
        kind: AgentKind,
        folder: PathBuf,
        front: bool,
    ) -> Result<(), StartError> {
        self.start_placed_as(&kind.name(command), command, args, kind, folder, front)
    }

    /// As `start_placed`, under the name given (made distinct in its folder).
    pub fn start_placed_as(
        &mut self,
        name: &str,
        command: &str,
        args: Vec<String>,
        kind: AgentKind,
        folder: PathBuf,
        front: bool,
    ) -> Result<(), StartError> {
        // A workspace with more would not be started at the next launch.
        if self.entries.len() >= crate::state::MOST_AGENTS {
            return Err(StartError::Refused(format!(
                "Lillignode keeps at most {} agents in a workspace, and that many are open. Close one first",
                crate::state::MOST_AGENTS
            )));
        }
        if let Some(why) = self.start_problem(command, &args, kind) {
            return Err(StartError::Refused(why));
        }
        let mut saved = SavedAgent {
            name: self.distinct_name(name, &folder),
            command: command.to_string(),
            kind: Some(kind.saved_word().to_string()),
            args,
            folder: folder.clone(),
            conversation: crate::abilities::of(kind, command).keeps_conversations().then(new_conversation_id),
            other: Default::default(),
        };
        let (spec, _) = self.spec_for(&mut saved, Conversation::New).map_err(StartError::Failed)?;
        let id = self.start_spec(&mut saved, &spec)?;
        let key = self.new_key();
        let (term, track) = terminal_and_track(&saved, self.size);
        self.entries.push(Entry {
            key,
            usage: usage_reader(&saved),
            saved,
            status: Status::Running,
            term,
            track,
            id: Some(id),
            resuming_since: None,
            cost_warned: false,
            sends: 0,
            typed_since: None,
            begun: false,
        });
        if front || self.entries.len() == 1 {
            self.bring_to_front(self.entries.len() - 1);
        }
        Ok(())
    }

    /// Start the focused agent again after it exited or failed to start.
    /// Returns whether it was asked to continue its conversation, or None if
    /// there was nothing to restart.
    pub fn restart_focused(&mut self) -> Option<bool> {
        let key = self.focused()?.key;
        self.restart(key)
    }

    /// Start an agent again after it exited or failed to start. Returns
    /// whether it was asked to continue its conversation, or None if there
    /// is no such agent or it is running.
    pub fn restart(&mut self, key: AgentKey) -> Option<bool> {
        let at = self.index_of(key)?;
        let entry = &self.entries[at];
        if entry.is_running() {
            return None;
        }
        let conversation = entry.saved.conversation.clone();
        let mut saved = entry.saved.clone();
        if !entry.begun {
            // It never got as far as a conversation (it stopped at its start,
            // at its folder trust question, say): there is none to continue,
            // so it starts a new one rather than ask to continue nothing.
            saved.conversation = None;
        }
        saved.conversation = self.conversation_of(&saved, self.shares_folder(entry));
        // Started again, it is still the same agent.
        let (mut entry, continuing) = self.open(entry.key, saved);
        if entry.saved.conversation == conversation {
            // The same conversation, so the same record: what it had used
            // when Lillignode started, and whether its warning was given,
            // are still true.
            let old = &mut self.entries[at];
            entry.usage = old.usage.take();
            entry.cost_warned = old.cost_warned;
        }
        self.entries[at] = entry;
        Some(continuing)
    }

    /// Stop an agent if it runs and start it again at once, keeping it the
    /// same agent: what `restart` does, for one still running too. Returns
    /// whether it was asked to continue its conversation, or None if there
    /// is no such agent.
    pub fn start_over(&mut self, key: AgentKey) -> Option<bool> {
        let at = self.index_of(key)?;
        if let Some(id) = self.entries[at].id.take() {
            self.backend.close(id);
            self.entries[at].status = Status::Exited(Exit { code: 0 });
        }
        self.restart(key)
    }

    /// Stop the focused agent if it is running and remove it from the workspace.
    pub fn close_focused(&mut self) -> Option<String> {
        let key = self.focused()?.key;
        self.close(key)
    }

    /// Stop an agent if it is running and remove it from the workspace.
    /// Returns its label, or None if there is no such agent. The agent in
    /// front stays in front unless it is the one closed.
    pub fn close(&mut self, key: AgentKey) -> Option<String> {
        let removed = self.index_of(key)?;
        let entry = self.entries.remove(removed);
        self.former.retain(|(k, _, _)| *k != key);
        if let Some(id) = entry.id {
            self.backend.close(id);
        }
        // Closed for good: Claude Code is asked to stop its session too.
        if let (Some(supervisor), Some(session)) = (&self.supervisor, session_of(&entry.saved)) {
            supervisor.stop(session);
        }
        if removed < self.focused {
            self.focused -= 1;
        }
        self.focused = self.focused.min(self.entries.len().saturating_sub(1));
        self.mend_pair(removed);
        Some(entry.label())
    }

    /// Brings forward the next agent after the one in front that needs
    /// the user, coming round again after the last. Its label, or None if
    /// no agent needs the user.
    pub fn focus_next_needing_you(&mut self) -> Option<String> {
        let n = self.entries.len();
        let at =
            (1..=n).map(|step| (self.focused + step) % n).find(|&i| self.entries[i].needs_you().is_some())?;
        self.bring_to_front(at);
        Some(self.entries[at].label())
    }

    pub fn focus_next(&mut self) {
        if !self.entries.is_empty() {
            self.bring_to_front((self.focused + 1) % self.entries.len());
        }
    }

    pub fn focus_previous(&mut self) {
        if !self.entries.is_empty() {
            self.bring_to_front((self.focused + self.entries.len() - 1) % self.entries.len());
        }
    }

    /// Put agent `index` in front. With two agents side by side: one that
    /// is already shown is simply given the keyboard, where it is. Any
    /// other takes the place of the agent that was in front, and the agent
    /// beside it stays where it was.
    fn bring_to_front(&mut self, index: usize) {
        if let Some(pair) = &mut self.pair {
            if index != pair.left && index != pair.right {
                if pair.left == self.focused {
                    pair.left = index;
                } else {
                    pair.right = index;
                }
            }
        }
        self.focused = index;
    }

    /// The two agents shown side by side, if the user has asked for two.
    pub fn pair(&self) -> Option<Pair> {
        self.pair
    }

    /// Put the agent in front on the left and the next one beside it.
    /// Nothing is resized here: sizes are the caller's, with `resize`.
    pub fn show_two(&mut self) -> Result<Pair, NoPair> {
        let count = self.entries.len();
        if count < 2 {
            return Err(NoPair::TooFewAgents(count));
        }
        let pair = Pair { left: self.focused, right: (self.focused + 1) % count };
        self.pair = Some(pair);
        Ok(pair)
    }

    /// Back to one agent on screen: the one in front.
    pub fn show_one(&mut self) {
        self.pair = None;
    }

    /// After the agent at `removed` has been taken out of the list: keep
    /// the pair pointing at the same agents, give the empty side to an
    /// agent not already shown, and go back to one agent on screen when
    /// there are no longer two to show.
    fn mend_pair(&mut self, removed: usize) {
        let Some(mut pair) = self.pair else { return };
        let count = self.entries.len();
        if count < 2 {
            self.pair = None;
            return;
        }
        let kept = |side: usize| match side.cmp(&removed) {
            std::cmp::Ordering::Less => Some(side),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(side - 1),
        };
        // `focused` has already been moved to an agent that still exists.
        let spare = |taken: usize, focused: usize| {
            if focused != taken {
                focused
            } else {
                (taken + 1) % count
            }
        };
        match (kept(pair.left), kept(pair.right)) {
            (Some(left), Some(right)) => pair = Pair { left, right },
            (None, Some(right)) => pair = Pair { left: spare(right, self.focused), right },
            (Some(left), None) => pair = Pair { left, right: spare(left, self.focused) },
            // One agent was removed and the sides differ, so this cannot
            // happen. If it ever did, one agent on screen is the safe answer.
            (None, None) => {
                self.pair = None;
                return;
            }
        }
        // The agent in front is always one of the two.
        if self.focused != pair.left && self.focused != pair.right {
            self.focused = pair.left;
        }
        self.pair = Some(pair);
    }

    /// Send what the user typed or pasted to the focused agent. Dropped if it
    /// is not running. The view returns to the present, so the user sees
    /// where their typing lands.
    pub fn send_to_focused(&mut self, bytes: &[u8]) {
        if let Some(key) = self.focused().map(Entry::key) {
            self.send_as_person(key, bytes);
        }
    }

    /// Keys of the person's own, to one agent: in Lillignode's window or in
    /// that agent's pane on the page. The line is theirs, unfinished until
    /// an Enter, or until it is cleared; nothing Lillignode types goes onto it.
    pub fn send_as_person(&mut self, key: AgentKey, bytes: &[u8]) -> bool {
        if !self.send_to(key, bytes) {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
            let ends = bytes.iter().any(|b| matches!(b, b'\r' | b'\n' | 0x03 | 0x15));
            let typed = bytes.iter().any(|b| *b >= 0x20 && *b != 0x7f);
            // Refreshed on every key: the wait is a minute from the last one.
            if ends {
                entry.typed_since = None;
            } else if typed {
                entry.typed_since = Some(Instant::now());
            }
        }
        true
    }

    /// A paste of the person's into this agent: unfinished until an Enter.
    pub fn mark_draft(&mut self, key: AgentKey) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
            entry.typed_since = Some(Instant::now());
        }
    }

    /// Whether the person has an unfinished line in this agent, typed in the
    /// last minute (an older one is taken to be left).
    pub fn has_draft(&self, key: AgentKey) -> bool {
        self.by_key(key).and_then(|e| e.typed_since).is_some_and(|t| t.elapsed() < DRAFT_WAIT)
    }

    /// Send to the agent with this key, as `send_to_focused` does. False if
    /// it is gone or not running, or the write to it failed: nothing reached it.
    pub fn send_to(&mut self, key: AgentKey, bytes: &[u8]) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) else { return false };
        let (Some(id), Status::Running) = (entry.id, &entry.status) else { return false };
        entry.sends += 1;
        entry.term.scroll_to_live();
        // Once the user is using it, the resume worked.
        entry.resuming_since = None;
        self.backend.send(id, bytes).is_ok()
    }

    pub fn resize(&mut self, size: Size) {
        if size == self.size {
            return;
        }
        self.size = size;
        for entry in &mut self.entries {
            entry.term.resize(size.rows, size.cols);
            if let (Some(id), true) = (entry.id, entry.status == Status::Running) {
                self.backend.resize(id, size);
            }
        }
    }

    /// What an agent's program wrote of itself in its own log.
    pub fn written(&mut self, agent: AgentKey, status: AgentStatus) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == agent) {
            entry.begun = true;
            entry.track.written(status, SystemTime::now());
        }
    }

    pub fn handle(&mut self, event: AgentEvent) -> Option<Happened> {
        match event {
            AgentEvent::Output(id, bytes) => {
                // Before anything else: a closed agent's last output took up room too.
                self.backend.took(bytes.len());
                let entry = self.entries.iter_mut().find(|e| e.id == Some(id))?;
                entry.track.output(Instant::now());
                let reply = entry.term.feed(&bytes);
                if !reply.is_empty() {
                    let _ = self.backend.send(id, &reply);
                }
                for message in entry.term.take_status() {
                    match message {
                        StatusMessage::Asked => entry.track.asked(Instant::now()),
                        StatusMessage::Report(body) => entry.track.received(&body, SystemTime::now()),
                        StatusMessage::Prompt => entry.track.prompt(),
                    }
                }
                if matches!(entry.track.shown, AgentStatus::Working | AgentStatus::WorkingQuiet(_)) {
                    entry.begun = true;
                }
                None
            }
            AgentEvent::Exited(id, exit) => {
                // An agent the user already closed also reports its exit; by
                // then it has no entry and there is nothing to say.
                let index = self.entries.iter().position(|e| e.id == Some(id))?;
                self.backend.close(id);
                let entry = &mut self.entries[index];
                entry.id = None;
                entry.status = Status::Exited(exit);
                let (agent, label) = (entry.key(), entry.label());
                let resume_failed =
                    !exit.clean() && entry.resuming_since.take().is_some_and(|t| t.elapsed() < RESUME_WINDOW);
                if !resume_failed {
                    return Some(Happened::Exited { agent, label, exit });
                }
                // The earlier conversation is not there to continue (for
                // example, nothing was ever said in it). Start a new one
                // rather than leave a dead agent.
                let mut saved = entry.saved.clone();
                saved.conversation = row_of(&saved).keeps_conversations().then(new_conversation_id);
                let (status, id) = self.try_start(&mut saved, Conversation::New);
                let entry = &mut self.entries[index];
                match status {
                    Status::Running => {
                        // A new conversation has a new record, and its own cost.
                        entry.usage = usage_reader(&saved);
                        entry.cost_warned = false;
                        (entry.term, entry.track) = terminal_and_track(&saved, self.size);
                        entry.saved = saved;
                        entry.status = Status::Running;
                        entry.id = id;
                        Some(Happened::StartedNewConversation { agent, label })
                    }
                    Status::NotStarted(why) => Some(Happened::CouldNotContinue { agent, label, why }),
                    Status::Exited(_) => unreachable!("try_start never reports an exit"),
                }
            }
        }
    }

    /// True if any agent changed into Needs you since the last call and
    /// may ring: the bell rings once for each such change, and an agent that
    /// changes over and over is held to a few (`Track::take_bell`).
    pub fn take_began_needing_you(&mut self) -> bool {
        !self.take_began_needing_you_each().is_empty()
    }

    /// The same, naming each agent that did: its key, and its name and
    /// folder.
    pub fn take_began_needing_you_each(&mut self) -> Vec<(AgentKey, String)> {
        let now = Instant::now();
        let mut began = Vec::new();
        for entry in self.entries.iter_mut().filter(|e| e.is_running()) {
            if entry.track.take_bell(now) {
                began.push((entry.key(), entry.label()));
            }
        }
        began
    }

    /// Call regularly. True if any status or cost changed and should be
    /// redrawn.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            if entry.is_running() {
                changed |= entry.track.tick(now);
            }
            // Whether or not the program is running: the record is still there.
            if let (true, Some(reader)) = (self.cost_on, &mut entry.usage) {
                changed |= reader.look(now, self.claude_folder.as_deref());
            }
        }
        changed
    }

    pub fn to_saved(&self) -> SavedWorkspace {
        SavedWorkspace {
            version: VERSION,
            agents: self.entries.iter().map(|e| e.saved.clone()).collect(),
            focused: self.focused_index(),
            other: {
                let mut other = self.saved_other.clone();
                let here: Vec<serde_json::Value> = self
                    .leads
                    .iter()
                    .filter(|(name, folder)| {
                        self.entries.iter().any(|e| e.name() == *name && e.saved.folder == *folder)
                    })
                    .map(|(name, folder)| serde_json::json!({ "name": name, "folder": folder }))
                    .collect();
                if let Some(first) = here.first() {
                    other.insert("lead".into(), first.clone());
                    other.insert("leads".into(), serde_json::Value::Array(here));
                }
                other
            },
        }
    }

    /// Stops every running agent, unless they run in the background host
    /// and `stop` is false: then each is let go, and goes on running there.
    /// Used at quit. Gives the names of those not heard to have ended.
    pub fn stop_all(&mut self, stop: bool) -> Vec<String> {
        let keep = self.backend.keeps_running() && !stop;
        let mut closed = Vec::new();
        for entry in &mut self.entries {
            if let Some(id) = entry.id.take() {
                if !keep {
                    // For Claude Code under its supervisor this ends only
                    // the attach; the session goes on unless asked to stop.
                    self.backend.close(id);
                    closed.push((id, entry.label()));
                }
            }
            if let (true, Some(supervisor), Some(session)) =
                (stop, &self.supervisor, session_of(&entry.saved))
            {
                supervisor.stop(session);
            }
        }
        let ids: Vec<AgentId> = closed.iter().map(|(id, _)| *id).collect();
        let left = self.backend.not_ended(&ids);
        if stop {
            self.backend.turn_off();
        }
        closed.into_iter().filter(|(id, _)| left.contains(id)).map(|(_, label)| label).collect()
    }

    /// Agents whose program had already ended by itself, so closing
    /// Lillignode stops nothing of theirs.
    pub fn ended_labels(&self) -> Vec<String> {
        self.entries.iter().filter(|e| matches!(e.status, Status::Exited(_))).map(Entry::label).collect()
    }
}

/// The line printed when Lillignode closes. Every agent it stops is named
/// and counted. One whose program had already ended is named apart, so
/// the count is of what was stopped and no agent goes unmentioned.
/// The line said on closing when agents go on running in the background
/// host: those left running, and those that had already ended.
pub fn closing_line_kept(running: &[String], ended: &[String]) -> String {
    let mut line = match running {
        [] => "Lillignode closed.".to_string(),
        [one] => format!("Lillignode closed. 1 agent keeps running in the background: {one}."),
        many => format!(
            "Lillignode closed. {} agents keep running in the background: {}.",
            many.len(),
            many.join(", ")
        ),
    };
    if !ended.is_empty() {
        line += &format!(" Already ended: {}.", ended.join(", "));
    }
    if !running.is_empty() {
        line += " Start lillignode again to see them.";
    }
    line
}

/// The line said on closing: what was stopped, and what keeps running.
pub fn closing_line_both(stopped: &[String], kept: &[String], ended: &[String]) -> String {
    match (stopped.is_empty(), kept.is_empty()) {
        (_, true) => closing_line(stopped, ended),
        (true, false) => closing_line_kept(kept, ended),
        (false, false) => {
            let line = closing_line(stopped, ended);
            let n = kept.len();
            let agents = if n == 1 { "1 agent keeps" } else { "agents keep" };
            let count = if n == 1 { String::new() } else { format!("{n} ") };
            format!(
                "{line} {count}{agents} running in the background: {}. Start lillignode again to see them.",
                kept.join(", ")
            )
        }
    }
}

/// The line said when agents were told to stop and not heard to have ended.
/// None when every end was heard.
pub fn not_ended_line(left: &[String]) -> Option<String> {
    (!left.is_empty()).then(|| {
        format!(
            "Told to stop, but not seen to end: {}. Start lillignode again to see whether it still runs.",
            left.join(", ")
        )
    })
}

pub fn closing_line(stopped: &[String], ended: &[String]) -> String {
    let mut line = match stopped {
        [] => "Lillignode closed.".to_string(),
        [one] => format!("Lillignode closed and stopped 1 agent: {one}."),
        many => format!("Lillignode closed and stopped {} agents: {}.", many.len(), many.join(", ")),
    };
    if !ended.is_empty() {
        line += &format!(" Already ended, so not stopped now: {}.", ended.join(", "));
    }
    line
}

/// For tests of other parts.
#[cfg(test)]
impl<B: AgentBackend> Workspace<B> {
    /// A seat's key held here, its mark the same word.
    pub(crate) fn give_seat_key(&mut self, seat: &str, key: &str) {
        self.seat_keys.insert(seat.to_string(), key.to_string());
        self.seat_marks.insert(seat.to_string(), key.to_string());
    }

    /// An agent to change directly.
    pub(crate) fn entry_mut_for_test(&mut self, index: usize) -> &mut Entry {
        &mut self.entries[index]
    }
}

#[cfg(test)]
mod closing_tests {
    use super::closing_line;

    #[test]
    fn with_a_background_host_the_closing_line_says_they_keep_running() {
        let s = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(
            super::closing_line_kept(&s(&["Codex (work)"]), &[]),
            "Lillignode closed. 1 agent keeps running in the background: Codex (work). Start lillignode again to see them."
        );
        assert_eq!(super::closing_line_kept(&[], &[]), "Lillignode closed.");
    }

    #[test]
    fn an_agent_not_seen_to_end_is_named_and_not_called_stopped() {
        assert_eq!(super::not_ended_line(&[]), None);
        assert_eq!(
            super::not_ended_line(&["Grok Build (work)".to_string()]).unwrap(),
            "Told to stop, but not seen to end: Grok Build (work). Start lillignode again to see whether it still runs."
        );
    }

    #[test]
    fn the_closing_line_names_every_agent_and_counts_only_those_it_stopped() {
        let s = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(closing_line(&[], &[]), "Lillignode closed.");
        assert_eq!(
            closing_line(&s(&["Codex (work)", "Claude Code (cc)"]), &[]),
            "Lillignode closed and stopped 2 agents: Codex (work), Claude Code (cc)."
        );
        assert_eq!(
            closing_line(&s(&["Claude Code (cc)"]), &s(&["Codex (work)"])),
            "Lillignode closed and stopped 1 agent: Claude Code (cc). Already ended, so not stopped now: \
             Codex (work)."
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A backend that gives back an agent started with these options.
    struct GivesBack(Vec<String>);

    impl AgentBackend for GivesBack {
        fn start(&mut self, _: &AgentSpec, _: Size) -> Result<AgentId, StartError> {
            Ok(AgentId(1))
        }
        fn send(&mut self, _: AgentId, _: &[u8]) -> std::io::Result<()> {
            Ok(())
        }
        fn resize(&mut self, _: AgentId, _: Size) {}
        fn close(&mut self, _: AgentId) {}
        fn back_options(&self, _: AgentId) -> Option<&[String]> {
            Some(&self.0)
        }
    }

    /// A background host: it gives each seat the same mark, and gives back
    /// what is asked for where `back`.
    struct Host {
        back: bool,
    }

    impl AgentBackend for Host {
        fn start(&mut self, _: &AgentSpec, _: Size) -> Result<AgentId, StartError> {
            Ok(AgentId(1))
        }
        fn send(&mut self, _: AgentId, _: &[u8]) -> std::io::Result<()> {
            Ok(())
        }
        fn resize(&mut self, _: AgentId, _: Size) {}
        fn close(&mut self, _: AgentId) {}
        fn was_running(&self, _: AgentId) -> bool {
            self.back
        }
        fn keeps_running(&self) -> bool {
            true
        }
        fn ticket(&mut self, _: &str, _: &str, _: &Path) -> crate::seat_key::HostTicket {
            crate::seat_key::HostTicket::Given {
                pipe: "pipe".into(),
                ticket: "ticket".into(),
                mark: "mark".into(),
                asks: !self.back,
            }
        }
    }

    /// Renamed, then left running at a quit: its connector still signs under
    /// the old name, so that name is still tied to it, still reaches it, and
    /// is still refused to another. Started anew, the old name is let go.
    #[test]
    fn a_renamed_agent_kept_running_is_still_known_by_its_old_name_after_a_quit() {
        let kit = crate::Scratch::new("lg-was-called");
        let open = |back: bool, from: SavedWorkspace| {
            let mut ws = Workspace::new(Host { back }, SIZE);
            ws.attach_kit("lillignode".into(), kit.to_path_buf());
            ws.restore(from);
            ws
        };
        let mut first = open(false, saved(vec![agent("claude", "api")], None));
        let old = first.entries()[0].name();
        let old_label = first.entries()[0].label();
        first.rename(first.entries()[0].key(), "planner").unwrap();
        first.rename(first.entries()[0].key(), "lead dev").unwrap();

        let back = open(true, first.to_saved());
        let key = back.entries()[0].key();
        for seat in [old_label.as_str(), "planner (api)", "lead dev (api)"] {
            assert!(back.seat_tied(seat, Some("mark")), "{seat}");
        }
        assert_eq!(back.renamed_from(&old), Some((key, "lead dev".to_string())));
        assert!(back.was_called(&old, "api", None));
        // And after another quit.
        assert!(open(true, back.to_saved()).seat_tied(&old_label, Some("mark")));

        let anew = open(false, back.to_saved());
        assert!(anew.seat_tied("lead dev (api)", Some("mark")) && !anew.seat_tied(&old_label, Some("mark")));
        assert_eq!(anew.renamed_from(&old), None);
        assert!(!anew.to_saved().agents[0].other.contains_key(WAS_CALLED));
    }

    /// An agent given back that was started another way is named, with what
    /// differs; one first started by Lillignode, now continued, is not.
    #[test]
    fn an_agent_given_back_with_other_options_is_named() {
        let given_back = |options: &[&str]| {
            let mut ws = Workspace::new(GivesBack(options.iter().map(|o| o.to_string()).collect()), SIZE);
            let mut claude = agent("claude", "api");
            claude.args = vec!["--verbose".into()];
            ws.restore(saved(vec![claude], None));
            ws.other_options
        };
        assert_eq!(given_back(&["--verbose", "--session-id", ID]), vec![], "its own first start");
        assert_eq!(given_back(&["--verbose", "--resume", ID]), vec![], "its own later start");
        let seat = seat_of(&agent("claude", "api"));
        let found = given_back(&["--verbose", "--skip-checks", "--resume", ID]);
        assert_eq!(found, vec![(seat.clone(), vec!["--skip-checks".to_string()])]);
        assert_eq!(given_back(&["--resume", ID]), vec![(seat.clone(), vec![])], "one it lacks");
        let other = given_back(&["--verbose", "--resume", "another"]);
        assert_eq!(other, vec![(seat, vec!["another".to_string()])], "another conversation");
    }

    /// A backend that starts nothing. `claude` in an existing folder works;
    /// everything else fails the way the real one would.
    #[derive(Default)]
    struct Fake {
        next: u32,
        log: Rc<RefCell<Vec<String>>>,
        /// Every agent asked for is given back still running.
        back: bool,
    }

    impl AgentBackend for Fake {
        fn was_running(&self, _: AgentId) -> bool {
            self.back
        }
        fn start(&mut self, spec: &AgentSpec, _: Size) -> Result<AgentId, StartError> {
            if spec.folder.to_string_lossy().contains("gone") {
                return Err(StartError::FolderMissing(spec.folder.clone()));
            }
            // Only `claude`, `pi` and `agy` are found, and the one program given by
            // a full path in the test of names.
            if !["claude", "pi", "agy", "opencode", "copilot", "qwen", "kimi"].contains(&&*spec.command)
                && !spec.command.ends_with("tell.cmd")
            {
                return Err(StartError::CommandNotFound(spec.command.clone()));
            }
            self.next += 1;
            self.log.borrow_mut().push(format!("start {} {}", self.next, spec.args.join(" ")));
            Ok(AgentId(self.next))
        }
        fn send(&mut self, id: AgentId, bytes: &[u8]) -> std::io::Result<()> {
            self.log.borrow_mut().push(format!("send {} {:?}", id.0, String::from_utf8_lossy(bytes)));
            Ok(())
        }
        fn resize(&mut self, _: AgentId, _: Size) {}
        fn close(&mut self, id: AgentId) {
            self.log.borrow_mut().push(format!("close {}", id.0));
        }
    }

    const SIZE: Size = Size { rows: 24, cols: 80 };
    const ID: &str = "11111111-2222-4333-8444-555555555555";

    fn root(name: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(format!("C:\\work\\{name}"))
        } else {
            PathBuf::from(format!("/work/{name}"))
        }
    }

    fn agent(command: &str, folder: &str) -> SavedAgent {
        let kind = AgentKind::of_command(command);
        SavedAgent {
            name: kind.name(command),
            command: command.into(),
            kind: None,
            args: vec![],
            folder: root(folder),
            conversation: crate::abilities::of(kind, command).keeps_conversations().then(|| ID.to_string()),
            other: Default::default(),
        }
    }

    fn saved(agents: Vec<SavedAgent>, focused: Option<usize>) -> SavedWorkspace {
        SavedWorkspace { version: VERSION, agents, focused, other: Default::default() }
    }

    fn log(ws: &Workspace<Fake>) -> Vec<String> {
        ws.backend.log.borrow().clone()
    }

    #[test]
    fn restore_reports_what_came_back_and_what_did_not_and_keeps_every_entry() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let report = ws.restore(saved(
            vec![agent("claude", "api"), agent("aider", "web"), agent("claude", "gone")],
            Some(1),
        ));

        assert_eq!(
            report.restored,
            vec![Restored { label: "Claude Code (api)".into(), continuing: true, still_running: false }]
        );
        assert_eq!(report.not_restored.len(), 2);
        assert_eq!(report.not_restored[0].0, "aider (web)");
        assert!(report.not_restored[0].1.contains("not installed"), "{:?}", report.not_restored[0]);
        assert!(report.not_restored[1].1.contains("does not exist"), "{:?}", report.not_restored[1]);

        // Nothing was dropped: a failed agent is still in the workspace and
        // still saved, so fixing the cause and restarting works.
        assert_eq!(ws.entries().len(), 3);
        assert_eq!(ws.to_saved().agents.len(), 3);
        assert_eq!(ws.focused_index(), Some(1));
    }

    #[test]
    fn restore_rejects_incomplete_saved_entries_with_a_reason() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let mut no_command = agent("claude", "api");
        no_command.command = "  ".into();
        let mut relative = agent("claude", "api");
        relative.folder = PathBuf::from("api");
        let report = ws.restore(saved(vec![no_command, relative], Some(7)));
        assert!(report.restored.is_empty());
        assert!(report.not_restored[0].1.contains("no command"));
        assert!(report.not_restored[1].1.contains("not a full path"));
        // A stale focus index falls back to the first agent.
        assert_eq!(ws.focused_index(), Some(0));
    }

    #[test]
    fn no_more_agents_are_opened_than_a_saved_workspace_may_hold() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for i in 0..crate::state::MOST_AGENTS {
            ws.start_as_named("claude", root(&format!("f{i}"))).unwrap();
        }
        let refused = ws.start_as_named("claude", root("one-more")).unwrap_err().to_string();
        assert!(refused.starts_with("Lillignode keeps at most 64 agents"), "{refused}");
        assert_eq!(ws.entries().len(), crate::state::MOST_AGENTS, "nothing was added");
    }

    #[test]
    fn a_refused_agent_is_not_given_a_conversation() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let mut a = agent("claude", "api");
        a.conversation = None;
        a.name = "bad\x07".into();
        ws.restore(saved(vec![a], Some(0)));
        assert_eq!(ws.to_saved().agents[0].conversation, None);
        let why = match &ws.entries()[0].status {
            Status::NotStarted(why) => why.clone(),
            other => panic!("{other:?}"),
        };
        assert!(why.ends_with("r will not help: x removes it, or quit Lillignode, correct workspace.json (lillignode --where says where it is) and start Lillignode again"), "{why}");
    }

    #[test]
    fn typed_options_split_on_spaces_and_quotes_keep_a_space_inside_one() {
        let split = |t: &str| split_options(t).args;
        assert!(split("").is_empty());
        assert!(split("   ").is_empty());
        assert_eq!(split("--no-alt-screen -a on-request"), ["--no-alt-screen", "-a", "on-request"]);
        assert_eq!(split("  -m   x  "), ["-m", "x"]);
        assert_eq!(split(r#"--name "two words" end"#), ["--name", "two words", "end"]);
        assert_eq!(split(r#"--x="a b""#), ["--x=a b"]);
        assert_eq!(split(r#"-p """#), ["-p", ""]);
        assert!(!split_options(r#"a "b c""#).unclosed_quote);
    }

    #[test]
    fn a_quote_with_no_partner_is_kept_as_text_and_said() {
        let o = split_options(r#"-m "two words"#);
        assert!(o.unclosed_quote);
        assert_eq!(o.args, ["-m", "\"two words"]);
        let o = split_options(r#"a"b"#);
        assert!(o.unclosed_quote);
        assert_eq!(o.args, ["a\"b"]);
    }

    /// With the hub on, a Claude Code is given the hub's status line for its
    /// run, as a settings file of its own; a plain program is not.
    #[test]
    fn with_the_hub_on_claude_code_is_given_its_status_line_for_the_run() {
        let kit = std::env::temp_dir().join(format!("lillignode-ws-hub-{}", std::process::id()));
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.give_status_line(PathBuf::from("lillignode"), kit.clone());
        ws.start_new("claude", vec![], AgentKind::ClaudeCode, root("c")).unwrap();
        ws.start_new("claude", vec![], AgentKind::Program, root("p")).unwrap();
        let seat = seat_of(&ws.to_saved().agents[0]);
        let file = kit.join(format!("claude-status-{}.json", crate::handoff::check(&seat)));
        assert!(log(&ws)[0].ends_with(&format!(" --settings {}", file.display())), "{:?}", log(&ws));
        assert!(file.is_file());
        assert_eq!(log(&ws)[1].trim(), "start 2");
        assert!(ws.kit_problems.is_empty());
        let _ = std::fs::remove_dir_all(kit);
    }

    #[test]
    fn a_new_agent_takes_its_options_and_the_kind_it_was_given() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        // claude started as a plain program: no conversation is given to it.
        ws.start_new("claude", vec!["-a".into(), "b c".into()], AgentKind::Program, root("p")).unwrap();
        assert_eq!(log(&ws), ["start 1 -a b c"]);
        let saved = ws.to_saved();
        assert_eq!(saved.agents[0].kind.as_deref(), Some("program"));
        assert_eq!(saved.agents[0].args, ["-a", "b c"]);
        assert_eq!(saved.agents[0].conversation, None);
        assert_eq!(saved.agents[0].name, "claude");
        assert!(!ws.entries()[0].kind_by_name());
        // As Claude Code: its options first, then the conversation it is given.
        ws.start_new("claude", vec!["--model".into(), "x".into()], AgentKind::ClaudeCode, root("c")).unwrap();
        let id = ws.to_saved().agents[1].conversation.clone().unwrap();
        assert_eq!(log(&ws)[1], format!("start 2 --model x --session-id {id}"));
        assert!(ws.entries()[1].kind_by_name());
    }

    #[test]
    fn a_program_started_from_a_full_path_is_named_by_its_file_and_a_saved_name_is_kept() {
        let path = if cfg!(windows) { r"D:\tools\two words\tell.cmd" } else { "/tmp/two words/tell.cmd" };
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_new(path, vec![], AgentKind::Program, root("a")).unwrap();
        ws.start_new(path, vec![], AgentKind::Program, root("a")).unwrap();
        let saved = ws.to_saved();
        assert_eq!(saved.agents[0].name, "tell");
        assert_eq!(saved.agents[1].name, "tell 2");
        assert_eq!(saved.agents[0].command, path, "the program itself is unchanged");

        // Saved by an earlier version under the whole path, with and without
        // a recorded kind: loaded, the name is as it was saved.
        for kind in [None, Some("program".to_string())] {
            let mut ws = Workspace::new(Fake::default(), SIZE);
            let old = SavedAgent { name: format!("{path} 2"), kind, ..agent(path, "a") };
            ws.restore(SavedWorkspace {
                version: crate::state::VERSION,
                agents: vec![old],
                focused: Some(0),
                other: Default::default(),
            });
            assert_eq!(ws.to_saved().agents[0].name, format!("{path} 2"));
        }
    }

    #[test]
    fn claude_code_is_not_given_a_conversation_twice() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for given in ["--resume", "--session-id", "--resume=abc", "-r", "--continue", "-c"] {
            let args = vec![given.to_string()];
            let why = ws.start_problem("claude", &args, AgentKind::ClaudeCode).unwrap();
            // A value joined to the option is not said back.
            let named = given.split('=').next().unwrap();
            assert_eq!(
                why,
                format!("Take out {named}: Lillignode sets the conversation itself. Or start it as a plain program")
            );
            let refused = ws.start_new("claude", args.clone(), AgentKind::ClaudeCode, root("a"));
            assert!(matches!(refused, Err(StartError::Refused(_))), "{given}");
            // As a plain program it is the user's own business.
            assert_eq!(ws.start_problem("claude", &args, AgentKind::Program), None);
        }
        assert!(ws.entries().is_empty() && log(&ws).is_empty(), "nothing was started");
        assert_eq!(ws.start_problem("claude", &["--model".into()], AgentKind::ClaudeCode), None);
    }

    #[test]
    fn unknown_lines_survive_restore_restart_and_save() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let mut a = agent("claude", "api");
        a.other.insert("colour".into(), "red".into());
        let mut saved_ws = saved(vec![a], Some(0));
        saved_ws.other.insert("team".into(), "web".into());
        ws.restore(saved_ws);
        // Started again after it stopped: still the same saved agent.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 0 }));
        ws.restart_focused();
        let back = ws.to_saved();
        assert_eq!(back.other["team"], "web");
        assert_eq!(back.agents[0].other["colour"], "red");
        // A new agent has none.
        ws.start_as_named("claude", root("web")).unwrap();
        assert!(ws.to_saved().agents[1].other.is_empty());
    }

    #[test]
    fn restore_starts_nothing_lillignode_would_never_have_written_and_says_what() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let with = |change: fn(&mut SavedAgent)| {
            let mut a = agent("claude", "api");
            change(&mut a);
            a
        };
        let agents = vec![
            with(|a| a.name = "Claude\x1b[2J Code".into()),
            with(|a| a.command = "claude\r\nother".into()),
            with(|a| a.args = vec!["--x".into(), "a\x07b".into()]),
            with(|a| a.folder = root("a\u{9b}b")),
            with(|a| a.conversation = Some("not-an-id".into())),
            with(|a| a.conversation = Some("{11111111-2222-4333-8444-555555555555}".into())),
            agent("claude", "fine"),
        ];
        let report = ws.restore(saved(agents, Some(0)));
        let why: Vec<&str> = report.not_restored.iter().map(|(_, why)| why.as_str()).collect();
        assert_eq!(why.len(), 6, "{why:?}");
        for (i, what) in ["name holds", "command holds", "arguments hold", "folder holds"].iter().enumerate()
        {
            assert_eq!(
                why[i],
                format!(
                    "its saved {what} a control character, which Lillignode never writes. {FIX_IN_THE_FILE}"
                )
            );
        }
        assert!(why[4].starts_with("its saved conversation id is not one Lillignode writes"), "{}", why[4]);
        assert!(why[5].starts_with("its saved conversation id"), "the braced form is not written either");
        assert_eq!(report.restored.len(), 1, "the good one still starts");
        assert_eq!(log(&ws).len(), 1, "nothing else was started");
        // Each stays in the workspace, as written: its id was not replaced.
        assert_eq!(ws.entries().len(), 7);
        assert_eq!(ws.entries()[4].saved.conversation.as_deref(), Some("not-an-id"));
        assert_eq!(ws.to_saved().agents[0].name, "Claude\x1b[2J Code");
        // What is shown of it cannot act on the screen.
        assert_eq!(ws.entries()[0].label(), "Claude [2J Code (api)");
        assert!(!ws.entries()[3].label().chars().any(char::is_control));
    }

    #[test]
    fn a_new_claude_code_agent_gets_a_conversation_id_and_restore_continues_it() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("api")).unwrap();
        let id = ws.to_saved().agents[0].conversation.clone().expect("a conversation id is saved");
        assert_eq!(log(&ws), vec![format!("start 1 --session-id {id}")]);

        let mut again = Workspace::new(Fake::default(), SIZE);
        let report = again.restore(ws.to_saved());
        assert!(report.restored[0].continuing);
        assert_eq!(log(&again), vec![format!("start 1 --resume {id}")]);
    }

    #[test]
    fn a_resume_that_fails_at_once_becomes_a_new_conversation_and_says_so() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![agent("claude", "api")], Some(0)));
        // Claude Code prints "No conversation found" and exits with code 1.
        let happened = ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 }));
        let agent = ws.entries()[0].key();
        assert_eq!(
            happened,
            Some(Happened::StartedNewConversation { agent, label: "Claude Code (api)".into() })
        );
        assert_eq!(ws.focused().unwrap().status, Status::Running);

        let new_id = ws.to_saved().agents[0].conversation.clone().unwrap();
        assert_ne!(new_id, ID, "the id that failed must not be kept");
        assert_eq!(log(&ws).last().unwrap(), &format!("start 2 --session-id {new_id}"));

        // If the new one dies too, that is an ordinary exit: no second retry.
        let happened = ws.handle(AgentEvent::Exited(AgentId(2), Exit { code: 1 }));
        assert!(matches!(happened, Some(Happened::Exited { .. })));
    }

    #[test]
    fn an_exit_after_the_user_typed_is_an_exit_not_a_failed_resume() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![agent("claude", "api")], Some(0)));
        ws.send_to_focused(b"hello");
        let happened = ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 }));
        assert!(matches!(happened, Some(Happened::Exited { .. })));
        assert_eq!(ws.to_saved().agents[0].conversation.as_deref(), Some(ID));
    }

    #[test]
    fn an_older_saved_workspace_without_ids_starts_fresh_and_begins_tracking() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let mut old = agent("claude", "api");
        old.conversation = None;
        let report = ws.restore(saved(vec![old], Some(0)));
        assert!(!report.restored[0].continuing);
        let id = ws.to_saved().agents[0].conversation.clone().unwrap();
        assert_eq!(log(&ws), vec![format!("start 1 --session-id {id}")]);
    }

    #[test]
    fn an_agent_that_dies_is_marked_exited_and_can_be_started_again() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("api")).unwrap();
        assert_eq!(ws.focused().unwrap().status, Status::Running);

        let died = ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 3 }));
        assert_eq!(
            died,
            Some(Happened::Exited {
                agent: ws.entries()[0].key(),
                label: "Claude Code (api)".into(),
                exit: Exit { code: 3 }
            })
        );
        assert_eq!(ws.focused().unwrap().status, Status::Exited(Exit { code: 3 }));
        // Still in the workspace, so it comes back on the next launch.
        assert_eq!(ws.to_saved().agents.len(), 1);

        // Keys typed at a dead agent go nowhere.
        ws.send_to_focused(b"x");
        assert!(!log(&ws).iter().any(|l| l.starts_with("send")));

        // It never worked, so it has no conversation: a new one, not --resume.
        assert_eq!(ws.restart_focused(), Some(false));
        assert_eq!(ws.focused().unwrap().status, Status::Running);
        assert!(log(&ws).last().unwrap().contains("--session-id"), "{:?}", log(&ws));
        assert!(!log(&ws).last().unwrap().contains("--resume"));
    }

    #[test]
    fn an_agent_that_stopped_before_its_conversation_began_starts_a_new_one_and_one_that_worked_continues() {
        // Stopped at its start (its folder trust question, say): nothing to continue.
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("api")).unwrap();
        let first = ws.to_saved().agents[0].conversation.clone().unwrap();
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 }));
        assert_eq!(ws.restart_focused(), Some(false), "not asked to continue");
        let new = ws.to_saved().agents[0].conversation.clone().unwrap();
        assert_ne!(new, first, "a new conversation");
        assert_eq!(log(&ws).last().unwrap(), &format!("start 2 --session-id {new}"));
        // It worked (a conversation began), then stopped: started again, it continues it.
        ws.handle(AgentEvent::Output(AgentId(2), b"\x1b]7501;state=working\x1b\\".to_vec()));
        ws.handle(AgentEvent::Exited(AgentId(2), Exit { code: 0 }));
        assert_eq!(ws.restart_focused(), Some(true));
        assert_eq!(log(&ws).last().unwrap(), &format!("start 3 --resume {new}"));
    }

    #[test]
    fn a_failed_start_adds_nothing() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        assert!(ws.start_as_named("codex", root("api")).is_err());
        assert!(ws.start_as_named("claude", root("gone")).is_err());
        assert!(ws.entries().is_empty());
        assert_eq!(ws.focused_index(), None);
    }

    /// A workspace with agents in folders a, b, c, d; `front` is in front.
    fn four(front: usize) -> Workspace<Fake> {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for folder in ["a", "b", "c", "d"] {
            ws.start_as_named("claude", root(folder)).unwrap();
        }
        while ws.focused_index() != Some(front) {
            ws.focus_next();
        }
        ws
    }

    fn shown(ws: &Workspace<Fake>) -> (String, String, String) {
        let pair = ws.pair().expect("two are shown");
        let folder = |i: usize| ws.entries()[i].folder_name();
        (folder(pair.left), folder(pair.right), ws.focused().unwrap().folder_name())
    }

    #[test]
    fn two_side_by_side_takes_two_agents_and_starts_with_the_one_in_front_on_the_left() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        assert_eq!(ws.show_two(), Err(NoPair::TooFewAgents(0)));
        ws.start_as_named("claude", root("a")).unwrap();
        assert_eq!(ws.show_two(), Err(NoPair::TooFewAgents(1)));
        assert_eq!(ws.pair(), None, "a refusal changes nothing");

        let mut ws = four(1);
        assert_eq!(ws.show_two(), Ok(Pair { left: 1, right: 2 }));
        // The last agent pairs with the first: the list wraps.
        let mut last = four(3);
        assert_eq!(last.show_two(), Ok(Pair { left: 3, right: 0 }));
        ws.show_one();
        assert_eq!(ws.pair(), None);
        assert_eq!(ws.focused_index(), Some(1), "the agent in front stays in front");
    }

    #[test]
    fn with_two_shown_switching_moves_the_keyboard_or_replaces_only_the_side_in_front() {
        let mut ws = four(1);
        ws.show_two().unwrap();
        assert_eq!(shown(&ws), ("b".into(), "c".into(), "b".into()));
        // The next agent is already on screen: only the keyboard moves.
        ws.focus_next();
        assert_eq!(shown(&ws), ("b".into(), "c".into(), "c".into()));
        // The next is not on screen: it takes the side in front (the
        // right), and the agent on the left stays where it was.
        ws.focus_next();
        assert_eq!(shown(&ws), ("b".into(), "d".into(), "d".into()));
        ws.focus_next();
        assert_eq!(shown(&ws), ("b".into(), "a".into(), "a".into()));
        // Back to one already shown, then on to one that is not.
        ws.focus_next();
        assert_eq!(shown(&ws), ("b".into(), "a".into(), "b".into()));
        ws.focus_previous();
        assert_eq!(shown(&ws), ("b".into(), "a".into(), "a".into()));
        ws.focus_previous();
        assert_eq!(shown(&ws), ("b".into(), "d".into(), "d".into()));
        // A new agent takes the side in front too.
        ws.start_as_named("claude", root("e")).unwrap();
        assert_eq!(shown(&ws), ("b".into(), "e".into(), "e".into()));
    }

    #[test]
    fn closing_one_of_two_gives_its_side_to_another_agent_or_goes_back_to_one() {
        // Close the one in front, on the left. As with one agent on
        // screen, the next in the list comes to the front: here that is the
        // agent already on the right, which does not move. The empty side
        // goes to the next agent not already shown.
        let mut ws = four(1);
        ws.show_two().unwrap();
        ws.close_focused();
        assert_eq!(shown(&ws), ("d".into(), "c".into(), "c".into()));

        // Close the one in front, on the right, when it is last in the list.
        let mut ws = four(2);
        ws.show_two().unwrap();
        ws.focus_next();
        assert_eq!(shown(&ws), ("c".into(), "d".into(), "d".into()));
        ws.close_focused();
        assert_eq!(shown(&ws), ("c".into(), "a".into(), "c".into()));

        // Down to two agents, then one: back to one on screen, by itself.
        let mut ws = four(0);
        ws.show_two().unwrap();
        ws.close_focused();
        ws.close_focused();
        assert_eq!(ws.entries().len(), 2);
        let (left, right, front) = shown(&ws);
        assert_ne!(left, right, "never the same agent on both sides");
        assert!(front == left || front == right, "the agent in front is always one of the two");
        ws.close_focused();
        assert_eq!(ws.pair(), None);
        assert_eq!(ws.entries().len(), 1);
        ws.close_focused();
        assert_eq!(ws.pair(), None);
        assert_eq!(ws.focused_index(), None);
    }

    #[test]
    fn closing_stops_the_agent_removes_it_and_ignores_its_late_exit() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("a")).unwrap();
        ws.start_as_named("claude", root("b")).unwrap();
        assert_eq!(ws.close_focused(), Some("Claude Code (b)".to_string()));
        assert!(log(&ws).contains(&"close 2".to_string()));
        assert_eq!(ws.focused().unwrap().label(), "Claude Code (a)");
        assert_eq!(ws.handle(AgentEvent::Exited(AgentId(2), Exit { code: 1 })), None);
        assert_eq!(ws.entries().len(), 1);
    }

    #[test]
    fn closing_an_agent_by_its_key_leaves_the_agent_in_front_in_front() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for folder in ["a", "b", "c"] {
            ws.start_as_named("claude", root(folder)).unwrap();
        }
        ws.focus_previous();
        assert_eq!(ws.focused().unwrap().label(), "Claude Code (b)");
        // One before it.
        let a = ws.entries()[0].key();
        assert_eq!(ws.close(a), Some("Claude Code (a)".to_string()));
        assert_eq!(ws.focused().unwrap().label(), "Claude Code (b)");
        // One after it.
        let c = ws.entries()[1].key();
        assert_eq!(ws.close(c), Some("Claude Code (c)".to_string()));
        assert_eq!(ws.focused().unwrap().label(), "Claude Code (b)");
        // Gone: nothing.
        assert_eq!(ws.close(a), None);
        assert_eq!(ws.restart(a), None);
        assert_eq!(ws.entries().len(), 1);
    }

    /// Two side by side, with three agents, and one of the shown pair
    /// closed by its key: the agent in front stays in front and on screen,
    /// the pair names two different agents that still exist, and the one
    /// not shown fills the empty side.
    #[test]
    fn closing_either_side_of_a_pair_by_key_keeps_the_agent_in_front_shown() {
        for close_front in [true, false] {
            let mut ws = Workspace::new(Fake::default(), SIZE);
            for folder in ["a", "b", "c"] {
                ws.start_as_named("claude", root(folder)).unwrap();
            }
            // c in front, on the left, beside a.
            assert_eq!(ws.show_two(), Ok(Pair { left: 2, right: 0 }));
            let (_, _, front) = shown(&ws);
            assert_eq!(front, "c");
            let target = if close_front { 2 } else { 0 };
            let key = ws.entries()[target].key();
            ws.close(key).unwrap();
            assert_eq!(ws.entries().len(), 2);
            let (left, right, front) = shown(&ws);
            assert_ne!(left, right, "{close_front}: never the same agent on both sides");
            assert!(front == left || front == right, "{close_front}: the agent in front is shown");
            if close_front {
                assert_ne!(front, "c");
            } else {
                assert_eq!(front, "c", "closing the other side leaves the front alone");
                assert!([left.as_str(), right.as_str()].contains(&"b"), "b fills the empty side");
            }
        }
    }

    #[test]
    fn agents_shown_with_the_same_folder_get_numbered_names_that_stay_put() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for _ in 0..3 {
            ws.start_as_named("claude", root("api")).unwrap();
        }
        ws.start_as_named("claude", root("web")).unwrap();
        let labels = |ws: &Workspace<Fake>| ws.entries().iter().map(Entry::label).collect::<Vec<_>>();
        assert_eq!(
            labels(&ws),
            ["Claude Code (api)", "Claude Code 2 (api)", "Claude Code 3 (api)", "Claude Code (web)"]
        );

        // Closing one does not renumber the others, and its number is reused
        // only by a new agent.
        ws.focus_next();
        ws.focus_next();
        assert_eq!(ws.close_focused(), Some("Claude Code 2 (api)".to_string()));
        assert_eq!(labels(&ws), ["Claude Code (api)", "Claude Code 3 (api)", "Claude Code (web)"]);
        ws.start_as_named("claude", root("api")).unwrap();
        assert_eq!(ws.entries().last().unwrap().label(), "Claude Code 2 (api)");

        // Restoring keeps the numbers as saved.
        let mut again = Workspace::new(Fake::default(), SIZE);
        again.restore(ws.to_saved());
        assert_eq!(labels(&again), labels(&ws));
    }

    #[test]
    fn a_workspace_saved_with_identical_agents_is_numbered_on_restore() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let report = ws.restore(saved(vec![agent("claude", "api"), agent("claude", "api")], Some(0)));
        assert_eq!(report.restored[1].label, "Claude Code 2 (api)");
        assert_eq!(ws.to_saved().agents[1].name, "Claude Code 2");
    }

    #[test]
    fn terminal_questions_are_answered_to_the_agent_that_asked() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("a")).unwrap();
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b[6n".to_vec()));
        assert!(log(&ws).contains(&"send 1 \"\\u{1b}[1;1R\"".to_string()));
    }

    #[test]
    fn a_claude_code_agent_shows_what_it_reports_and_starts_over_when_restarted() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("a")).unwrap();
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Starting));
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;?\x07".to_vec()));
        assert!(log(&ws).contains(&"send 1 \"\\u{1b}]7501;?\\u{7}\"".to_string()), "{:?}", log(&ws));
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;state=working:app=claude-code\x07".to_vec()));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Working));

        // Once it exits there is no reported status, and starting it again
        // begins at Starting: nothing is carried over.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 0 }));
        assert_eq!(ws.focused().unwrap().reported(), None);
        ws.restart_focused();
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Starting));
        assert!(ws.focused().unwrap().track.trace().last.is_none());
    }

    #[test]
    fn any_program_that_reports_gets_a_status_and_one_that_does_not_is_unknown() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        // Same backend, but an agent that is not Claude Code.
        let mut other = agent("claude", "a");
        other.kind = Some("program".into());
        ws.restore(saved(vec![other], Some(0)));
        // Nothing is expected of it: Unknown from the start, and no
        // deadline to pass.
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(Why::NothingSent)));
        assert!(!ws.tick(Instant::now() + crate::status::STARTING_DEADLINE));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(Why::NothingSent)));
        assert!(!ws.focused().unwrap().is_settled());
        // Its status question is answered, like any program's.
        assert_eq!(ask(&mut ws, 1), yes(1));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(Why::NothingSent)));
        // What it reports is shown, and it rings.
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;state=blocked:app=terraform\x1b\\".to_vec()));
        assert_eq!(ws.focused().unwrap().needs_you(), Some(None));
        assert!(ws.take_began_needing_you());
        assert_eq!(ws.focused().unwrap().track.trace().app.as_deref(), Some("terraform"));
        // Its shell coming back to a prompt ends that.
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]133;A\x07".to_vec()));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(Why::AtPrompt)));
        // It has no extras: no conversation and no cost.
        assert_eq!(ws.focused().unwrap().cost(), Cost::Unknown(cost::WhyNot::NotClaudeCode));
    }

    #[test]
    fn the_next_agent_that_needs_you_is_brought_forward_coming_round_after_the_last() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for folder in ["a", "b", "c"] {
            ws.start_as_named("claude", root(folder)).unwrap();
        }
        let report = |ws: &mut Workspace<Fake>, id: u32, body: &str| {
            ws.handle(AgentEvent::Output(AgentId(id), format!("]7501;{body}").into_bytes()));
        };
        assert_eq!(ws.focus_next_needing_you(), None, "none needs you");
        for id in [1, 2, 3] {
            report(&mut ws, id, "?");
        }
        report(&mut ws, 1, "state=blocked:app=claude-code:kind=permission");
        report(&mut ws, 3, "state=blocked:app=claude-code:kind=question");
        ws.bring_to_front(0);
        let third = ws.focus_next_needing_you().unwrap();
        assert!(third.ends_with("(c)"), "{third}");
        let first = ws.focus_next_needing_you().unwrap();
        assert!(first.ends_with("(a)"), "round again: {first}");
    }

    #[test]
    fn needs_you_rings_once_and_settled_means_done_idle_or_error() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("a")).unwrap();
        let report = |ws: &mut Workspace<Fake>, body: &str| {
            ws.handle(AgentEvent::Output(AgentId(1), format!("\x1b]7501;{body}\x07").into_bytes()));
        };
        report(&mut ws, "?");
        assert!(!ws.focused().unwrap().is_settled(), "Starting is not settled");
        report(&mut ws, "state=blocked:app=claude-code:kind=permission");
        assert_eq!(ws.focused().unwrap().needs_you(), Some(Some(Kind::Permission)));
        assert!(ws.take_began_needing_you());
        assert!(!ws.take_began_needing_you());
        for (body, settled) in [
            ("state=working:app=claude-code", false),
            ("state=done:app=claude-code", true),
            ("state=idle:app=claude-code", true),
            ("state=error:app=claude-code", true),
            ("state=pondering:app=claude-code", false),
        ] {
            report(&mut ws, body);
            assert_eq!(ws.focused().unwrap().is_settled(), settled, "{body}");
        }
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 0 }));
        assert!(!ws.focused().unwrap().is_settled(), "an exited agent is not running at all");
    }

    #[test]
    fn the_deadline_turns_a_silent_agent_unknown() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("a")).unwrap();
        // The first tick also takes a first look at the cost.
        ws.tick(Instant::now());
        assert!(!ws.tick(Instant::now()));
        assert!(ws.tick(Instant::now() + crate::status::STARTING_DEADLINE));
        assert!(matches!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(_))));
    }

    #[test]
    fn a_working_agent_that_draws_nothing_for_a_minute_is_working_quiet_and_not_settled() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_as_named("claude", root("a")).unwrap();
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;?\x07".to_vec()));
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;state=working:app=claude-code\x07".to_vec()));
        let start = Instant::now();
        ws.tick(start);
        assert!(!ws.tick(start + crate::status::SILENCE / 2));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Working));
        assert!(ws.tick(start + crate::status::SILENCE + Duration::from_secs(1)));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::WorkingQuiet(1)));
        assert!(!ws.focused().unwrap().is_settled(), "quit still asks");
    }

    /// A throwaway stand-in for Claude Code's folder, with one reply
    /// recorded for conversation `id`. Never the real one.
    fn claude_folder_with_record(name: &str, id: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-test-ws-cost-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("projects").join("C--work-a");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join(format!("{id}.jsonl")),
            "{\"type\":\"assistant\",\"message\":{\"id\":\"msg_1\",\"model\":\"claude-opus-5-5\",\"usage\":{\
             \"input_tokens\":100,\"output_tokens\":50,\"cache_creation_input_tokens\":1000,\
             \"cache_read_input_tokens\":2000}}}\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn cost_is_read_for_claude_code_only_and_is_unknown_until_lillignode_is_told_where_to_look() {
        use crate::cost::{Cost, Waiting, WhyNot};
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let mut other = agent("claude", "b");
        other.kind = Some("program".into());
        ws.restore(saved(vec![agent("claude", "a"), other], Some(0)));
        assert_eq!(ws.entries[0].cost(), Cost::Pending(Waiting::NotLooked));
        assert_eq!(ws.entries[1].cost(), Cost::Unknown(WhyNot::NotClaudeCode));
        // The readout is off until the program switches it on: no look.
        assert!(!ws.cost_on());
        assert!(!ws.tick(Instant::now()));
        assert_eq!(ws.entries[0].cost(), Cost::Pending(Waiting::NotLooked));
        // On, with no folder named: nothing is looked at, and it says so.
        ws.read_cost_from(None);
        assert!(ws.tick(Instant::now()));
        assert_eq!(ws.entries[0].cost(), Cost::Unknown(WhyNot::NoFolder));

        let folder = claude_folder_with_record("read", ID);
        ws.read_cost_from(Some(folder.clone()));
        assert!(ws.tick(Instant::now() + crate::cost::LOOK_EVERY));
        let Cost::Known(usage) = ws.entries[0].cost() else { panic!("{:?}", ws.entries[0].cost()) };
        assert_eq!(usage.total().total(), 3150);
        assert!(ws.entries[0].cost_last_grew().is_some());

        // The cost belongs to the conversation: it is still there once the
        // program has ended.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 0 }));
        ws.tick(Instant::now() + crate::cost::LOOK_EVERY * 2);
        assert!(matches!(ws.entries[0].cost(), Cost::Known(_)));
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Add one more reply, of the same size, to the record made above.
    fn record_another(folder: &Path, id: &str, reply: &str) {
        use std::io::Write;
        let path = folder.join("projects").join("C--work-a").join(format!("{id}.jsonl"));
        let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        writeln!(
            file,
            "{{\"type\":\"assistant\",\"message\":{{\"id\":\"{reply}\",\"model\":\"claude-opus-5-5\",\
             \"usage\":{{\"input_tokens\":100,\"output_tokens\":50,\"cache_creation_input_tokens\":1000,\
             \"cache_read_input_tokens\":2000}}}}}}"
        )
        .unwrap();
    }

    #[test]
    fn since_started_counts_only_what_came_after_the_first_full_reading() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let folder = claude_folder_with_record("since", ID);
        ws.read_cost_from(Some(folder.clone()));
        ws.restore(saved(vec![agent("claude", "a")], Some(0)));
        assert_eq!(ws.entries[0].cost_since_started(), None, "not known before the first look");
        let now = Instant::now();
        ws.tick(now);
        // What was there before Lillignode started is not counted.
        let since = ws.entries[0].cost_since_started().unwrap();
        assert_eq!(since.total().total(), 0);
        record_another(&folder, ID, "msg_2");
        ws.tick(now + crate::cost::LOOK_EVERY);
        let since = ws.entries[0].cost_since_started().unwrap();
        assert_eq!((since.total().total(), since.total().headline()), (3150, 1150));
        let all = ws.cost_summary();
        assert_eq!((all.known, all.pending, all.unknown), (1, 0, 0));
        assert_eq!(all.usage.total().total(), 6300);
        assert_eq!(all.since_started.unwrap().total().total(), 3150);

        // A record swapped for another while Lillignode is open: there is
        // no honest starting point any more, so none is claimed.
        let path = folder.join("projects").join("C--work-a").join(format!("{ID}.jsonl"));
        std::fs::write(&path, "").unwrap();
        record_another(&folder, ID, "msg_9");
        ws.tick(now + crate::cost::LOOK_EVERY * 2);
        assert!(matches!(ws.entries[0].cost(), crate::cost::Cost::Known(_)));
        assert_eq!(ws.entries[0].cost_since_started(), None);
        assert_eq!(ws.cost_summary().since_started, None);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn passing_the_cost_warning_is_told_once_and_stops_nothing() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let folder = claude_folder_with_record("warn", ID);
        ws.read_cost_from(Some(folder.clone()));
        ws.restore(saved(vec![agent("claude", "a")], Some(0)));
        let now = Instant::now();
        ws.tick(now);
        // No threshold set: nothing is ever over.
        assert_eq!(ws.over_cost_warning(&ws.entries[0]), None);
        assert!(ws.take_passed_cost_warning().is_empty());
        // The count compared is the one shown: 1,150, without cache reads.
        ws.set_cost_warning(Some(1151));
        assert!(ws.take_passed_cost_warning().is_empty());
        record_another(&folder, ID, "msg_2");
        ws.tick(now + crate::cost::LOOK_EVERY);
        assert_eq!(ws.over_cost_warning(&ws.entries[0]), Some(2300));
        let passed = ws.take_passed_cost_warning();
        assert_eq!(passed, vec![(ws.entries[0].key(), ws.entries[0].label(), 2300)], "with its key");
        assert!(ws.take_passed_cost_warning().is_empty(), "once");
        assert_eq!(ws.over_cost_warning(&ws.entries[0]), Some(2300), "the row stays marked");
        // A cost that is pending or unknown is never over: there is no
        // count to compare. And the agent still runs.
        use crate::cost::{Cost, Waiting, WhyNot};
        assert_eq!(cost::over(&Cost::Pending(Waiting::NoReplies), Some(1)), None);
        assert_eq!(cost::over(&Cost::Unknown(WhyNot::NoFolder), Some(1)), None);
        assert!(ws.entries[0].is_running());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn starting_an_agent_again_keeps_what_its_conversation_had_used_and_its_warning() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let folder = claude_folder_with_record("again", ID);
        ws.read_cost_from(Some(folder.clone()));
        ws.set_cost_warning(Some(2000));
        ws.restore(saved(vec![agent("claude", "a")], Some(0)));
        let now = Instant::now();
        ws.tick(now);
        record_another(&folder, ID, "msg_2");
        ws.tick(now + crate::cost::LOOK_EVERY);
        assert_eq!(ws.take_passed_cost_warning().len(), 1);
        // It exits cleanly and is started again: the same conversation.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 0 }));
        assert_eq!(ws.restart_focused(), Some(true));
        ws.tick(now + crate::cost::LOOK_EVERY * 2);
        let since = ws.entries[0].cost_since_started().unwrap();
        assert_eq!(since.total().total(), 3150, "what was used before the restart still counts");
        assert!(ws.take_passed_cost_warning().is_empty(), "and its warning is not given twice");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_new_conversation_starts_its_cost_afresh() {
        use crate::cost::Cost;
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let folder = claude_folder_with_record("fresh", ID);
        ws.read_cost_from(Some(folder.clone()));
        ws.restore(saved(vec![agent("claude", "a")], Some(0)));
        ws.tick(Instant::now());
        assert!(matches!(ws.entries[0].cost(), Cost::Known(_)));
        // The resume fails, so a new conversation is started: the earlier
        // conversation's cost must not be shown as this one's.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 }));
        ws.tick(Instant::now() + crate::cost::LOOK_EVERY);
        assert!(matches!(ws.entries[0].cost(), Cost::Pending(_)), "{:?}", ws.entries[0].cost());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn typing_returns_the_view_to_the_present() {
        let mut ws = Workspace::new(Fake::default(), Size { rows: 3, cols: 20 });
        ws.start_as_named("claude", root("a")).unwrap();
        let lines: String = (1..=10).map(|i| format!("line {i}\r\n")).collect();
        ws.handle(AgentEvent::Output(AgentId(1), lines.into_bytes()));
        ws.focused_mut().unwrap().term.scroll(5);
        assert_eq!(ws.focused().unwrap().term.scrolled_back(), 5);
        ws.send_to_focused(b"x");
        assert_eq!(ws.focused().unwrap().term.scrolled_back(), 0);
    }

    #[test]
    fn an_agents_key_outlives_closing_another_and_starting_it_again() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(
            vec![agent("claude", "api"), agent("claude", "web"), agent("claude", "docs")],
            Some(0),
        ));
        let keys: Vec<AgentKey> = ws.entries().iter().map(Entry::key).collect();
        assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2]);

        // Closing the first moves the others up the list. Their keys stay.
        assert_eq!(ws.close_focused().as_deref(), Some("Claude Code (api)"));
        assert_eq!(ws.index_of(keys[0]), None);
        assert!(ws.by_key(keys[0]).is_none());
        assert_eq!(ws.index_of(keys[1]), Some(0));
        assert_eq!(ws.index_of(keys[2]), Some(1));
        assert_eq!(ws.by_key(keys[2]).unwrap().label(), "Claude Code (docs)");

        // The agent in front stops and is started again: the same agent.
        let id = ws.focused().unwrap().id.unwrap();
        ws.handle(AgentEvent::Exited(id, Exit { code: 0 }));
        assert_eq!(ws.restart_focused(), Some(true));
        assert_eq!(ws.focused().unwrap().key(), keys[1]);

        // A new agent never gets a key that was used before, the closed one's included.
        ws.start_as_named("claude", root("new")).unwrap();
        let new = ws.focused().unwrap().key();
        assert!(!keys.contains(&new));
    }

    #[test]
    fn an_agent_saved_without_a_kind_gets_one_from_its_command_and_it_is_saved() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![agent("claude", "api"), agent("aider", "web")], Some(0)));
        assert_eq!(ws.entries()[0].kind(), AgentKind::ClaudeCode);
        assert_eq!(ws.entries()[1].kind(), AgentKind::Program);
        // Recorded for the one that could not be started too.
        let kinds =
            |ws: &Workspace<Fake>| ws.to_saved().agents.into_iter().map(|a| a.kind).collect::<Vec<_>>();
        let both = [Some("claude-code".to_string()), Some("program".to_string())];
        assert_eq!(kinds(&ws), both);
        // Nothing else about it changed: it was asked to continue, as before.
        assert_eq!(log(&ws), [format!("start 1 --resume {ID}")]);

        // It stops at once with an error, so it is given a new conversation:
        // still Claude Code, and told the new id the way Claude Code is.
        assert_eq!(
            ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 })),
            Some(Happened::StartedNewConversation {
                agent: ws.entries()[0].key(),
                label: "Claude Code (api)".into()
            })
        );
        assert_eq!(kinds(&ws), both);
        let new_id = ws.focused().unwrap().saved.conversation.clone().unwrap();
        assert_eq!(log(&ws).last().unwrap(), &format!("start 2 --session-id {new_id}"));

        // Stopped and started again: the same kind, continuing by its id.
        ws.handle(AgentEvent::Exited(AgentId(2), Exit { code: 0 }));
        assert_eq!(ws.restart_focused(), Some(true));
        assert_eq!(kinds(&ws), both);
        assert_eq!(log(&ws).last().unwrap(), &format!("start 3 --resume {new_id}"));
    }

    #[test]
    fn the_saved_kind_decides_not_the_name_of_the_program() {
        // A program named claude that was saved as a plain program is one:
        // no conversation is passed, and none is made up for it.
        let mut plain = agent("claude", "api");
        plain.kind = Some("program".into());
        plain.conversation = None;
        // The same, but with a conversation saved beside it: it is not
        // passed on, not read for cost, and not thrown away.
        let mut with_id = agent("claude", "web");
        with_id.kind = Some("program".into());
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let report = ws.restore(saved(vec![plain, with_id], Some(0)));
        assert_eq!(
            report.restored,
            vec![
                Restored { label: "Claude Code (api)".into(), continuing: false, still_running: false },
                Restored { label: "Claude Code (web)".into(), continuing: false, still_running: false },
            ]
        );
        assert_eq!(log(&ws), ["start 1 ", "start 2 "]);
        assert!(ws.entries()[1].usage.is_none());
        assert_eq!(ws.entries()[1].cost(), Cost::Unknown(cost::WhyNot::NotClaudeCode));
        assert_eq!(ws.to_saved().agents[1].conversation.as_deref(), Some(ID));
        let entry = ws.focused().unwrap();
        assert!(!entry.is_claude_code());
        assert_eq!(entry.saved.conversation, None);
        assert_eq!(entry.reported(), Some(AgentStatus::Unknown(Why::NothingSent)));
        assert_eq!(entry.cost(), Cost::Unknown(cost::WhyNot::NotClaudeCode));
    }

    #[test]
    fn a_kind_from_a_newer_lillignode_runs_as_a_plain_program_and_is_kept() {
        let mut newer = agent("claude", "api");
        newer.kind = Some("something-newer".into());
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let report = ws.restore(saved(vec![newer], Some(0)));

        // Started, with nothing added to its arguments and not asked to
        // continue: this Lillignode does not know how that kind does it.
        assert_eq!(
            report.restored,
            vec![Restored { label: "Claude Code (api)".into(), continuing: false, still_running: false }]
        );
        assert_eq!(log(&ws), ["start 1 "]);
        let entry = ws.focused().unwrap();
        assert_eq!(entry.kind(), AgentKind::Program);
        // It says why its status is not shown, and it is not the usual reason.
        assert_eq!(entry.reported(), Some(AgentStatus::Unknown(Why::KindNotKnown)));
        // Its cost is not read either.
        assert!(entry.usage.is_none());
        assert_eq!(entry.cost(), Cost::Unknown(cost::WhyNot::NotClaudeCode));
        // What the newer Lillignode saved is still there for it to read.
        let kept = &ws.to_saved().agents[0];
        assert_eq!(kept.kind.as_deref(), Some("something-newer"));
        assert_eq!(kept.conversation.as_deref(), Some(ID));
    }

    /// Have agent `id` ask the status question; what was sent back to it.
    fn ask(ws: &mut Workspace<Fake>, id: u32) -> Vec<String> {
        let before = log(ws).len();
        ws.handle(AgentEvent::Output(AgentId(id), b"\x1b]7501;?\x07".to_vec()));
        log(ws)[before..].to_vec()
    }

    fn yes(id: u32) -> Vec<String> {
        vec![format!("send {id} {:?}", "\x1b]7501;?\x07")]
    }

    #[test]
    fn claude_code_is_answered_and_read_however_it_was_started() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![agent("claude", "a")], Some(0)));
        assert_eq!(ask(&mut ws, 1), yes(1));

        // It cannot continue, so it is started with a new conversation.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 }));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Starting));
        assert_eq!(ask(&mut ws, 2), yes(2));
        ws.handle(AgentEvent::Output(AgentId(2), b"\x1b]7501;state=idle:app=claude-code\x07".to_vec()));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Idle));

        // It exits and the user starts it again.
        ws.handle(AgentEvent::Exited(AgentId(2), Exit { code: 0 }));
        ws.restart_focused();
        assert_eq!(ask(&mut ws, 3), yes(3));

        // A new size is the same terminal, still answering.
        ws.resize(Size { rows: 30, cols: 100 });
        assert_eq!(ask(&mut ws, 3), yes(3));

        // And a new one, started by the user.
        ws.start_as_named("claude", root("b")).unwrap();
        assert_eq!(ask(&mut ws, 4), yes(4));
    }

    #[test]
    fn a_silent_claude_code_agent_says_which_silence_it_was() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![agent("claude", "a"), agent("claude", "b")], Some(0)));
        // The second asks and is answered; neither reports.
        assert_eq!(ask(&mut ws, 2), yes(2));
        assert!(ws.tick(Instant::now() + crate::status::STARTING_DEADLINE));
        assert_eq!(ws.entries()[0].reported(), Some(AgentStatus::Unknown(Why::NotAsked)));
        assert_eq!(ws.entries()[1].reported(), Some(AgentStatus::Unknown(Why::NoReport)));
    }

    #[test]
    fn an_agent_of_a_kind_not_known_says_so_until_it_reports() {
        let mut newer = agent("claude", "api");
        newer.kind = Some("something-newer".into());
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![newer], Some(0)));
        assert_eq!(ask(&mut ws, 1), yes(1));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(Why::KindNotKnown)));
        assert!(!ws.tick(Instant::now() + crate::status::STARTING_DEADLINE));
        ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;state=blocked:app=claude-code\x07".to_vec()));
        let entry = ws.focused().unwrap();
        assert_eq!(entry.needs_you(), Some(None));
        assert_eq!(entry.track.trace().reports, 1);
        assert!(ws.take_began_needing_you());
    }

    /// A Codex agent that the fake backend will start: it starts only
    /// programs named claude, so this one is Codex by its saved kind.
    fn codex_agent(folder: &str) -> SavedAgent {
        SavedAgent {
            name: "Codex".into(),
            command: "claude".into(),
            kind: Some("codex".into()),
            args: vec![],
            folder: root(folder),
            conversation: None,
            other: Default::default(),
        }
    }

    fn codex_says(ws: &mut Workspace<Fake>, id: u32, body: &str) {
        // Codex ends its reports this way.
        ws.handle(AgentEvent::Output(AgentId(id), format!("\x1b]7501;{body}\x1b\\").into_bytes()));
    }

    #[test]
    fn when_codex_was_started_is_kept_and_one_given_back_still_running_keeps_it() {
        let opened = |back: bool, since: Option<u64>| {
            let mut codex = codex_agent("web");
            codex.other.extend(since.map(|t| (STARTED_AT.to_string(), t.into())));
            let mut ws = Workspace::new(Fake { back, ..Fake::default() }, SIZE);
            ws.restore(saved(vec![codex], Some(0)));
            started_at(&ws.to_saved().agents[0])
        };
        assert!(opened(false, Some(5)).is_some_and(|t| t > 1_700_000_000), "started anew: now");
        assert_eq!(opened(true, Some(5)), Some(5), "given back: when it was started");
        assert_eq!(opened(true, None), None, "given back, and its start was never kept");
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.start_placed("claude", vec![], AgentKind::Codex, root("web"), true).unwrap();
        assert!(started_at(&ws.to_saved().agents[0]).is_some());
    }

    /// A Codex seat whose connector never asked for its key is said once,
    /// after the wait and only at its prompt; one whose connector asked,
    /// even refused, is not.
    #[test]
    fn a_codex_seat_whose_connector_never_asked_for_its_key_is_said_once_at_its_prompt() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![codex_agent("web"), codex_agent("api")], Some(0)));
        let desk = std::sync::Arc::new(crate::seat_key::KeyDesk::open().unwrap());
        ws.use_key_desk(desk.clone());
        for seat in ["Codex (web)", "Codex (api)"] {
            ws.key_waits.insert(seat.into(), None);
        }
        let (web, api) = (ws.entries[0].key(), ws.entries[1].key());
        // Renamed while waited on: still waited on, and each ask, under the old name, is its own.
        ws.rename(web, "front").unwrap();
        ws.rename(api, "back").unwrap();
        assert!(ws.without_connector(Duration::ZERO).is_empty(), "still starting: not at its prompt");
        codex_says(&mut ws, 1, "state=idle:app=codex");
        codex_says(&mut ws, 2, "state=idle:app=codex");
        assert!(ws.without_connector(Duration::from_secs(60)).is_empty(), "within the wait");
        let ticket = desk.issue("Codex (api)", "key");
        assert!(crate::seat_key::fetch(desk.name(), &ticket).is_err(), "this test is not inside the agent");
        ws.take_key_asks();
        assert_eq!(ws.without_connector(Duration::ZERO), [(web, "front (web)".to_string())]);
        assert!(ws.without_connector(Duration::ZERO).is_empty(), "said once");
        assert_eq!(ws.untied, [("back (api)".to_string(), Untied::Refused)], "its refusal is still said");
    }

    /// Only a seat given its connector is waited on: one whose folder holds
    /// the person's own `.codex/config.toml` was not given it, and is told so
    /// once, as a connector problem, not later as Codex's.
    #[test]
    fn a_codex_seat_is_waited_on_only_when_its_connector_was_given() {
        let dir =
            std::env::temp_dir().join(format!("lillignode-key-waits-{}", uuid::Uuid::new_v4().simple()));
        let (own, fresh) = (dir.join("own"), dir.join("fresh"));
        std::fs::create_dir_all(own.join(".codex")).unwrap();
        std::fs::write(own.join(".codex").join("config.toml"), "model = \"mine\"\n").unwrap();
        std::fs::create_dir_all(&fresh).unwrap();
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.use_key_desk(std::sync::Arc::new(crate::seat_key::KeyDesk::open().unwrap()));
        ws.attach_kit(dir.join("lillignode.exe"), dir.join("kit"));
        let codex = |folder: &Path| SavedAgent { folder: folder.to_path_buf(), ..codex_agent("web") };
        ws.restore(saved(vec![codex(&own), codex(&fresh)], Some(0)));
        assert_eq!(ws.kit_problems.len(), 1, "{:?}", ws.kit_problems);
        assert_eq!(ws.key_waits.keys().collect::<Vec<_>>(), ["Codex (fresh)"], "{:?}", ws.kit_problems);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Antigravity cannot be given a conversation's id. It is found in its
    /// own files each time it is started again, and never guessed.
    #[test]
    fn an_antigravity_goes_on_with_the_conversation_its_own_files_name() {
        let home = std::env::temp_dir().join(format!("lillignode-agy-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(home.join("antigravity-cli")).unwrap();
        let seat = |name: &str, folder: &str| {
            let mut a = agent("agy", folder);
            a.name = name.into();
            a.other.insert(STARTED_AT.into(), 1_798_080_000_u64.into());
            a
        };
        let said = serde_json::json!({ "timestamp": 1_798_080_111_949_u64, "workspace": root("web"), "conversationId": ID });
        std::fs::write(home.join("antigravity-cli/history.jsonl"), said.to_string()).unwrap();
        let opened = |agents: Vec<SavedAgent>| {
            let mut ws = Workspace::new(Fake::default(), SIZE);
            ws.home_read = Some(home.clone());
            let report = ws.restore(saved(agents, Some(0)));
            (ws, report.restored.iter().map(|r| r.continuing).collect::<Vec<_>>())
        };
        let (mut ws, continuing) = opened(vec![seat("a", "web"), seat("b", "api")]);
        assert_eq!(continuing, [true, false], "nothing was said in the other folder");
        assert_eq!(log(&ws), [format!("start 1 --conversation {ID}"), "start 2 ".to_string()]);
        let on: Vec<bool> = ws.entries().iter().map(|e| ws.goes_on_next_time(e)).collect();
        assert_eq!(on, [true, false]);
        // When it started is kept: only what is said from then on is this agent's own.
        assert!(started_at(&ws.entries()[1].saved).is_some_and(|at| at != 1_798_080_000));
        // That conversation is not there after all: a new one, with no made-up id kept for it.
        ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 }));
        assert_eq!(log(&ws).last().unwrap(), "start 3 ");
        assert_eq!(ws.to_saved().agents[0].conversation, None);

        let (ws, continuing) = opened(vec![seat("a", "web"), seat("b", "web")]);
        assert_eq!(continuing, [false, false], "two in one folder: whose is whose is not known");
        assert_eq!(log(&ws), ["start 1 ", "start 2 "]);
        // One typed at the start would stand against the one found.
        let typed = ws.start_problem("agy", &["--conversation=x".into()], AgentKind::Program);
        assert!(typed.unwrap().starts_with("Take out --conversation:"));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Neither can Kimi Code, whose own ids begin with a word of its own.
    #[test]
    fn a_kimi_goes_on_with_the_conversation_its_own_list_names() {
        let home = std::env::temp_dir().join(format!("lillignode-kimi-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("state.json"), r#"{"updatedAt":1798080111949}"#).unwrap();
        let listed = serde_json::json!({ "sessionId": format!("session_{ID}"), "sessionDir": home, "workDir": root("web") });
        std::fs::write(home.join("session_index.jsonl"), listed.to_string()).unwrap();
        let mut seat = agent("kimi", "web");
        seat.other.insert(STARTED_AT.into(), 1_798_080_000_u64.into());
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.home_read = Some(home.clone());
        ws.restore(saved(vec![seat], Some(0)));
        assert_eq!(log(&ws), [format!("start 1 --session session_{ID}")]);
        assert_eq!(ws.to_saved().agents[0].conversation.as_deref(), Some(ID));
        // When it started is kept, so its conversation is found the next time too.
        assert!(started_at(&ws.entries()[0].saved).is_some_and(|at| at != 1_798_080_000));
        assert!(ws.start_problem("kimi", &["-S".into(), "x".into()], AgentKind::Program).is_some());
        let _ = std::fs::remove_dir_all(home);
    }

    /// Pi runs every command its model asks for: the add-on that has it ask
    /// first goes with every start, with the connector or without.
    #[test]
    fn every_pi_is_started_with_the_add_on_that_asks_first() {
        let dir = std::env::temp_dir().join(format!("lillignode-pi-{}", uuid::Uuid::new_v4().simple()));
        for connector in [false, true] {
            let mut ws = Workspace::new(Fake::default(), SIZE);
            ws.keep_add_ons_in(dir.join("kit"));
            if connector {
                ws.attach_kit(dir.join("lillignode.exe"), dir.join("kit"));
            }
            ws.restore(saved(vec![agent("pi", "web"), agent("claude", "web")], Some(0)));
            assert!(ws.kit_problems.is_empty(), "{:?}", ws.kit_problems);
            let started = log(&ws);
            let file = started[0].split("--extension ").nth(1).expect("its add-on").trim();
            assert!(!started[1].contains("--extension"), "{started:?}");
            let text = std::fs::read_to_string(file).unwrap();
            assert!(text.contains("pi.on(\"tool_call\""), "it asks");
            assert_eq!(text.starts_with("const CREW = null;\n"), !connector, "{text}");
            assert_eq!(text.lines().next().unwrap().contains("\"connector\",\"--seat\""), connector);
        }
        // Where it cannot be written, the start says what that means.
        std::fs::write(dir.join("a-file"), "").unwrap();
        for program in ["pi", "opencode"] {
            let mut ws = Workspace::new(Fake::default(), SIZE);
            ws.keep_add_ons_in(dir.join("a-file"));
            ws.restore(saved(vec![agent(program, "web")], Some(0)));
            assert!(ws.kit_problems[0]
                .1
                .contains("does not ask before it deletes, pushes, publishes or deploys"));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Copilot CLI begins and continues a conversation by the same option, Qwen Code by two.
    #[test]
    fn a_copilot_and_a_qwen_go_on_with_a_conversation_only_lillignode_names() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        for (command, again) in [("copilot", "--session-id"), ("qwen", "--resume")] {
            let mut saved = agent(command, "web");
            saved.conversation = Some(ID.into());
            for (how, option) in [(Conversation::New, "--session-id"), (Conversation::Continue, again)] {
                let (spec, _) = ws.spec_for(&mut saved.clone(), how).unwrap();
                assert_eq!(spec.args, [option, ID]);
            }
            let typed = |arg: &str| ws.start_problem(command, &[arg.into()], AgentKind::Program);
            assert!(typed("--resume=x").is_some() && typed("--connect").is_some());
            assert!(typed("--yolo").is_none());
        }
    }

    /// So does OpenCode: what has it ask is in the settings it is given for the run.
    #[test]
    fn every_opencode_is_started_with_the_settings_that_have_it_ask_first() {
        let dir = std::env::temp_dir().join(format!("lillignode-opencode-{}", uuid::Uuid::new_v4().simple()));
        let kit = dir.join("kit");
        let mut oc = agent("opencode", "web");
        oc.conversation = Some(ID.into());
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.keep_add_ons_in(kit.clone());
        ws.attach_kit(dir.join("lillignode.exe"), kit.clone());
        let (spec, _) = ws.spec_for(&mut oc.clone(), Conversation::New).unwrap();
        let id = crate::abilities::opencode_id(ID);
        assert_eq!(spec.args, ["--session", id.as_str(), "--standalone"]);
        let [(name, settings)] = &spec.env[..] else { panic!("{:?}", spec.env) };
        assert_eq!(name, "OPENCODE_CONFIG_CONTENT");
        let settings: serde_json::Value = serde_json::from_str(settings).unwrap();
        let add_on = &settings["plugins"][0];
        assert_eq!(add_on["options"]["conversation"], id);
        let text = std::fs::read_to_string(Path::new(add_on["package"].as_str().unwrap()).join("index.js"));
        assert!(text.unwrap().contains("event.effect = \"ask\""), "it asks");
        assert_eq!(settings["mcp"]["servers"]["lillignode"]["command"][1], "connector");

        // What the person gives by that variable is kept.
        let crew = || Some(("lillignode".to_string(), vec![]));
        let given =
            |theirs: &str| crate::connector::opencode_add_on(&oc, "s", crew(), &kit, Some(theirs.into()));
        let theirs = r#"{"model": "a/b", "plugins": ["mine"], "mcp": {"servers": {"docs": {}}}, /* so */}"#;
        let both: serde_json::Value = serde_json::from_str(&given(theirs).unwrap().1).unwrap();
        assert_eq!((both["model"].as_str(), both["plugins"][0].as_str()), (Some("a/b"), Some("mine")));
        assert_eq!(both["plugins"].as_array().unwrap().len(), 2);
        assert_eq!(both["mcp"]["servers"].as_object().unwrap().len(), 2);
        assert!(given("{ no").is_err() && given(r#"{"mcp": 1}"#).is_err());

        // On a server the add-on would not be read: said, never passed over.
        oc.args = vec!["--server=http://127.0.0.1:1".into()];
        let (spec, _) = ws.spec_for(&mut oc, Conversation::New).unwrap();
        assert!(spec.env.is_empty() && !spec.args.contains(&"--standalone".to_string()));
        assert!(ws.kit_problems[0].1.contains("--server"), "{:?}", ws.kit_problems);
        let typed = |arg: &str| ws.start_problem("opencode", &[arg.into()], AgentKind::Program);
        assert!(typed("-s").is_some() && typed("--session").is_some() && typed("--auto").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Codex given the connector starts its tools itself where it can, so the
    /// connector runs inside the seat's agent and is given its key. The
    /// option comes last: a continued conversation still begins "resume".
    #[test]
    fn codex_with_the_connector_starts_its_own_tools_where_it_can() {
        let dir =
            std::env::temp_dir().join(format!("lillignode-own-tools-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let started = |takes_it: bool, kit: bool| {
            let mut ws = Workspace::new(Fake::default(), SIZE);
            if kit {
                ws.attach_kit(dir.join("lillignode.exe"), dir.join("kit"));
            }
            // `codex_agent` is saved as Codex under another command.
            ws.own_tools.insert("claude".into(), takes_it);
            let at = |folder: &str| dir.join(folder);
            let codex = SavedAgent { folder: at("a"), ..codex_agent("a") };
            let again = SavedAgent { conversation: Some(ID.into()), folder: at("b"), ..codex_agent("b") };
            let claude = SavedAgent { folder: at("c"), ..agent("claude", "c") };
            ws.restore(saved(vec![codex, again, claude], Some(0)));
            log(&ws)
        };
        let with = started(true, true);
        assert_eq!(with[0], "start 1 --no-daemon");
        assert_eq!(with[1], format!("start 2 resume {ID} --no-daemon"));
        assert!(!with[2].contains("--no-daemon"), "only Codex: {}", with[2]);
        assert!(!started(false, true).concat().contains("--no-daemon"), "an older Codex would not start");
        assert!(
            !started(true, false).concat().contains("--no-daemon"),
            "nothing to tie without the connector"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A Codex too slow to say what it takes is asked again at the next start, not taken for an older
    /// one for the rest of the run; and it is asked without the variables no agent is given.
    #[cfg(unix)]
    #[test]
    fn a_codex_that_did_not_answer_is_asked_again() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::Scratch::new("lg-asked-again");
        let program = dir.join("codex");
        let says = |script: &str| {
            std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.withheld = vec!["HOME".into()];
        let command = program.display().to_string();
        says("exit 1");
        assert!(!ws.starts_own_tools(&command));
        says("[ -z \"$HOME\" ] && echo --no-daemon");
        assert!(ws.starts_own_tools(&command), "asked again, and it answered");
        says("exit 1");
        assert!(ws.starts_own_tools(&command), "an answer is kept");
    }

    #[test]
    fn a_program_named_codex_is_codex_and_is_saved_as_it() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        // The fake backend does not start it, which is enough to see what it is.
        ws.restore(saved(vec![agent("codex", "web")], Some(0)));
        let entry = ws.focused().unwrap();
        assert_eq!(entry.kind(), AgentKind::Codex);
        assert_eq!(entry.label(), "Codex (web)");
        let kept = &ws.to_saved().agents[0];
        assert_eq!(kept.kind.as_deref(), Some("codex"));
        // No conversation id is made up for it.
        assert_eq!(kept.conversation, None);
    }

    #[test]
    fn codex_shows_what_it_reports_without_being_answered_and_rings_once() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        let report = ws.restore(saved(vec![codex_agent("web")], Some(0)));
        // Started as typed: nothing added, and not asked to continue.
        assert_eq!(
            report.restored,
            vec![Restored { label: "Codex (web)".into(), continuing: false, still_running: false }]
        );
        assert_eq!(log(&ws), ["start 1 "]);
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Starting));

        codex_says(&mut ws, 1, "state=idle:app=codex");
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Idle));
        assert!(ws.focused().unwrap().is_settled());
        codex_says(&mut ws, 1, "state=working:app=codex");
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Working));
        assert!(!ws.focused().unwrap().is_settled());
        assert!(!ws.take_began_needing_you());
        codex_says(&mut ws, 1, "state=blocked:app=codex:kind=permission");
        assert_eq!(ws.focused().unwrap().needs_you(), Some(Some(Kind::Permission)));
        assert!(ws.take_began_needing_you());
        assert!(!ws.take_began_needing_you());
        codex_says(&mut ws, 1, "state=done:app=codex");
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Done));

        // Nothing was sent back to it: it asked nothing. If it ever asks,
        // it is answered like any program.
        assert_eq!(log(&ws), ["start 1 "]);
        assert_eq!(ask(&mut ws, 1), yes(1));
        // Its cost is not read, and says so; it is never zero or pending.
        assert_eq!(ws.focused().unwrap().cost(), Cost::Unknown(cost::WhyNot::NotClaudeCode));
    }

    #[test]
    fn codex_started_again_begins_a_new_conversation_and_is_read_again() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![codex_agent("web")], Some(0)));
        codex_says(&mut ws, 1, "state=working:app=codex");
        // It stops with an error straight away. That is not a failed
        // continue, because it was never asked to continue.
        assert_eq!(
            ws.handle(AgentEvent::Exited(AgentId(1), Exit { code: 1 })),
            Some(Happened::Exited {
                agent: ws.entries()[0].key(),
                label: "Codex (web)".into(),
                exit: Exit { code: 1 }
            })
        );
        assert_eq!(ws.focused().unwrap().reported(), None);
        assert_eq!(ws.restart_focused(), Some(false));
        assert_eq!(log(&ws).last().unwrap(), "start 2 ");
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Starting));
        codex_says(&mut ws, 2, "state=idle:app=codex");
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Idle));
        assert_eq!(ws.to_saved().agents[0].conversation, None);
    }

    #[test]
    fn a_report_under_another_programs_name_is_shown_and_the_extras_follow_the_kind() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![codex_agent("web"), agent("claude", "api")], Some(0)));
        codex_says(&mut ws, 1, "state=blocked:app=claude-code");
        assert_eq!(ws.entries()[0].needs_you(), Some(None));
        assert_eq!(ws.entries()[0].track.trace().app.as_deref(), Some("claude-code"));
        ws.handle(AgentEvent::Output(AgentId(2), b"\x1b]7501;state=done:app=codex\x07".to_vec()));
        assert_eq!(ws.entries()[1].reported(), Some(AgentStatus::Done));
        assert!(ws.take_began_needing_you());
        // Who reported changes nothing else: the agent started as Codex
        // still has no conversation or cost, and the other keeps both.
        assert_eq!(ws.entries()[0].kind(), AgentKind::Codex);
        assert_eq!(ws.entries()[0].cost(), Cost::Unknown(cost::WhyNot::NotClaudeCode));
        assert!(ws.entries()[1].is_claude_code());
        assert!(ws.to_saved().agents[1].conversation.is_some());
        assert_eq!(ws.to_saved().agents[0].conversation, None);
    }

    #[test]
    fn a_silent_codex_agent_is_unknown_for_no_report_until_it_reports() {
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![codex_agent("web")], Some(0)));
        assert!(ws.tick(Instant::now() + crate::status::STARTING_DEADLINE));
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Unknown(Why::NoReport)));
        assert!(!ws.focused().unwrap().is_settled(), "quit asks about it");
        codex_says(&mut ws, 1, "state=idle:app=codex");
        assert_eq!(ws.focused().unwrap().reported(), Some(AgentStatus::Idle));
    }

    #[test]
    fn a_codex_agent_saved_before_kinds_were_recorded_is_named_as_a_new_one_would_be() {
        // As the released program saved them: named as typed, numbered, no kind.
        let old = |name: &str| SavedAgent { name: name.into(), ..agent("codex", "web") };
        // Only a name that is the command, or the command and a number.
        let mut other = old("codexplorer");
        other.folder = root("docs");
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![old("codex"), old("codex 2"), other, agent("claude", "api")], Some(0)));
        let names: Vec<_> = ws.entries().iter().map(|e| e.label()).collect();
        assert_eq!(names, ["Codex (web)", "Codex 2 (web)", "codexplorer (docs)", "Claude Code (api)"]);
        // A new one beside them is numbered after them, not given a twin's name.
        assert!(ws.start_as_named("codex", root("web")).is_err(), "the fake backend starts only claude");
        // Once the kind is saved the name is left alone, whatever it is.
        let again = ws.to_saved();
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(again.clone());
        assert_eq!(ws.to_saved().agents, again.agents);
    }

    #[test]
    fn a_program_named_codex_that_was_saved_as_a_plain_program_stays_one() {
        let mut plain = agent("codex", "web");
        plain.name = "codex".into();
        plain.kind = Some("program".into());
        let mut ws = Workspace::new(Fake::default(), SIZE);
        ws.restore(saved(vec![plain], Some(0)));
        let entry = ws.focused().unwrap();
        assert_eq!(entry.kind(), AgentKind::Program);
        assert_eq!(entry.label(), "codex (web)");
        assert_eq!(ws.to_saved().agents[0].kind.as_deref(), Some("program"));
    }
}
