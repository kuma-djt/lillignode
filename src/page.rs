//! The page: a second face, in a browser on this machine. Read only,
//! unless the user has also asked that it may type to agents.
//!
//! It is handed the reading half of the engine's published copies
//! (`snapshot::Reader`), so by itself it has no way to ask the engine for
//! anything: "read only" is not a promise this file has to keep. A test
//! (`tests/boundaries.rs`) holds it to that.
//!
//! Typing is one more thing it may be handed, and only when the user has
//! switched it on: somewhere to pass on text for one agent (`Typing`).
//! What becomes of the text is decided where it arrives, by the same
//! command a paste in the terminal uses. Without it, no request can send
//! anything, whatever it says.
//!
//! Acting on a card of the Board is another, switched on apart from
//! typing: somewhere to pass on what the reader did to which card
//! (`Acting`). Whether it may be done, and the writing of it to the
//! Board's outbox, happen where it arrives. Without it no request can act
//! on a card.
//!
//! It listens on this machine only (127.0.0.1), and only when the user has
//! switched it on. It is the first place an agent's screen leaves the
//! terminal window, so every request is checked before it is answered:
//!
//! - only with the word in its address: a random word that only the person
//!   shown it knows. Without it a request gets nothing of the page and no
//!   data. While the page is read only the word is made once and kept in a
//!   file only this user can read, so the address can be bookmarked. While
//!   the page may type it is new each start and kept nowhere: a word that
//!   has leaked (to a program that took the port while Lillignode was
//!   closed and heard an open page ask for it, or to anything that reads
//!   this user's files) must not be enough to type to an agent later;
//! - only `GET`, and, where typing is on, the one `POST` the page's own
//!   Send button makes: from this page (`Origin` is required and must be
//!   this address), as JSON, with the token the page was given with its
//!   data. A link, a form or another site's script can make none of that;
//! - only when the browser says it is talking to this address (`Host`), so
//!   a web site that points a name of its own at this machine is refused;
//! - never for another site's page (`Origin`, `Sec-Fetch-Site`), and no
//!   answer says another site may read it.
//!
//! What the word cannot keep out: a program that can read the screen
//! Lillignode is drawn on, this user's files, or the browser's history.
//!
//! It tells the engine one thing: which agents' screens open pages are
//! showing (`Reader::show`), so that only those are copied.

use std::io::{BufRead, BufReader, Read as _, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::board;
use crate::private;
use crate::snapshot::{AgentCopy, Published, Read, Reader};
use crate::status::AgentStatus;
use crate::terminal::{Run, ScreenCopy, Tint};
use crate::workspace::Status;

/// No more than this many browsers' requests are answered at once. One
/// open page holds one.
const MAX_OPEN: usize = 32;

/// The most of a request that is read before it is refused, and the
/// longest it may take to arrive.
const MAX_HEAD: usize = 16 * 1024;
const HEAD_WITHIN: Duration = Duration::from_secs(10);

/// The most text one Send may carry, with what wraps it.
const MAX_BODY: usize = 64 * 1024;
/// The same for a file added to a message: its bytes as base64, and a little beside them.
pub(crate) const MAX_FILE_BODY: usize = crate::attached::MOST_BYTES / 3 * 4 + 4096;

/// How long a Send waits to be told what became of it. After that its
/// sender is told it is not known whether it was sent, and it is no longer
/// carried out.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(5);

/// Text typed on the page for one agent, passed on to be sent. The page
/// decides nothing about it.
pub struct Typed {
    /// The run of Lillignode the page believes it is talking to: agents'
    /// keys begin again with each run.
    pub run: String,
    /// The key number of the agent it is for.
    pub agent: u64,
    pub text: String,
    /// The reader was asked whether it may go line by line, and said yes.
    pub agreed: bool,
    /// The words are a mod's, sent on a press in it.
    pub by_mod: bool,
    /// Enter alone, from the page's own button for it. `text` is empty.
    pub enter: bool,
    /// Start this agent again: it has stopped, and the page's Start again
    /// button was pressed. `text` is empty.
    pub again: bool,
    /// Keys typed in the agent's pane, passed on as they are. `text` is empty.
    pub keys: String,
    /// One of the agent's own options, by its key, chosen on its question's
    /// card, with the check of the question as shown. `text` is empty.
    pub choose: String,
    pub check: String,
    /// The model it starts on next time: Lillignode keeps it in its own
    /// record of the agent and passes it at its start. `text` is empty.
    pub next_model: String,
    /// The model to start it again on now, continuing its conversation
    /// where its program can. `text` is empty.
    pub switch_model: String,
    /// When it arrived: one that has waited longer than its sender was
    /// told to wait is not carried out.
    pub asked: Instant,
    /// Where to say what became of it.
    pub answer: mpsc::Sender<TypedAnswer>,
}

/// What became of text passed on, in the words to show the reader.
pub struct TypedAnswer {
    pub outcome: TypedOutcome,
    pub words: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypedOutcome {
    /// It was sent, and Enter after it.
    Sent,
    /// Nothing was sent: the reader is asked first, and may send it again
    /// having agreed.
    Ask,
    /// Nothing was sent.
    Refused,
}

/// Where the page passes on what was typed. False: there was nowhere left
/// to pass it to.
pub type Typing = Arc<dyn Fn(Typed) -> bool + Send + Sync>;

/// What the reader did to a card of the Board on the page, passed on. The
/// page decides nothing about it.
pub struct Acted {
    /// The card's id, as the Board's file has it.
    pub card: String,
    /// approve, revise, hold, done or got-it, as the page sent it.
    pub action: String,
    /// The note that goes with a Revise.
    pub note: String,
    /// The card's title and recommendation as the page showed them when
    /// the button was pressed.
    pub title: String,
    pub recommendation: Option<String>,
    /// When it arrived: one that has waited longer than its sender was
    /// told to wait is not carried out.
    pub asked: Instant,
    /// Take back what was done to this card, instead of doing something.
    pub undo: bool,
    /// Where to say what became of it.
    pub answer: mpsc::Sender<TypedAnswer>,
}

/// Where the page passes on what was done to a card. False: there was
/// nowhere left to pass it to.
pub type Acting = Arc<dyn Fn(Acted) -> bool + Send + Sync>;

/// A saved team the reader asked to start from the page, passed on. The
/// page decides nothing about it.
pub struct Started {
    /// Which run of Lillignode the page was showing when it was pressed.
    pub run: String,
    /// The team's name, as the page showed it: to start as it was saved, or,
    /// with `members`, the one that `saved` counts in.
    pub name: String,
    /// The fingerprint of the team as the page showed it: a team changed
    /// since is not started.
    pub shown: String,
    /// Or a new crew from the page's form: the folder as typed, and each
    /// member's kind (an agent Lillignode knows) and name, the lead first.
    pub folder: String,
    pub members: Vec<(String, String)>,
    /// The model picked for each member, in order: "" for its default.
    pub models: Vec<String>,
    /// Which members the person's Duet is to reach, in order.
    pub duet: Vec<bool>,
    /// Which agent of the team `name` each member is, in order, counted from
    /// 0: it starts with all that is saved of it. None: a new agent.
    pub saved: Vec<Option<usize>>,
    /// Adding to the running crew of the agent with this key (its folder),
    /// not starting a new one; with `helper`, the one member joins as a
    /// helper of that agent.
    pub beside: Option<u64>,
    pub helper: bool,
    /// Standing instructions for that one member, kept with it. Empty for none.
    pub instructions: String,
    /// The person chose to add these agents to the crew already running in
    /// that folder. Without it, a folder where a crew runs starts nothing.
    pub join: bool,
    /// The person said to make `folder` if it is not there ("Create it").
    pub create: bool,
    /// Or, in place of `folder`, a new project by this name: the projects
    /// folder plus it, made on Start.
    pub project: String,
    /// Or something done to a saved setup (see `SetupAsk`); nothing starts.
    pub setup: Option<SetupAsk>,
    /// Or, from the "?" page, where new projects go from now on; nothing starts.
    pub projects_folder: String,
    /// The "?" page's switch for answering Claude Code's trust question for
    /// a folder Lillignode has just made empty.
    pub trust_new_folders: Option<bool>,
    /// For a new crew: words to send its lead as its first message once it
    /// is ready. Empty for none.
    pub first_message: String,
    /// When it arrived.
    pub asked: Instant,
    /// Where to say what became of it.
    pub answer: mpsc::Sender<TypedAnswer>,
}

/// Where the page passes on a team to start. False: there was nowhere
/// left to pass it to.
pub type Starting = Arc<dyn Fn(Started) -> bool + Send + Sync>;

/// The page's button that turns Lillignode off, pressed and said yes to there.
pub struct TurnOff {
    /// The run of Lillignode the page showed: another run is not turned off.
    pub run: String,
    pub asked: Instant,
    pub answer: mpsc::Sender<TypedAnswer>,
}

/// Where the page passes that on. False: there was nowhere left to pass it to.
pub type TurningOff = Arc<dyn Fn(TurnOff) -> bool + Send + Sync>;

/// Something done to a hand-off on the page: approve, undo or dismiss a
/// card, or propose a new one. The page decides nothing about it.
pub struct Handed {
    /// approve, undo, dismiss or propose.
    pub action: String,
    /// The card, and the check of its words as the page showed them.
    pub id: String,
    pub check: String,
    /// For a new one: who it is to, who it says it is from, and the words.
    pub to: String,
    pub from: String,
    pub words: String,
    /// For a reply to a card with options: which one, from 0.
    pub choice: Option<usize>,
    pub asked: Instant,
    pub answer: mpsc::Sender<TypedAnswer>,
}

/// Where the page passes on what was done to a hand-off. False: there was
/// nowhere left to pass it to.
pub type Handing = Arc<dyn Fn(Handed) -> bool + Send + Sync>;

/// The ways a page may send something, each only if the user switched it
/// on. With none, the page is read only.
#[derive(Default)]
pub struct Ways {
    pub typing: Option<Typing>,
    pub acting: Option<Acting>,
    /// Starting a saved team, where the settings allow it.
    pub starting: Option<Starting>,
    /// Turning Lillignode off, where the settings allow it.
    pub turning_off: Option<TurningOff>,
    /// The React page at the address, with the page served by default beside it at `next`.
    pub react: bool,
    /// Where the Board comes from when an adapter keeps it; otherwise the
    /// Board's file.
    pub adapter: Option<crate::adapter::Link>,
    /// Whether the page may offer to notify its reader when an agent comes
    /// to need them.
    pub notify: bool,
    /// Hand-offs, where the settings allow them.
    pub handing: Option<Handing>,
    /// Editing an agent from the page: its name, its standing instructions,
    /// removing it. Passed on as a hand-off action is, to the same place.
    pub seating: Option<Handing>,
    /// Looks for the agents Lillignode knows by name on this machine (for
    /// the page's "Your agents" and the set-up panel). Nothing is run.
    pub agents: Option<FindAgents>,
    /// Setting an agent up: run its maker's install line where it can be
    /// watched, stop it, and check the result. Needs starting to be allowed.
    pub setup: Option<SettingUp>,
    /// Starting an agent's own sign-in, where the settings allow it.
    pub signing_in: Option<SigningIn>,
    /// What each agent's own sign-in status command says.
    pub sign_in: SignIns,
    /// Reads the tool servers each agent of the person's has, where the
    /// settings allow it. Runs list commands: asked only when the panel
    /// asks, and at most once in a few seconds.
    pub settings: Option<Settings>,
    /// Whether each agent started is given the connector (for the setup review).
    pub connector: bool,
    /// Whether senders and the lead are told what became of hand-offs (for the setup review).
    pub tell_sender: bool,
    /// Which agents' proposals are not tied to their seats because they run
    /// under Claude Code's own background service (for the setup review):
    /// "claude-code" or None.
    pub untied: Option<&'static str>,
    /// Where new projects live, as the page shows paths.
    pub projects_folder: Option<String>,
    /// Opens the system's own folder dialog, at the folder given if any,
    /// and gives the folder chosen (None if the person closed it). Only a
    /// page that may start crews is offered it, and only its Browse asks.
    pub choose_folder: Option<ChooseFolder>,
    /// The person's projects, and the check of a new one's name.
    pub projects: Option<Projects>,
    /// What an agent can call and reads (its servers and its files), for its
    /// About page, read only; and one of those files, by its place and check.
    pub about: Option<About>,
    /// The plain agent hub page, at `hub`.
    pub hub: bool,
    /// A skill's file, opened from the hub, and, where the page may send,
    /// edited and copied (`skill_files::answer`).
    pub skills: Option<SkillDoor>,
    /// The person's mods, for the React look.
    pub mods: Option<Arc<crate::mods::Mods>>,
    /// Setting a phone up to use this page, and the phones using it now.
    pub phone: Option<Phoning>,
}

/// What the page asks of phone access: an action and what goes with it (a
/// name or a PIN); what comes back is the whole picture or a refusal.
pub type AskPhone = Arc<dyn Fn(&str, &str) -> Result<serde_json::Value, String> + Send + Sync>;

/// Phone access, and whether it is on with how many phones let in now. The
/// second is said with every state, so that a phone is never in unseen.
#[derive(Clone)]
pub struct Phoning {
    pub ask: AskPhone,
    pub visits: Arc<dyn Fn() -> (bool, usize) + Send + Sync>,
}

/// An agent's kind and folder, and what the hub asks of one of its skills.
pub type SkillDoor = Arc<dyn Fn(&str, &Path, &serde_json::Value) -> serde_json::Value + Send + Sync>;

/// An agent Lillignode knows by name, as the page offers it: whether it was
/// found on this machine and, for one that was not, what it is, the line its
/// maker gives to install it on this system, and where its instructions are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownAgent {
    pub name: &'static str,
    pub found: bool,
    pub what: &'static str,
    pub install: &'static [&'static str],
    pub docs: &'static str,
}

/// Looks for the agents Lillignode knows, running nothing. Given true, it
/// first reads PATH again as a new terminal would get it, so an agent
/// installed since Lillignode started can be found.
/// What the page asks of setting an agent up: its name and one of `status`,
/// `run`, `stop`, `check`; what comes back is the whole picture or a refusal.
pub type SettingUp = Arc<dyn Fn(&str, &str) -> Result<serde_json::Value, String> + Send + Sync>;

/// What the page asks of signing in to an agent: its name and one of
/// `status`, `start`, `cancel`; what comes back is where it stands, in one
/// word, or why nothing was started.
pub type SigningIn = Arc<dyn Fn(&str, &str) -> Result<&'static str, String> + Send + Sync>;

pub type FindAgents = Arc<dyn Fn(bool) -> Vec<KnownAgent> + Send + Sync>;

/// How long after one look at the sign-ins the next may begin.
const SIGN_IN_EVERY: Duration = Duration::from_secs(3);

/// What each agent's own sign-in status command said, by agent name, as
/// Lillignode words it (no account names). Read in the background, once at
/// the start; an agent that said it is not signed in is asked again while the
/// page keeps asking, so signing in is seen without a restart.
#[derive(Clone, Default)]
pub struct SignIns(Option<Arc<SignInsRead>>);

/// Runs one agent's sign-in status command, by the agent's name.
type AskSignIn = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

struct SignInsRead {
    names: Vec<&'static str>,
    ask: AskSignIn,
    said: Mutex<Vec<(&'static str, String)>>,
    /// Whether a look is under way, and when the last one ended.
    looking: Mutex<(bool, Option<Instant>)>,
}

impl SignIns {
    /// `ask` runs one agent's command and gives its answer in Lillignode's
    /// words. The first look begins at once.
    pub fn new(
        names: Vec<&'static str>,
        ask: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        let read =
            SignInsRead { names, ask: Box::new(ask), said: Mutex::default(), looking: Mutex::default() };
        let signs = SignIns(Some(Arc::new(read)));
        signs.look(true);
        signs
    }

    /// Keeps what an agent's status command said when it was asked outside
    /// these looks, so that the page shows it at once.
    pub fn heard(&self, name: &str, words: &str) {
        let Some(read) = &self.0 else { return };
        let Some(name) = read.names.iter().copied().find(|n| *n == name) else { return };
        if let Ok(mut said) = read.said.lock() {
            said.retain(|(n, _)| *n != name);
            said.push((name, words.to_string()));
        }
    }

    fn said(&self, name: &str) -> Option<String> {
        let said = self.0.as_ref()?.said.lock().ok()?;
        said.iter().find(|(n, _)| *n == name).map(|(_, words)| words.clone())
    }

    /// Asks again, in the background: every agent, or only those that said
    /// they are not signed in. One look at a time, `SIGN_IN_EVERY` apart.
    fn look(&self, all: bool) {
        let Some(read) = self.0.clone() else { return };
        let names: Vec<&'static str> = read
            .names
            .iter()
            .copied()
            .filter(|n| all || self.said(n).as_deref() == Some(crate::guide::NOT_SIGNED_IN))
            .collect();
        {
            let Ok(mut looking) = read.looking.lock() else { return };
            if names.is_empty() || looking.0 || looking.1.is_some_and(|at| at.elapsed() < SIGN_IN_EVERY) {
                return;
            }
            looking.0 = true;
        }
        let signs = self.clone();
        std::thread::spawn(move || {
            for name in names {
                // A command that gave no answer says nothing new: what was said last stands.
                let Some(words) = (read.ask)(name) else { continue };
                signs.heard(name, &words);
            }
            if let Ok(mut looking) = read.looking.lock() {
                *looking = (false, Some(Instant::now()));
            }
        });
    }
}

/// Opens the system's folder dialog: the folder chosen, None when closed
/// without one, or why there is no dialog.
pub type ChooseFolder = Arc<dyn Fn(Option<String>) -> Result<Option<String>, String> + Send + Sync>;

/// The person's projects as the page shows them. With no name: where new
/// projects go, the projects Lillignode's record knows, and why none can
/// be made, if none can. With a name: the folder a new project of that
/// name would make, whether it is there already, and why it cannot be
/// made, if it cannot. Nothing is made or written.
pub type Projects = Arc<dyn Fn(Option<&str>) -> serde_json::Value + Send + Sync>;

/// An agent's kind, as a person reads it, and its folder; and, to read one of
/// its files, that file's place in the list and its check. Read only.
pub type About = Arc<dyn Fn(&str, &Path, Option<(usize, &str)>) -> serde_json::Value + Send + Sync>;

/// The last answer about the agents' tool servers, and when it was read.
type LastRead = Option<(Instant, serde_json::Value)>;

/// Gives the agents' tool servers as the page shows them.
pub type Settings = Arc<dyn Fn() -> serde_json::Value + Send + Sync>;

impl From<Option<Typing>> for Ways {
    fn from(typing: Option<Typing>) -> Self {
        Ways {
            typing,
            hub: false,
            acting: None,
            adapter: None,
            starting: None,
            turning_off: None,
            react: false,
            notify: false,
            handing: None,
            seating: None,
            agents: None,
            setup: None,
            signing_in: None,
            sign_in: Default::default(),
            settings: None,
            connector: false,
            tell_sender: false,
            untied: None,
            projects_folder: None,
            choose_folder: None,
            projects: None,
            about: None,
            skills: None,
            phone: None,
            mods: None,
        }
    }
}

/// The token as each way of sending is shown it with the page's data:
/// for typing, and for acting. None for a way that is off.
type Tokens<'a> = (Option<&'a str>, Option<&'a str>);

/// One place among the requests being answered, given back when dropped:
/// however the answering ends, and if it never starts.
struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

const NEXT_HTML: &str = include_str!("next.html");
/// The page, in React: `web/` builds its two files into `web/dist/`, so cargo needs no Node. The
/// page before it (`"page_look": "next"`) stands beside it at `next`, where the page goes by itself
/// when this one cannot be drawn (`react-start.js`).
const REACT_HTML: &str = include_str!("react.html");
const REACT_START_JS: &str = include_str!("react-start.js");
/// What the browser's tab shows.
const ICON: &str = include_str!("../assets/lillignode-icon.svg");
const REACT_JS: &str = include_str!("../web/dist/react.js");
const REACT_CSS: &str = include_str!("../web/dist/react.css");
const HUB_HTML: &str = include_str!("hub.html");
const HUB_JS: &str = include_str!("hub.js");
const HUB_CSS: &str = include_str!("hub.css");
const NEXT_CSS: &str = include_str!("next.css");
// The lengths, curves, depths, type sizes and colours the page and the hub share.
const TOKENS_CSS: &str = include_str!("tokens.css");
const NEXT_JS: &str = include_str!("next.js");
const SIGNS_JS: &str = include_str!("signs.js");
/// The pixel gnome: a plain text sprite file (format `lillignode-sprite 2`; its size is in it),
/// drawn by the page in the theme's colours.
const NEXT_SPRITE: &str = include_str!("gnome-tile.txt");
/// The cabinet screen's smaller gnome, the same format; its size is in it too.
const NEXT_SPRITE_SCREEN: &str = include_str!("gnome-screen.txt");
/// The workshop scene for the start page: its stills (previews for now; finished ones replace them at
/// the same names) and the boxes they are laid out by.
const SCENE: [(&str, &str, &[u8]); 8] = [
    ("scene.json", "application/json", include_bytes!("../assets/scene/scene.json")),
    ("reach.webp", "image/webp", include_bytes!("../assets/scene/reach.webp")),
    ("on.webp", "image/webp", include_bytes!("../assets/scene/on.webp")),
    ("head-1.webp", "image/webp", include_bytes!("../assets/scene/head-1.webp")),
    ("head-2.webp", "image/webp", include_bytes!("../assets/scene/head-2.webp")),
    ("head-3.webp", "image/webp", include_bytes!("../assets/scene/head-3.webp")),
    ("head-4.webp", "image/webp", include_bytes!("../assets/scene/head-4.webp")),
    ("head-5.webp", "image/webp", include_bytes!("../assets/scene/head-5.webp")),
];

/// What the browser may do with the page: load its own style, script and
/// pictures, listen to its own address, and nothing else.
const POLICY: &str =
    "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'; \
                      base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The React page's: the same, and frames from this address, which hold
/// mods. No frame may be led anywhere else, so a mod cannot carry what it
/// was shown to another site in an address.
const REACT_POLICY: &str =
    "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'; \
                      frame-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The letters a word is made of: no 0, 1, l or o, which are easily
/// taken for each other.
const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// How many letters a word has. Five random bits each: 80 in all.
const WORD_LETTERS: usize = 16;

/// The file, in the folder Lillignode saves in, that keeps the word from
/// one start to the next.
pub const WORD_FILE: &str = "page-word";

fn is_a_word(text: &str) -> bool {
    text.len() == WORD_LETTERS && text.bytes().all(|b| LETTERS.contains(&b))
}

/// The word kept in `folder`: None if there is none, or what is there is
/// not a word, or others on this machine could read it. A word others
/// could read is no longer one only this user knows.
fn read_word(folder: &Path) -> Option<String> {
    let path = folder.join(WORD_FILE);
    if !private::is_private(&path) {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.trim().to_string()).filter(|word| is_a_word(word))
}

/// Keep `word` in `folder` for the next start, in a file only this user
/// can read. If it cannot be kept, the word kept before is taken away too,
/// so that an address meant to be gone does not come back with the next
/// start. Returns why it was not kept.
fn keep_word(folder: &Path, word: &str) -> Result<(), String> {
    let path = folder.join(WORD_FILE);
    let text = format!("{word}\n");
    let kept = std::fs::create_dir_all(folder).and_then(|()| private::write_whole(folder, WORD_FILE, &text));
    kept.map_err(|e| match std::fs::remove_file(&path) {
        Err(gone) if gone.kind() != std::io::ErrorKind::NotFound => {
            format!("{e}; and {} could not be removed, so delete it yourself", path.display())
        }
        _ => e.to_string(),
    })
}

/// The word to serve under: the one kept in `folder`, or a new one, kept
/// from now on, if none is. With it, why it is not kept, if it is not: it
/// then lasts until Lillignode closes.
fn kept_word(folder: Option<&Path>) -> (String, Option<String>) {
    let Some(folder) = folder else {
        return (new_word(), Some("Lillignode has nowhere to save".to_string()));
    };
    match read_word(folder) {
        Some(word) => (word, None),
        None => {
            let word = new_word();
            let not_kept = keep_word(folder, &word).err();
            (word, not_kept)
        }
    }
}

/// A new random word for the page's address, or for its mods' frames.
pub fn new_word() -> String {
    // A version 4 id is random but for its version (byte 6) and variant
    // (byte 8): these ten bytes are random throughout.
    let id = uuid::Uuid::new_v4();
    let b = id.as_bytes();
    let random: Vec<u8> = b[..6].iter().chain(&b[9..13]).copied().collect();
    let bits = random.iter().fold(0u128, |all, byte| all << 8 | u128::from(*byte));
    (0..WORD_LETTERS).map(|i| LETTERS[(bits >> (5 * i) & 31) as usize] as char).collect()
}

/// A page being served: where it listens, and the word in its address.
pub struct Served {
    pub address: SocketAddr,
    word: Arc<Mutex<String>>,
    /// Where the word is kept between starts.
    folder: Option<PathBuf>,
    /// Why the word is not kept for the next start, if it was meant to be
    /// and is not.
    pub word_not_kept: Option<String>,
    /// Whether the page was handed somewhere to pass typing on to. Then
    /// the word is new each start, on purpose, and kept nowhere.
    pub can_type: bool,
    /// Whether the page was handed somewhere to pass on what is done to a
    /// card. Then, too, the word is new each start and kept nowhere.
    pub can_act: bool,
    /// Whether the page was handed somewhere to pass on a team to start.
    pub can_start: bool,
    /// The token anything sent must carry, where the page may send.
    token: Option<Arc<Mutex<String>>>,
}

/// The word now. A thread that died holding it left it whole.
fn word_now(word: &Mutex<String>) -> String {
    word.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

impl Served {
    /// The address to give a person, word and all.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/{}/", self.address.port(), word_now(&self.word))
    }

    /// The page's port, and the word in its address whenever that is asked for.
    pub fn place(&self) -> crate::phone_door::PageAt {
        let (port, word) = (self.address.port(), self.word.clone());
        Arc::new(move || (port, word_now(&word)))
    }

    /// Make a new word and answer only under it from now on: the address
    /// before stops working at once, for pages already open too. The new
    /// word is kept for the next start; returns why, if it could not be.
    ///
    /// Where the page may type the word is kept nowhere, and the token goes
    /// with it: whoever had the old address has nothing left that works.
    pub fn change_word(&mut self) -> Option<String> {
        let word = new_word();
        self.word_not_kept = match (&self.folder, self.token.is_some()) {
            (_, true) => None,
            (Some(folder), false) => keep_word(folder, &word).err(),
            (None, false) => Some("Lillignode has nowhere to save".to_string()),
        };
        *self.word.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = word;
        if let Some(token) = &self.token {
            *token.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = new_token();
        }
        self.word_not_kept.clone()
    }
}

/// A new token for a Send to carry: 160 random bits.
fn new_token() -> String {
    format!("{}{}", new_word(), new_word())
}

/// What every request is answered with: the copies to read, the word, and,
/// where the page may send, where each kind of thing is passed on and the
/// token it must carry.
struct Serving {
    reader: Reader,
    port: u16,
    word: Arc<Mutex<String>>,
    typing: Option<Typing>,
    acting: Option<Acting>,
    /// There if and only if the page may send anything.
    token: Option<Arc<Mutex<String>>>,
    /// Where the Board's file is read: the folder Lillignode saves in.
    folder: Option<PathBuf>,
    /// The Board's adapter, where one keeps the Board.
    adapter: Option<crate::adapter::Link>,
    starting: Option<Starting>,
    turning_off: Option<TurningOff>,
    react: bool,
    notify: bool,
    handing: Option<Handing>,
    seating: Option<Handing>,
    agents: Option<FindAgents>,
    setup: Option<SettingUp>,
    signing_in: Option<SigningIn>,
    sign_in: SignIns,
    /// The agents' tool servers, and the last answer with when it was read.
    settings: Option<(Settings, Mutex<LastRead>)>,
    connector: bool,
    tell_sender: bool,
    untied: Option<&'static str>,
    projects_folder: Option<String>,
    choose_folder: Option<ChooseFolder>,
    projects: Option<Projects>,
    about: Option<About>,
    hub: bool,
    skills: Option<SkillDoor>,
    phone: Option<Phoning>,
    mods: Option<Arc<crate::mods::Mods>>,
    /// True while a folder dialog is open: one at a time.
    choosing: AtomicBool,
}

impl Serving {
    /// The token anything sent must carry now, where the page may send.
    fn token(&self) -> Option<String> {
        self.token.as_ref().map(|token| word_now(token))
    }

    /// The token as the page is shown it: under each way that is on.
    fn tokens<'a>(&self, token: Option<&'a str>) -> Tokens<'a> {
        (token.filter(|_| self.typing.is_some()), token.filter(|_| self.acting.is_some()))
    }
}

/// Listen on this machine's own address, and on Windows alone: no other
/// program, even one running as this user, may listen on the same port
/// and take the page's requests (`SO_EXCLUSIVEADDRUSE`). Elsewhere the
/// system already refuses a second listener there.
pub(crate) fn listen_alone(port: u16) -> std::io::Result<TcpListener> {
    #[cfg(windows)]
    {
        use std::os::windows::io::FromRawSocket;
        use windows_sys::Win32::Networking::WinSock as ws;
        let failed = || std::io::Error::from_raw_os_error(unsafe { ws::WSAGetLastError() });
        // Sockets are set up once for the program; std does the same, and
        // a second start is counted, not repeated.
        let mut data: ws::WSADATA = unsafe { std::mem::zeroed() };
        let started = unsafe { ws::WSAStartup(0x0202, &mut data) };
        if started != 0 {
            return Err(std::io::Error::from_raw_os_error(started));
        }
        let socket = unsafe {
            ws::WSASocketW(
                ws::AF_INET as i32,
                ws::SOCK_STREAM,
                ws::IPPROTO_TCP,
                std::ptr::null(),
                0,
                ws::WSA_FLAG_OVERLAPPED | ws::WSA_FLAG_NO_HANDLE_INHERIT,
            )
        };
        if socket == ws::INVALID_SOCKET {
            return Err(failed());
        }
        // Owned from here: closed if anything below fails.
        let listener = unsafe { TcpListener::from_raw_socket(socket as u64) };
        let yes: i32 = 1;
        let set = unsafe {
            ws::setsockopt(
                socket,
                ws::SOL_SOCKET,
                ws::SO_EXCLUSIVEADDRUSE,
                (&yes as *const i32).cast(),
                std::mem::size_of::<i32>() as i32,
            )
        };
        if set != 0 {
            return Err(failed());
        }
        let address = ws::SOCKADDR_IN {
            sin_family: ws::AF_INET,
            sin_port: port.to_be(),
            sin_addr: ws::IN_ADDR { S_un: ws::IN_ADDR_0 { S_addr: u32::from(Ipv4Addr::LOCALHOST).to_be() } },
            sin_zero: [0; 8],
        };
        let bound = unsafe {
            ws::bind(
                socket,
                (&address as *const ws::SOCKADDR_IN).cast(),
                std::mem::size_of::<ws::SOCKADDR_IN>() as i32,
            )
        };
        if bound != 0 || unsafe { ws::listen(socket, ws::SOMAXCONN as i32) } != 0 {
            return Err(failed());
        }
        Ok(listener)
    }
    #[cfg(not(windows))]
    {
        TcpListener::bind((Ipv4Addr::LOCALHOST, port))
    }
}

/// Start answering on this machine at `port` (0: any free port). With no
/// way to send (`ways`), the page is read only, under the word kept in
/// `folder`, or a new one kept there from now on. With any, the page may
/// pass on text for an agent or what was done to a card, and its word is
/// new each start and kept nowhere. Returns where, or why it could not be
/// started; then nothing is listening.
pub fn serve(
    reader: Reader,
    port: u16,
    folder: Option<&Path>,
    ways: impl Into<Ways>,
) -> Result<Served, String> {
    let Ways {
        typing,
        acting,
        adapter,
        starting,
        turning_off,
        react,
        notify,
        handing,
        seating,
        agents,
        setup,
        signing_in,
        sign_in,
        settings,
        connector,
        tell_sender,
        untied,
        projects_folder,
        choose_folder,
        projects,
        about,
        hub,
        skills,
        phone,
        mods,
    } = ways.into();
    let sends = typing.is_some()
        || acting.is_some()
        || starting.is_some()
        || turning_off.is_some()
        || signing_in.is_some()
        || handing.is_some();
    let listener = listen_alone(port).map_err(|e| e.to_string())?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    let (word, word_not_kept) = if sends { (new_word(), None) } else { kept_word(folder) };
    let word = Arc::new(Mutex::new(word));
    // The token is new each start and is never kept: it reaches a page only
    // with the data, which only a page under the word is given.
    let token = sends.then(|| Arc::new(Mutex::new(new_token())));
    let served = Served {
        address,
        word: word.clone(),
        folder: folder.map(Path::to_path_buf),
        word_not_kept,
        can_type: typing.is_some(),
        can_act: acting.is_some(),
        can_start: starting.is_some(),
        token: token.clone(),
    };
    if let Some(folder) = folder {
        crate::attached::clear_old(folder, SystemTime::now());
    }
    let serving = Arc::new(Serving {
        reader,
        port: address.port(),
        word,
        typing,
        acting,
        token,
        folder: folder.map(Path::to_path_buf),
        adapter,
        starting,
        turning_off,
        react,
        notify,
        handing,
        seating,
        agents,
        setup,
        signing_in,
        sign_in,
        settings: settings.map(|read| (read, Mutex::new(None))),
        connector,
        tell_sender,
        untied,
        projects_folder,
        choose_folder,
        projects,
        about,
        hub,
        skills,
        phone,
        mods,
        choosing: AtomicBool::new(false),
    });
    let open = Arc::new(AtomicUsize::new(0));
    let accept = move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Whatever stops connections being taken, do not spin on it.
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
            let place = Place(open.clone());
            if open.fetch_add(1, Ordering::SeqCst) >= MAX_OPEN {
                let _ = refuse(&stream, "503 Service Unavailable", "Too many pages are open. Close one.");
                continue;
            }
            let serving = serving.clone();
            let answer = move || {
                let _place = place;
                let _ = answer(&stream, &serving);
            };
            // If no thread can be started the place is given back with the
            // closure, and the connection closed.
            let _ = std::thread::Builder::new().name("page-request".into()).spawn(answer);
        }
    };
    std::thread::Builder::new().name("page".into()).spawn(accept).map_err(|e| e.to_string())?;
    Ok(served)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Get,
    /// Only where the page may type or act, and only from this page.
    Post,
}

struct Request {
    method: Method,
    path: String,
    query: String,
    /// What a browser has in front of the path: this machine's own address,
    /// or the one a phone is at.
    seen_at: String,
    /// What a `POST` carried. Empty for a `GET`.
    body: Vec<u8>,
}

/// Why a request is not answered, as a status line and a sentence.
type Refusal = (&'static str, String);

/// Reads from a connection until a time, and no later: each read may wait
/// only for what is left of it. So a request sent a byte at a time does
/// not hold a place for longer than `HEAD_WITHIN`, in all.
struct Until<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl std::io::Read for Until<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        (&mut &*self.stream).read(buf)
    }
}

/// Said to anything that is not a read where the page is read only.
const TAKES_NOTHING: &str = "This page is read only: it takes nothing.";

/// Read and check one request. Nothing is answered that fails a check.
/// `can_type`: the one request that is not a read is allowed, from this
/// page only.
///
/// A requester without `word` learns nothing from how it is refused about
/// whether the page may type: past the check of where it asks from, it is
/// told the same nothing as for any address without the word.
///
/// `in_box` says whether a word is one that a project's pages are read under.
/// Such a page has no address of its own, so what it reads of its own folder
/// comes from nowhere the browser can name. Knowing the word is then all
/// there is to know, and it gives those files and nothing else.
fn read_request(
    stream: &TcpStream,
    port: u16,
    can_type: bool,
    word: &str,
    in_box: impl Fn(&str) -> bool,
) -> Result<Request, Refusal> {
    let bad = |why: &str| ("400 Bad Request", why.to_string());
    let until = Until { stream, until: Instant::now() + HEAD_WITHIN };
    let mut all = BufReader::new(until);
    // No more than `MAX_HEAD` is read before the request's body, however
    // long a line claims to be.
    let mut head_left = MAX_HEAD as u64;
    let mut next_line = |line: &mut String| -> std::io::Result<usize> {
        let read = (&mut all).take(head_left).read_line(line)?;
        head_left -= read as u64;
        Ok(read)
    };
    let mut line = String::new();
    next_line(&mut line).map_err(|_| bad("The request could not be read."))?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Err(bad("The request could not be read."));
    };
    let (method, target) = (method.to_string(), target.to_string());
    let (mut host, mut origin, mut site, mut kind, mut length) = (None, None, None, None, None);
    let mut seen_at = None;
    loop {
        let mut line = String::new();
        match next_line(&mut line) {
            Ok(0) | Err(_) => return Err(bad("The request was cut short or too long.")),
            Ok(_) if !line.ends_with('\n') => return Err(bad("The request was cut short or too long.")),
            Ok(_) if line.trim().is_empty() => break,
            Ok(_) => {}
        }
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim().to_ascii_lowercase();
        // A header given twice is not chosen between: one of the two would
        // be the one a browser did not write.
        let once = |held: &mut Option<String>| match held.replace(value.clone()) {
            None => Ok(()),
            Some(_) => Err(bad("The request says one thing twice.")),
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => once(&mut host)?,
            "origin" => once(&mut origin)?,
            "sec-fetch-site" => once(&mut site)?,
            "content-type" => once(&mut kind)?,
            "content-length" => once(&mut length)?,
            name if name.eq_ignore_ascii_case(crate::phone_door::SEEN_AT) => once(&mut seen_at)?,
            // A body sent in pieces is not read: its length must be said.
            "transfer-encoding" => return Err(bad("The request could not be read.")),
            _ => {}
        }
    }
    // The address Lillignode shows, and for a page that only reads, this
    // machine's other name for itself too. A page that may type answers to
    // the one address only: `localhost` can lead a browser to another
    // program on this machine, and the word with it.
    let mut here = vec![format!("127.0.0.1:{port}")];
    if !can_type {
        here.push(format!("localhost:{port}"));
    }
    let elsewhere =
        || ("403 Forbidden", format!("This page answers only at http://127.0.0.1:{port}/… on this machine."));
    let Some(host) = host.filter(|host| here.contains(host)) else {
        return Err(elsewhere());
    };
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let given = path.strip_prefix('/').unwrap_or("").split('/').next().unwrap_or("");
    let has_word = same(given, word);
    let from_here = |origin: &String| *origin == format!("http://{host}");
    let mut body = Vec::new();
    let mut rest = || -> Result<Method, Refusal> {
        let method = match method.as_str() {
            "GET" => Method::Get,
            "POST" if can_type => Method::Post,
            _ if can_type => {
                return Err((
                    "405 Method Not Allowed",
                    "This page takes only what its own buttons send.".into(),
                ))
            }
            _ => return Err(("405 Method Not Allowed", TAKES_NOTHING.to_string())),
        };
        match method {
            Method::Get if origin.as_ref().is_none_or(|origin| origin == "null") && in_box(given) => {}
            Method::Get => {
                if origin
                    .as_ref()
                    .is_some_and(|origin| !here.iter().any(|h| *origin == format!("http://{h}")))
                {
                    return Err(elsewhere());
                }
                if site.as_ref().is_some_and(|site| site != "same-origin" && site != "none") {
                    return Err(elsewhere());
                }
            }
            // Something is being sent: the browser must say it comes from
            // this very page. A browser always says where a `POST` comes
            // from, so one that does not say is not this page's.
            Method::Post => {
                if !origin.as_ref().is_some_and(from_here) {
                    return Err(elsewhere());
                }
                if site.as_ref().is_some_and(|site| site != "same-origin") {
                    return Err(elsewhere());
                }
                // JSON, which a form or a link cannot send and another
                // site's script may not without asking first (and asking
                // is refused).
                let json = kind.as_deref().map(|kind| kind.split(';').next().unwrap_or("").trim());
                if json != Some("application/json") {
                    return Err((
                        "415 Unsupported Media Type",
                        "This page takes only what its own buttons send.".into(),
                    ));
                }
                let Some(length) = length.as_ref().and_then(|length| length.parse::<usize>().ok()) else {
                    return Err((
                        "411 Length Required",
                        "The request did not say how long it is.".to_string(),
                    ));
                };
                let file = has_word && (path.ends_with("/attach") || path.ends_with("/project-file"));
                if length > if file { MAX_FILE_BODY } else { MAX_BODY } {
                    return Err((
                        "413 Content Too Large",
                        "That is too much text to send at once.".to_string(),
                    ));
                }
                if (&mut all).take(length as u64).read_to_end(&mut body).is_err() || body.len() != length {
                    return Err(bad("The request was cut short or too long."));
                }
            }
        }
        Ok(method)
    };
    let method = rest().map_err(|refusal| match refusal {
        // Where it asks from is judged the same for everyone.
        (status, _) if has_word || status.starts_with("403") => refusal,
        _ => ("404 Not Found", NOTHING.to_string()),
    })?;
    let seen_at = seen_at.unwrap_or_else(|| format!("http://{host}"));
    Ok(Request { method, path: path.to_string(), query: query.to_string(), seen_at, body })
}

/// The value of `name` in a query such as `after=3&agent=2`, as a number.
fn number(query: &str, name: &str) -> Option<u64> {
    query.split('&').filter_map(|pair| pair.split_once('=')).find(|(n, _)| *n == name)?.1.parse().ok()
}

fn head(status: &str, kind: &str) -> String {
    head_under(POLICY, status, kind)
}

fn head_under(policy: &str, status: &str, kind: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Cross-Origin-Resource-Policy: same-origin\r\nCross-Origin-Opener-Policy: same-origin\r\n\
         Content-Security-Policy: {policy}\r\nX-DNS-Prefetch-Control: off\r\n\
         Connection: close\r\n"
    )
}

fn send(mut stream: &TcpStream, status: &str, kind: &str, body: &str) -> std::io::Result<()> {
    let head = head(status, kind);
    stream.write_all(format!("{head}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes())?;
    stream.flush()
}

/// A page with a policy of its own.
fn send_under(mut stream: &TcpStream, policy: &str, body: &str) -> std::io::Result<()> {
    let head = head_under(policy, "200 OK", "text/html; charset=utf-8");
    stream.write_all(format!("{head}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes())?;
    stream.flush()
}

/// A picture: its bytes as they are, said to be what they are (every head
/// already tells the browser not to guess).
fn send_bytes(mut stream: &TcpStream, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = head("200 OK", kind);
    stream.write_all(format!("{head}Content-Length: {}\r\n\r\n", body.len()).as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// A file from a project, for the closed box a mod shows it in. The page in
/// the box is a stranger to this one (`null`), and may read its own folder.
fn send_shown(mut stream: &TcpStream, file: &crate::stage::Shown) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Access-Control-Allow-Origin: null\r\nOrigin-Agent-Cluster: ?1\r\n\
         Content-Security-Policy: {}\r\nX-DNS-Prefetch-Control: off\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n",
        file.kind,
        file.policy,
        file.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&file.body)?;
    stream.flush()
}

fn refuse(stream: &TcpStream, status: &str, why: &str) -> std::io::Result<()> {
    send(stream, status, "text/plain; charset=utf-8", why)
}

/// Closes a connection whose request may not have been read to its end.
/// Closed with bytes still unread, the connection is reset, and the asker
/// can lose the answer already written. So: say nothing more, then read
/// and drop what is left, at most a little and for at most a moment.
pub(crate) fn close_unread(mut stream: &TcpStream) {
    const MOST: usize = 4 * MAX_BODY;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let (mut left, mut buf) = (MOST, [0u8; 8192]);
    while left > 0 {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

/// The part of `NOTHING` by which an open page knows that Lillignode is
/// running again under a new word (`next.js`).
#[cfg(test)]
const MOVED_ON: &str = "Lillignode shows its page's address";

/// Said to a request without the word. Nothing of the page, and no data.
const NOTHING: &str =
    "Nothing here. Lillignode shows its page's address, word and all, when it starts and in its \
                       status report.";

/// True when `given` is `wanted`, compared so that how long it takes says
/// nothing about how much of it was right.
pub(crate) fn same(given: &str, wanted: &str) -> bool {
    given.len() == wanted.len() && given.bytes().zip(wanted.bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}

/// The folders where an agent is open. A page can name no other.
fn open_folders(serving: &Serving) -> Vec<PathBuf> {
    let agents = serving.reader.latest().map(|(_, copy)| copy);
    let folders = agents.iter().flat_map(|copy| &copy.state.agents).map(|a| a.folder.clone());
    folders.collect::<std::collections::BTreeSet<_>>().into_iter().collect()
}

fn answer(stream: &TcpStream, serving: &Serving) -> std::io::Result<()> {
    // A browser that stops reading or never finishes asking does not hold
    // a place for ever.
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    // Everything is under the word: /<word>/ and what is beside it.
    let word = word_now(&serving.word);
    let in_box = |given: &str| serving.mods.as_ref().is_some_and(|mods| mods.shows_under(given));
    let request = match read_request(stream, serving.port, serving.token.is_some(), &word, in_box) {
        Ok(request) => request,
        Err((status, why)) => {
            let said = refuse(stream, status, &why);
            close_unread(stream);
            return said;
        }
    };
    let under = request.path.strip_prefix('/').unwrap_or("");
    let (given, rest) = under.split_once('/').map_or((under, None), |(given, rest)| (given, Some(rest)));
    // A mod's frame is read under a word of its own, which gives nothing else.
    if let (Some(mods), Some(id), Method::Get) = (&serving.mods, rest, request.method) {
        if same(given, mods.word()) {
            return match mods.document(id) {
                Some(document) => send_under(stream, crate::mods::POLICY, &document),
                None => refuse(stream, "404 Not Found", "There is no such mod."),
            };
        }
        // So are the pages of a project that a mod may show.
        if mods.shows_under(given) {
            let here = format!("{}/{given}/", request.seen_at);
            return match mods.page(given, id, &here, &open_folders(serving)) {
                Some(file) => send_shown(stream, &file),
                None => refuse(stream, "404 Not Found", "There is no such page."),
            };
        }
    }
    if !same(given, &word) {
        return refuse(stream, "404 Not Found", NOTHING);
    }
    let token = serving.token();
    let token = token.as_deref();
    if request.method == Method::Post {
        if let (Some(token), Some("off"), Some(turning_off)) = (token, rest, &serving.turning_off) {
            return take_turn_off(stream, &request.body, turning_off, token);
        }
        if let (Some(token), Some("start"), Some(starting)) = (token, rest, &serving.starting) {
            return take_started(stream, &request.body, starting, token);
        }
        if let (Some(token), Some("folder"), Some(_), Some(choose)) =
            (token, rest, &serving.starting, &serving.choose_folder)
        {
            return take_folder_asked(stream, &request.body, choose, &serving.choosing, token);
        }
        if let (Some(token), Some("folders"), Some(_)) = (token, rest, &serving.starting) {
            return take_folders_asked(stream, &request.body, token);
        }
        if let (Some(token), Some("project"), Some(_), Some(projects)) =
            (token, rest, &serving.starting, &serving.projects)
        {
            return take_project_asked(stream, &request.body, projects, token);
        }
        if let (Some(token), Some("setup"), Some(_), Some(setup)) =
            (token, rest, &serving.starting, &serving.setup)
        {
            return take_set_up(stream, &request.body, setup, token);
        }
        if let (Some(token), Some("phone"), Some(phone)) = (token, rest, &serving.phone) {
            return take_phone(stream, &request.body, phone, token, "");
        }
        if let (Some(token), Some("alerts"), Some(phone)) = (token, rest, &serving.phone) {
            return take_phone(stream, &request.body, phone, token, "alerts ");
        }
        if let (Some(token), Some("signin"), Some(signing_in)) = (token, rest, &serving.signing_in) {
            return take_sign_in(stream, &request.body, signing_in, token);
        }
        if let (Some(token), Some("handoff"), Some(handing)) = (token, rest, &serving.handing) {
            return take_handed(stream, &request.body, handing, token);
        }
        if let (Some(token), Some("seat"), Some(seating)) = (token, rest, &serving.seating) {
            return take_handed(stream, &request.body, seating, token);
        }
        if let (Some(token), Some("skill"), Some(door)) = (token, rest, &serving.skills) {
            return take_skill(stream, &request.body, &serving.reader, door, token);
        }
        if let (Some(token), Some("attach"), Some(_), Some(folder)) =
            (token, rest, &serving.typing, &serving.folder)
        {
            return take_attached(stream, &request.body, folder, token);
        }
        if let (Some(token), Some(to @ ("project-page" | "project-file")), Some(_), Some(folder)) =
            (token, rest, &serving.typing, &serving.folder)
        {
            let (body, reader) = (&request.body, &serving.reader);
            return match to {
                "project-page" => {
                    take_project(stream, body, reader, folder, token, serving.starting.is_some())
                }
                _ => take_project_file(stream, body, reader, folder, token),
            };
        }
        if let (Some(token), Some("mod"), Some(mods), Some(_)) = (token, rest, &serving.mods, &serving.typing)
        {
            // A phone reads the page at an address of its own (`phone_door.rs`).
            let from_phone = request.seen_at.starts_with("https://");
            return take_mod(stream, &request.body, mods, &open_folders(serving), from_phone, token);
        }
        if let (Some(token), Some("tabs"), true, Some(folder)) = (token, rest, serving.hub, &serving.folder) {
            return take_tabs(stream, &request.body, folder, token);
        }
        return match (token, rest, &serving.typing, &serving.acting) {
            (Some(token), Some("send"), Some(typing), _) => take_typed(stream, &request.body, typing, token),
            (Some(token), Some("act"), _, Some(acting)) => take_acted(stream, &request.body, acting, token),
            _ => refuse(stream, "404 Not Found", "There is nothing here."),
        };
    }
    let Some(rest) = rest else {
        // The word without the slash after it: the page's own files are
        // found beside it, so the address must end with one.
        let head = head("308 Permanent Redirect", "text/plain; charset=utf-8");
        return (&*stream)
            .write_all(format!("{head}Location: /{word}/\r\nContent-Length: 0\r\n\r\n").as_bytes());
    };
    let reader = &serving.reader;
    match rest {
        "" if serving.react => send_under(stream, REACT_POLICY, REACT_HTML),
        "mods" if serving.react => match &serving.mods {
            Some(mods) => send(stream, "200 OK", "application/json", &mods.list().to_string()),
            None => refuse(stream, "404 Not Found", "Lillignode was started without mods this time."),
        },
        // A mod's guide, for a page that may change nothing too.
        "mod" if serving.react => match &serving.mods {
            Some(mods) => {
                let id = request.query.strip_prefix("guide=").unwrap_or("");
                send(stream, "200 OK", "application/json", &mods.guide(id).to_string())
            }
            None => refuse(stream, "404 Not Found", "Lillignode was started without mods this time."),
        },
        // The numbers an agent or a script saved for a mod that is on.
        "feeds" if serving.react => match &serving.mods {
            Some(mods) => {
                send(stream, "200 OK", "application/json", &mods.feeds(&open_folders(serving)).to_string())
            }
            None => refuse(stream, "404 Not Found", "Lillignode was started without mods this time."),
        },
        "icon.svg" if serving.react => send(stream, "200 OK", "image/svg+xml", ICON),
        "react-start.js" if serving.react => {
            send(stream, "200 OK", "text/javascript; charset=utf-8", REACT_START_JS)
        }
        "react.js" if serving.react => send(stream, "200 OK", "text/javascript; charset=utf-8", REACT_JS),
        "react.css" if serving.react => send(stream, "200 OK", "text/css; charset=utf-8", REACT_CSS),
        "" | "next" => send(stream, "200 OK", "text/html; charset=utf-8", NEXT_HTML),
        "next.css" => send(stream, "200 OK", "text/css; charset=utf-8", NEXT_CSS),
        "next.js" => send(stream, "200 OK", "text/javascript; charset=utf-8", NEXT_JS),
        "tokens.css" => send(stream, "200 OK", "text/css; charset=utf-8", TOKENS_CSS),
        // The signs and shapes both the page and the hub draw with.
        "signs.js" => send(stream, "200 OK", "text/javascript; charset=utf-8", SIGNS_JS),
        "gnome-tile.txt" => send(stream, "200 OK", "text/plain; charset=utf-8", NEXT_SPRITE),
        scene if scene.starts_with("scene/") => {
            match SCENE.iter().find(|(name, _, _)| Some(*name) == scene.strip_prefix("scene/")) {
                Some((_, kind, bytes)) => send_bytes(stream, kind, bytes),
                None => refuse(stream, "404 Not Found", "There is no such file."),
            }
        }
        "gnome-screen.txt" => send(stream, "200 OK", "text/plain; charset=utf-8", NEXT_SPRITE_SCREEN),
        // The agent hub, only when the settings turn it on.
        "hub" if serving.hub => send(stream, "200 OK", "text/html; charset=utf-8", HUB_HTML),
        "hub.js" if serving.hub => send(stream, "200 OK", "text/javascript; charset=utf-8", HUB_JS),
        "hub.css" if serving.hub => send(stream, "200 OK", "text/css; charset=utf-8", HUB_CSS),
        "hub" => refuse(
            stream,
            "404 Not Found",
            "The hub is off in Lillignode's settings. Add \"hub\": true to turn it on.",
        ),
        "state" => {
            // A screen is copied only while a reader shows it: say so, and
            // give the engine a moment to publish a copy that has it.
            let agent = number(&request.query, "agent");
            let _showing = agent.map(|agent| reader.show(agent));
            let has_screen = |p: &Published| p.screens.iter().any(|(key, _)| Some(key.number()) == agent);
            let mut latest = reader.latest();
            let limit = Instant::now() + Duration::from_millis(500);
            while let (Some((count, published)), true) = (&latest, agent.is_some()) {
                if has_screen(published) || Instant::now() >= limit {
                    break;
                }
                match reader.newer_than(*count, Duration::from_millis(100)) {
                    Read::Copy(count, published) => latest = Some((count, published)),
                    Read::NothingNewer => {}
                    Read::Ended => break,
                }
            }
            let tokens = serving.tokens(token);
            state_once(stream, latest.map(|(_, published)| published), agent, &request.query, tokens, serving)
        }
        "stream" => stream_states(stream, serving, &word, &request.query),
        // An agent's About page: what it can call and the files it reads, read only.
        "about" => {
            let Some(about) = &serving.about else {
                return refuse(stream, "404 Not Found", "The About page is off in Lillignode's settings.");
            };
            let agent = number(&request.query, "agent");
            let found = reader.latest().and_then(|(_, published)| {
                published
                    .state
                    .agents
                    .iter()
                    .find(|a| Some(a.key.number()) == agent)
                    .map(|a| (a.kind_name, a.folder.clone()))
            });
            let Some((kind, folder)) = found else {
                return refuse(stream, "404 Not Found", "There is no such agent.");
            };
            // A file: by its place in the list, and the check the list gave it (letters and digits only).
            let check = request.query.split('&').find_map(|pair| pair.strip_prefix("check=")).unwrap_or("");
            let file = number(&request.query, "file")
                .filter(|_| {
                    !check.is_empty() && check.len() <= 32 && check.bytes().all(|b| b.is_ascii_hexdigit())
                })
                .map(|at| (at as usize, check));
            send(stream, "200 OK", "application/json", &about(kind, &folder, file).to_string())
        }
        // The order the person put the hub's tabs in.
        "tabs" if serving.hub => {
            let order = serving.folder.as_deref().map(crate::hub::tab_order).unwrap_or_default();
            send(stream, "200 OK", "application/json", &json!({ "order": order }).to_string())
        }
        // One of an agent's skills, opened to read: by the id the hub's list gave it.
        "skill" => {
            let Some(door) = &serving.skills else {
                return refuse(stream, "404 Not Found", "The hub is off in Lillignode's settings.");
            };
            let id = request.query.split('&').find_map(|pair| pair.strip_prefix("id=")).unwrap_or("");
            let ask = json!({ "do": "open", "id": id });
            match seat_of(reader, number(&request.query, "agent")) {
                Some((kind, folder)) => {
                    send(stream, "200 OK", "application/json", &door(kind, &folder, &ask).to_string())
                }
                None => refuse(stream, "404 Not Found", "There is no such agent."),
            }
        }
        // Setting an agent up: where it stands. Read only; acting is a POST.
        "setup" if serving.starting.is_some() && serving.setup.is_some() => {
            let agent = request
                .query
                .split('&')
                .find_map(|pair| pair.strip_prefix("agent="))
                .map(|a| a.replace("%20", " ").replace('+', " "))
                .unwrap_or_default();
            match serving.setup.as_ref().expect("checked")(&agent, "status") {
                Ok(v) => send(stream, "200 OK", "application/json", &v.to_string()),
                Err(why) => refuse(stream, "404 Not Found", &why),
            }
        }
        // Phone access: where setting it up stands. Read only; acting is a POST.
        "phone" if serving.phone.is_some() => {
            match (serving.phone.as_ref().expect("checked").ask)("status", "") {
                Ok(v) => send(stream, "200 OK", "application/json", &v.to_string()),
                Err(why) => refuse(stream, "404 Not Found", &why),
            }
        }
        // The saved teams, read again at each request, and, where the
        // settings allow starting one from here, the token a start carries.
        "teams" => {
            let shown = match crate::teams::read(serving.folder.as_deref()) {
                Ok(teams) => json!({
                    // Each agent as it runs: its program and options in
                    // full, and its folder's last part.
                    "teams": teams.iter().map(|t| json!({
                        "name": t.name,
                        "shown": crate::teams::digest(t),
                        "lead": t.lead,
                        "first_message": t.first_message,
                        "agents": t.agents.iter().map(|a| json!({
                            "label": a.label(),
                            "runs": a.runs(),
                            "model": crate::teams::model_in_args(&a.args),
                            "folder": a.folder.file_name().map(|f| f.to_string_lossy().to_string()),
                            "folder_path": a.folder.display().to_string(),
                            "helper_of": a.helper_of,
                            "instructions": a.instructions,
                        })).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "problem": null,
                }),
                Err(why) => json!({ "teams": [], "problem": why }),
            };
            let mut shown = shown;
            shown["starting"] = json!(serving.starting.as_ref().and(token));
            shown["turning_off"] = json!(serving.turning_off.as_ref().and(token));
            shown["signing_in"] = json!(serving.signing_in.as_ref().and(token));
            shown["phone"] = json!(serving.phone.as_ref().and(token));
            shown["connector"] = json!(serving.connector);
            // Lillignode's own connector tools, listed once on the ? page.
            shown["connector_tools"] = if serving.connector {
                json!(crate::connector::tool_list()
                    .iter()
                    .map(|(n, w)| json!({ "name": n, "what": w }))
                    .collect::<Vec<_>>())
            } else {
                json!([])
            };
            shown["tell_sender"] = json!(serving.tell_sender);
            shown["untied"] = json!(serving.untied);
            // Where new projects live, and whether Browse can open the system's folder dialog.
            shown["projects_folder"] = json!(serving.projects_folder);
            shown["browse"] = json!(serving.starting.is_some() && serving.choose_folder.is_some());
            shown["about"] = json!(serving.about.is_some());
            // The projects Lillignode's record knows, and where new ones go now.
            if let Some(projects) = &serving.projects {
                let known = projects(None);
                if let Some(home) = known.get("folder").filter(|f| f.is_string()) {
                    shown["projects_folder"] = home.clone();
                }
                shown["trust_new_folders"] = known.get("trust_new_folders").cloned().unwrap_or(json!(false));
                shown["projects"] = known;
            }
            // Looked for at each request; "again=1" (the set-up panel's Check
            // again) reads PATH again first, as a new terminal would get it.
            let again = request.query.split('&').any(|pair| pair == "again=1");
            let known = serving.agents.as_ref().map(|find| find(again)).unwrap_or_default();
            serving.sign_in.look(again);
            shown["agents"] = json!(known
                .iter()
                .map(|a| {
                    let said = serving.sign_in.said(a.name);
                    let stands = serving.signing_in.as_ref().and_then(|s| s(a.name, "status").ok());
                    let plan = said.as_deref().and_then(crate::guide::plan_named);
                    json!({ "name": a.name, "found": a.found, "sign_in": said, "plan": plan, "signing_in": stands,
                        "own_screen": crate::guide::own_screen_only(a.name),
                        "what": a.what, "install": a.install, "docs": a.docs })
                })
                .collect::<Vec<_>>());
            send(stream, "200 OK", "application/json", &shown.to_string())
        }
        // The tool servers each agent of the person's has, where the
        // settings allow it. Read when asked, at most once in five seconds:
        // reading runs the agents' own list commands.
        "settings" => match &serving.settings {
            None => refuse(
                stream,
                "404 Not Found",
                "Not shown: \"page_settings\" is off in Lillignode's settings.",
            ),
            Some((read, last)) => {
                // One read at a time: a press while one runs is told so, not queued.
                let mut last = match last.try_lock() {
                    Ok(last) => last,
                    // A read that failed part way does not lock Show for good.
                    Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => {
                        return refuse(stream, "409 Conflict", "Still reading; try again in a moment.");
                    }
                };
                let fresh = matches!(&*last, Some((at, _)) if at.elapsed() < Duration::from_secs(5));
                if !fresh {
                    let answer = read();
                    // Timed from when the read ended, so a slow read is not stale at once.
                    *last = Some((Instant::now(), answer));
                }
                let shown = last.as_ref().map(|(_, v)| v.to_string()).unwrap_or_default();
                send(stream, "200 OK", "application/json", &shown)
            }
        },
        // Read again at each request: the file is the user's to change.
        "board" => {
            let folder = serving.folder.as_deref();
            // If which cards were acted on cannot be read, the page is told
            // why, and offers no button: a card must not be acted on twice.
            let (mut waiting, acting_off) = match board::sent(folder) {
                Ok(waiting) => (waiting, None),
                Err(why) => (Vec::new(), Some(why)),
            };
            // Held by the adapter for their ten seconds: waiting too.
            if let Some(adapter) = &serving.adapter {
                waiting.extend(adapter.held());
            }
            let mut shown = match &serving.adapter {
                Some(adapter) => adapter.board().to_json(&waiting),
                None => board::read(folder).to_json(&waiting),
            };
            shown["acting_off"] = json!(acting_off);
            if let Some(adapter) = &serving.adapter {
                shown["adapter"] = adapter.to_json(SystemTime::now());
            }
            let shown = json!({ "board": shown });
            send(stream, "200 OK", "application/json", &shown.to_string())
        }
        _ => refuse(stream, "404 Not Found", "There is nothing here."),
    }
}

/// What the page's Send button sends, and nothing else: a line this does
/// not know is a request this page did not write.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendBody {
    token: String,
    run: String,
    agent: u64,
    text: String,
    agreed: bool,
    #[serde(default)]
    by_mod: bool,
    /// The button that presses Enter alone. Left out by an older page: no.
    #[serde(default)]
    enter: bool,
    /// Start again, for an agent that has stopped. Left out by an older page: no.
    #[serde(default)]
    again: bool,
    #[serde(default)]
    keys: String,
    #[serde(default)]
    answer: String,
    #[serde(default)]
    check: String,
    /// The model this agent starts on next time, kept by Lillignode.
    #[serde(default)]
    next_model: String,
    /// Start this agent again now on this model, continuing its
    /// conversation where its program can.
    #[serde(default)]
    switch_model: String,
}

/// Said to a Send whose token is not this start's. The page gets the token
/// with its data, so a page that is listening has the right one.
const STALE: &str = "This page is out of step with Lillignode, so nothing was sent. Reload the page and \
                     send it again.";

/// Said when a Send was passed on and no word came back in time.
const NO_ANSWER: &str = "Lillignode did not say what became of this, so it is not known whether it was \
                         sent. Look at the agent's terminal before sending it again.";

/// What the page's buttons on a card send, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActBody {
    token: String,
    card: String,
    action: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    undo: bool,
    /// What the page showed of the card: its title, and its
    /// recommendation if it had one.
    #[serde(default)]
    title: String,
    #[serde(default)]
    recommendation: Option<String>,
}

/// Something done to a card on this page: check its token, pass it on, and
/// say back what became of it. Nothing here decides whether it may be done.
fn take_acted(stream: &TcpStream, body: &[u8], acting: &Acting, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<ActBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let (answer, heard) = mpsc::channel();
    let acted = Acted {
        card: sent.card,
        action: sent.action,
        note: sent.note,
        undo: sent.undo,
        title: sent.title,
        recommendation: sent.recommendation,
        asked: Instant::now(),
        answer,
    };
    if !acting(acted) {
        return refuse(stream, "503 Service Unavailable", "Lillignode is closing. Nothing was sent.");
    }
    said_back(stream, &heard)
}

/// What the page's Start on a team sends, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartBody {
    token: String,
    run: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    shown: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    members: Vec<MemberBody>,
    #[serde(default)]
    beside: Option<u64>,
    #[serde(default)]
    helper: bool,
    #[serde(default)]
    instructions: String,
    #[serde(default)]
    join: bool,
    #[serde(default)]
    create: bool,
    #[serde(default)]
    project: String,
    #[serde(default)]
    setup: Option<SetupAsk>,
    #[serde(default)]
    projects_folder: String,
    #[serde(default)]
    trust_new_folders: Option<bool>,
    #[serde(default)]
    first_message: String,
}

/// What the page's New project form asks before Start: its token, and the
/// name typed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBody {
    token: String,
    #[serde(default)]
    name: String,
}

/// The New project form asks what a name would make: the folder, whether it
/// is there, and why it cannot be made, if it cannot. Nothing is made.
fn take_project_asked(
    stream: &TcpStream,
    body: &[u8],
    projects: &Projects,
    token: &str,
) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<ProjectBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let name: String = sent.name.chars().take(200).collect();
    send(stream, "200 OK", "application/json", &projects(Some(&name)).to_string())
}

/// What the page's Browse sends: its token, and the folder to look in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderBody {
    token: String,
    #[serde(default)]
    from: String,
}

/// The person pressed Browse: the system's folder dialog is opened, one at
/// a time, and the answer waits until it closes. The folder chosen, or
/// none, is said back; nothing is started.
fn take_folder_asked(
    stream: &TcpStream,
    body: &[u8],
    choose: &ChooseFolder,
    choosing: &AtomicBool,
    token: &str,
) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<FolderBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    if choosing.swap(true, Ordering::SeqCst) {
        let body = json!({ "outcome": "refused", "words": "The folder dialog is already open: look for it on your screen." });
        return send(stream, "200 OK", "application/json", &body.to_string());
    }
    let from = Some(sent.from.trim().to_string()).filter(|f| !f.is_empty());
    let chosen = choose(from);
    choosing.store(false, Ordering::SeqCst);
    // The dialog may have been open for minutes: the answer is written now, however long that was.
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let body = match chosen {
        Ok(Some(folder)) => json!({ "outcome": "sent", "folder": folder, "words": "" }),
        Ok(None) => json!({ "outcome": "refused", "words": "" }),
        Err(why) => {
            json!({ "outcome": "refused", "type_instead": true, "words": format!("{why} Type the folder's full path instead.") })
        }
    };
    send(stream, "200 OK", "application/json", &body.to_string())
}

/// The folders in one, by name: for a phone, which cannot see the system's
/// folder dialog. Reads names, and changes nothing.
fn take_folders_asked(stream: &TcpStream, body: &[u8], token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<FolderBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let answer = match crate::projects::inside(&sent.from) {
        Ok(found) => json!({
            "folder": found.folder.display().to_string(),
            "up": found.up.map(|up| up.display().to_string()),
            "folders": found.folders.iter().map(|n| json!({ "name": n, "path": found.folder.join(n).display().to_string() })).collect::<Vec<_>>(),
            "more": found.more,
        }),
        Err(why) => json!({ "problem": why }),
    };
    send(stream, "200 OK", "application/json", &answer.to_string())
}

/// Something done to a saved setup from the page: `save` the crew of the
/// agent `beside` under `name`; `remove` it (Undo); or `update` it: renamed
/// to `new_name`, keeping only the agents named in `keep`, with `lead` and
/// `first_message`. Names only, never a command.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct SetupAsk {
    pub action: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub new_name: String,
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    pub lead: String,
    #[serde(default)]
    pub first_message: bool,
}

/// One member of a new crew: its kind and its name. Never a command.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberBody {
    kind: String,
    name: String,
    /// The model picked for this launch. Left out by an older page: its default.
    #[serde(default)]
    model: String,
    /// Which agent of the saved team named beside `members` it is.
    #[serde(default)]
    saved: Option<usize>,
    /// Started so that the person's Duet can reach it, by its name here.
    #[serde(default)]
    duet: bool,
}

/// A team to start, from this page: check its token, pass it on, and say
/// back what became of it. Nothing here decides whether it may be started.
fn take_started(stream: &TcpStream, body: &[u8], starting: &Starting, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<StartBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let (answer, heard) = mpsc::channel();
    let started = Started {
        run: sent.run,
        name: sent.name,
        shown: sent.shown,
        folder: sent.folder,
        models: sent.members.iter().take(16).map(|m| m.model.clone()).collect(),
        duet: sent.members.iter().take(16).map(|m| m.duet).collect(),
        saved: sent.members.iter().take(16).map(|m| m.saved).collect(),
        members: sent.members.into_iter().take(16).map(|m| (m.kind, m.name)).collect(),
        beside: sent.beside,
        setup: sent.setup,
        helper: sent.helper,
        instructions: sent.instructions,
        join: sent.join,
        create: sent.create,
        project: sent.project,
        projects_folder: sent.projects_folder,
        trust_new_folders: sent.trust_new_folders,
        first_message: sent.first_message.chars().take(20_000).collect(),
        asked: Instant::now(),
        answer,
    };
    if !starting(started) {
        return refuse(stream, "503 Service Unavailable", "Lillignode is closing. Nothing was started.");
    }
    said_back(stream, &heard)
}

/// What the page sends to turn Lillignode off, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OffBody {
    token: String,
    run: String,
}

fn take_turn_off(stream: &TcpStream, body: &[u8], turn: &TurningOff, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<OffBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let (answer, heard) = mpsc::channel();
    if !turn(TurnOff { run: sent.run, asked: Instant::now(), answer }) {
        return refuse(stream, "503 Service Unavailable", "Lillignode is closing already.");
    }
    said_back(stream, &heard)
}

/// What the page sends to set an agent up or sign in to it, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupBody {
    token: String,
    agent: String,
    action: String,
}

fn take_set_up(stream: &TcpStream, body: &[u8], setup: &SettingUp, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<SetupBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    match setup(&sent.agent, &sent.action) {
        Ok(v) => send(stream, "200 OK", "application/json", &v.to_string()),
        Err(why) => refuse(stream, "400 Bad Request", &why),
    }
}

/// What the page sends for phone access, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhoneBody {
    token: String,
    action: String,
    #[serde(default)]
    value: String,
}

/// `about` goes before the action, so that a phone, which may ask about its
/// own alerts, reaches nothing else of phone access that way.
fn take_phone(
    stream: &TcpStream,
    body: &[u8],
    phone: &Phoning,
    token: &str,
    about: &str,
) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<PhoneBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    match (phone.ask)(&format!("{about}{}", sent.action), &sent.value) {
        Ok(v) => send(stream, "200 OK", "application/json", &v.to_string()),
        Err(why) => refuse(stream, "409 Conflict", &why),
    }
}

/// Signing in to an agent, asked with the same three things as setting one
/// up. Says back where the sign-in stands, or why nothing was started.
fn take_sign_in(stream: &TcpStream, body: &[u8], signing_in: &SigningIn, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<SetupBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    match signing_in(&sent.agent, &sent.action) {
        Ok(stands) => {
            send(stream, "200 OK", "application/json", &json!({ "signing_in": stands }).to_string())
        }
        Err(why) => refuse(stream, "409 Conflict", &why),
    }
}

/// What the page sends for a hand-off, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandoffBody {
    token: String,
    action: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    check: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    words: String,
    #[serde(default)]
    choice: Option<usize>,
}

/// A hand-off acted on from this page: check its token, pass it on, and
/// say back what became of it. Nothing here decides anything.
fn take_handed(stream: &TcpStream, body: &[u8], handing: &Handing, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<HandoffBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let (answer, heard) = mpsc::channel();
    let handed = Handed {
        action: sent.action,
        id: sent.id,
        check: sent.check,
        to: sent.to,
        from: sent.from,
        words: sent.words,
        choice: sent.choice,
        asked: Instant::now(),
        answer,
    };
    if !handing(handed) {
        return refuse(stream, "503 Service Unavailable", "Lillignode is closing. Nothing was sent.");
    }
    said_back(stream, &heard)
}

/// Wait to be told what became of something passed on, and say it back.
fn said_back(stream: &TcpStream, heard: &mpsc::Receiver<TypedAnswer>) -> std::io::Result<()> {
    match heard.recv_timeout(ANSWER_WITHIN) {
        Ok(TypedAnswer { outcome, words }) => {
            let outcome = match outcome {
                TypedOutcome::Sent => "sent",
                TypedOutcome::Ask => "ask",
                TypedOutcome::Refused => "refused",
            };
            let body = json!({ "outcome": outcome, "words": words });
            send(stream, "200 OK", "application/json", &body.to_string())
        }
        Err(_) => refuse(stream, "503 Service Unavailable", NO_ANSWER),
    }
}

/// An agent's kind and folder, as the newest copy of state has them.
fn seat_of(reader: &Reader, agent: Option<u64>) -> Option<(&'static str, PathBuf)> {
    reader.latest().and_then(|(_, published)| {
        published
            .state
            .agents
            .iter()
            .find(|a| Some(a.key.number()) == agent)
            .map(|a| (a.kind_name, a.folder.clone()))
    })
}

/// What the hub asks of a skill: the token, the agent it is shown under,
/// and what to do. Only what `skill_files` lists can be read or written.
fn take_skill(
    stream: &TcpStream,
    body: &[u8],
    reader: &Reader,
    door: &SkillDoor,
    token: &str,
) -> std::io::Result<()> {
    let Ok(ask) = serde_json::from_slice::<serde_json::Value>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(ask["token"].as_str().unwrap_or(""), token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    match seat_of(reader, ask["agent"].as_u64()) {
        Some((kind, folder)) => {
            send(stream, "200 OK", "application/json", &door(kind, &folder, &ask).to_string())
        }
        None => refuse(stream, "404 Not Found", "There is no such agent. Nothing was changed."),
    }
}

/// The hub's tabs, put in a new order by the person.
/// What the page asks of a mod: turning it on or off, starting a draft, getting one.
fn take_mod(
    stream: &TcpStream,
    body: &[u8],
    mods: &crate::mods::Mods,
    open: &[PathBuf],
    from_phone: bool,
    token: &str,
) -> std::io::Result<()> {
    let Ok(mut ask) = serde_json::from_slice::<Value>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(ask["token"].as_str().unwrap_or(""), token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    ask["from_phone"] = from_phone.into();
    send(stream, "200 OK", "application/json", &mods.act(&ask, open).to_string())
}

fn take_tabs(stream: &TcpStream, body: &[u8], folder: &Path, token: &str) -> std::io::Result<()> {
    #[derive(serde::Deserialize)]
    struct Tabs {
        token: String,
        order: Vec<String>,
    }
    let Ok(asked) = serde_json::from_slice::<Tabs>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&asked.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    match crate::hub::keep_tab_order(folder, &asked.order) {
        Ok(()) => send(stream, "200 OK", "application/json", "{}"),
        Err(why) => refuse(stream, "409 Conflict", &why),
    }
}

/// A Send from this page: check its token, pass it on, and say back what
/// became of it. Nothing here decides what is sent to whom.
fn take_typed(stream: &TcpStream, body: &[u8], typing: &Typing, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<SendBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let (answer, heard) = mpsc::channel();
    // Enter alone, keys, or an answer: each alone, with no text. One that
    // mixes them is not the page's own.
    let ways = [
        !sent.text.is_empty(),
        sent.enter,
        sent.again,
        !sent.keys.is_empty(),
        !sent.answer.is_empty(),
        !sent.next_model.is_empty(),
        !sent.switch_model.is_empty(),
    ];
    if ways.iter().filter(|w| **w).count() > 1 {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    }
    let typed = Typed {
        run: sent.run,
        agent: sent.agent,
        text: sent.text,
        agreed: sent.agreed,
        by_mod: sent.by_mod,
        enter: sent.enter,
        again: sent.again,
        keys: sent.keys,
        choose: sent.answer,
        check: sent.check,
        next_model: sent.next_model,
        switch_model: sent.switch_model,
        asked: Instant::now(),
        answer,
    };
    if !typing(typed) {
        return refuse(stream, "503 Service Unavailable", "Lillignode is closing. Nothing was sent.");
    }
    said_back(stream, &heard)
}

/// A file the user added to a message, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AttachBody {
    token: String,
    name: String,
    /// What is in it, as base64.
    bytes: String,
}

/// Keep a file the user added to a message, and say its path for the page to
/// put in that message. No agent hears of it until the message is sent.
fn take_attached(stream: &TcpStream, body: &[u8], folder: &Path, token: &str) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<AttachBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let Some(bytes) = crate::host::b64_decode(&sent.bytes) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    let body = match crate::attached::keep(folder, &sent.name, &bytes) {
        Ok(path) => json!({ "outcome": "sent", "words": "", "path": path }),
        Err(why) => {
            json!({ "outcome": "refused", "words": format!("It could not be kept on this computer: {why}.") })
        }
    };
    send(stream, "200 OK", "application/json", &body.to_string())
}

/// The project whose folder a page names: one with an agent open or in the
/// record of projects. No other folder is touched.
fn project_named(reader: &Reader, state: &Path, named: &str) -> Option<PathBuf> {
    let open = reader.latest().map(|(_, p)| p.state.agents.iter().map(|a| a.folder.clone()).collect());
    let known = crate::projects::read(Some(state)).into_iter().map(|k| k.folder);
    let mut all = Option::<Vec<PathBuf>>::unwrap_or_default(open).into_iter().chain(known);
    all.find(|f| crate::projects::same(f, Path::new(named)))
}

/// What the page's screen of one project sends, and nothing else: `open`
/// reads it, `save` keeps its name, its instructions and, if sent, its goal,
/// `team` its team size, `care` how much care its jobs are done with, and `note` changes the note that says `was` to
/// `words`, or takes it away when there are none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectPageBody {
    token: String,
    folder: String,
    action: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    instructions: String,
    #[serde(default)]
    goal: Option<String>,
    #[serde(default)]
    team: Option<usize>,
    #[serde(default)]
    care: String,
    #[serde(default)]
    rule: Option<usize>,
    #[serde(default)]
    was: String,
    #[serde(default)]
    words: String,
}

/// One project: its name, its goal, what its agents are told first, its team
/// size, the person's rules, its notes, and its files.
fn take_project(
    stream: &TcpStream,
    body: &[u8],
    reader: &Reader,
    state: &Path,
    token: &str,
    can_start: bool,
) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<ProjectPageBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let Some(folder) = project_named(reader, state, &sent.folder) else {
        return refuse(stream, "404 Not Found", "Lillignode knows no project in that folder.");
    };
    let became = |done: Result<(), String>| match done {
        Ok(()) => json!({ "outcome": "sent", "words": "Saved." }),
        Err(why) => json!({ "outcome": "refused", "words": why }),
    };
    let answer = match sent.action.as_str() {
        "save" => became(crate::projects::describe(
            state,
            &folder,
            &sent.name,
            &sent.instructions,
            sent.goal.as_deref(),
        )),
        "team" if !can_start => became(Err("This page cannot start agents.".into())),
        "team" => became(crate::projects::set_team_size(state, &folder, sent.team)),
        "care" => became(crate::projects::set_care(state, &folder, &sent.care)),
        "rule-remove" => became(crate::projects::change_rules(state, &folder, |rules| {
            let had = rules.rules.len();
            rules.rules.retain(|r| Some(r.number) != sent.rule);
            match rules.rules.len() < had {
                true => Ok(()),
                false => Err("That rule is not there any more. Open the project's page again.".into()),
            }
        })),
        "note" => became(
            crate::notes::change(state, &folder, &sent.was, &sent.words, SystemTime::now())
                .map_err(|why| format!("Not changed: {why}.")),
        ),
        "open" => {
            let known = crate::projects::read(Some(state));
            let kept = known.iter().find(|k| crate::projects::same(&k.folder, &folder));
            let (files, more, problem) = match crate::projects::files(&folder) {
                Ok((files, more)) => (files, more, None),
                Err(why) => (Vec::new(), 0, Some(why)),
            };
            let (notes, notes_problem) = match crate::notes::read(state, &folder) {
                Ok(notes) => (notes, None),
                Err(why) => (Vec::new(), Some(why)),
            };
            json!({
                "name": kept.and_then(|k| k.name.clone()),
                "goal": kept.and_then(|k| k.goal.clone()),
                "instructions": kept.and_then(|k| k.instructions.clone()),
                "team_size": kept.and_then(|k| k.team_size),
                "care": kept.map(|k| k.care).unwrap_or_default().slug(),
                "team_sizes": can_start.then(|| crate::projects::TEAM_SIZES.collect::<Vec<_>>()),
                "rules": kept.into_iter().flat_map(|k| &k.rules.rules).map(|r| json!({
                    "rule": r.number, "question": r.question, "about": r.about, "answer": r.answer, "at": r.at, "used": r.used,
                    "idle": r.idle(millis(SystemTime::now())),
                    "uses": r.uses.iter().rev().map(|u| json!({ "by": u.by, "at": u.at, "on": u.on })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "notes": notes.iter().map(|n| json!({
                    "words": n.words, "from": n.from, "at": n.at, "job": n.job,
                })).collect::<Vec<_>>(),
                "notes_problem": notes_problem,
                "files": files.iter().map(|(n, dir)| json!({ "name": n, "is_folder": dir })).collect::<Vec<_>>(),
                "more": more,
                "problem": problem,
            })
        }
        _ => return refuse(stream, "400 Bad Request", "The request could not be read."),
    };
    send(stream, "200 OK", "application/json", &answer.to_string())
}

/// A file the user adds to a project, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFileBody {
    token: String,
    folder: String,
    name: String,
    /// What is in it, as base64.
    bytes: String,
}

/// Puts a copy of a file in a project's folder, never over another.
fn take_project_file(
    stream: &TcpStream,
    body: &[u8],
    reader: &Reader,
    state: &Path,
    token: &str,
) -> std::io::Result<()> {
    let Ok(sent) = serde_json::from_slice::<ProjectFileBody>(body) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    if !same(&sent.token, token) {
        return refuse(stream, "403 Forbidden", STALE);
    }
    let Some(folder) = project_named(reader, state, &sent.folder) else {
        return refuse(stream, "404 Not Found", "Lillignode knows no project in that folder.");
    };
    let Some(bytes) = crate::host::b64_decode(&sent.bytes) else {
        return refuse(stream, "400 Bad Request", "The request could not be read.");
    };
    let answer = match crate::projects::add_file(&folder, &sent.name, &bytes) {
        Ok(()) => json!({ "outcome": "sent", "words": "" }),
        Err(why) => json!({ "outcome": "refused", "words": why }),
    };
    send(stream, "200 OK", "application/json", &answer.to_string())
}

/// The events to send to a reader that has read up to `after` in the run
/// it names: everything, if that was another run.
fn after_in(query: &str, published: &Published) -> u64 {
    match query.split('&').find_map(|pair| pair.strip_prefix("run=")) {
        Some(run) if run != published.state.run.to_string() => 0,
        _ => number(query, "after").unwrap_or(0),
    }
}

fn state_once(
    stream: &TcpStream,
    published: Option<Arc<Published>>,
    agent: Option<u64>,
    query: &str,
    tokens: Tokens,
    serving: &Serving,
) -> std::io::Result<()> {
    {
        match published {
            Some(published) => {
                let after = after_in(query, &published);
                let body = json!({
                    "at": millis(published.state.taken_at),
                    "state": state_json(&published, agent, after, tokens, serving),
                });
                send(stream, "200 OK", "application/json", &body.to_string())
            }
            None => refuse(stream, "503 Service Unavailable", "Lillignode has not said anything yet."),
        }
    }
}

/// Send each new state as it is published, for as long as the browser
/// listens. At least once a second something is sent, so a page can tell
/// silence from a quiet moment. One agent's screen is sent: `agent`.
///
/// It ends when the word in the page's address is changed: the page then
/// looks again, and finds that its address is gone.
fn stream_states(mut stream: &TcpStream, serving: &Serving, word: &str, query: &str) -> std::io::Result<()> {
    let reader = &serving.reader;
    // A stream ends when the word changes, and the token changes only with
    // the word: the one read here is right for as long as this runs.
    let token = serving.token();
    let tokens = serving.tokens(token.as_deref());
    let agent = number(query, "agent");
    // For as long as this page listens, its agent's screen is copied.
    let _showing = agent.map(|agent| reader.show(agent));
    let mut after = None;
    stream.write_all(format!("{}\r\n", head("200 OK", "text/event-stream")).as_bytes())?;
    let (mut count, mut sent) = (0, String::new());
    // The history last sent, and a copy whose newer history waits its turn.
    let (mut history_sent, mut waiting): (Option<(u64, Instant)>, Option<Arc<Published>>) = (None, None);
    loop {
        let mut read = reader.newer_than(count, Duration::from_secs(1));
        // Nothing newer, but a history held back is due now: that copy is sent again.
        if let (Read::NothingNewer, Some(held)) = (&read, &waiting) {
            if history_sent.is_some_and(|(_, at)| at.elapsed() >= HISTORY_EVERY) {
                read = Read::Copy(count, held.clone());
            }
        }
        if !same(word, &word_now(&serving.word)) {
            return stream.flush();
        }
        match read {
            Read::Copy(newer, published) => {
                count = newer;
                let at = millis(published.state.taken_at);
                let from = after.unwrap_or_else(|| after_in(query, &published));
                let mut state = state_json(&published, agent, from, tokens, serving);
                waiting =
                    hold_history(&mut state, &mut history_sent, Instant::now()).then(|| published.clone());
                after = Some(from.max(published.state.as_of));
                // Events are sent once. Apart from them, has anything
                // changed since the last state sent?
                let events = std::mem::replace(&mut state["events"], json!([]));
                let quiet = events.as_array().is_none_or(Vec::is_empty);
                let without_events = state.to_string();
                let same = without_events == sent;
                sent = without_events;
                state["events"] = events;
                // Nothing but the time has changed: say only the time.
                if same && quiet {
                    stream.write_all(format!("event: state\ndata: {{\"at\":{at}}}\n\n").as_bytes())?;
                } else {
                    let message = format!("event: state\ndata: {{\"at\":{at},\"state\":{state}}}\n\n");
                    stream.write_all(message.as_bytes())?;
                }
            }
            // Lillignode is there and has said nothing new: not a word from
            // it, so the page's count of silence runs on.
            Read::NothingNewer => stream.write_all(b": quiet\n\n")?,
            Read::Ended => {
                stream.write_all(b"event: ended\ndata: {}\n\n")?;
                return stream.flush();
            }
        }
        stream.flush()?;
    }
}

fn millis(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

/// The state as the page reads it: every agent, the screen of `agent`, and
/// the events numbered after `after`. Where the page may type, or act on
/// a card, the token what it sends must carry.
fn state_json(
    published: &Published,
    agent: Option<u64>,
    after: u64,
    tokens: Tokens,
    serving: &Serving,
) -> Value {
    let state = &published.state;
    let agents: Vec<Value> = state.agents.iter().map(|a| agent_json(a, state.front == Some(a.key))).collect();
    let screen = published
        .screens
        .iter()
        .find(|(key, _)| Some(key.number()) == agent)
        .map(|(key, screen)| screen_json(key.number(), screen));
    let events: Vec<Value> = published
        .events
        .iter()
        .filter(|e| e.number > after)
        .map(|e| json!({ "n": e.number, "what": e.what, "agent": e.agent.map(|a| a.number()), "label": e.label }))
        .collect();
    let mut whole = json!({
        "run": state.run.to_string(),
        "as_of": state.as_of,
        "agents": agents,
        "screen": screen,
        "events": events,
        // Events after `after` that are no longer kept.
        "missed": published.events_let_go.saturating_sub(after),
        "typing": tokens.0,
        "acting": tokens.1,
        // What each kind of agent can do: the page offers what its row says.
        "kinds": crate::abilities::table_json(crate::abilities::KINDS),
        // The agent hub's readings, when the hub is on.
        "hub": state.hub.as_ref().map(|h| {
            let mut hub = crate::hub::to_json(h);
            hub["cost_on"] = json!(state.cost_on);
            hub
        }),
        // Why every setting is at its default, when the settings file could not be used.
        "settings_problem": state.settings_problem,
        // A helper the settings name is said on the page too: it is sent
        // agents' screens.
        "helper": state.helper.as_ref().map(|(name, stopped)| json!({ "name": name, "stopped": stopped })),
        // The page may offer its reader a notification when an agent comes
        // to need them: only where the settings say so.
        "notify": serving.notify,
        // Whether phones are let in, and how many are in now.
        "phone": serving.phone.as_ref().map(|phone| (phone.visits)()).map(|(on, visits)| json!({ "on": on, "visits": visits })),
        "taken_at": millis(state.taken_at),
        // The hand-offs, where the settings allow them, with the token their
        // buttons must carry.
        "handoffs": state.handoffs.as_ref().map(|cards| json!({
            "token": tokens.0,
            "cards": cards.iter().map(handoff_json).collect::<Vec<_>>(),
            "crew": state.agents.iter().map(|a| json!({ "label": a.label, "lead": a.lead })).collect::<Vec<_>>(),
        })),
        // Each project's jobs, with their steps as its lead listed them, for the plan.
        "plans": state.plans.iter().map(plan_json).collect::<Vec<_>>(),
        // Claude Code's own background sessions, only where the settings
        // ask for them: as its list last said.
        "background": state.background.as_ref().map(background_json),
        // Crew talk, only where the settings turn it on: the bounds, and each
        // project's count and lines.
        "crew_talk": state.crew_bounds.map(|b| json!({
            "bounds": { "messages": b.messages, "turns": b.turns, "no_progress": b.no_progress },
            "talks": state.crew_talk.iter().flatten().map(|t| json!({
                "folder": t.folder_shown,
                "count": t.count,
                "limit": t.limit,
                "in_a_row": t.in_a_row.as_ref().map(|(a, z, n)| json!({ "a": a, "z": z, "n": n })),
                "quiet": t.quiet,
                "held": t.held,
                "tripped": t.tripped,
                "auto": t.auto,
                "earlier": t.earlier,
                "lines": t.lines.iter().map(|l| json!({
                    "card": l.card, "from": l.from, "to": l.to, "words": l.words, "at": millis(l.at), "held": l.held, "dropped": l.dropped,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })),
    });
    whole["bots"] = json!(state.bots.as_ref().map(|all| bots_json(all)));
    whole
}

/// One hand-off as the page reads it: the words whole, as they will be
/// typed.
fn handoff_json(h: &crate::snapshot::HandoffCopy) -> Value {
    use crate::handoff::CardState;
    let c = &h.card;
    json!({
        "id": c.id,
        "check": h.check,
        "from": c.from,
        "to": c.to,
        "to_label": h.to_label,
        "words": c.words,
        "state": c.state.slug(),
        "made_at": millis(c.made_at),
        "sent_at": match &c.state { CardState::Sent { at, .. } => Some(millis(*at)), _ => None },
        "sent_to": match &c.state {
            CardState::Sent { to_label, .. } | CardState::Sending { to_label } => Some(to_label.clone()),
            _ => None,
        },
        "why": match &c.state { CardState::NotSent(why) => Some(why.clone()), _ => None },
        // Held back by the person's unfinished line in that agent.
        "waiting_for": h.waiting_for,
        "asks": h.asks,
        "checklist": h.checklist,
        // What a card raised for the person carries besides its words, as Lillignode checked it.
        "extra": c.extra,
        // What the person answered on it, kept by Lillignode.
        "answer": c.answer,
        "openable": h.openable,
        // Whether an agent can be told what the person answers.
        "tied": h.tied,
        // Whether the answer may be kept as a rule, and what was answered before.
        "rule": h.rule.as_ref().map(|before| json!({ "before": before })),
    })
}

/// The bots with a seat in a project, and the kinds there are. What a bot's
/// connection is known by is never among it.
fn bots_json(all: &[crate::snapshot::BotCopy]) -> Value {
    let kinds = crate::bots::KINDS.iter().map(|k| json!({ "name": k.name, "starts": k.starts.join(" ") }));
    json!({ "all": all.iter().map(bot_json).collect::<Vec<_>>(), "kinds": kinds.collect::<Vec<_>>() })
}

/// One bot as the page reads it.
fn bot_json(b: &crate::snapshot::BotCopy) -> Value {
    json!({
        "id": b.bot.number.to_string(),
        "name": b.bot.name,
        "label": b.label,
        "kind": b.bot.kind,
        "folder_path": b.bot.folder.display().to_string(),
        "folder_shown": b.folder_shown,
        "under": b.bot.under,
        "stand": b.stand.slug(),
        "words": b.words(),
        "starts": b.starts,
        "trouble": b.trouble,
        "connected": b.bot.connected,
        "seen": b.bot.seen,
        "jobs": b.bot.jobs.iter().map(|j| json!({
            "id": j.id, "words": j.words, "from": j.from, "at": j.at, "given": j.given,
        })).collect::<Vec<_>>(),
        "reports": b.bot.reports.iter().map(|r| json!({
            "id": r.id, "job": r.job, "words": r.words, "at": r.at, "failed": r.failed, "pasted": r.pasted,
        })).collect::<Vec<_>>(),
    })
}

/// One job of a project's plan as the page reads it.
fn plan_json(p: &crate::steps::Job) -> Value {
    json!({
        "folder_path": p.folder.display().to_string(),
        "job": p.job,
        "title": p.title,
        "state": p.state().slug(),
        "by": p.by,
        "at": p.at,
        "steps": p.steps.iter().map(|s| json!({
            "words": s.words,
            "state": s.state.slug(),
            "handed": s.handed.iter().map(|h| json!({ "card": h.card, "to": h.to, "done": h.done, "record": h.record })).collect::<Vec<_>>(),
            "record": s.record,
            "pick": s.pick.as_ref().map(|k| json!({
                "agent": k.agent, "work": k.work, "because": k.because, "yours": k.yours, "prompt": k.prompt, "may_rule": k.yours && k.may_rule(),
            })),
        })).collect::<Vec<_>>(),
        "lines": p.lines.iter().map(|l| json!({
            "words": l.words,
            "yours": l.yours,
            "holds": l.holds(),
            "how": l.check.as_ref().map(|c| c.how.words()),
            "seen": l.check.as_ref().map(|c| c.seen.clone()),
            "by": l.check.as_ref().and_then(|c| c.by.clone()),
        })).collect::<Vec<_>>(),
        "look": look_json(p),
        "drafts": p.drafts.iter().filter(|d| d.waits()).map(|d| json!({
            "draft": d.number, "by": d.by, "files": d.files, "state": d.state, "clash": d.clash, "changed_by": d.changed_by,
        })).collect::<Vec<_>>(),
    })
}

/// A job's second look, with what the last one that answered found.
fn look_json(p: &crate::steps::Job) -> Value {
    let rounds = p.look.as_ref().map(|l| l.rounds.as_slice()).unwrap_or_default();
    let found = rounds.iter().rev().find_map(|r| r.found.as_ref());
    json!({
        "far": crate::second_look::far(p).slug(),
        "by": rounds.last().map(|r| r.by.clone()),
        "faults": found.map(|f| f.faults.iter().map(|x| json!({ "what": x.what, "shown": x.shown })).collect::<Vec<_>>()).unwrap_or_default(),
        "remarks": found.map(|f| f.remarks.clone()).unwrap_or_default(),
    })
}

/// Claude Code's background sessions as the page reads them: the words
/// are the engine's, the same as the sidebar's.
fn background_json(list: &crate::background::BgList) -> Value {
    use crate::background::BgState;
    json!({
        "read_at": list.read_at.map(millis),
        "unknown": list.unknown,
        "sessions": list.sessions.iter().map(|s| json!({
            "id": s.id,
            "title": s.title(),
            "folder": s.folder_name(),
            "state": s.state.slug(),
            "words": s.state.words(),
            "why": match &s.state { BgState::Unknown(why) => Some(why.clone()), _ => None },
        })).collect::<Vec<_>>(),
    })
}

/// One agent as the page reads it. The words for its status are the
/// engine's, the same as the terminal shows; ages are worked out by the
/// page from the two times.
fn agent_json(agent: &AgentCopy, front: bool) -> Value {
    let slug = match &agent.status {
        Some(AgentStatus::Starting) => "starting",
        Some(AgentStatus::Working | AgentStatus::WorkingQuiet(_)) => "working",
        Some(AgentStatus::NeedsYou(_)) => "needs-you",
        Some(AgentStatus::Done) => "done",
        Some(AgentStatus::Idle) => "idle",
        Some(AgentStatus::Error(_)) => "error",
        Some(AgentStatus::UsageLimit(_)) => "usage-limit",
        Some(AgentStatus::Unknown(_)) => "unknown",
        None => match &agent.program {
            Status::Running => "unknown",
            Status::Exited(_) => "exited",
            Status::NotStarted(_) => "not-started",
        },
    };
    let words = agent.status.as_ref().map_or_else(|| agent.program.text(), AgentStatus::text);
    let program_note = match &agent.program {
        Status::Running => None,
        Status::Exited(e) if !e.clean() && agent.kind_name == "OpenCode" => {
            Some(format!("Its program has ended with an error. {}", crate::abilities::NEEDS_OPENCODE_2))
        }
        Status::Exited(_) => Some("Its program has ended. This is its last screen.".to_string()),
        Status::NotStarted(why) => Some(format!("It was not started: {why}.")),
    };
    json!({
        "exited_clean": match &agent.program { Status::Exited(e) => Some(e.clean()), _ => None },
        "key": agent.key.number(),
        "name": agent.name,
        "folder": agent.folder_name,
        "folder_shown": agent.folder_shown,
        // In full, so the page can tell a folder typed another way is this project's.
        "folder_path": agent.folder.display().to_string(),
        "asked": agent.asked.iter().map(|(w, at)| json!({ "words": w, "at": millis(*at) })).collect::<Vec<_>>(),
        "held": agent.held,
        "task_waiting": agent.task_waiting,
        "label": agent.label,
        "kind": agent.kind.saved_word(),
        "kind_name": agent.kind_name,
        "vendor": agent.vendor,
        "model": agent.model.as_ref().map(|(m, _)| m.clone()),
        "model_from": agent.model.as_ref().map(|(_, f)| *f),
        "model_name": agent.model_name,
        "model_why": agent.model_why,
        "next_model": agent.next_model,
        "agent_version": agent.agent_version,
        "plan": agent.plan,
        "permission_mode": agent.permission_mode.as_ref().map(|(m, _)| m.clone()),
        "permission_mode_from": agent.permission_mode.as_ref().map(|(_, f)| *f),
        "from_home": agent.from_home,
        "question": agent.question,
        "catch_up": agent.catch_up.as_ref().map(|c| json!({ "needs": c.needs, "line": c.line })),
        "running": agent.is_running(),
        "front": front,
        "state": slug,
        "words": words,
        "needs_you": agent.needs_you.is_some(),
        "needs": agent.needs_you.flatten().map(|kind| kind.word()),
        "needs_you_since": agent.needs_you_since.map(millis),
        "reported_at": agent.reported_at.map(millis),
        // A helper's guess, while there is one: shown as a guess.
        "guess": agent.guess.map(|g| g.word()),
        // Since when the screen the guess is about has been still.
        "text_changed_at": agent.text_changed_at.map(millis),
        // When the agent said its usage limit resets, for the page to say
        // in the reader's own time; null when it did not say.
        "resets_at": match &agent.status {
            Some(AgentStatus::UsageLimit(Some(at))) => json!(at.saturating_mul(1000)),
            _ => Value::Null,
        },
        "program_note": program_note,
        // The one the user marked as the lead.
        "lead": agent.lead,
        "helper_of": agent.helper_of,
        "instructions": agent.instructions,
    })
}

fn tint_json(tint: Tint) -> Value {
    match tint {
        Tint::Default => Value::Null,
        Tint::Indexed(i) => json!(i),
        Tint::Rgb(r, g, b) => json!([r, g, b]),
    }
}

fn run_json(run: &Run) -> Value {
    let mut out = serde_json::Map::new();
    out.insert("t".into(), json!(run.text));
    let drawn = run.drawn;
    if drawn.fg != Tint::Default {
        out.insert("fg".into(), tint_json(drawn.fg));
    }
    if drawn.bg != Tint::Default {
        out.insert("bg".into(), tint_json(drawn.bg));
    }
    let marks = [("b", drawn.bold), ("d", drawn.dim), ("i", drawn.italic), ("u", drawn.underline)];
    for (name, on) in marks.into_iter().chain([("v", drawn.inverse)]) {
        if on {
            out.insert(name.into(), json!(1));
        }
    }
    Value::Object(out)
}

fn screen_json(key: u64, screen: &ScreenCopy) -> Value {
    let lines: Vec<Vec<Value>> =
        screen.lines.iter().map(|runs| runs.iter().map(run_json).collect()).collect();
    json!({
        "key": key,
        "rows": screen.rows,
        "cols": screen.cols,
        "lines": lines,
        "cursor": screen.cursor.map(|(row, col)| [row, col]),
        "scrolled_back": screen.scrolled_back,
        // The rows that scrolled off, for the page to scroll back through.
        "history_n": screen.history.as_ref().map(|(n, _)| *n),
        "history": screen.history.as_ref().map(|(_, rows)| {
            rows.iter().map(|runs| runs.iter().map(run_json).collect::<Vec<_>>()).collect::<Vec<_>>()
        }),
    })
}

/// How often a stream sends a screen's history anew while it keeps changing.
const HISTORY_EVERY: Duration = Duration::from_secs(1);

/// On a stream, a screen's history is sent only when it has changed since the
/// last sent, and at most once each `HISTORY_EVERY`; otherwise the copy says
/// the history last sent. Whether a newer one is still waiting.
fn hold_history(state: &mut Value, sent: &mut Option<(u64, Instant)>, now: Instant) -> bool {
    let Some(screen) = state.get_mut("screen").filter(|s| s.is_object()) else { return false };
    let Some(n) = screen["history_n"].as_u64() else { return false };
    match *sent {
        Some((last, _)) if last == n => {}
        Some((_, at)) if now.duration_since(at) < HISTORY_EVERY => {}
        _ => {
            *sent = Some((n, now));
            return false;
        }
    }
    // The page already has it, or a newer one waits its turn.
    let (last, _) = sent.expect("matched above");
    screen["history_n"] = json!(last);
    if let Some(map) = screen.as_object_mut() {
        map.remove("history");
    }
    last != n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page reads which answer a finished card got from the state, so its mark shows in any browser.
    #[test]
    fn a_cards_answer_is_in_the_state_the_page_reads() {
        let card = crate::handoff::Card {
            id: "r1".into(),
            from: Some("a".into()),
            to: "you".into(),
            words: "Done".into(),
            made_at: std::time::SystemTime::UNIX_EPOCH,
            state: crate::handoff::CardState::Dismissed,
            seat_key: None,
            seat_proof: None,
            extra: None,
            proposal: None,
            answer: Some("send-back".into()),
        };
        let copy = crate::snapshot::HandoffCopy {
            tied: true,
            check: card.check(),
            card,
            to_label: None,
            waiting_for: None,
            asks: None,
            checklist: None,
            rule: None,
            openable: None,
        };
        assert_eq!(handoff_json(&copy)["answer"], "send-back");
    }
    use crate::snapshot::{channel, EventCopy, Publisher, StateCopy};

    /// Windows: whether a socket that asks to share an address in use
    /// (`SO_REUSEADDR`) may listen on 127.0.0.1 at `port`.
    #[cfg(windows)]
    fn may_share(port: u16) -> bool {
        use std::os::windows::io::FromRawSocket;
        use windows_sys::Win32::Networking::WinSock as ws;
        unsafe {
            let socket =
                ws::WSASocketW(ws::AF_INET as i32, ws::SOCK_STREAM, ws::IPPROTO_TCP, std::ptr::null(), 0, 0);
            assert_ne!(socket, ws::INVALID_SOCKET);
            let _closed_after = TcpListener::from_raw_socket(socket as u64);
            let yes: i32 = 1;
            let set =
                ws::setsockopt(socket, ws::SOL_SOCKET, ws::SO_REUSEADDR, (&yes as *const i32).cast(), 4);
            assert_eq!(set, 0);
            let address = ws::SOCKADDR_IN {
                sin_family: ws::AF_INET,
                sin_port: port.to_be(),
                sin_addr: ws::IN_ADDR {
                    S_un: ws::IN_ADDR_0 { S_addr: u32::from(Ipv4Addr::LOCALHOST).to_be() },
                },
                sin_zero: [0; 8],
            };
            ws::bind(
                socket,
                (&address as *const ws::SOCKADDR_IN).cast(),
                std::mem::size_of::<ws::SOCKADDR_IN>() as i32,
            ) == 0
        }
    }

    #[test]
    fn the_pages_port_is_its_own_and_nothing_else_can_listen_there() {
        let page = listen_alone(0).unwrap();
        let port = page.local_addr().unwrap().port();
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_err(), "a plain listener is refused");
        #[cfg(windows)]
        {
            // Whether an ordinary listener can be shared so depends on the
            // version of Windows (a recent one refuses it too); the page's
            // must never be.
            let plain = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let _ = may_share(plain.local_addr().unwrap().port());
            assert!(!may_share(port), "the page's port cannot be shared");
        }
        // And it answers: a connection reaches it.
        let _client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        assert!(page.accept().is_ok());
    }

    #[test]
    fn background_sessions_reach_the_page_with_the_sidebars_words_and_why_when_unknown() {
        use crate::background::{read, BgList, Reading};
        let mut list = BgList::default();
        let one = r#"[{"kind":"background","id":"b2","name":"docs","cwd":"/w/site","state":"blocked","waitingFor":"input needed"}]"#;
        list.take(read(one.as_bytes()), SystemTime::UNIX_EPOCH + Duration::from_secs(5));
        let v = background_json(&list);
        assert_eq!(v["read_at"], 5000);
        assert_eq!(v["unknown"], Value::Null);
        assert_eq!(v["sessions"][0]["title"], "docs");
        assert_eq!(v["sessions"][0]["state"], "needs-you");
        assert_eq!(v["sessions"][0]["words"], "Needs you: input");
        assert_eq!(v["sessions"][0]["why"], Value::Null);
        list.take(Reading::Unknown("Claude Code did not answer in time".into()), SystemTime::UNIX_EPOCH);
        let v = background_json(&list);
        assert_eq!(v["unknown"], "Claude Code did not answer in time");
        assert_eq!(v["sessions"][0]["state"], "unknown");
        assert_eq!(v["sessions"][0]["why"], "Claude Code did not answer in time");
    }

    /// The history goes with a screen once, then again only when it changed,
    /// and no more than once a second; one held back is said to wait.
    #[test]
    fn a_stream_sends_a_screens_history_only_when_it_changed_and_not_too_often() {
        let screen = |n: u64| json!({ "screen": { "history_n": n, "history": [[{ "t": "old" }]] } });
        let (mut sent, start) = (None, Instant::now());
        let mut first = screen(1);
        assert!(!hold_history(&mut first, &mut sent, start));
        assert_eq!(first["screen"]["history"][0][0]["t"], "old", "the first is sent");
        let mut same = screen(1);
        assert!(!hold_history(&mut same, &mut sent, start + Duration::from_millis(100)));
        assert!(same["screen"].get("history").is_none(), "not sent twice");
        let mut soon = screen(2);
        assert!(hold_history(&mut soon, &mut sent, start + Duration::from_millis(200)), "a newer one waits");
        assert!(soon["screen"].get("history").is_none());
        assert_eq!(soon["screen"]["history_n"], 1, "the copy names the history the page has");
        let mut later = screen(2);
        assert!(!hold_history(&mut later, &mut sent, start + Duration::from_millis(1200)));
        assert_eq!(later["screen"]["history_n"], 2);
        assert!(later["screen"]["history"].is_array(), "sent once its turn comes");
        // No screen, or a screen without history: nothing to hold.
        assert!(!hold_history(&mut json!({ "screen": null }), &mut sent, start));
    }

    fn published(as_of: u64) -> Published {
        Published {
            state: StateCopy {
                run: 7,
                as_of,
                taken_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1000),
                agents: Vec::new(),
                front: None,
                shown_two: None,
                question: None,
                cost_on: false,
                cost_summary: crate::cost::Summary::new(),
                hub: None,
                settings_problem: None,
                helper: None,
                background: None,
                bots: None,
                plans: Vec::new(),
                handoffs: None,
                crew_talk: None,
                crew_bounds: None,
            },
            screens: Vec::new(),
            events: (1..=as_of)
                .map(|number| EventCopy { number, what: "exited", agent: None, label: Some("a (x)".into()) })
                .collect(),
            events_let_go: 0,
        }
    }

    /// A page being served, as a test reaches it: its address and word.
    #[derive(Clone, Copy)]
    struct At {
        address: SocketAddr,
        word: &'static str,
    }

    impl At {
        fn port(self) -> u16 {
            self.address.port()
        }
    }

    fn served() -> (Publisher, At) {
        let (publisher, reader) = channel();
        let served = serve(reader, 0, None, None).expect("a free port on this machine");
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        assert_eq!(served.url(), format!("http://127.0.0.1:{}/{word}/", served.address.port()));
        (publisher, At { address: served.address, word })
    }

    /// Send `request` as it is, and read everything that comes back until
    /// the page closes the connection.
    fn ask_raw(at: At, request: &str) -> String {
        let mut stream = TcpStream::connect(at.address).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    /// The same, with the word put before the path the request names, as
    /// the page's own requests have it.
    fn ask(at: At, request: &str) -> String {
        let (first, rest) = request.split_once("\r\n").unwrap_or((request, ""));
        let first = match first.split_once(" /") {
            Some((method, target)) => format!("{method} /{}/{target}", at.word),
            None => first.to_string(),
        };
        ask_raw(at, &format!("{first}\r\n{rest}"))
    }

    fn get(at: At, path: &str) -> String {
        ask(at, &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", at.port()))
    }

    #[test]
    fn without_the_word_a_request_gets_nothing_of_the_page_and_no_data() {
        let (publisher, at) = served();
        publisher.publish(published(1));
        let raw = |path: &str| {
            ask_raw(at, &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", at.port()))
        };
        let word = at.word;
        let mut wrong: Vec<u8> = word.bytes().collect();
        wrong[15] = if wrong[15] == b'a' { b'b' } else { b'a' };
        let wrong = String::from_utf8(wrong).unwrap();
        for path in [
            "/".to_string(),
            "/state".into(),
            "/stream".into(),
            "/next.js".into(),
            format!("/{wrong}/"),
            format!("/{wrong}/state"),
            format!("/{}/state", word.to_uppercase()),
            format!("/{word}x/state"),
            format!("/{}/state", &word[..15]),
            format!("/x/{word}/state"),
            "//state".into(),
        ] {
            let answer = raw(&path);
            assert!(answer.starts_with("HTTP/1.1 404"), "{path}: {answer}");
            let body = answer.split_once("\r\n\r\n").unwrap().1;
            assert_eq!(body, NOTHING, "{path}: the same few words, whatever was asked");
            assert!(!answer.contains(word), "{path}: the word is never said back");
        }
        // The page tells a new start from a lost one by these words: the
        // two must not drift apart.
        assert!(NOTHING.contains(MOVED_ON) && NEXT_JS.contains(MOVED_ON), "{MOVED_ON}");
        // With it, all of it.
        assert!(raw(&format!("/{word}/")).contains("<title>Lillignode</title>"));
        assert!(raw(&format!("/{word}/state")).contains("\"agents\""));
        // The word without the slash after it is sent on to it.
        let moved = raw(&format!("/{word}"));
        assert!(moved.starts_with("HTTP/1.1 308"), "{moved}");
        assert!(moved.contains(&format!("Location: /{word}/\r\n")), "{moved}");
    }

    #[test]
    fn a_request_sent_a_byte_at_a_time_is_dropped_when_its_time_is_up() {
        let (_publisher, at) = served();
        let began = std::time::Instant::now();
        let mut stream = TcpStream::connect(at.address).unwrap();
        // When the page lets go of the connection, by its 400 or by closing
        // it (on Windows, closing with bytes unread resets it, and the 400
        // may be lost): either way the reading here ends.
        let mut reading = stream.try_clone().unwrap();
        let ended = std::thread::spawn(move || {
            let mut answer = Vec::new();
            let _ = reading.read_to_end(&mut answer);
            began.elapsed()
        });
        // One byte every second, never ending its first line: each read
        // alone is well inside the five seconds a read may wait.
        for byte in b"GET /aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".iter() {
            if ended.is_finished() || stream.write_all(&[*byte]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let held = ended.join().unwrap();
        assert!(held <= HEAD_WITHIN + Duration::from_secs(3), "held for {held:?}");
        assert!(held >= HEAD_WITHIN - Duration::from_secs(1), "let go too soon, at {held:?}");
    }

    /// A page that may type, passing on to `typing`: where it is, and the
    /// token that came with its data.
    fn served_passing_to(typing: Typing) -> (Publisher, At, String) {
        let (publisher, reader) = channel();
        let served = serve(reader, 0, None, Some(typing)).expect("a free port on this machine");
        assert!(served.can_type);
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        // The token is in no page file: it comes only with the data.
        for path in ["/", "/next.js", "/next.css", "/signs.js"] {
            let file = get(at, path);
            assert!(file.starts_with("HTTP/1.1 200") && !file.contains("\"typing\":"), "{path}");
        }
        publisher.publish(published(1));
        let state = get(at, "/state");
        let body: Value = serde_json::from_str(state.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let token = body["state"]["typing"].as_str().expect("the token comes with the data").to_string();
        (publisher, at, token)
    }

    /// A page that may type. What it passes on arrives at the returned
    /// receiver, already answered with `outcome` and these words.
    fn served_typing(outcome: TypedOutcome) -> (Publisher, At, String, mpsc::Receiver<Typed>) {
        let (passed, arrived) = mpsc::channel();
        let passed = Mutex::new(passed);
        let typing: Typing = Arc::new(move |typed: Typed| {
            let _ = typed.answer.send(TypedAnswer { outcome, words: "What Lillignode said.".into() });
            passed.lock().unwrap().send(typed).is_ok()
        });
        let (publisher, at, token) = served_passing_to(typing);
        (publisher, at, token, arrived)
    }

    /// The headers this page's own Send carries.
    fn own(at: At) -> String {
        format!(
            "Origin: http://127.0.0.1:{}\r\nSec-Fetch-Site: same-origin\r\nContent-Type: application/json\r\n",
            at.port()
        )
    }

    fn post_to(at: At, path: &str, headers: &str, body: &str) -> String {
        let (port, length) = (at.port(), body.len());
        ask_raw(
            at,
            &format!(
                "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{headers}Content-Length: {length}\r\n\r\n{body}"
            ),
        )
    }

    fn post(at: At, headers: &str, body: &str) -> String {
        post_to(at, &format!("/{}/send", at.word), headers, body)
    }

    fn send_body(token: &str) -> String {
        json!({ "token": token, "run": "7", "agent": 2, "text": "do this\nthen that", "agreed": false })
            .to_string()
    }

    /// The hub's tabs: their order is kept beside the workspace, on the
    /// page's own token only, and there is nothing of it with the hub off.
    #[test]
    fn the_hubs_tabs_are_put_in_order_only_with_the_pages_token() {
        let folder = crate::Scratch::new("lillignode-page-tabs");
        let at_with = |hub: bool| {
            let (_p, reader) = channel();
            let typing: Typing = Arc::new(|_| true);
            let ways = Ways { hub, typing: Some(typing), ..Ways::default() };
            let served = serve(reader, 0, Some(&folder), ways).unwrap();
            let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
            let token = served.token.as_ref().unwrap().lock().unwrap().clone();
            (At { address: served.address, word }, token, served)
        };
        let (at, token, _on) = at_with(true);
        let put = |at: At, token: &str| {
            let body = json!({ "token": token, "order": ["Codex", "Claude Code"] }).to_string();
            post_to(at, &format!("/{}/tabs", at.word), &own(at), &body)
        };
        assert!(get(at, "/tabs").ends_with(r#"{"order":[]}"#));
        assert!(put(at, "not-it").starts_with("HTTP/1.1 403"));
        assert!(crate::hub::tab_order(&folder).is_empty());
        assert!(put(at, &token).starts_with("HTTP/1.1 200"));
        assert!(get(at, "/tabs").ends_with(r#"{"order":["Codex","Claude Code"]}"#));
        let (off, token, _off) = at_with(false);
        assert!(
            put(off, &token).starts_with("HTTP/1.1 404") && get(off, "/tabs").starts_with("HTTP/1.1 404")
        );
    }

    /// A file is kept only with this page's token, and only this address
    /// takes more than a message holds.
    #[test]
    fn a_file_added_to_a_message_is_kept_and_its_path_said() {
        let folder = crate::Scratch::new("lillignode-page-attach");
        let (_publisher, reader) = crate::snapshot::channel();
        let typing: Typing = Arc::new(|_| true);
        let ways = Ways { typing: Some(typing), ..Ways::default() };
        let served = serve(reader, 0, Some(&folder), ways).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let token = served.token.as_ref().unwrap().lock().unwrap().clone();
        let at = At { address: served.address, word };
        let put = |to: &str, token: &str, bytes: &str| {
            let body = json!({ "token": token, "name": "a b.png", "bytes": bytes }).to_string();
            post_to(at, &format!("/{word}/{to}"), &own(at), &body)
        };
        let kept = || std::fs::read_dir(folder.join(crate::attached::FOLDER)).map_or(0, |d| d.count());
        assert!(put("attach", "not-it", "aGk=").starts_with("HTTP/1.1 403"));
        assert!(put("attach", &token, "not base64!").starts_with("HTTP/1.1 400"));
        assert!(put("send", &token, &"A".repeat(MAX_BODY)).starts_with("HTTP/1.1 413"));
        assert_eq!(kept(), 0);
        let large = vec![7u8; 200_000];
        let answer = put("attach", &token, &crate::host::b64_encode(&large));
        let said: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(std::fs::read(said["path"].as_str().unwrap()).unwrap(), large);
        assert_eq!(kept(), 1);
    }

    /// A project's words and files are changed only with this page's token,
    /// and only in a folder that is a project's.
    #[test]
    fn a_projects_page_reaches_its_own_folder_and_no_other() {
        let folder = crate::Scratch::new("lillignode-page-project");
        let (shop, other) = (folder.join("shop"), folder.join("other"));
        std::fs::create_dir_all(&shop).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        crate::projects::note(Some(&folder), &shop).unwrap();
        let (_publisher, reader) = crate::snapshot::channel();
        let typing: Typing = Arc::new(|_| true);
        let ways = Ways { typing: Some(typing), ..Ways::default() };
        let served = serve(reader, 0, Some(&folder), ways).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let token = served.token.as_ref().unwrap().lock().unwrap().clone();
        let at = At { address: served.address, word };
        let ask = |to: &str, body: Value| post_to(at, &format!("/{word}/{to}"), &own(at), &body.to_string());
        let file = |token: &str, to: &Path, name: &str, bytes: &[u8]| {
            let bytes = crate::host::b64_encode(bytes);
            ask("project-file", json!({ "token": token, "folder": to, "name": name, "bytes": bytes }))
        };
        assert!(file("not-it", &shop, "a.md", b"a").starts_with("HTTP/1.1 403"));
        assert!(file(&token, &other, "a.md", b"a").starts_with("HTTP/1.1 404"));
        assert!(file(&token, &shop.join("..").join("other"), "a.md", b"a").starts_with("HTTP/1.1 404"));
        assert!(!shop.join("a.md").exists() && !other.join("a.md").exists());
        let large = vec![7u8; 200_000];
        assert!(file(&token, &shop, "a.md", &large).contains(r#""outcome":"sent""#));
        assert!(file(&token, &shop, "a.md", b"b").contains(r#""outcome":"refused""#));
        assert_eq!(std::fs::read(shop.join("a.md")).unwrap(), large);
        let save = json!({ "token": token, "folder": shop, "action": "save", "name": "Tea", "goal": "Sell tea", "instructions": "Be brief." });
        assert!(ask("project-page", save).contains(r#""outcome":"sent""#));
        let open = ask("project-page", json!({ "token": token, "folder": shop, "action": "open" }));
        let said: Value = serde_json::from_str(open.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!((&said["name"], &said["instructions"]), (&json!("Tea"), &json!("Be brief.")));
        assert_eq!(said["goal"], "Sell tea");
        assert_eq!(said["files"], json!([{ "name": "a.md", "is_folder": false }]));
    }

    #[test]
    fn a_page_that_is_read_only_takes_nothing_and_is_given_no_token() {
        let (publisher, at) = served();
        publisher.publish(published(1));
        let state = get(at, "/state");
        let body: Value = serde_json::from_str(state.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["state"]["typing"], Value::Null);
        // Even a Send made exactly as the page would make it.
        let answer = post(at, &own(at), &send_body("anything"));
        assert!(answer.starts_with("HTTP/1.1 405"), "{answer}");
        assert!(answer.ends_with(TAKES_NOTHING), "{answer}");
    }

    #[test]
    fn a_send_from_this_page_with_its_token_is_passed_on_and_what_came_of_it_said_back() {
        for (outcome, word) in
            [(TypedOutcome::Sent, "sent"), (TypedOutcome::Ask, "ask"), (TypedOutcome::Refused, "refused")]
        {
            let (_publisher, at, token, arrived) = served_typing(outcome);
            assert_eq!(token.len(), 2 * WORD_LETTERS, "160 random bits");
            assert_ne!(&token[..WORD_LETTERS], at.word, "not the word, nor made from it");
            let answer = post(at, &own(at), &send_body(&token));
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
            let said: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            assert_eq!(said, json!({ "outcome": word, "words": "What Lillignode said." }));
            // Passed on as it came: the page chose nothing about it.
            let typed = arrived.try_recv().expect("passed on");
            assert_eq!(
                (typed.run.as_str(), typed.agent, typed.text.as_str(), typed.agreed, typed.enter),
                ("7", 2, "do this\nthen that", false, false)
            );
            assert!(arrived.try_recv().is_err(), "once");
        }
    }

    /// A request refused before its body is read still gets its answer:
    /// closing with the body unread must not reset the connection first.
    #[test]
    fn a_refused_request_too_large_to_read_is_always_answered() {
        let (_publisher, at, _token, _arrived) = served_typing(TypedOutcome::Sent);
        let too_much = "x".repeat(MAX_BODY * 2);
        for round in 0..40 {
            let answer = post(at, &own(at), &too_much);
            assert!(answer.starts_with("HTTP/1.1 413"), "round {round}: {answer:?}");
        }
    }

    #[test]
    fn nothing_is_passed_on_for_a_send_that_is_not_this_pages_own() {
        let (_publisher, at, token, arrived) = served_typing(TypedOutcome::Sent);
        let port = at.port();
        let good = send_body(&token);
        let json = "Content-Type: application/json\r\n";
        let mine = format!("Origin: http://127.0.0.1:{port}\r\n");
        let cases: Vec<(&str, String, String, &str)> = vec![
            // Who is asking.
            ("no origin at all", json.to_string(), good.clone(), "403"),
            ("another site", format!("Origin: https://evil.example\r\n{json}"), good.clone(), "403"),
            (
                "another port on this machine",
                format!("Origin: http://127.0.0.1:1\r\n{json}"),
                good.clone(),
                "403",
            ),
            (
                "this machine by its other name",
                format!("Origin: http://localhost:{port}\r\n{json}"),
                good.clone(),
                "403",
            ),
            ("a page with no origin", format!("Origin: null\r\n{json}"), good.clone(), "403"),
            ("two origins", format!("{mine}Origin: https://evil.example\r\n{json}"), good.clone(), "400"),
            (
                "the browser says another site",
                format!("{mine}Sec-Fetch-Site: cross-site\r\n{json}"),
                good.clone(),
                "403",
            ),
            (
                "the browser says a sibling site",
                format!("{mine}Sec-Fetch-Site: same-site\r\n{json}"),
                good.clone(),
                "403",
            ),
            (
                "the browser says a typed address",
                format!("{mine}Sec-Fetch-Site: none\r\n{json}"),
                good.clone(),
                "403",
            ),
            // What a form or a link can send.
            (
                "a form",
                format!("{mine}Content-Type: application/x-www-form-urlencoded\r\n"),
                good.clone(),
                "415",
            ),
            ("plain text", format!("{mine}Content-Type: text/plain\r\n"), good.clone(), "415"),
            ("no kind said", mine.clone(), good.clone(), "415"),
            // The token.
            ("a wrong token", own(at), send_body(&token.to_uppercase()), "403"),
            ("the word for a token", own(at), send_body(at.word), "403"),
            ("an empty token", own(at), send_body(""), "403"),
            ("no token", own(at), r#"{"run":"7","agent":2,"text":"x","agreed":true}"#.to_string(), "400"),
            // A request this page did not write.
            ("a line the page never sends", own(at), good.replacen('{', r#"{"front":true,"#, 1), "400"),
            ("not json", own(at), "text=do+this".to_string(), "400"),
            ("too much", own(at), "x".repeat(MAX_BODY + 1), "413"),
        ];
        for (what, headers, body, status) in cases {
            let answer = post(at, &headers, &body);
            assert!(answer.starts_with(&format!("HTTP/1.1 {status}")), "{what}: {answer}");
            assert!(arrived.try_recv().is_err(), "{what}: passed on");
            assert!(!answer.contains(&token) && !answer.contains(at.word), "{what}: says a secret back");
        }
        // Without the word: the same nothing as any other request.
        for path in ["/send".to_string(), format!("/{}x/send", at.word), "/aaaaaaaaaaaaaaaa/send".to_string()]
        {
            let answer = post_to(at, &path, &own(at), &good);
            assert!(answer.starts_with("HTTP/1.1 404") && answer.ends_with(NOTHING), "{path}: {answer}");
        }
        // Under the word, only `send` takes anything.
        for path in ["state", "stream", "", "send/", "send/x"] {
            let answer = post_to(at, &format!("/{}/{path}", at.word), &own(at), &good);
            assert!(answer.starts_with("HTTP/1.1 404"), "{path}: {answer}");
        }
        // No link sends: a read of the same address passes nothing on,
        // whatever follows it.
        // Enter alone with text is not the page's own.
        let both =
            json!({ "token": token, "run": "7", "agent": 2, "text": "x", "agreed": false, "enter": true });
        assert!(post(at, &own(at), &both.to_string()).starts_with("HTTP/1.1 400"));
        assert!(arrived.try_recv().is_err(), "Enter with text: passed on");
        let link = format!("/send?token={token}&run=7&agent=2&text=x&agreed=true");
        assert!(get(at, &link).starts_with("HTTP/1.1 404"));
        // Nor any other way of asking.
        for method in ["PUT", "PATCH", "DELETE", "OPTIONS"] {
            let answer = ask_raw(
                at,
                &format!(
                    "{method} /{}/send HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{}Content-Length: {}\r\n\r\n{good}",
                    at.word,
                    own(at),
                    good.len()
                ),
            );
            assert!(answer.starts_with("HTTP/1.1 405"), "{method}: {answer}");
            assert!(!answer.to_ascii_lowercase().contains("access-control-allow"), "{method}: {answer}");
        }
        // A name some web site pointed at this machine.
        let rebound = format!(
            "POST /{}/send HTTP/1.1\r\nHost: evil.example:{port}\r\nOrigin: http://evil.example:{port}\r\n{json}\
             Content-Length: {}\r\n\r\n{good}",
            at.word,
            good.len()
        );
        assert!(ask_raw(at, &rebound).starts_with("HTTP/1.1 403"));
        // No length said, and a body sent in pieces.
        let unsized_ =
            format!("POST /{}/send HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{}\r\n{good}", at.word, own(at));
        assert!(ask_raw(at, &unsized_).starts_with("HTTP/1.1 411"));
        let chunked = format!(
            "POST /{}/send HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{}Transfer-Encoding: chunked\r\n\r\n",
            at.word,
            own(at)
        );
        assert!(ask_raw(at, &chunked).starts_with("HTTP/1.1 400"));
        assert!(arrived.try_recv().is_err(), "none of it was passed on");
        // And after all that, this page's own Send still is.
        assert!(post(at, &own(at), &good).starts_with("HTTP/1.1 200"));
        assert!(arrived.try_recv().is_ok());
    }

    #[test]
    fn the_board_is_read_from_its_file_under_the_word_and_nowhere_else() {
        let folder = scratch("board");
        let (_publisher, reader) = channel();
        let page = serve(reader, 0, Some(&folder), None).unwrap();
        let word: &'static str = Box::leak(word_now(&page.word).into_boxed_str());
        let at = At { address: page.address, word };
        let board = || {
            let answer = get(at, "/board");
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
            let body: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            body["board"].clone()
        };
        // No file: empty, and nothing wrong.
        assert_eq!((board()["empty"].as_bool(), board()["problem"].is_null()), (Some(true), true));
        // The file is read again at each request.
        std::fs::write(folder.join(board::FILE), include_str!("../examples/board-standin.json")).unwrap();
        let shown = board();
        assert!(shown["decide"][0]["sent"].is_null(), "{shown}");
        assert_eq!(shown["decide"].as_array().unwrap().len(), 4, "{shown}");
        // A card acted on says so, with what and when.
        let c1 = board::read(Some(&folder)).decide.into_iter().find(|c| c.id == "c1").unwrap();
        let seen = board::Seen { title: c1.title, recommendation: c1.recommendation };
        board::act(Some(&folder), "c1", "approve", "", &seen, SystemTime::now()).unwrap();
        let acted = board()["decide"].as_array().unwrap().iter().find(|c| c["id"] == "c1").cloned().unwrap();
        assert_eq!(acted["sent"]["action"], "approve", "{acted}");
        assert!(acted["sent"]["at"].is_u64());
        // The fire is the Hub's: the page is told, and offered nothing.
        let fire = board()["decide"].as_array().unwrap().iter().find(|c| c["id"] == "c2").cloned().unwrap();
        assert_eq!((fire["hub_only"].clone(), fire["actions"].clone()), (json!(true), json!([])), "{fire}");
        assert_eq!(shown["yours"].as_array().unwrap().len(), 2, "{shown}");
        assert_eq!(shown["know"].as_array().unwrap().len(), 2, "{shown}");
        // Which cards were acted on cannot be read: the page is told why,
        // and that nothing can be acted on.
        assert!(board()["acting_off"].is_null());
        std::fs::write(folder.join(board::SENT), "not what Lillignode wrote").unwrap();
        let off = board()["acting_off"].as_str().unwrap_or_default().to_string();
        assert!(off.ends_with("no card can be acted on from the page."), "{off}");
        std::fs::write(folder.join(board::FILE), "{").unwrap();
        assert!(board()["problem"]
            .as_str()
            .unwrap()
            .starts_with("The Board's file, board.json, was not read"));
        // Without the word: nothing, as for anything else.
        let raw = ask_raw(at, &format!("GET /board HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", at.port()));
        assert!(raw.starts_with("HTTP/1.1 404") && raw.ends_with(NOTHING), "{raw}");
        drop(page);
        // With no folder there is no file to read.
        let (_publisher, at) = served();
        assert!(get(at, "/board").contains("\"empty\":true"));
    }

    /// The hub's page is served only when the settings turn it on.
    #[test]
    fn the_hub_page_is_served_only_when_turned_on() {
        let at_with = |hub: bool| {
            let (_p, reader) = channel();
            let served = serve(reader, 0, None, Ways { hub, ..Ways::default() }).unwrap();
            let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
            let address = served.address;
            (served, At { address, word })
        };
        let (_off, off) = at_with(false);
        let answer = get(off, "/hub");
        assert!(answer.starts_with("HTTP/1.1 404") && answer.contains("\"hub\": true"), "{answer}");
        let (_on, on) = at_with(true);
        let answer = get(on, "/hub");
        assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("<h1>Your setup</h1>"), "{answer}");
        // Its script is a file of its own: the page's policy refuses a script written in the page.
        assert!(!answer.contains("<script>") && answer.contains("<script src=\"hub.js\">"), "{answer}");
        assert!(get(on, "/hub.js").contains("function seatRow"));
        assert!(get(on, "/hub.css").contains(".seat{"));
        assert!(get(off, "/hub.js").starts_with("HTTP/1.1 404"));
        assert!(get(off, "/hub.css").starts_with("HTTP/1.1 404"));
        // The signs it shares with the page come with it.
        assert!(answer.contains("<script src=\"signs.js\">") && get(on, "/signs.js").contains("LG_SIGNS"));
        // And the tokens both draw with, loaded before its own style sheet.
        assert!(
            matches!((answer.find("href=\"tokens.css\""), answer.find("href=\"hub.css\"")), (Some(t), Some(h)) if t < h),
            "{answer}"
        );
        assert!(get(on, "/tokens.css").contains("--d-enter:"));
    }

    /// Every time the page and the hub move by is a named token in tokens.css, so a length written by
    /// hand in a transition or an animation would drift from the rest. Zero is allowed: it means "at once".
    #[test]
    fn the_page_and_the_hub_move_only_by_the_shared_tokens() {
        for (file, css) in [("next.css", NEXT_CSS), ("hub.css", HUB_CSS)] {
            for (at, _) in css.match_indices("transition").chain(css.match_indices("animation")) {
                let rest = &css[at..];
                let Some(colon) = rest.find(':') else { continue };
                // Only a declaration: "transition:..." or "animation-delay:..."; not "@keyframes" names.
                if rest[..colon].contains(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                    continue;
                }
                let end = rest.find([';', '}']).unwrap_or(rest.len());
                let value = &rest[colon + 1..end];
                for word in value.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')) {
                    let number = word.strip_suffix("ms").or_else(|| word.strip_suffix('s'));
                    if let Some(Ok(n)) = number.map(str::parse::<f64>) {
                        assert!(n == 0.0, "{file} writes a time by hand: {}", &rest[..end]);
                    }
                }
            }
        }
    }

    #[test]
    fn the_page_is_served_with_its_files_and_the_old_ones_are_gone() {
        let (_publisher, at) = served();
        let page = get(at, "/");
        assert!(
            matches!((page.find("href=\"tokens.css\""), page.find("href=\"next.css\"")), (Some(t), Some(n)) if t < n),
            "{page}"
        );
        for file in ["next.js", "signs.js", "next.css", "tokens.css"] {
            assert!(
                page.contains(file) && get(at, &format!("/{file}")).starts_with("HTTP/1.1 200"),
                "{file}"
            );
        }
        for gone in ["page.js", "page.css", "look.css"] {
            assert!(get(at, &format!("/{gone}")).starts_with("HTTP/1.1 404"), "{gone}");
        }
        // The teams answer names the agents found, with nothing run.
        let teams = get(at, "/teams");
        assert!(teams.contains("\"agents\""), "{teams}");
    }

    #[test]
    fn the_react_look_has_the_next_look_beside_it_to_go_back_to() {
        let (_p, reader) = channel();
        let served = serve(reader, 0, None, Ways { react: true, ..Ways::default() }).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let page = get(at, "/");
        // Each file the page names is served.
        let files = ["tokens.css", "react.css", "react-start.js", "signs.js", "react.js"];
        for file in files {
            assert!(page.contains(&format!("\"{file}\"")), "{file}: {page}");
            assert!(get(at, &format!("/{file}")).starts_with("HTTP/1.1 200"), "{file}");
        }
        let next = get(at, "/next");
        assert!(next.contains("next.js") && !next.contains("react.js"), "{next}");
        assert!(get(at, "/next.js").starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn check_again_looks_for_the_agents_afresh_and_gives_what_the_set_up_panel_says() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let installed = Arc::new(AtomicBool::new(false));
        let read_again = Arc::new(AtomicUsize::new(0));
        let (i, r) = (installed.clone(), read_again.clone());
        let find: FindAgents = Arc::new(move |again| {
            if again {
                r.fetch_add(1, Ordering::SeqCst);
            }
            vec![KnownAgent {
                name: "Codex",
                found: i.load(Ordering::SeqCst),
                what: "OpenAI's coding agent.",
                install: &["install codex"],
                docs: "example.invalid/codex",
            }]
        });
        let (_p, reader) = channel();
        let served = serve(reader, 0, None, Ways { agents: Some(find), ..Ways::default() }).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let agents = |path: &str| {
            let body = get(at, path);
            let json: Value = serde_json::from_str(body.split("\r\n\r\n").nth(1).unwrap_or("")).unwrap();
            json["agents"][0].clone()
        };
        let first = agents("/teams");
        assert_eq!(first["found"], json!(false));
        assert_eq!(first["install"], json!(["install codex"]));
        assert_eq!(first["docs"], json!("example.invalid/codex"));
        assert_eq!(first["what"], json!("OpenAI's coding agent."));
        assert_eq!(read_again.load(Ordering::SeqCst), 0, "a plain read does not read PATH again");
        installed.store(true, Ordering::SeqCst);
        assert_eq!(agents("/teams?again=1")["found"], json!(true));
        assert_eq!(read_again.load(Ordering::SeqCst), 1);
    }

    /// Signing in outside Lillignode is seen by a page that asks again: the
    /// answer read at the start is not kept for good. An agent that is signed
    /// in is not asked over and over.
    #[test]
    fn a_sign_in_after_the_start_is_seen_without_a_restart() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let (signed_in, asked_claude) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let (s, c, failed_once) = (signed_in.clone(), asked_claude.clone(), AtomicBool::new(false));
        let signs = SignIns::new(vec!["Claude Code", "Codex", "Grok Build"], move |name| match name {
            "Claude Code" => {
                c.fetch_add(1, Ordering::SeqCst);
                Some("signed in with claude.ai".into())
            }
            "Codex" if s.load(Ordering::SeqCst) => {
                // The first time it is asked after that, its command gives no answer.
                failed_once.swap(true, Ordering::SeqCst).then(|| "signed in using ChatGPT".into())
            }
            "Codex" => Some("not signed in".into()),
            _ => None,
        });
        let find: FindAgents =
            Arc::new(|_| vec![KnownAgent { name: "Codex", found: true, what: "", install: &[], docs: "" }]);
        let (_p, reader) = channel();
        let served =
            serve(reader, 0, None, Ways { agents: Some(find), sign_in: signs, ..Ways::default() }).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let until = |words: &str| {
            let end = Instant::now() + Duration::from_secs(20);
            loop {
                let body = get(at, "/teams");
                let v: Value = serde_json::from_str(body.split("\r\n\r\n").nth(1).unwrap_or("")).unwrap();
                if v["agents"][0]["sign_in"] == json!(words) {
                    return;
                }
                assert!(Instant::now() < end, "never said {words:?}: {body}");
                std::thread::sleep(Duration::from_millis(100));
            }
        };
        until("not signed in");
        signed_in.store(true, Ordering::SeqCst);
        until("signed in using ChatGPT");
        assert_eq!(asked_claude.load(Ordering::SeqCst), 1, "signed in already: asked once");
    }

    /// Browse opens the folder dialog only for a page that may start crews,
    /// only with its token, one at a time, and says back what was chosen.
    #[test]
    fn browse_asks_for_a_folder_only_with_the_token_and_says_what_was_chosen() {
        let (_p, reader) = channel();
        let starting: Starting = Arc::new(|_: Started| false);
        let opened = Arc::new(AtomicUsize::new(0));
        let counted = opened.clone();
        let choose: ChooseFolder = Arc::new(move |from: Option<String>| {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(Some(format!("{}\\picked", from.unwrap_or_default())))
        });
        let served = serve(
            reader,
            0,
            None,
            Ways {
                starting: Some(starting),
                choose_folder: Some(choose),
                projects_folder: Some("~\\Documents\\Lillignode".into()),
                ..Ways::default()
            },
        )
        .unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let teams = get(at, "/teams");
        let teams: Value = serde_json::from_str(teams.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(teams["browse"], true);
        assert_eq!(teams["projects_folder"], "~\\Documents\\Lillignode");
        let token = teams["starting"].as_str().unwrap().to_string();
        let path = format!("/{word}/folder");
        let wrong = post_to(at, &path, &own(at), &json!({ "token": "nope", "from": "C:\\x" }).to_string());
        assert!(wrong.starts_with("HTTP/1.1 403"), "{wrong}");
        assert_eq!(opened.load(Ordering::SeqCst), 0, "no dialog without the token");
        let right = post_to(at, &path, &own(at), &json!({ "token": token, "from": "C:\\x" }).to_string());
        let said: Value = serde_json::from_str(right.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(
            (said["outcome"].as_str(), said["folder"].as_str()),
            (Some("sent"), Some("C:\\x\\picked"))
        );
        assert_eq!(opened.load(Ordering::SeqCst), 1);
        // A dialog that cannot be shown: said, and the page is told to offer typing instead.
        let (_q, reader) = channel();
        let starting: Starting = Arc::new(|_: Started| false);
        let unshown: ChooseFolder =
            Arc::new(|_| Err("The folder dialog could not be shown on this screen.".into()));
        let served = serve(
            reader,
            0,
            None,
            Ways { starting: Some(starting), choose_folder: Some(unshown), ..Ways::default() },
        )
        .unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let teams: Value = serde_json::from_str(get(at, "/teams").split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let token = teams["starting"].as_str().unwrap().to_string();
        let path = format!("/{word}/folder");
        let answer = post_to(at, &path, &own(at), &json!({ "token": token, "from": "" }).to_string());
        let said: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(said["outcome"], "refused");
        assert_eq!(said["type_instead"], true, "{said}");
        assert!(said["words"].as_str().unwrap().contains("could not be shown"), "{said}");
        // The folders in one, for a phone: with the token only.
        let path = format!("/{word}/folders");
        let ask = |token: &str| {
            post_to(
                at,
                &path,
                &own(at),
                &json!({ "token": token, "from": env!("CARGO_MANIFEST_DIR") }).to_string(),
            )
        };
        assert!(ask("nope").starts_with("HTTP/1.1 403"));
        let said: Value = serde_json::from_str(ask(&token).split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").display().to_string();
        assert!(said["folders"].as_array().unwrap().iter().any(|f| f["path"] == src), "{said}");
        // A page that may not start crews has no Browse at all.
        let (_p, reader) = channel();
        let choose: ChooseFolder = Arc::new(|_| Ok(None));
        let plain = serve(reader, 0, None, Ways { choose_folder: Some(choose), ..Ways::default() }).unwrap();
        let word: &'static str = Box::leak(word_now(&plain.word).into_boxed_str());
        let at = At { address: plain.address, word };
        let teams = get(at, "/teams");
        assert!(teams.contains("\"browse\":false"), "{teams}");
    }

    /// Setting an agent up from the page: nothing is asked without the token,
    /// a page that may not start has no setup at all, and what the closure
    /// refuses comes back as a plain refusal.
    #[test]
    fn setting_up_needs_the_token_and_a_page_that_may_start() {
        let (_p, reader) = channel();
        let starting: Starting = Arc::new(|_: Started| false);
        let asked = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
        let kept = asked.clone();
        let setup: SettingUp = Arc::new(move |agent: &str, action: &str| {
            kept.lock().unwrap().push((agent.to_string(), action.to_string()));
            if agent == "Nobody" {
                return Err("Nobody is not an agent Lillignode knows how to set up.".into());
            }
            Ok(json!({ "agent": agent, "state": "idle" }))
        });
        let served = serve(
            reader,
            0,
            None,
            Ways { starting: Some(starting), setup: Some(setup.clone()), ..Ways::default() },
        )
        .unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let teams: Value = serde_json::from_str(get(at, "/teams").split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let token = teams["starting"].as_str().unwrap().to_string();
        let path = format!("/{word}/setup");
        let wrong = post_to(
            at,
            &path,
            &own(at),
            &json!({ "token": "nope", "agent": "Codex", "action": "run" }).to_string(),
        );
        assert!(wrong.starts_with("HTTP/1.1 403"), "{wrong}");
        assert!(asked.lock().unwrap().is_empty(), "the wrong token asked nothing");
        let right = post_to(
            at,
            &path,
            &own(at),
            &json!({ "token": token, "agent": "Codex", "action": "run" }).to_string(),
        );
        assert!(right.starts_with("HTTP/1.1 200"), "{right}");
        let no = post_to(
            at,
            &path,
            &own(at),
            &json!({ "token": token, "agent": "Nobody", "action": "run" }).to_string(),
        );
        assert!(no.starts_with("HTTP/1.1 400") && no.contains("not an agent Lillignode knows"), "{no}");
        let read = get(at, "/setup?agent=Grok%20Build");
        assert!(read.contains("\"agent\":\"Grok Build\""), "{read}");
        // A page that may not start has no setup, token or not.
        let (_p, reader) = channel();
        let plain = serve(reader, 0, None, Ways { setup: Some(setup), ..Ways::default() }).unwrap();
        let word: &'static str = Box::leak(word_now(&plain.word).into_boxed_str());
        let at = At { address: plain.address, word };
        assert!(get(at, "/setup?agent=Codex").starts_with("HTTP/1.1 404"));
    }

    /// Signing in is started only with the page's token, only where the
    /// settings allow it, and the page is told where it stands and nothing
    /// of what the agent's command printed.
    #[test]
    fn signing_in_needs_the_token_and_its_own_setting() {
        let asked = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
        let kept = asked.clone();
        let signing_in: SigningIn = Arc::new(move |agent: &str, action: &str| {
            if action != "status" {
                kept.lock().unwrap().push((agent.to_string(), action.to_string()));
            }
            if agent == "Codex" {
                Ok("waiting")
            } else {
                Err(format!("{agent} is signed in already, so nothing was started."))
            }
        });
        let find: FindAgents =
            Arc::new(|_| vec![KnownAgent { name: "Codex", found: true, what: "", install: &[], docs: "" }]);
        let (_p, reader) = channel();
        let ways = Ways { signing_in: Some(signing_in), agents: Some(find.clone()), ..Ways::default() };
        let served = serve(reader, 0, None, ways).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let teams = |at| -> Value {
            serde_json::from_str(get(at, "/teams").split("\r\n\r\n").nth(1).unwrap()).unwrap()
        };
        let shown = teams(at);
        assert_eq!(shown["agents"][0]["signing_in"], "waiting");
        let token = shown["signing_in"].as_str().unwrap().to_string();
        let path = format!("/{word}/signin");
        let body = |token: &str, agent: &str| {
            json!({ "token": token, "agent": agent, "action": "start" }).to_string()
        };
        let wrong = post_to(at, &path, &own(at), &body("nope", "Codex"));
        assert!(wrong.starts_with("HTTP/1.1 403"), "{wrong}");
        // Another site's page, even with the token.
        let elsewhere = own(at).replace("http://127.0.0.1", "http://example.com");
        assert_ne!(elsewhere, own(at));
        let other = post_to(at, &path, &elsewhere, &body(&token, "Codex"));
        assert!(!other.starts_with("HTTP/1.1 200"), "{other}");
        assert!(get(at, "/signin").starts_with("HTTP/1.1 404"), "a link starts nothing");
        assert!(asked.lock().unwrap().is_empty(), "none of those was passed on");
        let right = post_to(at, &path, &own(at), &body(&token, "Codex"));
        assert!(
            right.starts_with("HTTP/1.1 200") && right.ends_with(r#"{"signing_in":"waiting"}"#),
            "{right}"
        );
        let no = post_to(at, &path, &own(at), &body(&token, "Claude Code"));
        assert!(no.starts_with("HTTP/1.1 409") && no.contains("signed in already"), "{no}");
        assert_eq!(asked.lock().unwrap().len(), 2);
        // With its setting off there is no such door, though the page may start agents.
        let (_p, reader) = channel();
        let starting: Starting = Arc::new(|_: Started| false);
        let ways = Ways { starting: Some(starting), agents: Some(find), ..Ways::default() };
        let served = serve(reader, 0, None, ways).unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let shown = teams(at);
        assert!(shown["signing_in"].is_null() && shown["agents"][0]["signing_in"].is_null());
        let token = shown["starting"].as_str().unwrap();
        let shut = post_to(at, &format!("/{word}/signin"), &own(at), &body(token, "Codex"));
        assert!(shut.starts_with("HTTP/1.1 404"), "{shut}");
    }

    /// The teams answer carries the projects, and a page that may start asks
    /// what a name would make only with its token; the name is cut short.
    #[test]
    fn the_projects_come_with_the_teams_and_a_name_is_checked_only_with_the_token() {
        let (_p, reader) = channel();
        let starting: Starting = Arc::new(|_: Started| false);
        let asked = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
        let kept = asked.clone();
        let projects: Projects = Arc::new(move |name: Option<&str>| {
            kept.lock().unwrap().push(name.map(str::to_string));
            match name {
                None => {
                    json!({ "folder": "C:\\Home", "problem": null, "known": [{ "folder": "C:\\Home\\a", "used_at": 5 }] })
                }
                Some(n) => json!({ "folder": format!("C:\\Home\\{n}"), "exists": false, "problem": null }),
            }
        });
        let served = serve(
            reader,
            0,
            None,
            Ways { starting: Some(starting), projects: Some(projects), ..Ways::default() },
        )
        .unwrap();
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        let teams = get(at, "/teams");
        let teams: Value = serde_json::from_str(teams.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(teams["projects"]["known"][0]["folder"], "C:\\Home\\a");
        assert_eq!(teams["projects_folder"], "C:\\Home", "the folder shown is the one in use now");
        let token = teams["starting"].as_str().unwrap().to_string();
        let path = format!("/{word}/project");
        let wrong = post_to(at, &path, &own(at), &json!({ "token": "nope", "name": "x" }).to_string());
        assert!(wrong.starts_with("HTTP/1.1 403"), "{wrong}");
        let long = "n".repeat(500);
        let right = post_to(at, &path, &own(at), &json!({ "token": token, "name": long }).to_string());
        assert!(right.starts_with("HTTP/1.1 200"), "{right}");
        let said: Value = serde_json::from_str(right.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(said["exists"], false);
        let asked = asked.lock().unwrap();
        assert_eq!(asked.iter().filter(|a| a.is_some()).count(), 1, "the wrong token asked nothing");
        assert_eq!(asked.iter().flatten().next().unwrap().chars().count(), 200);
        // A page that may not start has no such question.
        let (_p, reader) = channel();
        let projects: Projects = Arc::new(|_| json!({}));
        let plain = serve(reader, 0, None, Ways { projects: Some(projects), ..Ways::default() }).unwrap();
        let word: &'static str = Box::leak(word_now(&plain.word).into_boxed_str());
        let at = At { address: plain.address, word };
        let refused = post_to(
            at,
            &format!("/{word}/project"),
            &own(at),
            &json!({ "token": "x", "name": "a" }).to_string(),
        );
        assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
    }

    #[test]
    fn a_page_that_may_start_teams_keeps_a_new_word_nowhere_either() {
        let folder = scratch("starting-word");
        let (_p, reader) = channel();
        let reading = serve(reader, 0, Some(&folder), None::<Typing>).unwrap();
        let kept = word_now(&reading.word);
        let (_p, reader) = channel();
        let starting: Starting = Arc::new(|_: Started| false);
        let mut one =
            serve(reader, 0, Some(&folder), Ways { starting: Some(starting), ..Ways::default() }).unwrap();
        let first = word_now(&one.word);
        assert_ne!(first, kept, "new each start");
        assert_eq!(one.change_word(), None);
        assert_ne!(word_now(&one.word), first);
        assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()), "the new word was not written");
        // Nor does one that may only hand off, or only turn Lillignode off.
        let handing: Handing = Arc::new(|_: Handed| false);
        let turning_off: TurningOff = Arc::new(|_: TurnOff| false);
        for ways in [
            Ways { handing: Some(handing), ..Ways::default() },
            Ways { turning_off: Some(turning_off), ..Ways::default() },
        ] {
            let (_p, reader) = channel();
            let mut one = serve(reader, 0, Some(&folder), ways).unwrap();
            one.change_word();
            assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()), "the new word was not written");
        }
    }

    #[test]
    fn a_page_that_may_type_has_a_word_that_is_new_each_start_and_kept_nowhere() {
        let folder = scratch("typing-word");
        let start = |typing: bool| {
            let (publisher, reader) = channel();
            let typing: Option<Typing> = typing.then(|| Arc::new(|_: Typed| false) as Typing);
            (publisher, serve(reader, 0, Some(&folder), typing).unwrap())
        };
        // Read only first: a word is kept.
        let (_p, reading) = start(false);
        let kept = word_now(&reading.word);
        assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()));
        // With typing: another word each start, and the kept one is neither
        // used nor changed.
        let (_p, one) = start(true);
        let (_p, two) = start(true);
        let (first, second) = (word_now(&one.word), word_now(&two.word));
        assert!(first != kept && second != kept && first != second, "{kept} {first} {second}");
        assert_eq!(one.word_not_kept, None, "not kept on purpose, so nothing to report");
        assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()));
        // A new word when asked: still nothing written, and a new token.
        let mut one = one;
        let before = word_now(one.token.as_ref().unwrap());
        assert_eq!(one.change_word(), None);
        assert_ne!(word_now(&one.word), first);
        assert_ne!(word_now(one.token.as_ref().unwrap()), before, "the token goes with the word");
        assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()));
        // Read only again: the bookmark still works.
        let (_p, reading) = start(false);
        assert_eq!(word_now(&reading.word), kept);
    }

    #[test]
    fn the_token_from_before_a_new_word_sends_nothing() {
        let (passed, arrived) = mpsc::channel();
        let passed = Mutex::new(passed);
        let typing: Typing = Arc::new(move |typed: Typed| {
            let _ = typed.answer.send(TypedAnswer { outcome: TypedOutcome::Sent, words: "Sent.".into() });
            passed.lock().unwrap().send(typed).is_ok()
        });
        let (publisher, reader) = channel();
        let mut served = serve(reader, 0, None, Some(typing)).unwrap();
        publisher.publish(published(1));
        let token_at = |served: &Served| {
            let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
            let at = At { address: served.address, word };
            let state = get(at, "/state");
            let body: Value = serde_json::from_str(state.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            (at, body["state"]["typing"].as_str().unwrap().to_string())
        };
        let (old_at, old_token) = token_at(&served);
        served.change_word();
        let (new_at, new_token) = token_at(&served);
        assert_ne!(old_token, new_token);
        // Old word: nothing. New word with the old token: refused.
        assert!(post(old_at, &own(old_at), &send_body(&old_token)).starts_with("HTTP/1.1 404"));
        let stale = post(new_at, &own(new_at), &send_body(&old_token));
        assert!(stale.starts_with("HTTP/1.1 403") && stale.ends_with(STALE), "{stale}");
        assert!(arrived.try_recv().is_err());
        assert!(post(new_at, &own(new_at), &send_body(&new_token)).starts_with("HTTP/1.1 200"));
        assert!(arrived.try_recv().is_ok());
    }

    #[test]
    fn a_page_that_may_type_answers_to_one_address_and_tells_nobody_without_the_word_that_it_may() {
        let (_publisher, at, token, arrived) = served_typing(TypedOutcome::Sent);
        let port = at.port();
        // This machine's other name: refused for reading and for sending.
        let named = format!("GET /{}/state HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n", at.word);
        assert!(ask_raw(at, &named).starts_with("HTTP/1.1 403"));
        let good = send_body(&token);
        let named = format!(
            "POST /{}/send HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: http://localhost:{port}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{good}",
            at.word,
            good.len()
        );
        assert!(ask_raw(at, &named).starts_with("HTTP/1.1 403"));
        assert!(arrived.try_recv().is_err());
        // Without the word, every way of asking that a read-only page and a
        // typing page would refuse differently gets the same nothing.
        let (_reading, read_only) = served();
        for page in [at, read_only] {
            let port = page.port();
            let host = format!("Host: 127.0.0.1:{port}\r\n");
            let mine = format!("{host}Origin: http://127.0.0.1:{port}\r\n");
            for (what, request) in [
                ("a send as the page makes it", format!("POST /send HTTP/1.1\r\n{mine}Content-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}")),
                ("a form", format!("POST /wrongwordwrongwor/send HTTP/1.1\r\n{mine}Content-Type: text/plain\r\nContent-Length: 1\r\n\r\nx")),
                ("no length", format!("POST /send HTTP/1.1\r\n{mine}Content-Type: application/json\r\n\r\n")),
                ("too long", format!("POST /send HTTP/1.1\r\n{mine}Content-Type: application/json\r\nContent-Length: 99999999\r\n\r\n")),
                ("another method", format!("PUT /send HTTP/1.1\r\n{host}\r\n")),
            ] {
                let answer = ask_raw(page, &request);
                assert!(answer.starts_with("HTTP/1.1 404") && answer.ends_with(NOTHING), "{what}: {answer}");
            }
        }
    }

    /// A page that may act on cards and cannot type. What it passes on
    /// arrives at the returned receiver, already answered.
    fn served_acting() -> (Publisher, At, String, mpsc::Receiver<Acted>) {
        let (passed, arrived) = mpsc::channel();
        let passed = Mutex::new(passed);
        let acting: Acting = Arc::new(move |acted: Acted| {
            let _ = acted
                .answer
                .send(TypedAnswer { outcome: TypedOutcome::Sent, words: "Sent: Approve.".into() });
            passed.lock().unwrap().send(acted).is_ok()
        });
        let (publisher, reader) = channel();
        let served = serve(
            reader,
            0,
            None,
            Ways {
                mods: None,
                typing: None,
                acting: Some(acting),
                adapter: None,
                starting: None,
                turning_off: None,
                react: false,
                notify: false,
                handing: None,
                seating: None,
                agents: None,
                setup: None,
                signing_in: None,
                sign_in: Default::default(),
                settings: None,
                connector: false,
                tell_sender: false,
                untied: None,
                projects_folder: None,
                choose_folder: None,
                projects: None,
                about: None,
                skills: None,
                phone: None,
                hub: false,
            },
        )
        .unwrap();
        assert!(served.can_act && !served.can_type);
        let word: &'static str = Box::leak(word_now(&served.word).into_boxed_str());
        let at = At { address: served.address, word };
        publisher.publish(published(1));
        let state = get(at, "/state");
        let body: Value = serde_json::from_str(state.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["state"]["typing"], Value::Null, "it cannot type, and is not told it can");
        let token = body["state"]["acting"].as_str().expect("the token comes with the data").to_string();
        (publisher, at, token, arrived)
    }

    fn act_to(at: At, headers: &str, body: &str) -> String {
        post_to(at, &format!("/{}/act", at.word), headers, body)
    }

    fn act_body(token: &str) -> String {
        json!({
            "token": token, "card": "c1", "action": "revise", "note": "Say when.", "undo": false,
            "title": "Keep it?", "recommendation": "Keep it.",
        })
        .to_string()
    }

    #[test]
    fn acting_on_a_card_is_passed_on_only_from_this_page_with_its_token() {
        let (_publisher, at, token, arrived) = served_acting();
        let answer = act_to(at, &own(at), &act_body(&token));
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        let said: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(said, json!({ "outcome": "sent", "words": "Sent: Approve." }));
        // Passed on as it came: the page chose nothing about it.
        let acted = arrived.try_recv().expect("passed on");
        assert_eq!(
            (acted.card.as_str(), acted.action.as_str(), acted.note.as_str(), acted.undo),
            ("c1", "revise", "Say when.", false)
        );
        assert_eq!(
            (acted.title.as_str(), acted.recommendation.as_deref()),
            ("Keep it?", Some("Keep it.")),
            "with what the page showed of the card"
        );
        // An undo is passed on as one.
        let undo = json!({ "token": token, "card": "c1", "action": "revise", "undo": true }).to_string();
        assert!(act_to(at, &own(at), &undo).starts_with("HTTP/1.1 200"));
        assert!(arrived.try_recv().expect("passed on").undo);

        let port = at.port();
        let good = act_body(&token);
        let json = "Content-Type: application/json\r\n";
        let mine = format!("Origin: http://127.0.0.1:{port}\r\n");
        let cases: Vec<(&str, String, String, &str)> = vec![
            ("no origin at all", json.to_string(), good.clone(), "403"),
            ("another site", format!("Origin: https://evil.example\r\n{json}"), good.clone(), "403"),
            (
                "another port on this machine",
                format!("Origin: http://127.0.0.1:1\r\n{json}"),
                good.clone(),
                "403",
            ),
            ("a page with no origin", format!("Origin: null\r\n{json}"), good.clone(), "403"),
            (
                "the browser says another site",
                format!("{mine}Sec-Fetch-Site: cross-site\r\n{json}"),
                good.clone(),
                "403",
            ),
            (
                "a form",
                format!("{mine}Content-Type: application/x-www-form-urlencoded\r\n"),
                good.clone(),
                "415",
            ),
            ("plain text", format!("{mine}Content-Type: text/plain\r\n"), good.clone(), "415"),
            ("a wrong token", own(at), act_body(&token.to_uppercase()), "403"),
            ("the word for a token", own(at), act_body(at.word), "403"),
            ("no token", own(at), r#"{"card":"c1","action":"approve"}"#.to_string(), "400"),
            (
                "a line the page never sends",
                own(at),
                good.replacen('{', r#"{"status":"approved","#, 1),
                "400",
            ),
            ("no card named", own(at), json!({ "token": token, "action": "approve" }).to_string(), "400"),
            ("not json", own(at), "card=c1&action=approve".to_string(), "400"),
        ];
        for (what, headers, body, status) in cases {
            let answer = act_to(at, &headers, &body);
            assert!(answer.starts_with(&format!("HTTP/1.1 {status}")), "{what}: {answer}");
            assert!(arrived.try_recv().is_err(), "{what}: passed on");
            assert!(!answer.contains(&token) && !answer.contains(at.word), "{what}: says a secret back");
        }
        // Without the word, and by a plain link: nothing.
        let nowhere = post_to(at, "/act", &own(at), &good);
        assert!(nowhere.starts_with("HTTP/1.1 404") && nowhere.ends_with(NOTHING), "{nowhere}");
        assert!(get(at, &format!("/act?token={token}&card=c1&action=approve")).starts_with("HTTP/1.1 404"));
        // This machine's other name is refused, for reading and for acting.
        let named = format!("GET /{}/state HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n", at.word);
        assert!(ask_raw(at, &named).starts_with("HTTP/1.1 403"));
        let length = good.len();
        let named = format!(
            "POST /{}/act HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: http://localhost:{port}\r\n{json}\
             Content-Length: {length}\r\n\r\n{good}",
            at.word
        );
        assert!(ask_raw(at, &named).starts_with("HTTP/1.1 403"));
        // What the browser itself says of where the request comes from.
        for site in ["same-site", "none"] {
            let said = format!("{mine}Sec-Fetch-Site: {site}\r\n{json}");
            assert!(act_to(at, &said, &good).starts_with("HTTP/1.1 403"), "{site}");
        }
        assert!(act_to(at, &own(at), &"x".repeat(MAX_BODY + 1)).starts_with("HTTP/1.1 413"));
        // No other way of asking acts.
        for method in ["PUT", "PATCH", "DELETE", "OPTIONS"] {
            let asked = format!(
                "{method} /{}/act HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{}Content-Length: {length}\r\n\r\n{good}",
                at.word,
                own(at)
            );
            assert!(ask_raw(at, &asked).starts_with("HTTP/1.1 405"), "{method}");
        }
        assert!(arrived.try_recv().is_err(), "none of it was passed on");
    }

    #[test]
    fn each_way_of_sending_is_on_only_if_it_was_handed_over() {
        // Acting, not typing: a Send made as the page makes one is nothing.
        let (_publisher, at, token, arrived) = served_acting();
        let answer = post(at, &own(at), &send_body(&token));
        assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        assert!(arrived.try_recv().is_err());
        // Typing, not acting: an action made as the page makes one is nothing.
        let (_publisher, at, token, typed) = served_typing(TypedOutcome::Sent);
        let state = get(at, "/state");
        let body: Value = serde_json::from_str(state.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["state"]["acting"], Value::Null, "it cannot act, and is not told it can");
        let answer = act_to(at, &own(at), &act_body(&token));
        assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        assert!(typed.try_recv().is_err());
        // Neither: read only, and it takes nothing.
        let (publisher, at) = served();
        publisher.publish(published(1));
        let state = get(at, "/state");
        let body: Value = serde_json::from_str(state.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!((&body["state"]["typing"], &body["state"]["acting"]), (&Value::Null, &Value::Null));
        let answer = act_to(at, &own(at), &act_body("anything"));
        assert!(answer.starts_with("HTTP/1.1 405") && answer.ends_with(TAKES_NOTHING), "{answer}");
    }

    #[test]
    fn a_projects_pages_are_read_under_their_own_word_by_a_page_from_nowhere_and_open_nothing_else() {
        let folder = scratch("in-the-box");
        let (project, viewer) = (folder.join("project"), folder.join("mods").join("viewer"));
        std::fs::create_dir_all(project.join("previews")).unwrap();
        std::fs::create_dir_all(&viewer).unwrap();
        std::fs::write(project.join("previews").join("a.html"), "<h1>Hello</h1>").unwrap();
        std::fs::write(viewer.join("mod.json"), r#"{"name":"Viewer","shows":"previews"}"#).unwrap();
        std::fs::write(viewer.join("mod.js"), "1").unwrap();
        let mods = Arc::new(crate::mods::Mods::new(&folder, new_word, |_| Ok(())));
        let turn = |action: &str| {
            let check = mods.list()["mods"][0]["check"].clone();
            mods.act(&json!({ "action": action, "id": "viewer", "check": check }), &[])["outcome"].clone()
        };
        let key = project.display().to_string();
        let open = || mods.feeds(std::slice::from_ref(&project))["shown"][&key]["previews"].clone();
        assert!(open().is_null(), "not allowed yet");
        assert_eq!(turn("on"), "sent");
        let word = open()["at"].as_str().unwrap().to_string();

        let (publisher, reader) = channel();
        let ways = Ways {
            mods: Some(mods.clone()),
            typing: None,
            acting: Some(Arc::new(|_: Acted| false) as Acting),
            adapter: None,
            starting: None,
            turning_off: None,
            react: true,
            notify: false,
            handing: None,
            seating: None,
            agents: None,
            setup: None,
            signing_in: None,
            sign_in: Default::default(),
            settings: None,
            connector: false,
            tell_sender: false,
            untied: None,
            projects_folder: None,
            choose_folder: None,
            projects: None,
            about: None,
            skills: None,
            phone: None,
            hub: false,
        };
        let served = serve(reader, 0, None, ways).unwrap();
        let mut open_now = published(1);
        open_now.state.agents = crate::engine::tests::one_in(&project);
        publisher.publish(open_now);
        let at = At { address: served.address, word: Box::leak(word_now(&served.word).into_boxed_str()) };
        let host = format!("Host: 127.0.0.1:{}", at.port());
        let asked = |method: &str, path: &str, more: &str| {
            ask_raw(at, &format!("{method} /{path} HTTP/1.1\r\n{host}\r\n{more}\r\n"))
        };
        let (page, boxed) = (format!("{word}/a.html"), "Origin: null\r\nSec-Fetch-Site: cross-site\r\n");
        let got = asked("GET", &page, boxed);
        assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("<h1>Hello</h1>"), "{got}");
        assert!(
            got.contains("Access-Control-Allow-Origin: null\r\n")
                && got.contains("; sandbox allow-scripts allow-pointer-lock\r\n")
        );
        assert!(got.contains(&format!("connect-src http://127.0.0.1:{}/{word}/;", at.port())), "{got}");
        assert!(!got.contains("Cross-Origin-Resource-Policy") && !got.contains(at.word));
        // On a phone the page is at another address, and may reach its own folder there.
        let far = asked("GET", &page, "Lillignode-Seen-At: https://my-computer.tail1.ts.net\r\n");
        assert!(far.contains(&format!("connect-src https://my-computer.tail1.ts.net/{word}/;")), "{far}");
        assert!(!far.contains("127.0.0.1"), "{far}");
        // Nobody else asks for it, and nothing is sent to it.
        let site = "Origin: https://evil.example\r\nSec-Fetch-Site: cross-site\r\n";
        assert!(asked("GET", &page, site).starts_with("HTTP/1.1 403"));
        let json = "Content-Type: application/json\r\nContent-Length: 0\r\n";
        assert!(asked("POST", &page, &format!("{boxed}{json}")).starts_with("HTTP/1.1 403"));
        let evil = format!("GET /{page} HTTP/1.1\r\nHost: evil.example:{}\r\n\r\n", at.port());
        assert!(ask_raw(at, &evil).starts_with("HTTP/1.1 403"));
        // Its word gives nothing of the page, and the page's own is as closed to it as before.
        for path in ["", "state", "stream", "mods", "feeds", "viewer", "../state"] {
            assert!(asked("GET", &format!("{word}/{path}"), boxed).starts_with("HTTP/1.1 404"), "{path}");
        }
        for path in ["state", "mods", "a.html"] {
            assert!(
                asked("GET", &format!("{}/{path}", at.word), boxed).starts_with("HTTP/1.1 403"),
                "{path}"
            );
        }
        // Closed means closed at once, and off means off, not when the page looks again.
        publisher.publish(published(2));
        assert!(asked("GET", &page, boxed).starts_with("HTTP/1.1 404"), "its last agent was closed");
        let mut again = published(3);
        again.state.agents = crate::engine::tests::one_in(&project);
        publisher.publish(again);
        assert!(asked("GET", &page, boxed).starts_with("HTTP/1.1 200"));
        assert_eq!(turn("off"), "sent");
        assert!(asked("GET", &page, "").starts_with("HTTP/1.1 404"));
        assert!(open().is_null());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_that_may_act_has_a_word_that_is_new_each_start_and_kept_nowhere() {
        let folder = scratch("acting-word");
        let start = |acting: bool| {
            let (publisher, reader) = channel();
            let acting: Option<Acting> = acting.then(|| Arc::new(|_: Acted| false) as Acting);
            (
                publisher,
                serve(
                    reader,
                    0,
                    Some(&folder),
                    Ways {
                        mods: None,
                        typing: None,
                        acting,
                        adapter: None,
                        starting: None,
                        turning_off: None,
                        react: false,
                        notify: false,
                        handing: None,
                        seating: None,
                        agents: None,
                        setup: None,
                        signing_in: None,
                        sign_in: Default::default(),
                        settings: None,
                        connector: false,
                        tell_sender: false,
                        untied: None,
                        projects_folder: None,
                        choose_folder: None,
                        projects: None,
                        about: None,
                        skills: None,
                        phone: None,
                        hub: false,
                    },
                )
                .unwrap(),
            )
        };
        let (_p, reading) = start(false);
        let kept = word_now(&reading.word);
        let (_p, one) = start(true);
        let (_p, mut two) = start(true);
        let (first, second) = (word_now(&one.word), word_now(&two.word));
        assert!(first != kept && second != kept && first != second, "{kept} {first} {second}");
        assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()), "the kept word is left alone");
        let before = word_now(two.token.as_ref().unwrap());
        assert_eq!(two.change_word(), None);
        assert_ne!(word_now(two.token.as_ref().unwrap()), before, "the token goes with the word");
        assert_eq!(read_word(&folder).as_deref(), Some(kept.as_str()));
    }

    #[test]
    fn a_send_that_is_never_answered_says_it_is_not_known_whether_it_was_sent() {
        let held = Arc::new(Mutex::new(Vec::new()));
        let keep = held.clone();
        // Taken, and never answered.
        let typing: Typing = Arc::new(move |typed: Typed| {
            keep.lock().unwrap().push(typed);
            true
        });
        let (_publisher, at, token) = served_passing_to(typing);
        let answer = post(at, &own(at), &send_body(&token));
        assert!(answer.starts_with("HTTP/1.1 503") && answer.ends_with(NO_ANSWER), "{answer}");
        assert_eq!(held.lock().unwrap().len(), 1);
        // Nowhere left to pass it: Lillignode is closing.
        let (_publisher, at, token) = served_passing_to(Arc::new(|_| false));
        let answer = post(at, &own(at), &send_body(&token));
        assert!(answer.starts_with("HTTP/1.1 503") && answer.ends_with("Nothing was sent."), "{answer}");
    }

    /// A folder of this test's own, empty.
    fn scratch(name: &str) -> crate::Scratch {
        crate::Scratch::new(&format!("lillignode-page-{name}"))
    }

    fn served_in(folder: &Path) -> (Publisher, Served) {
        let (publisher, reader) = channel();
        let served = serve(reader, 0, Some(folder), None).expect("a free port on this machine");
        publisher.publish(published(1));
        (publisher, served)
    }

    fn status_at(served: &Served, word: &str, path: &str) -> String {
        let port = served.address.port();
        let mut stream = TcpStream::connect(served.address).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream
            .write_all(format!("GET /{word}/{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes())
            .unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    #[test]
    fn the_word_is_made_once_kept_where_only_this_user_can_read_it_and_used_at_every_start() {
        let folder = scratch("kept");
        let (first, served) = served_in(&folder);
        #[cfg(windows)]
        assert_eq!(served.word_not_kept, None, "the folder's own list: {:?}", private::who_may_use(&folder));
        assert_eq!(served.word_not_kept, None);
        let word = word_now(&served.word);
        assert_eq!(std::fs::read_to_string(folder.join(WORD_FILE)).unwrap().trim(), word);
        assert!(!folder.join(format!("{WORD_FILE}.new")).exists(), "nothing left beside it");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(folder.join(WORD_FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "this user, and nobody else");
        }
        #[cfg(windows)]
        {
            // Nothing handed down from the folder, and nobody named but
            // this user (and, on some machines, the system and its
            // administrators, who can read any file).
            let list = private::who_may_use(&folder.join(WORD_FILE));
            assert!(private::only_this_users(&folder.join(WORD_FILE)), "{list:?}");
            assert!(list.as_deref().is_some_and(|list| !list.contains("ID;")), "{list:?}");
            // A file that everyone on the machine may read is not: the
            // check can say no.
            let open = folder.join("open-to-all");
            std::fs::write(&open, "x").unwrap();
            let everyone = std::ffi::OsString::from("*S-1-1-0:R");
            private::system_tool("icacls.exe", &[open.clone().into(), "/grant".into(), everyone]).unwrap();
            assert!(!private::only_this_users(&open), "{:?}", private::who_may_use(&open));
        }
        // Lillignode closes and is started again: the same address, so a
        // bookmark still works and an open page finds it again.
        let url = served.url();
        drop(first);
        let (_second, again) = served_in(&folder);
        assert_eq!(word_now(&again.word), word);
        assert_eq!(again.url().rsplit(':').next().unwrap().split_once('/').unwrap().1, format!("{word}/"));
        assert!(url.ends_with(&format!("/{word}/")));
        assert!(status_at(&again, &word, "state").starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn a_kept_word_that_is_not_a_word_or_that_others_could_read_is_replaced() {
        let folder = scratch("replaced");
        for bad in
            ["", "short", "ABCDEFGHIJKMNPQR", "abcdefghijkmnpq0", "abcdefghijkmnpqrs", "../../etc/passwd"]
        {
            std::fs::write(folder.join(WORD_FILE), bad).unwrap();
            let (word, not_kept) = kept_word(Some(&folder));
            assert!(is_a_word(&word) && word != bad, "{bad:?} gave {word:?}");
            assert_eq!(not_kept, None);
            assert_eq!(read_word(&folder).as_deref(), Some(word.as_str()), "the new one is kept");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = folder.join(WORD_FILE);
            let open = "abcdefghijkmnpqr";
            std::fs::write(&path, open).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let (word, _) = kept_word(Some(&folder));
            assert_ne!(word, open, "a word others could read is no longer a secret");
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        #[cfg(windows)]
        {
            // A file as open as its folder, as a copy or a restore makes.
            let path = folder.join(WORD_FILE);
            let _ = std::fs::remove_file(&path);
            let open = "abcdefghijkmnpqr";
            std::fs::write(&path, open).unwrap();
            let everyone = std::ffi::OsString::from("*S-1-1-0:R");
            private::system_tool("icacls.exe", &[path.clone().into(), "/grant".into(), everyone]).unwrap();
            assert!(!private::only_this_users(&path));
            let (word, not_kept) = kept_word(Some(&folder));
            assert_ne!(word, open, "a word others could read is no longer a secret");
            assert_eq!(not_kept, None);
            assert!(private::only_this_users(&path));
        }
        // Nowhere to keep it: a word all the same, and the reason said.
        let (word, not_kept) = kept_word(None);
        assert!(is_a_word(&word));
        assert!(not_kept.is_some());
        // A folder that cannot be written in: the same, and nothing of an
        // earlier word is left to come back.
        let file = folder.join("a-file");
        std::fs::write(&file, "x").unwrap();
        let (word, not_kept) = kept_word(Some(&file));
        assert!(is_a_word(&word));
        assert!(not_kept.is_some(), "said, not passed over");
    }

    #[test]
    fn a_new_word_when_asked_stops_the_old_address_at_once_and_is_the_one_kept() {
        let folder = scratch("changed");
        let (publisher, mut served) = served_in(&folder);
        let old = word_now(&served.word);
        // A page open on the old address, listening.
        let port = served.address.port();
        let mut open = TcpStream::connect(served.address).unwrap();
        open.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        open.write_all(format!("GET /{old}/stream HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes())
            .unwrap();
        let listening = std::thread::spawn(move || {
            let began = Instant::now();
            let mut heard = String::new();
            let _ = open.read_to_string(&mut heard);
            (began.elapsed(), heard)
        });
        std::thread::sleep(Duration::from_millis(300));

        assert_eq!(served.change_word(), None, "kept");
        let new = word_now(&served.word);
        assert!(is_a_word(&new) && new != old);
        assert!(served.url().ends_with(&format!("/{new}/")));
        // The old address: nothing, as for any wrong word. The new: all.
        let gone = status_at(&served, &old, "state");
        assert!(gone.starts_with("HTTP/1.1 404") && gone.ends_with(NOTHING), "{gone}");
        assert!(status_at(&served, &new, "state").starts_with("HTTP/1.1 200"));
        // The page that was open is let go within moments, and is told
        // nothing of the new word.
        publisher.publish(published(2));
        let (held, heard) = listening.join().unwrap();
        assert!(held < Duration::from_secs(4), "held for {held:?}");
        assert!(!heard.contains(&new), "{heard}");
        assert!(!heard.contains("\"as_of\":2"), "nothing more is sent to the old address: {heard}");
        // And it is the new one that the next start uses.
        assert_eq!(read_word(&folder).as_deref(), Some(new.as_str()));
        drop(publisher);
        let (_next, again) = served_in(&folder);
        assert_eq!(word_now(&again.word), new);
    }

    #[test]
    fn a_word_is_random_and_made_of_letters_that_are_not_mistaken() {
        let words: Vec<String> = (0..50).map(|_| new_word()).collect();
        for word in &words {
            assert_eq!(word.len(), WORD_LETTERS);
            assert!(word.bytes().all(|b| LETTERS.contains(&b)), "{word}");
            assert!(!word.contains(['0', '1', 'l', 'o']), "{word}");
        }
        let mut distinct = words.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), words.len(), "no two alike");
        // With nowhere to keep one, each start makes its own.
        let (_, one) = served();
        let (_, two) = served();
        assert_ne!(one.word, two.word);
        // Compared whole: a word that is only its start, or longer, is not it.
        assert!(same("abc", "abc"));
        assert!(!same("ab", "abc") && !same("abcd", "abc") && !same("abd", "abc"));
    }

    #[test]
    fn it_listens_on_this_machine_only_and_serves_the_page_with_its_limits() {
        let (_publisher, address) = served();
        assert!(address.address.ip().is_loopback(), "{}", address.address);
        let page = get(address, "/");
        assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
        assert!(page.contains("<title>Lillignode</title>"));
        assert!(page.contains("Content-Security-Policy: default-src 'none'"));
        assert!(page.contains("Cache-Control: no-store"));
        assert!(!page.to_ascii_lowercase().contains("access-control-allow"), "no other site may read it");
        assert!(get(address, "/next.js").contains("EventSource"));
        assert!(get(address, "/elsewhere").starts_with("HTTP/1.1 404"));
        // The policy refuses a script written in the page itself.
        assert!(!NEXT_HTML.contains("<script>"));
        // Only a page's own drawings are read as markup: what an agent wrote is written as text.
        for (name, js) in [("next.js", NEXT_JS), ("hub.js", HUB_JS)] {
            assert_eq!(js.matches("innerHTML").count(), 1, "{name}: only in svg()");
            assert!(!js.contains("insertAdjacentHTML") && !js.contains("eval("), "{name}");
        }
    }

    #[test]
    fn a_request_that_is_not_a_plain_read_from_this_address_is_refused() {
        let (publisher, address) = served();
        publisher.publish(published(1));
        let port = address.port();
        let with = |first: &str, headers: &str| ask(address, &format!("{first}\r\n{headers}\r\n"));
        let host = format!("Host: 127.0.0.1:{port}\r\n");
        // It takes nothing.
        for method in ["POST", "PUT", "DELETE", "OPTIONS"] {
            let answer = with(&format!("{method} /state HTTP/1.1"), &host);
            assert!(answer.starts_with("HTTP/1.1 405"), "{method}: {answer}");
        }
        // A name some web site pointed at this machine.
        let answer = with("GET /state HTTP/1.1", &format!("Host: evil.example:{port}\r\n"));
        assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
        assert!(!answer.contains("agents"), "{answer}");
        assert!(with("GET /state HTTP/1.1", "").starts_with("HTTP/1.1 403"), "no Host at all");
        // Another site's page asking from the browser.
        let cross = format!("{host}Origin: https://evil.example\r\n");
        assert!(with("GET /state HTTP/1.1", &cross).starts_with("HTTP/1.1 403"));
        let cross = format!("{host}Sec-Fetch-Site: cross-site\r\n");
        assert!(with("GET /stream HTTP/1.1", &cross).starts_with("HTTP/1.1 403"));
        // The page's own requests, and a person typing the address.
        let own = format!("{host}Origin: http://127.0.0.1:{port}\r\nSec-Fetch-Site: same-origin\r\n");
        assert!(with("GET /state HTTP/1.1", &own).starts_with("HTTP/1.1 200"));
        let typed = format!("Host: localhost:{port}\r\nSec-Fetch-Site: none\r\n");
        assert!(with("GET /state HTTP/1.1", &typed).starts_with("HTTP/1.1 200"));
        // Not a request at all.
        assert!(ask(address, "\r\n\r\n").starts_with("HTTP/1.1 400"));
    }

    #[test]
    fn the_state_says_why_the_settings_file_was_not_used() {
        let (publisher, address) = served();
        publisher.publish(published(1));
        let body = |answer: String| -> Value {
            serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap()
        };
        assert!(body(get(address, "/state"))["state"]["settings_problem"].is_null(), "none: said as none");
        let mut broken = published(2);
        broken.state.settings_problem = Some("Settings not used; to fix: correct line 1, column 143".into());
        publisher.publish(broken);
        let state = body(get(address, "/state"));
        assert_eq!(
            state["state"]["settings_problem"],
            "Settings not used; to fix: correct line 1, column 143"
        );
        assert!(state["state"]["hub"].is_null(), "and the hub is off, which the page says with it");
    }

    #[test]
    fn the_state_carries_its_time_its_event_number_and_only_the_events_asked_after() {
        let (publisher, address) = served();
        assert!(get(address, "/state").starts_with("HTTP/1.1 503"), "nothing published yet");
        publisher.publish(published(3));
        let answer = get(address, "/state?after=2");
        let body: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["at"], 1_000_000);
        assert_eq!(body["state"]["as_of"], 3);
        assert_eq!(body["state"]["events"].as_array().unwrap().len(), 1);
        assert_eq!(body["state"]["events"][0]["n"], 3);
        assert_eq!(body["state"]["missed"], 0);
        // A reader that asks after a number already let go is told how many
        // it missed.
        let mut late = published(3);
        late.events.remove(0);
        late.events_let_go = 1;
        publisher.publish(late);
        let answer = get(address, "/state");
        let body: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["state"]["missed"], 1);
        assert_eq!(body["state"]["events"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn the_stream_sends_each_new_state_then_only_the_time_and_says_when_lillignode_has_gone() {
        let (publisher, address) = served();
        publisher.publish(published(1));
        let reading = std::thread::spawn(move || get(address, "/stream?after=0"));
        std::thread::sleep(Duration::from_millis(300));
        // The same state again: only its time is sent.
        publisher.publish(published(1));
        std::thread::sleep(Duration::from_millis(300));
        publisher.publish(published(2));
        std::thread::sleep(Duration::from_millis(300));
        drop(publisher);
        let heard = reading.join().unwrap();
        assert!(heard.contains("Content-Type: text/event-stream"), "{heard}");
        let body = heard.split_once("\r\n\r\n").unwrap().1;
        let messages: Vec<&str> = body.split("\n\n").filter(|m| m.starts_with("event: ")).collect();
        assert_eq!(messages.len(), 4, "{heard}");
        assert!(messages[0].contains("\"state\":") && messages[0].contains("\"as_of\":1"), "{}", messages[0]);
        assert_eq!(messages[1], "event: state\ndata: {\"at\":1000000}", "nothing changed but the time");
        // The second state brings only the event the reader has not had.
        assert!(messages[2].contains("\"as_of\":2") && messages[2].contains("\"n\":2"), "{}", messages[2]);
        assert!(!messages[2].contains("\"n\":1"), "{}", messages[2]);
        assert_eq!(messages[3], "event: ended\ndata: {}");
    }
}
