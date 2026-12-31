//! What each kind of agent can do, in one table.
//!
//! The hub and the page decide what to offer for a seat from its row here
//! and from nothing else: how its state is known, whether its questions are
//! read off its screen, how it takes a model at its start and while it runs,
//! how it continues a conversation, where its plan's windows, its tokens and
//! its model are read, and which parts of its inventory are read.
//!
//! A program Lillignode has no row for gets [`PROGRAM`]: nothing offered,
//! everything Unknown. A new kind of agent is a new row; the readers named
//! in a row are the only code that knows a program's own files.

use serde_json::{json, Value};

use crate::kind::AgentKind;

/// How a kind continues a conversation when it is started again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// It cannot be asked to continue one.
    Never,
    /// It is given an id when it begins (`new <id>`) and continues by it
    /// (`again <id>`).
    Given { new: &'static str, again: &'static str },
    /// It cannot be given an id; the id is found in its own records when it
    /// is started again, and it continues with `<word> <id>` before its
    /// other options.
    Found { word: &'static str },
}

/// The readers a row may name. Each knows one program's own files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// The status line Lillignode gives a Claude Code seat it started.
    StatusLine,
    /// Claude Code's own record of a conversation.
    ClaudeRecord,
    /// Codex's own session files.
    CodexSessions,
    /// Grok Build's own log.
    GrokLog,
    /// Grok Build's own per-conversation usage file.
    GrokSessions,
    /// Pi's own session files.
    PiSessions,
    /// Copilot CLI's own record of a conversation.
    CopilotRecord,
    /// Qwen Code's own record of a conversation.
    QwenRecord,
    /// Kimi Code's own record of a conversation.
    KimiRecord,
    /// Antigravity's own transcript of a conversation.
    AntigravityTranscript,
    /// The file Lillignode's add-on for OpenCode keeps a seat's figures in.
    OpenCodeAddOn,
}

impl Reader {
    /// Where it reads, said to a person.
    pub fn said(self) -> &'static str {
        match self {
            Reader::StatusLine => "its status line, in a seat Lillignode started",
            Reader::ClaudeRecord => "its own record of the conversation",
            Reader::CodexSessions | Reader::PiSessions => "its own session files",
            Reader::CopilotRecord | Reader::QwenRecord | Reader::KimiRecord => {
                "its own record of the conversation"
            }
            Reader::AntigravityTranscript => "its own transcript of the conversation",
            Reader::OpenCodeAddOn => "Lillignode's add-on, in a seat Lillignode started",
            Reader::GrokLog => "its own log",
            Reader::GrokSessions => "its own usage file or log for the conversation",
        }
    }
}

/// One section of an inventory a kind has read, with the command that
/// opens that section in its own screen, where it has one.
pub type Section = (&'static str, Option<&'static str>);

/// One kind of agent and what Lillignode can do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// Its name as a person reads it.
    pub name: &'static str,
    /// The kind it is saved as, where it has its own; None for a kind known
    /// by its program's file name among plain programs.
    pub saved_as: Option<AgentKind>,
    /// Its program's file name, without extension; empty for no program.
    pub command: &'static str,
    /// The sign the page draws it with, by its name in `signs.js`: its maker's
    /// mark, or a plain shape.
    pub shape: &'static str,
    pub vendor: Option<&'static str>,
    /// Whether it writes its turns in its own log, where its state is read
    /// until it sends a report.
    pub logs_turns: bool,
    /// Whether a question it asks is read off its screen.
    pub questions: bool,
    /// The option it takes a model by at its start.
    pub model_at_start: Option<&'static str>,
    /// The model names it takes by short name, offered as choices; empty:
    /// a name is typed.
    pub model_names: &'static [&'static str],
    /// The command it takes a model by while it runs (followed by the
    /// model's name); None: switching starts it again on the new model.
    pub model_live: Option<&'static str>,
    pub resume: Resume,
    /// Where its plan's windows are read.
    pub windows: Option<Reader>,
    /// Where the model it runs is read.
    pub model_runs: Option<Reader>,
    /// Where the tokens one of its conversations ran are read.
    pub tokens: Option<Reader>,
    /// The plan names, as its start banner gives them, of an account billed
    /// per use: only for such a seat is a cost in dollars shown.
    pub per_use: &'static [&'static str],
    /// Its own folder: the variable that names it, else this under home.
    pub home: Option<(&'static str, &'static str)>,
    /// The sections of its inventory that are read.
    pub inventory: &'static [Section],
    /// What goes before a skill's name to call it, at the start of a message;
    /// None: skills are not called by name.
    pub skill_mark: Option<&'static str>,
    /// Whether Enter after a paste waits until its screen settles.
    pub settles_before_enter: bool,
    /// The command typed into its screen to sign in, where it has one.
    pub login: Option<&'static str>,
    /// Whether its start banner names its version: until that is read, it
    /// is still starting.
    pub banner: bool,
}

pub const CLAUDE_CODE: Kind = Kind {
    name: "Claude Code",
    saved_as: Some(AgentKind::ClaudeCode),
    command: "claude",
    shape: "claudecode",
    vendor: Some("Anthropic"),
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &crate::agent_settings::CLAUDE_MODELS,
    model_live: Some("/model"),
    resume: Resume::Given { new: "--session-id", again: "--resume" },
    windows: Some(Reader::StatusLine),
    model_runs: Some(Reader::StatusLine),
    tokens: Some(Reader::ClaudeRecord),
    per_use: &["API Usage Billing"],
    home: Some(("CLAUDE_CONFIG_DIR", ".claude")),
    inventory: &[
        ("plugins", Some("/plugin")),
        ("skills", Some("/skills")),
        ("hooks", Some("/hooks")),
        ("tasks", None),
        ("servers", Some("/mcp")),
    ],
    skill_mark: Some("/"),
    settles_before_enter: false,
    login: Some("/login"),
    banner: true,
};

pub const CODEX: Kind = Kind {
    name: "Codex",
    saved_as: Some(AgentKind::Codex),
    command: "codex",
    shape: "codex",
    vendor: Some("OpenAI"),
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // Its /model is a picker with no line that takes a name.
    model_live: None,
    resume: Resume::Found { word: "resume" },
    windows: Some(Reader::CodexSessions),
    model_runs: Some(Reader::CodexSessions),
    tokens: Some(Reader::CodexSessions),
    per_use: &[],
    home: Some(("CODEX_HOME", ".codex")),
    inventory: &[
        ("plugins", Some("/plugins")),
        ("skills", Some("/skills")),
        ("hooks", Some("/hooks")),
        ("tasks", None),
        ("servers", Some("/mcp")),
    ],
    skill_mark: Some("$"),
    // It takes an Enter that comes while a paste is still arriving as a new
    // line inside it (see `AgentKind::settles_before_enter`).
    settles_before_enter: true,
    login: None,
    banner: false,
};

pub const GROK_BUILD: Kind = Kind {
    name: "Grok Build",
    saved_as: None,
    command: "grok",
    shape: "grok",
    vendor: Some("xAI"),
    logs_turns: true,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // It sets its model at its start.
    model_live: None,
    resume: Resume::Given { new: "--session-id", again: "--resume" },
    windows: Some(Reader::GrokLog),
    model_runs: Some(Reader::GrokLog),
    tokens: Some(Reader::GrokSessions),
    per_use: &[],
    home: Some(("GROK_HOME", ".grok")),
    inventory: &[
        ("skills", Some("/skills")),
        ("plugins", Some("/plugins")),
        ("hooks", Some("/hooks")),
        ("tasks", None),
        ("servers", Some("/mcps")),
    ],
    skill_mark: Some("/"),
    // An Enter that comes while several pasted lines are still arriving is lost.
    settles_before_enter: true,
    login: None,
    banner: false,
};

pub const PI: Kind = Kind {
    name: "Pi",
    saved_as: None,
    command: "pi",
    shape: "pimark",
    // Its models come from whichever services the person signed in to.
    vendor: None,
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // Its /model is a picker.
    model_live: None,
    // One option does both: it goes on with the conversation of that id, or begins it.
    resume: Resume::Given { new: "--session-id", again: "--session-id" },
    windows: None,
    model_runs: Some(Reader::PiSessions),
    tokens: Some(Reader::PiSessions),
    per_use: &[],
    home: Some(("PI_CODING_AGENT_DIR", ".pi/agent")),
    inventory: &[("skills", None), ("plugins", None), ("servers", Some("/mcp"))],
    skill_mark: Some("/skill:"),
    settles_before_enter: false,
    login: Some("/login"),
    banner: false,
};

pub const ANTIGRAVITY: Kind = Kind {
    name: "Antigravity",
    saved_as: None,
    command: "agy",
    shape: "antigravity",
    vendor: Some("Google"),
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // Its /model is a picker.
    model_live: None,
    resume: Resume::Found { word: "--conversation" },
    windows: None,
    model_runs: Some(Reader::AntigravityTranscript),
    tokens: Some(Reader::AntigravityTranscript),
    per_use: &[],
    // No variable moves it: it is always under home.
    home: Some(("", ".gemini")),
    inventory: &[
        ("skills", Some("/skills")),
        ("plugins", None),
        ("hooks", Some("/hooks")),
        ("tasks", None),
        ("servers", Some("/mcp")),
    ],
    skill_mark: Some("/"),
    settles_before_enter: false,
    login: None,
    banner: false,
};

pub const OPENCODE: Kind = Kind {
    name: "OpenCode",
    saved_as: None,
    command: "opencode",
    shape: "opencode",
    // Its models come from whichever services the person signed in to.
    vendor: None,
    logs_turns: false,
    questions: true,
    // Its screen takes no model as an option, and its /models is a picker.
    model_at_start: None,
    model_names: &[],
    model_live: None,
    // One option does both: it goes on with the conversation of that id, or begins it.
    resume: Resume::Given { new: "--session", again: "--session" },
    windows: None,
    model_runs: Some(Reader::OpenCodeAddOn),
    tokens: Some(Reader::OpenCodeAddOn),
    per_use: &[],
    home: Some(("OPENCODE_CONFIG_DIR", ".config/opencode")),
    inventory: &[("skills", Some("/skills")), ("plugins", None), ("servers", Some("/mcps"))],
    skill_mark: Some("/"),
    settles_before_enter: false,
    login: Some("/connect"),
    banner: false,
};

pub const COPILOT_CLI: Kind = Kind {
    name: "Copilot CLI",
    saved_as: None,
    command: "copilot",
    shape: "copilot",
    vendor: Some("GitHub"),
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // Its /model is a picker.
    model_live: None,
    // One option does both: it goes on with the conversation of that id, or begins it.
    resume: Resume::Given { new: "--session-id", again: "--session-id" },
    windows: None,
    model_runs: Some(Reader::CopilotRecord),
    tokens: Some(Reader::CopilotRecord),
    per_use: &[],
    home: Some(("COPILOT_HOME", ".copilot")),
    inventory: &[
        ("skills", Some("/skills")),
        ("plugins", Some("/plugin")),
        ("hooks", None),
        ("tasks", None),
        ("servers", Some("/mcp")),
    ],
    skill_mark: Some("/"),
    settles_before_enter: false,
    login: Some("/login"),
    banner: false,
};

pub const QWEN_CODE: Kind = Kind {
    name: "Qwen Code",
    saved_as: None,
    command: "qwen",
    shape: "qwen",
    vendor: Some("Alibaba"),
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // Its /model also changes the model of every later run.
    model_live: None,
    resume: Resume::Given { new: "--session-id", again: "--resume" },
    windows: None,
    model_runs: Some(Reader::QwenRecord),
    tokens: Some(Reader::QwenRecord),
    per_use: &[],
    home: Some(("QWEN_HOME", ".qwen")),
    inventory: &[
        ("skills", Some("/skills")),
        ("plugins", Some("/extensions")),
        ("hooks", Some("/hooks")),
        ("tasks", None),
        ("servers", Some("/mcp")),
    ],
    skill_mark: Some("/"),
    // A long message whose Enter comes with it reaches the model as the words "[Pasted Content …]".
    settles_before_enter: true,
    login: Some("/auth"),
    banner: false,
};

pub const KIMI_CODE: Kind = Kind {
    name: "Kimi Code",
    saved_as: None,
    command: "kimi",
    shape: "kimi",
    vendor: Some("Moonshot AI"),
    logs_turns: false,
    questions: true,
    model_at_start: Some("--model"),
    model_names: &[],
    // Its /model is a picker.
    model_live: None,
    resume: Resume::Found { word: "--session" },
    windows: None,
    model_runs: Some(Reader::KimiRecord),
    tokens: Some(Reader::KimiRecord),
    per_use: &[],
    home: Some(("KIMI_CODE_HOME", ".kimi-code")),
    inventory: &[
        ("skills", Some("/skills")),
        ("plugins", Some("/plugins")),
        ("hooks", None),
        ("tasks", None),
        ("servers", Some("/mcp")),
    ],
    skill_mark: Some("/skill:"),
    settles_before_enter: false,
    login: Some("/login"),
    banner: false,
};

pub const MUSE_CODE: Kind = Kind {
    name: "Muse Code",
    saved_as: None,
    command: "muse",
    shape: "spark",
    vendor: Some("Meta"),
    logs_turns: false,
    questions: false,
    model_at_start: Some("--model"),
    model_names: &[],
    model_live: Some("/model"),
    // `muse resume` goes on with one, but which one a seat was on is not read yet.
    resume: Resume::Never,
    windows: None,
    model_runs: None,
    tokens: None,
    per_use: &[],
    home: None,
    inventory: &[],
    skill_mark: None,
    settles_before_enter: false,
    login: Some("/login"),
    banner: false,
};

/// Any program Lillignode has no row for: nothing offered.
pub const PROGRAM: Kind = Kind {
    name: "program",
    saved_as: None,
    command: "",
    shape: "spark",
    vendor: None,
    logs_turns: false,
    questions: true,
    model_at_start: None,
    model_names: &[],
    model_live: None,
    resume: Resume::Never,
    windows: None,
    model_runs: None,
    tokens: None,
    per_use: &[],
    home: None,
    inventory: &[("tasks", None)],
    skill_mark: None,
    settles_before_enter: false,
    login: None,
    banner: false,
};

/// Every kind Lillignode has a row for.
pub const KINDS: &[Kind] = &[
    CLAUDE_CODE,
    CODEX,
    GROK_BUILD,
    PI,
    ANTIGRAVITY,
    OPENCODE,
    COPILOT_CLI,
    QWEN_CODE,
    KIMI_CODE,
    MUSE_CODE,
];

/// A kind of thing a program has none of its own of, and why: drawn as
/// that, never as a gap in what Lillignode reads.
const NONE_OF_ITS_OWN: &[(&str, &str, &str)] = &[
    ("Codex", "tasks", "Codex's command line has no scheduled tasks of its own: the ChatGPT app runs them."),
    ("Pi", "tasks", "Pi has no scheduled tasks of its own."),
    ("OpenCode", "tasks", "OpenCode has no scheduled tasks of its own."),
    ("OpenCode", "hooks", "OpenCode has no hooks of its own: its plugins do that work."),
    ("Pi", "hooks", "Pi has no hooks of its own: its plugins, which it calls extensions, do that work."),
];

/// A kind of thing a program has, kept where Lillignode cannot read it, and
/// why: drawn beside what is read, so a list is never taken as all of them.
const KEPT_UNREAD: &[(&str, &str, &str)] = &[
    (
        "Grok Build",
        "tasks",
        "Grok Build keeps its own scheduled tasks (/loop) inside its background service, in no file Lillignode reads: Ctrl+G in its pane lists them.",
    ),
    ("Pi", "skills", "Pi also reads skills in .agents/skills folders, and those its plugins bring. They are not in this list."),
    (
        "Antigravity",
        "skills",
        "Antigravity also reads skills built into it, those its plugins bring, and those in other folders of its own and in ~/.agents/skills. They are not in this list: /skills in its pane shows them all.",
    ),
    (
        "OpenCode",
        "skills",
        "OpenCode also reads skills in .claude/skills and .agents/skills folders, those built into it, and those its settings name. They are not in this list: /skills in its pane shows them all.",
    ),
    ("Antigravity", "plugins", "Antigravity also has plugins built into it. They are not in this list."),
    ("Antigravity", "tasks", "Antigravity can schedule work of its own, which Lillignode does not read."),
    (
        "Copilot CLI",
        "skills",
        "Copilot CLI also reads skills in ~/.agents/skills, those built into it, those its plugins bring, and those in folders you add. They are not in this list: /skills in its pane shows them all, and which are off.",
    ),
    (
        "Copilot CLI",
        "plugins",
        "Copilot CLI also has plugins built into it. They are not in this list: /plugin in its pane shows them all.",
    ),
    ("Copilot CLI", "hooks", "Copilot CLI runs a project's hooks only once you trust the folder there."),
    (
        "Copilot CLI",
        "tasks",
        "Copilot CLI keeps the prompts it runs on a schedule (/every and /after) inside its conversation, which Lillignode does not read for them.",
    ),
    (
        "Qwen Code",
        "skills",
        "Qwen Code also reads skills in ~/.agents/skills, those built into it, those its extensions bring, and those in folders its settings name. They are not in this list: /skills in its pane shows them all, and which are off.",
    ),
    ("Qwen Code", "plugins", "Qwen Code calls its plugins extensions."),
    ("Qwen Code", "hooks", "Qwen Code runs a project's hooks only once you approve them there."),
    (
        "Qwen Code",
        "tasks",
        "Qwen Code keeps the prompts it runs on a schedule (/loop) only while it is open, so there is no list to read.",
    ),
    ("Qwen Code", "servers", "Qwen Code connects to a project's servers only once you approve them there."),
    (
        "Kimi Code",
        "skills",
        "Kimi Code also reads skills in ~/.agents/skills, those kept as a single .md file, those built into it, those its plugins bring, and those in folders its settings name. They are not in this list.",
    ),
    (
        "Kimi Code",
        "tasks",
        "Kimi Code keeps the prompts it runs on a schedule inside its conversation, which Lillignode does not read for them.",
    ),
    ("Kimi Code", "servers", "Kimi Code connects to a project's servers only once you trust the folder there."),
];

/// The words a table of notes holds for one program's section, if any.
fn note(table: &[(&str, &str, &'static str)], kind_name: &str, section: &str) -> Option<&'static str> {
    table.iter().find(|(k, s, _)| *k == kind_name && *s == section).map(|(_, _, why)| *why)
}

/// Why `kind_name` has no `section` of its own, where it has none.
pub fn none_of_its_own(kind_name: &str, section: &str) -> Option<&'static str> {
    note(NONE_OF_ITS_OWN, kind_name, section)
}

/// Why some of `kind_name`'s `section` cannot be read, where that is known.
pub fn kept_unread(kind_name: &str, section: &str) -> Option<&'static str> {
    note(KEPT_UNREAD, kind_name, section)
}

/// Every section an inventory shows, in order, read or not.
pub const SECTIONS: &[(&str, &str, &str)] = &[
    ("skills", "Skills", "its skills folders"),
    ("plugins", "Plugins", "its settings and installed plugins"),
    ("hooks", "Hooks", "its settings files"),
    ("servers", "Tool servers", "its settings files"),
    ("tasks", "Scheduled tasks", "its scheduled-tasks folder and this project's workflows"),
];

/// A program's file name, without folder or extension, in lower case:
/// either slash, on every system, since a saved command may name a Windows
/// path anywhere.
pub fn stem(command: &str) -> String {
    let file = command.trim().trim_matches('"').rsplit(['/', '\\']).next().unwrap_or("");
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_lowercase()
}

/// The row for an agent saved as `kind` and run as `command`, in `table`.
/// A kind of its own decides; a plain program is known by its program's
/// file name among the rows with no kind of their own.
pub fn row_in<'a>(table: &'a [Kind], kind: AgentKind, command: &str) -> &'a Kind {
    let found = match kind {
        AgentKind::Program => {
            let stem = stem(command);
            table.iter().find(|k| k.saved_as.is_none() && !k.command.is_empty() && k.command == stem)
        }
        own => table.iter().find(|k| k.saved_as == Some(own)),
    };
    found.unwrap_or(&PROGRAM)
}

/// The row for an agent, in Lillignode's own table.
pub fn of(kind: AgentKind, command: &str) -> &'static Kind {
    row_in(KINDS, kind, command)
}

/// The row whose name is this, in Lillignode's own table.
pub fn named(name: &str) -> &'static Kind {
    KINDS.iter().find(|k| k.name == name).unwrap_or(&PROGRAM)
}

/// The row whose own folder and readers serve an agent's model and
/// inventory: one run as a known program's file is read as that program,
/// whatever it was saved as, so every agent of a program is read alike.
pub fn read_as(kind: AgentKind, command: &str) -> &'static Kind {
    let by_file = KINDS.iter().find(|k| k.saved_as.is_some() && k.command == stem(command));
    by_file.unwrap_or_else(|| of(kind, command))
}

/// A conversation's id as Kimi Code writes it, where that is one Lillignode keeps.
pub fn from_kimi_id(id: &str) -> Option<String> {
    let id = id.strip_prefix(KIMI_ID)?;
    crate::workspace::is_conversation_id(id).then(|| id.to_string())
}

/// What Kimi Code's own ids begin with.
pub const KIMI_ID: &str = "session_";

/// Said where an OpenCode ends with an error: OpenCode 1 does not know what
/// it is started with, and ends at once.
pub const NEEDS_OPENCODE_2: &str = "Lillignode needs OpenCode 2: opencode --version says which this is.";

/// A conversation's id as OpenCode takes one: its own ids begin with "ses_".
pub fn opencode_id(id: &str) -> String {
    format!("ses_{}", id.replace('-', ""))
}

impl Kind {
    /// Whether it is given a conversation id when it begins.
    pub fn keeps_conversations(&self) -> bool {
        matches!(self.resume, Resume::Given { .. })
    }

    /// What to add to its options to begin the conversation `id` or to
    /// continue it: (before its options, after them).
    pub fn conversation_args(&self, id: &str, continuing: bool) -> (Vec<String>, Vec<String>) {
        let id = match self.name {
            name if name == OPENCODE.name => opencode_id(id),
            name if name == KIMI_CODE.name => format!("{KIMI_ID}{id}"),
            _ => id.to_string(),
        };
        match (self.resume, continuing) {
            (Resume::Given { new, .. }, false) => (vec![], vec![new.into(), id]),
            (Resume::Given { again, .. }, true) => (vec![], vec![again.into(), id]),
            (Resume::Found { word }, true) => (vec![word.into(), id], vec![]),
            _ => (vec![], vec![]),
        }
    }

    /// How to have this agent start its tool servers before its first
    /// message, where it starts them only with that message and so has none
    /// of them for it: what to type, what its menu then says, and the title
    /// of the panel that opens. Seen in Antigravity CLI 1.6.3.
    pub fn starts_tools_by(&self) -> Option<[&'static str; 3]> {
        (self.name == ANTIGRAVITY.name).then_some(["/mcp", "/mcp  Manage MCP servers", "MCP Servers"])
    }

    /// Whether an option of its own names a conversation, so that one typed
    /// by the person would stand against the one Lillignode gives.
    pub fn conversation_is_an_option(&self) -> bool {
        self.keeps_conversations() || matches!(self.resume, Resume::Found { word } if word.starts_with("--"))
    }

    /// `args` without what differs between an agent's first start and a later
    /// one, so the two can be compared: whether its conversation is begun or
    /// continued, and, where the id is only found after the start, the id.
    pub fn without_resuming(&self, args: &[String]) -> Vec<String> {
        let mut args = args.to_vec();
        match self.resume {
            Resume::Given { new, again } => {
                if let Some(at) = args.iter().position(|a| a == new || a == again) {
                    args.remove(at);
                }
            }
            Resume::Found { word } if args.first().is_some_and(|a| a == word) => {
                args.drain(..args.len().min(2));
            }
            _ => {}
        }
        args
    }

    /// Its own folder, where it has one.
    pub fn home(&self) -> Option<std::path::PathBuf> {
        self.home.map(|(var, dir)| crate::hub::own_home(var, dir))
    }

    /// Whether a seat of this kind on the plan its banner names is billed
    /// per use.
    pub fn billed_per_use(&self, plan: Option<&str>) -> bool {
        plan.is_some_and(|p| self.per_use.iter().any(|u| p.eq_ignore_ascii_case(u)))
    }

    /// The row as the page reads it: what to offer, never how.
    pub fn to_json(&self) -> Value {
        // A program's own list of the models its sign-in can use, where one is read, over the row's names.
        let listed = crate::agent_settings::listed_models(self.name);
        let names: Vec<&str> = match &listed {
            Some(list) => list.iter().map(|(id, _)| id.as_str()).collect(),
            None => self.model_names.to_vec(),
        };
        let shown: serde_json::Map<String, Value> =
            listed.iter().flatten().map(|(id, name)| (id.clone(), json!(name))).collect();
        json!({
            "name": self.name,
            "command": self.command,
            "makes_skills": !crate::skill_files::roots(self.name, std::path::Path::new(""), None).is_empty(),
            "skill_mark": self.skill_mark,
            "vendor": self.vendor,
            "shape": self.shape,
            "login": self.login,
            "banner": self.banner,
            "questions": self.questions,
            "model": {
                "at_start": self.model_at_start.is_some(),
                "names": names,
                "shown": shown,
                "listed": listed.is_some(),
                "live": self.model_live,
                "resumes": !matches!(self.resume, Resume::Never),
                "read_from": self.model_runs.map(Reader::said),
            },
            "windows": self.windows.map(Reader::said),
            "tokens": self.tokens.map(Reader::said),
            "inventory": self.inventory.iter().map(|(id, cmd)| json!({ "id": id, "command": cmd })).collect::<Vec<_>>(),
        })
    }
}

/// The whole table as the page reads it, the plain program's row last.
pub fn table_json(table: &[Kind]) -> Value {
    Value::Array(table.iter().chain(std::iter::once(&PROGRAM)).map(Kind::to_json).collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A made-up fourth kind: added as a row and nothing else.
    pub const PEBBLE: Kind = Kind {
        name: "Pebble",
        saved_as: None,
        command: "pebble",
        shape: "spark",
        vendor: None,
        logs_turns: false,
        questions: true,
        model_at_start: Some("--model"),
        model_names: &["small", "large"],
        model_live: Some("/use"),
        resume: Resume::Never,
        windows: None,
        model_runs: None,
        tokens: None,
        per_use: &[],
        home: None,
        inventory: &[("skills", Some("/skills"))],
        skill_mark: None,
        settles_before_enter: false,
        login: None,
        banner: false,
    };

    #[test]
    fn each_agent_finds_its_row_and_a_program_without_one_gets_none() {
        assert_eq!(of(AgentKind::ClaudeCode, "cc.cmd").name, "Claude Code");
        assert_eq!(of(AgentKind::Codex, "codex").name, "Codex");
        assert_eq!(of(AgentKind::Program, r"C:\tools\GROK.EXE").name, "Grok Build");
        assert_eq!(of(AgentKind::Program, "/usr/bin/pi").name, "Pi");
        assert_eq!(of(AgentKind::Program, r"C:\tools\agy.exe").name, "Antigravity");
        assert_eq!(of(AgentKind::Program, r"C:\npm\opencode.cmd").name, "OpenCode");
        assert_eq!(of(AgentKind::Program, "aider").name, "program");
        // Saved as a plain program, claude stays one: its row is for its own kind.
        assert_eq!(of(AgentKind::Program, "claude").name, "program");
        assert_eq!(read_as(AgentKind::Program, "claude").name, "Claude Code");
    }

    #[test]
    fn a_fourth_kind_added_as_a_row_is_offered_what_its_row_says() {
        let table: Vec<Kind> = KINDS.iter().copied().chain([PEBBLE]).collect();
        let row = row_in(&table, AgentKind::Program, "/opt/bin/pebble");
        assert_eq!(row.name, "Pebble");
        let v = row.to_json();
        assert_eq!(v["model"]["at_start"], true);
        assert_eq!(v["model"]["live"], "/use", "Switch now is live for it");
        assert_eq!(v["model"]["names"], json!(["small", "large"]));
        assert_eq!(v["model"]["resumes"], false);
        assert_eq!(v["windows"], Value::Null, "no windows: Unknown");
        assert_eq!(v["tokens"], Value::Null, "no tokens: Unknown");
        assert_eq!(v["inventory"], json!([{ "id": "skills", "command": "/skills" }]));
        assert_eq!(v["command"], "pebble", "its program's file, for the page to know it by");
        assert_eq!(v["shape"], "spark");
        assert_eq!(v["login"], Value::Null, "no sign-in command: nothing typed");
        let all = table_json(&table);
        assert_eq!(
            all.as_array().unwrap().len(),
            KINDS.len() + 2,
            "the made-up one and the plain program too"
        );
        assert!(all.as_array().unwrap().iter().any(|k| k["name"] == "Pebble"));
        // Without its row it is a plain program, offered nothing.
        assert_eq!(row_in(KINDS, AgentKind::Program, "pebble").name, "program");
        assert_eq!(PROGRAM.to_json()["model"]["at_start"], false);
        // Each program's own screen for each part of its setup, where it has one.
        let commands = |k: &Kind| {
            k.inventory.iter().filter_map(|(id, cmd)| cmd.map(|c| format!("{id} {c}"))).collect::<Vec<_>>()
        };
        assert_eq!(
            commands(&GROK_BUILD),
            ["skills /skills", "plugins /plugins", "hooks /hooks", "servers /mcps"]
        );
        assert_eq!(commands(&CODEX), ["plugins /plugins", "skills /skills", "hooks /hooks", "servers /mcp"]);
        // What the page offers Claude Code comes from its row too.
        let cc = CLAUDE_CODE.to_json();
        assert_eq!(
            (cc["login"].as_str(), cc["banner"].as_bool(), cc["vendor"].as_str()),
            (Some("/login"), Some(true), Some("Anthropic"))
        );
    }

    /// A sign the page has no drawing for would leave a seat with no picture.
    #[test]
    fn every_kind_has_its_sign_drawn_and_each_makers_mark_is_named_as_theirs() {
        let signs = include_str!("signs.js");
        let marks = include_str!("../TRADEMARKS.md");
        for kind in KINDS {
            assert!(signs.contains(&format!("\n    {}: '<svg ", kind.shape)), "{}", kind.name);
            // One drawn with the plain shape shows no maker's mark.
            let plain = kind.shape == PROGRAM.shape;
            assert!(plain || marks.contains(&format!("\n| {} | ", kind.name)), "{}", kind.name);
        }
        assert!(signs.contains("\n    spark: '<svg "), "any other program's");
    }

    #[test]
    fn a_conversation_is_begun_and_continued_as_each_row_says() {
        let none: Vec<String> = vec![];
        assert_eq!(
            CLAUDE_CODE.conversation_args("abc", false),
            (none.clone(), vec!["--session-id".into(), "abc".into()])
        );
        assert_eq!(
            CLAUDE_CODE.conversation_args("abc", true),
            (none.clone(), vec!["--resume".into(), "abc".into()])
        );
        assert_eq!(GROK_BUILD.conversation_args("abc", true).1, ["--resume", "abc"]);
        // Pi begins and goes on by the same option.
        assert_eq!(PI.conversation_args("abc", false).1, ["--session-id", "abc"]);
        assert_eq!(PI.conversation_args("abc", true).1, ["--session-id", "abc"]);
        // OpenCode too, by an id written its own way.
        let id = "11111111-2222-4333-8444-555555555555";
        for continuing in [false, true] {
            let given = OPENCODE.conversation_args(id, continuing).1;
            assert_eq!(given, ["--session", "ses_11111111222243338444555555555555"]);
        }
        // Codex is given no id when it begins; found later, it comes first.
        assert_eq!(CODEX.conversation_args("abc", false), (none.clone(), none.clone()));
        assert_eq!(CODEX.conversation_args("abc", true), (vec!["resume".into(), "abc".into()], none.clone()));
        assert_eq!(ANTIGRAVITY.conversation_args("abc", false), (none.clone(), none.clone()));
        assert_eq!(ANTIGRAVITY.conversation_args("abc", true).0, ["--conversation", "abc"]);
        // Codex's -c is a setting, not a conversation.
        assert!(ANTIGRAVITY.conversation_is_an_option() && !CODEX.conversation_is_an_option());
        assert!(
            !CODEX.keeps_conversations()
                && CLAUDE_CODE.keeps_conversations()
                && GROK_BUILD.keeps_conversations()
        );
        assert_eq!(PROGRAM.conversation_args("abc", true), (none.clone(), none));
    }

    #[test]
    fn dollars_are_only_for_a_seat_billed_per_use() {
        assert!(CLAUDE_CODE.billed_per_use(Some("API Usage Billing")));
        assert!(!CLAUDE_CODE.billed_per_use(Some("Claude Max")));
        assert!(!CLAUDE_CODE.billed_per_use(None));
        assert!(!CODEX.billed_per_use(Some("API Usage Billing")));
    }
}
