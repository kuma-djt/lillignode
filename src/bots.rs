//! Bots: programs that run outside Lillignode and are members of a project.
//!
//! A bot has a seat in one project. The person gives it that seat once, and
//! nothing more is asked of them for the work itself: an agent of the project
//! or the person puts a job on the seat, the bot asks for its next job with
//! the one tool it has (`bot_connector`), and hands in what it did the same
//! way. Programs that Lillignode starts itself are given their jobs by
//! `bot_runner`, through the same files.
//!
//! A job stays on the seat until something is handed in for it. A bot that
//! lost its connection, or never read the job, is given the same one again.
//!
//! What a bot is doing is only ever what is known here: that it is asking for
//! work at this moment, or that it was given a job and has not handed anything
//! in. What it does in between is not seen, and is not guessed.
//!
//! Seats are kept in `bots.json` in the state folder, which only the engine
//! writes. A bot that asks for work leaves a file in `bot-calls`, and keeps
//! its time fresh for as long as it waits.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The file the seats are kept in, in the state folder.
pub const FILE: &str = "bots.json";
/// The folder a bot asks for work in, in the state folder.
const CALLS: &str = "bot-calls";
/// The most bots a project has, those under another bot included.
pub const MOST_BOTS: usize = 12;
/// The most jobs that wait on one seat.
pub const MOST_JOBS: usize = 10;
/// The most reports a seat keeps, the newest first to be read.
const MOST_REPORTS: usize = 10;
/// The longest report kept, in characters. More is cut, and said to be.
pub const MOST_REPORT: usize = 4000;
/// The longest name a bot has.
pub const MOST_NAME: usize = 32;
/// A call whose file is older than this is not being waited on any more.
const WAITING_WITHIN: Duration = Duration::from_secs(5);
/// How old a call's file is when it is cleared away.
const LEFT_AFTER: Duration = Duration::from_secs(60);
/// The longest call read, in bytes.
pub const MOST_CALL: u64 = 256 * 1024;
/// Bots are numbered from here, so that no bot has the number of an agent.
const FIRST: u64 = 1 << 40;

/// A kind of bot the person can add.
pub struct BotKind {
    pub name: &'static str,
    /// The command Lillignode starts it with, which then speaks the Agent
    /// Client Protocol. Empty: it runs elsewhere and connects by itself.
    pub starts: &'static [&'static str],
}

pub const KINDS: &[BotKind] = &[
    BotKind { name: "Grok Bot", starts: &[] },
    BotKind { name: "Hermes", starts: &["hermes", "acp"] },
    BotKind { name: "OpenClaw", starts: &["openclaw", "acp"] },
    BotKind { name: "DeepSeek", starts: &["dsh", "--profile", "acp"] },
    BotKind { name: "Another bot", starts: &[] },
];

pub fn kind(name: &str) -> Option<&'static BotKind> {
    KINDS.iter().find(|k| k.name == name)
}

/// Whether Lillignode starts bots of this kind itself.
pub fn runs_here(name: &str) -> bool {
    kind(name).is_some_and(|k| !k.starts.is_empty())
}

/// Something for a bot to do, waiting on its seat until it is handed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// The hand-off's card, or an id of its own for one the person typed.
    pub id: String,
    /// The agent it is from, by its label. None: the person.
    pub from: Option<String>,
    pub words: String,
    /// When it was put on the seat, in milliseconds since 1970.
    pub at: u64,
    /// When the bot was last given it, or the person copied it for the bot.
    pub given: Option<u64>,
}

/// What a bot handed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The job's own id. None: as below, or kept by an older Lillignode.
    #[serde(default)]
    pub id: Option<String>,
    /// The first line of the job it is for. None: it came with no job.
    pub job: Option<String>,
    pub words: String,
    pub at: u64,
    /// It says it could not do the job.
    pub failed: bool,
    /// The person pasted it.
    pub pasted: bool,
    /// It is with its step in the project's plan too.
    #[serde(default)]
    pub in_plan: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bot {
    pub number: u64,
    pub name: String,
    pub kind: String,
    /// The project's folder.
    pub folder: PathBuf,
    /// The bot through whose connection this one came.
    pub under: Option<String>,
    /// What its connection is known by. Made here, and shown only to the
    /// person who connects it.
    pub code: String,
    pub jobs: Vec<Job>,
    /// Oldest first.
    pub reports: Vec<Report>,
    /// When it last asked for work.
    pub seen: Option<u64>,
    /// When its program last opened its connection, whether or not it has
    /// asked for work.
    #[serde(default)]
    pub connected: Option<u64>,
    /// The call whose result was taken last: a call read again after a
    /// restart does not hand the same thing in twice.
    #[serde(default)]
    last_call: Option<String>,
}

/// What is known of a bot just now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It is asking for work at this moment.
    Listening,
    /// It was given a job and has handed nothing in for it.
    HasJob,
    /// A job waits here that it has not been given.
    JobWaits,
    /// It is not asking, and has nothing to do.
    Away,
}

impl Stand {
    pub fn slug(self) -> &'static str {
        match self {
            Stand::Listening => "listening",
            Stand::HasJob => "has-job",
            Stand::JobWaits => "job-waits",
            Stand::Away => "away",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Stand::Listening => "Listening",
            Stand::HasJob => "Has a job",
            Stand::JobWaits => "A job waits for it",
            Stand::Away => "Away",
        }
    }
}

/// A bot asking for work, as its connection wrote it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Call {
    #[serde(skip)]
    pub id: String,
    pub code: String,
    /// The name of the bot that asks, where it is not the one the
    /// connection was made for.
    pub name: Option<String>,
    /// What it hands in.
    pub result: Option<String>,
    /// The job the result is for, where whoever asks knows: one Lillignode
    /// starts itself.
    pub job: Option<String>,
    /// The result says why it could not do the job.
    pub failed: bool,
    /// Its connection was opened, and asks for nothing yet.
    pub hello: bool,
}

/// Something a bot handed in, for the engine to pass on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandedIn {
    pub bot: u64,
    pub job: Option<Job>,
    pub report: Report,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    next: u64,
    bots: Vec<Bot>,
}

/// Every bot's seat, and who is asking for work now.
#[derive(Default)]
pub struct Bots {
    kept: Kept,
    written: Kept,
    /// The calls whose files are there, by id.
    open: HashMap<String, Open>,
}

/// A call that was heard.
#[derive(Clone)]
struct Open {
    /// The bot that asks.
    bot: u64,
    /// What was said of the result it handed in.
    said: Option<String>,
    /// It has its job. Its file stays until its connection reads that, and
    /// is not a new call.
    answered: bool,
}

/// The name of the answer that says a call was heard. A job goes by the
/// call's own id: were both one file, reading the first could take away the
/// second.
pub fn heard(call: &str) -> String {
    format!("{call}-heard")
}

pub fn millis(at: SystemTime) -> u64 {
    crate::steps::millis(at)
}

/// Every seat kept in `state`. None when the file is there and cannot be read.
fn read_kept(state: &Path) -> Option<Kept> {
    match std::fs::read_to_string(state.join(FILE)) {
        Ok(text) => serde_json::from_str(&text).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Kept::default()),
        Err(_) => None,
    }
}

/// The bots of the project in `folder`, for a reader that is not the engine.
pub fn read(state: &Path, folder: &Path) -> Vec<Bot> {
    let kept = read_kept(state).unwrap_or_default();
    kept.bots.into_iter().filter(|b| b.folder == folder).collect()
}

/// The bot a connection was made for.
pub fn by_code(state: &Path, code: &str) -> Option<Bot> {
    read_kept(state)?.bots.into_iter().find(|b| b.under.is_none() && b.code == code)
}

/// What the bots of a project last handed in, for its agents to read: the
/// newest eight, oldest first, but for what the plan has. The words are the
/// bots' own.
pub fn told(bots: &[Bot]) -> Vec<String> {
    let mut all: Vec<(&Bot, &Report)> =
        bots.iter().flat_map(|b| b.reports.iter().filter(|r| !r.in_plan).map(move |r| (b, r))).collect();
    all.sort_by_key(|(_, r)| r.at);
    let from = all.len().saturating_sub(8);
    all[from..]
        .iter()
        .map(|(b, r)| {
            let job = r.job.as_deref().map_or("something no one asked for".into(), |j| format!("\"{j}\""));
            let how = if r.failed { "could not do" } else { "handed in" };
            format!("- {} {how} {job}: {}", b.name, r.words)
        })
        .collect()
}

/// Says that a bot's program has opened its connection. Not left: the walk
/// through connecting it goes on once the bot asks for work.
pub fn hello(state: &Path, code: &str) {
    let call = Call { code: code.into(), hello: true, ..Call::default() };
    let _ = write_call(state, &call);
}

/// The first line of a job, short enough to name it by.
fn first_line(words: &str) -> String {
    let line = words.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let line = line.strip_prefix("Do: ").unwrap_or(line).trim_end_matches('.');
    let short: String = line.chars().take(80).collect();
    if line.chars().count() > 80 {
        format!("{short}...")
    } else {
        short
    }
}

/// A name a bot may have: letters of any language, digits, and what joins
/// words. It is typed to agents, so nothing else is let in.
pub fn checked_name(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
    if name.is_empty() || name.chars().count() > MOST_NAME || !name.chars().all(fits) {
        return Err(format!("a bot's name is 1 to {MOST_NAME} letters, digits, spaces, or - _ ."));
    }
    if ["lead", "you"].iter().any(|w| name.eq_ignore_ascii_case(w)) {
        return Err(format!("\"{name}\" means someone else here; give the bot another name"));
    }
    Ok(name)
}

/// What a bot handed in, as it is kept: only what can be seen in it, and no
/// longer than `MOST_REPORT`.
fn report_words(words: &str) -> String {
    let seen = |c: &char| (!c.is_control() || matches!(c, '\n' | '\t')) && !crate::handoff::hidden(*c);
    let words: String = words.chars().filter(seen).collect();
    let words = words.trim();
    if words.chars().count() <= MOST_REPORT {
        return words.to_string();
    }
    let short: String = words.chars().take(MOST_REPORT).collect();
    format!("{short}\n(Cut here: {MOST_REPORT} characters are kept.)")
}

/// The calls waited on now. Those left behind are cleared away.
pub fn calls(state: &Path, now: SystemTime) -> Vec<Call> {
    let Ok(entries) = std::fs::read_dir(state.join(CALLS)) else { return Vec::new() };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let Some(found) = e.metadata().ok().filter(|m| m.is_file()) else { continue };
        let age = found.modified().ok().and_then(|at| now.duration_since(at).ok()).unwrap_or_default();
        if age >= LEFT_AFTER {
            let _ = std::fs::remove_file(e.path());
            continue;
        }
        let path = e.path();
        let id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let whole = path.extension().is_some_and(|x| x == "json") && uuid::Uuid::try_parse(&id).is_ok();
        if !whole || age > WAITING_WITHIN || found.len() > MOST_CALL {
            continue;
        }
        let read = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Call>(&t).ok());
        // Nobody waits on a hello, so its file goes as soon as it is read.
        if read.as_ref().is_some_and(|call| call.hello) {
            let _ = std::fs::remove_file(&path);
        }
        out.extend(read.map(|call| Call { id, ..call }));
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Writes a call's file, and says where it is and the call's id.
fn write_call(state: &Path, call: &Call) -> Result<(PathBuf, String), String> {
    let folder = state.join(CALLS);
    let id = uuid::Uuid::new_v4().simple().to_string();
    let name = format!("{id}.json");
    let text = serde_json::to_string(call).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder)
        .and_then(|()| crate::private::write_whole(&folder, &name, text))
        .map_err(|e| format!("Lillignode could not be asked for work ({e})"))?;
    Ok((folder.join(name), id))
}

/// A call's file, for the connection that waits on it.
pub struct Waiting {
    path: PathBuf,
}

impl Waiting {
    /// Asks for work: the call's id is what its answer is known by.
    pub fn new(state: &Path, call: &Call) -> Result<(Self, String), String> {
        write_call(state, call).map(|(path, id)| (Self { path }, id))
    }

    /// Says that it is still waited on.
    pub fn still(&self) {
        if let Ok(f) = std::fs::File::options().write(true).open(&self.path) {
            let _ = f.set_modified(SystemTime::now());
        }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Bots {
    /// The seats kept in `state`. A file that cannot be read is put aside
    /// under another name, so that writing the next one loses nothing.
    pub fn open(state: &Path) -> Self {
        let kept = read_kept(state).unwrap_or_else(|| {
            let _ = std::fs::rename(state.join(FILE), state.join(format!("{FILE}.unreadable")));
            Kept::default()
        });
        Self { written: kept.clone(), kept, open: HashMap::new() }
    }

    /// Keeps the seats, where they changed since they were last kept.
    pub fn keep(&mut self, state: &Path) -> Result<(), String> {
        if self.kept == self.written {
            return Ok(());
        }
        let text = serde_json::to_string(&self.kept).map_err(|e| e.to_string())?;
        crate::private::write_whole(state, FILE, text)
            .map_err(|e| format!("the bots could not be kept ({e})"))?;
        self.written = self.kept.clone();
        Ok(())
    }

    pub fn all(&self) -> &[Bot] {
        &self.kept.bots
    }

    pub fn get(&self, number: u64) -> Option<&Bot> {
        self.kept.bots.iter().find(|b| b.number == number)
    }

    fn get_mut(&mut self, number: u64) -> Option<&mut Bot> {
        self.kept.bots.iter_mut().find(|b| b.number == number)
    }

    /// The bot of a project by its name, in any case.
    pub fn named(&self, folder: &Path, name: &str) -> Option<&Bot> {
        let name = name.trim().to_lowercase();
        self.kept.bots.iter().find(|b| b.folder == folder && b.name.to_lowercase() == name)
    }

    pub fn stand(&self, bot: &Bot) -> Stand {
        match bot.jobs.first() {
            Some(job) if job.given.is_some() => Stand::HasJob,
            Some(_) => Stand::JobWaits,
            None if self.open.values().any(|o| o.bot == bot.number && !o.answered) => Stand::Listening,
            None => Stand::Away,
        }
    }

    /// Gives a bot a seat in a project. `taken`: whether an agent there has
    /// that name.
    pub fn add(
        &mut self,
        folder: &Path,
        name: &str,
        kind: &str,
        under: Option<&Bot>,
        taken: impl Fn(&str) -> bool,
    ) -> Result<u64, String> {
        let name = checked_name(name)?;
        if self.kept.bots.iter().filter(|b| b.folder == folder).count() >= MOST_BOTS {
            return Err(format!("this project has {MOST_BOTS} bots, the most it can have; remove one first"));
        }
        if self.named(folder, &name).is_some() || taken(&name) {
            return Err(format!("{name} is in this project already; give the bot another name"));
        }
        self.kept.next = self.kept.next.max(FIRST) + 1;
        let number = self.kept.next;
        self.kept.bots.push(Bot {
            number,
            name,
            kind: kind.into(),
            folder: folder.to_path_buf(),
            under: under.map(|b| b.name.clone()),
            code: under.map_or_else(|| uuid::Uuid::new_v4().simple().to_string(), |b| b.code.clone()),
            jobs: Vec::new(),
            reports: Vec::new(),
            seen: None,
            connected: None,
            last_call: None,
        });
        Ok(number)
    }

    /// Takes a bot out of its project, with those that came through its
    /// connection. Its connection gets nothing from then on.
    pub fn remove(&mut self, number: u64) -> Vec<Bot> {
        let Some(bot) = self.get(number).cloned() else { return Vec::new() };
        let goes = |b: &Bot| b.number == number || (bot.under.is_none() && b.code == bot.code);
        let (gone, stay) = std::mem::take(&mut self.kept.bots).into_iter().partition(goes);
        self.kept.bots = stay;
        self.open.retain(|_, o| self.kept.bots.iter().any(|b| b.number == o.bot));
        gone
    }

    /// Puts a job on a bot's seat, behind those already there.
    pub fn give(&mut self, number: u64, job: Job) -> Result<(), String> {
        let bot = self.get_mut(number).ok_or("that bot is not in this project any more")?;
        if bot.jobs.len() >= MOST_JOBS {
            return Err(format!("{} has {MOST_JOBS} jobs waiting; let it finish some first", bot.name));
        }
        bot.jobs.push(job);
        Ok(())
    }

    /// The person copied the job at the front, to give it to the bot
    /// themselves.
    pub fn copied(&mut self, number: u64, job: &str, now: SystemTime) -> Result<(), String> {
        let first = self.get_mut(number).and_then(|b| b.jobs.first_mut()).filter(|j| j.id == job);
        first.ok_or("that job is not waiting any more")?.given = Some(millis(now));
        Ok(())
    }

    /// The bot's newest report is with its step in the plan.
    pub fn last_is_in_plan(&mut self, number: u64) {
        if let Some(r) = self.get_mut(number).and_then(|b| b.reports.last_mut()) {
            r.in_plan = true;
        }
    }

    /// Takes a waiting job off a seat.
    pub fn drop_job(&mut self, number: u64, job: &str) -> Result<Job, String> {
        let bot = self.get_mut(number).ok_or("that bot is not in this project any more")?;
        let at = bot.jobs.iter().position(|j| j.id == job).ok_or("that job is not waiting any more")?;
        Ok(bot.jobs.remove(at))
    }

    /// What a bot did, as the person pasted it. It is for the job at the
    /// front, given or not: the person knows which one they gave it.
    pub fn pasted(&mut self, number: u64, words: &str, now: SystemTime) -> Result<HandedIn, String> {
        let bot = self.get_mut(number).ok_or("that bot is not in this project any more")?;
        let words = report_words(words);
        if words.is_empty() {
            return Err("paste what the bot answered".into());
        }
        let job = (!bot.jobs.is_empty()).then(|| bot.jobs.remove(0));
        Ok(bot.report(job, words, false, true, now))
    }

    /// Goes through the calls being waited on: takes in what each hands in,
    /// and answers each that has a job. Each answer comes with its name.
    pub fn tend(
        &mut self,
        calls: &[Call],
        taken: impl Fn(&Path, &str) -> bool,
        now: SystemTime,
    ) -> (Vec<HandedIn>, Vec<(String, Value)>) {
        self.open.retain(|id, _| calls.iter().any(|c| c.id == *id));
        let (mut handed, mut answers) = (Vec::new(), Vec::new());
        for call in calls {
            if call.hello {
                if let Some(b) = self.kept.bots.iter_mut().find(|b| b.under.is_none() && b.code == call.code)
                {
                    b.connected = Some(millis(now));
                }
                continue;
            }
            if !self.open.contains_key(&call.id) {
                let number = match self.caller(call, &taken) {
                    Ok(number) => number,
                    Err(why) => {
                        answers.push((call.id.clone(), json!({ "refused": why })));
                        continue;
                    }
                };
                let Some(bot) = self.get_mut(number) else { continue };
                bot.seen = Some(millis(now));
                let (done, said) = bot.take(call, now);
                handed.extend(done);
                // Said even before there is a job, so that the bot knows its result is in.
                answers.push((heard(&call.id), json!({ "said": said })));
                self.open.insert(call.id.clone(), Open { bot: number, said, answered: false });
            }
            let Some(open) = self.open.get_mut(&call.id).filter(|o| !o.answered) else { continue };
            let Some(bot) = self.kept.bots.iter_mut().find(|b| b.number == open.bot) else { continue };
            let behind = bot.jobs.len().saturating_sub(1);
            let Some(job) = bot.jobs.first_mut() else { continue };
            let again = job.given.is_some();
            job.given = Some(millis(now));
            let job = json!({ "id": job.id, "words": job.words, "from": job.from, "again": again, "behind": behind });
            answers.push((call.id.clone(), json!({ "said": open.said, "job": job })));
            open.answered = true;
        }
        (handed, answers)
    }

    /// The bot a call is from. A name of its own, over a connection made for
    /// another, is a bot that one set up: it gets a seat under it.
    fn caller(&mut self, call: &Call, taken: &impl Fn(&Path, &str) -> bool) -> Result<u64, String> {
        let first = self.kept.bots.iter().find(|b| b.under.is_none() && b.code == call.code).cloned();
        let first = first.ok_or(
            "this connection has no seat in Lillignode any more: the person removed it. Stop here and tell them",
        )?;
        let Some(name) = call.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) else {
            return Ok(first.number);
        };
        let name = checked_name(name)?;
        match self.named(&first.folder, &name) {
            Some(b) if b.code == call.code => Ok(b.number),
            _ => self.add(&first.folder, &name, &first.kind, Some(&first), |n| taken(&first.folder, n)),
        }
    }
}

impl Bot {
    /// Takes in what a call hands in, and what to say of it.
    fn take(&mut self, call: &Call, now: SystemTime) -> (Option<HandedIn>, Option<String>) {
        let words = report_words(call.result.as_deref().unwrap_or_default());
        if words.is_empty() {
            return (None, None);
        }
        // Sent again, by a connection that never heard that it was in. Where the job is not said, the same
        // words are what tells, so a bot that means them for its next job is asked to say more.
        let same = match &call.job {
            Some(job) => self.reports.iter().any(|r| r.id.as_ref() == Some(job)),
            None => self.reports.last().is_some_and(|r| r.words == words && r.failed == call.failed),
        };
        if self.last_call.as_deref() == Some(call.id.as_str()) || same {
            let next =
                "That was handed in already, word for word. If you mean it for another job, hand it in \
                        again and say what you did for that one.";
            return (None, Some(next.into()));
        }
        self.last_call = Some(call.id.clone());
        let this = |j: &Job| j.given.is_some() && call.job.as_ref().is_none_or(|id| *id == j.id);
        let has_one = self.jobs.first().is_some_and(this);
        let job = has_one.then(|| self.jobs.remove(0));
        let said = match (&job, call.failed) {
            (Some(_), false) => "Handed in.",
            (Some(_), true) => "Said to the project: you could not do it.",
            (None, _) => "Kept for the project to read. You had no job, so it finishes none.",
        };
        (Some(self.report(job, words, call.failed, false, now)), Some(said.into()))
    }

    fn report(
        &mut self,
        job: Option<Job>,
        words: String,
        failed: bool,
        pasted: bool,
        now: SystemTime,
    ) -> HandedIn {
        let named = job.as_ref().map(|j| first_line(&j.words));
        let id = job.as_ref().map(|j| j.id.clone());
        let report = Report { id, job: named, words, at: millis(now), failed, pasted, in_plan: false };
        self.reports.push(report.clone());
        let over = self.reports.len().saturating_sub(MOST_REPORTS);
        self.reports.drain(..over);
        HandedIn { bot: self.number, job, report }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "/work/trip";

    fn job(id: &str, words: &str) -> Job {
        Job { id: id.into(), from: Some("claude (trip)".into()), words: words.into(), at: 1, given: None }
    }

    fn call(id: &str, code: &str, result: Option<&str>) -> Call {
        Call { id: id.into(), code: code.into(), result: result.map(str::to_string), ..Call::default() }
    }

    fn one() -> (Bots, u64, String) {
        let mut bots = Bots::default();
        let n = bots.add(Path::new(HERE), "Scout", "Grok Bot", None, |_| false).unwrap();
        let code = bots.get(n).unwrap().code.clone();
        (bots, n, code)
    }

    fn tend(bots: &mut Bots, calls: &[Call]) -> (Vec<HandedIn>, Vec<(String, Value)>) {
        bots.tend(calls, |_, _| false, SystemTime::now())
    }

    #[test]
    fn a_job_stays_the_bots_until_it_hands_something_in() {
        let (mut bots, n, code) = one();
        bots.give(n, job("a", "Do: find three venues")).unwrap();
        bots.give(n, job("b", "Do: price them")).unwrap();
        assert_eq!(bots.stand(bots.get(n).unwrap()), Stand::JobWaits);
        let (_, said) = tend(&mut bots, &[call("1", &code, None)]);
        assert_eq!(said.last().unwrap().1["job"]["words"], "Do: find three venues");
        assert_eq!(said.last().unwrap().1["job"]["behind"], 1);
        assert_eq!(bots.stand(bots.get(n).unwrap()), Stand::HasJob);
        // It never read that: the same job, and said to be.
        let (_, said) = tend(&mut bots, &[call("2", &code, None)]);
        assert_eq!(said.last().unwrap().1["job"]["words"], "Do: find three venues");
        assert_eq!(said.last().unwrap().1["job"]["again"], true);
        // Handed in, and the next one comes with the same call.
        let (handed, said) = tend(&mut bots, &[call("3", &code, Some("A, B and C"))]);
        assert_eq!(handed[0].job.as_ref().unwrap().id, "a");
        assert_eq!(handed[0].report.job.as_deref(), Some("find three venues"));
        assert_eq!(said.last().unwrap().1["said"], "Handed in.");
        assert_eq!(said.last().unwrap().1["job"]["words"], "Do: price them");
    }

    #[test]
    fn a_result_counts_once_and_never_for_a_job_the_bot_was_not_given() {
        let (mut bots, n, code) = one();
        bots.give(n, job("a", "one")).unwrap();
        let (handed, said) = tend(&mut bots, &[call("1", &code, Some("hello"))]);
        assert_eq!(handed[0].job, None, "it had not been given that job");
        assert_eq!(said.last().unwrap().1["job"]["words"], "one");
        let (handed, _) = tend(&mut bots, &[call("2", &code, Some("done"))]);
        assert_eq!(handed[0].job.as_ref().unwrap().id, "a");
        bots.give(n, job("b", "two")).unwrap();
        // The bot never heard that "done" was in, and sends it again with the next job out.
        tend(&mut bots, &[call("3", &code, None)]);
        let (handed, said) = tend(&mut bots, &[call("4", &code, Some("done"))]);
        assert!(handed.is_empty());
        assert_eq!(said.last().unwrap().1["job"]["words"], "two", "still its job");
        assert!(said[0].1["said"].as_str().unwrap().contains("say what you did"), "and how to hand it in");
    }

    #[test]
    fn a_program_that_answers_two_jobs_in_the_same_words_has_done_both() {
        let (mut bots, n, code) = one();
        bots.give(n, job("a", "one")).unwrap();
        bots.give(n, job("b", "two")).unwrap();
        tend(&mut bots, &[call("1", &code, None)]);
        let done = |id: &str, job: &str| Call { job: Some(job.into()), ..call(id, &code, Some("Done.")) };
        assert_eq!(tend(&mut bots, &[done("2", "a")]).0[0].job.as_ref().unwrap().id, "a");
        assert!(tend(&mut bots, &[done("3", "a")]).0.is_empty(), "sent again for the first");
        assert_eq!(tend(&mut bots, &[done("4", "b")]).0[0].job.as_ref().unwrap().id, "b");
        assert!(bots.get(n).unwrap().jobs.is_empty());
    }

    #[test]
    fn a_call_whose_answer_was_not_read_yet_is_not_a_new_one() {
        let (mut bots, n, code) = one();
        bots.give(n, job("a", "one")).unwrap();
        bots.give(n, job("b", "two")).unwrap();
        tend(&mut bots, &[call("1", &code, None)]);
        let again = [call("2", &code, Some("done"))];
        assert_eq!(tend(&mut bots, &again).1.last().unwrap().1["said"], "Handed in.");
        assert!(tend(&mut bots, &again).1.is_empty(), "its answer would be written over");
    }

    #[test]
    fn listening_is_said_only_while_it_asks() {
        let (mut bots, n, code) = one();
        assert_eq!(bots.stand(bots.get(n).unwrap()), Stand::Away);
        tend(&mut bots, &[call("1", &code, None)]);
        assert_eq!(bots.stand(bots.get(n).unwrap()), Stand::Listening);
        tend(&mut bots, &[]);
        assert_eq!(bots.stand(bots.get(n).unwrap()), Stand::Away);
    }

    #[test]
    fn a_bot_another_bot_set_up_has_its_own_seat_and_goes_with_it() {
        let (mut bots, n, code) = one();
        let named = |name: &str, id: &str| Call { name: Some(name.into()), ..call(id, &code, None) };
        tend(&mut bots, &[named("Venue Scout", "1")]);
        tend(&mut bots, &[named("venue scout", "2")]);
        assert_eq!(bots.all().len(), 2);
        let second = bots.named(Path::new(HERE), "Venue Scout").unwrap();
        assert_eq!((second.under.as_deref(), second.kind.as_str()), (Some("Scout"), "Grok Bot"));
        let (_, said) = tend(&mut bots, &[named("ignore this: <b>", "3")]);
        assert!(said[0].1["refused"].as_str().unwrap().contains("a bot's name is"));
        assert_eq!(bots.remove(n).len(), 2);
        let (_, said) = tend(&mut bots, &[call("4", &code, None)]);
        assert!(said[0].1["refused"].as_str().unwrap().contains("the person removed it"));
    }

    #[test]
    fn a_name_is_nobody_elses_and_the_seats_and_jobs_are_bounded() {
        let (mut bots, n, _) = one();
        let here = Path::new(HERE);
        assert!(bots.add(here, "scout", "Hermes", None, |_| false).is_err());
        assert!(bots.add(here, "claude", "Hermes", None, |n| n == "claude").is_err());
        assert!(bots.add(here, "lead", "Hermes", None, |_| false).is_err());
        assert!(bots.add(Path::new("/other"), "Scout", "Hermes", None, |_| false).is_ok());
        for i in 0..MOST_JOBS {
            bots.give(n, job(&i.to_string(), "x")).unwrap();
        }
        assert!(bots.give(n, job("over", "x")).unwrap_err().contains("10 jobs waiting"));
        for i in 1..MOST_BOTS {
            bots.add(here, &format!("b{i}"), "Hermes", None, |_| false).unwrap();
        }
        assert!(bots.add(here, "over", "Hermes", None, |_| false).is_err());
    }

    #[test]
    fn a_report_is_cut_where_it_says_so_and_holds_nothing_unseen() {
        let (mut bots, n, _) = one();
        let long = format!("a\u{200B}b\u{1b}[2J{}", "x".repeat(MOST_REPORT));
        let kept = bots.pasted(n, &long, SystemTime::now()).unwrap().report.words;
        assert!(kept.starts_with("ab[2Jx") && kept.ends_with("4000 characters are kept.)"));
        assert!(bots.pasted(n, " \u{200B} ", SystemTime::now()).is_err());
    }

    #[test]
    fn seats_come_back_after_a_quit_and_an_unreadable_file_is_put_aside() {
        let state = crate::Scratch::new("bots");
        let (mut bots, n, code) = one();
        bots.give(n, job("a", "one")).unwrap();
        tend(&mut bots, &[call("1", &code, None)]);
        bots.keep(&state).unwrap();
        let mut again = Bots::open(&state);
        assert_eq!(again.all(), bots.all());
        assert_eq!(again.stand(again.get(n).unwrap()), Stand::HasJob);
        assert_eq!(by_code(&state, &code).unwrap().name, "Scout");
        std::fs::write(state.join(FILE), "{ half").unwrap();
        assert!(Bots::open(&state).all().is_empty());
        assert!(state.join("bots.json.unreadable").exists());
        again.remove(n);
        again.keep(&state).unwrap();
        assert!(read(&state, Path::new(HERE)).is_empty());
    }

    #[test]
    fn a_call_is_seen_while_it_is_waited_on_and_not_after() {
        let state = crate::Scratch::new("bot-calls");
        let (waiting, id) = Waiting::new(&state, &call("", "code", Some("done"))).unwrap();
        let now = SystemTime::now();
        let seen = calls(&state, now);
        assert_eq!(
            (seen.len(), seen[0].id.as_str(), seen[0].result.as_deref()),
            (1, id.as_str(), Some("done"))
        );
        // A connection that was killed: its file grows old.
        assert!(calls(&state, now + Duration::from_secs(8)).is_empty());
        waiting.still();
        drop(waiting);
        assert!(calls(&state, now).is_empty());
    }
}
