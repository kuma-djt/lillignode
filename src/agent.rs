//! The one interface between Lillignode and running agents.
//!
//! Everything outside this module and `local` talks to agents only through
//! `AgentBackend`. Today the only backend starts agents as child processes of
//! this window (`local::LocalAgents`). Background running
//! is added later as a second backend that forwards the same calls to a
//! process that outlives the window; nothing else should need to change.

use std::fmt;
use std::path::PathBuf;

/// Identifies one running agent for the lifetime of this window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AgentId(pub u32);

/// What to run and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSpec {
    /// Program name or path, for example `claude`.
    pub command: String,
    pub args: Vec<String>,
    /// The folder the agent works in.
    pub folder: PathBuf,
    /// Variables set for this agent alone, over those it would have.
    pub env: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

/// Why an agent could not be started. Each variant is a different thing for
/// the user to fix, so they are never merged into one message.
#[derive(Debug)]
pub enum StartError {
    /// The folder is gone, or is not a folder.
    FolderMissing(PathBuf),
    /// The program is not installed or not on PATH.
    CommandNotFound(String),
    /// Found, but the operating system refused to start it.
    Failed(String),
    /// Lillignode would not start it as given, and why.
    Refused(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::FolderMissing(p) => {
                write!(f, "folder {} does not exist", p.display())
            }
            StartError::CommandNotFound(c) => {
                write!(f, "\"{c}\" is not installed or not on PATH")
            }
            StartError::Failed(why) => write!(f, "it would not start ({why})"),
            StartError::Refused(why) => write!(f, "{why}"),
        }
    }
}

/// Said in every refusal that goes on to say what to do itself, so the
/// place that shows it adds no generic way out of its own.
pub const NOTHING_RUN: &str = "Nothing was run.";

/// What to do about a saved entry Lillignode refuses to start. Starting it
/// again cannot help: the entry is the cause, and a running Lillignode would
/// save its own copy over a fix made to the file meanwhile.
pub const FIX_IN_THE_FILE: &str = "Nothing was run. r will not help: x removes it, or quit Lillignode, \
    correct workspace.json (lillignode --where says where it is) and start Lillignode again";

/// How an agent process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit {
    pub code: u32,
}

impl Exit {
    pub fn clean(self) -> bool {
        self.code == 0
    }
}

/// Something an agent did. Delivered through the sender given to the backend.
#[derive(Debug)]
pub enum AgentEvent {
    /// Bytes the agent wrote to its terminal.
    Output(AgentId, Vec<u8>),
    /// The agent process ended. Sent exactly once per started agent.
    Exited(AgentId, Exit),
}

pub trait AgentBackend {
    /// Start an agent. On success its events begin to arrive.
    fn start(&mut self, spec: &AgentSpec, size: Size) -> Result<AgentId, StartError>;

    /// Why `start` would refuse this program with these arguments, worded
    /// for someone who has just typed them, or None. Nothing is started.
    fn would_refuse(&self, _command: &str, _args: &[String]) -> Option<String> {
        None
    }

    /// The agent's own process, where it runs as a process this window
    /// started and the system gave its id. None for an agent kept by
    /// another process (the background host, Claude Code's own host).
    fn pid(&self, _id: AgentId) -> Option<u32> {
        None
    }

    /// Send keystrokes to an agent. Errors mean the agent is gone.
    fn send(&mut self, id: AgentId, bytes: &[u8]) -> std::io::Result<()>;

    /// Tell an agent its drawing area changed size.
    fn resize(&mut self, id: AgentId, size: Size);

    /// Stop an agent and release everything it holds. Safe to call twice.
    fn close(&mut self, id: AgentId);

    /// Everything is being turned off: a background host that would wait for
    /// a next window ends now.
    fn turn_off(&mut self) {}

    /// This much of an agent's output has been dealt with: there is room for
    /// as much again. Said for every `AgentEvent::Output`, whoever it is from.
    fn took(&mut self, _bytes: usize) {}

    /// Waits for closed agents to have ended, where another process ends
    /// them, and gives back those whose end was not heard of.
    fn not_ended(&mut self, _closed: &[AgentId]) -> Vec<AgentId> {
        Vec::new()
    }

    /// Whether `start` gave back an agent that was already running, kept
    /// by a process that outlived an earlier window, rather than starting
    /// it anew.
    fn was_running(&self, _id: AgentId) -> bool {
        false
    }

    /// The options an agent given back running was started with, where
    /// another process kept it.
    fn back_options(&self, _id: AgentId) -> Option<&[String]> {
        None
    }

    /// Whether agents go on running after this window ends.
    fn keeps_running(&self) -> bool {
        false
    }

    /// Where agents keep running in another process: the ticket for a seat's
    /// key at that process's own key desk, asked before the seat is started.
    /// The next `start` is for that seat. A backend whose agents run in this
    /// window has no desk of its own here.
    fn ticket(
        &mut self,
        _seat: &str,
        _command: &str,
        _folder: &std::path::Path,
    ) -> crate::seat_key::HostTicket {
        crate::seat_key::HostTicket::NoTies(None)
    }

    /// A seat has a new name; its connector goes on under the old one. For a
    /// process that keeps agents by seat, to give this one back by its new name.
    fn renamed(&mut self, _old: &str, _new: &str) {}

    /// Whether `proof` over `text` was made with `seat`'s key, asked of the
    /// process that holds it. The proposal `id` is taken once in its life.
    fn prove(&mut self, _seat: &str, _id: &str, _text: &str, _proof: &str) -> crate::seat_key::Proven {
        crate::seat_key::Proven::No
    }

    /// Whether `start` gave back a running agent whose connector holds no key
    /// the seat's ticket stands for: its proposals are not tied.
    fn back_untied(&self, _id: AgentId) -> bool {
        false
    }

    /// Seats whose connector asked for its key since asked last, each with
    /// whether it was refused.
    fn key_asks(&mut self) -> Vec<(String, bool)> {
        Vec::new()
    }
}
