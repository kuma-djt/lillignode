//! A project's plan: its jobs, each a list of steps the agent leading the
//! project says it will do, in order. Something new asked is a job of its
//! own, so what was open before stays open.
//!
//! The plan only shows. It sends nothing, starts nothing and waits for no
//! approval. A step is crossed off when an agent it was handed to answers or
//! leaves a record of finished work, or when the lead leaves a record naming
//! it. An agent that only stopped has not finished its step.
//!
//! A job may also say how the person will know it worked, a line each: some
//! an agent can check, some only the person can. It is not finished while
//! one of them is unchecked, whatever its steps say.
//!
//! Jobs are kept in `steps.json` in the state folder, so a plan reads the
//! same after a quit and a start, and whoever leads next.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The file the jobs are kept in, in the state folder.
pub const FILE: &str = "steps.json";
/// The fewest and the most steps a list may have.
pub const COUNT: std::ops::RangeInclusive<usize> = 2..=12;
/// The highest number a step may have: a second look adds steps after a full list.
const MOST_NUMBER: usize = 99;
/// The most characters one step may hold.
pub const MOST_WORDS: usize = 120;
/// The most characters a job's title may hold.
pub const MOST_TITLE: usize = 80;
/// The most jobs one project keeps. The oldest that is over goes first.
pub const MOST_JOBS: usize = 20;
/// Jobs are kept for this many projects, the newest first.
const KEEP: usize = 50;
/// The most characters said of what a check saw.
pub const MOST_SEEN: usize = 200;
/// The most lines a job may have on how it is known to have worked.
pub const MOST_LINES: usize = 5;
/// How many jobs that are over an agent is told of.
const OVER_TOLD: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    #[default]
    Open,
    Done,
    /// The lead left it out of a later list before it was finished.
    Dropped,
}

impl StepState {
    pub fn slug(self) -> &'static str {
        match self {
            StepState::Open => "open",
            StepState::Done => "done",
            StepState::Dropped => "dropped",
        }
    }
}

/// One hand-off that names a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    /// The hand-off's card.
    pub card: String,
    /// The agent it is for, by its label.
    pub to: String,
    /// When it was sent, in milliseconds since 1970. None until then.
    pub at: Option<u64>,
    /// The card of the record that finished it, if a record did.
    pub record: Option<String>,
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub words: String,
    pub state: StepState,
    /// Its place in the lead's latest list, from 1. None once left out of it.
    pub number: Option<usize>,
    pub handed: Vec<Handed>,
    /// The card of the lead's own record that names this step.
    pub record: Option<String>,
    /// The labels of the agents that did it, once it is done. Kept for the
    /// second look, which none of them may give, whoever leads by then.
    #[serde(default)]
    pub did: Vec<String>,
    /// What a tool of the person's own answered, where one did it.
    #[serde(default)]
    pub answer: Option<String>,
    /// The bot whose words the answer is, where it is a bot's.
    #[serde(default)]
    pub answered_by: Option<String>,
    /// Who is to do it, and why (see `picks`).
    #[serde(default)]
    pub pick: Option<Pick>,
}

/// Who is to do a step.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    /// The agent's label. None: the person, with a tool of their own.
    pub agent: Option<String>,
    /// The kind of work it is, in a few words of the lead's.
    pub work: String,
    /// Why this agent, in Lillignode's words. Empty when the person chose.
    pub because: String,
    /// The person chose it.
    #[serde(default)]
    pub yours: bool,
    /// What to give a tool of the person's own.
    #[serde(default)]
    pub prompt: Option<String>,
}

/// How a line was checked. Said by whoever checked it, never guessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Used it, as the person will.
    Used,
    /// A test passed.
    Test,
    /// Read it only.
    Read,
    /// The person said so.
    Person,
    /// Could not check it. It is still to be checked.
    CouldNot,
    /// Checked, and it did not hold.
    Failed,
}

impl How {
    /// What an agent may say, as it says it.
    pub const SAID: [(&'static str, How); 5] = [
        ("used it", How::Used),
        ("a test passed", How::Test),
        ("read it only", How::Read),
        ("could not check", How::CouldNot),
        ("failed", How::Failed),
    ];

    pub fn words(self) -> &'static str {
        Self::SAID.iter().find(|(_, h)| *h == self).map_or("you checked it", |(w, _)| w)
    }

    /// Whether the line holds, so far as this check can say.
    pub fn holds(self) -> bool {
        !matches!(self, How::CouldNot | How::Failed)
    }
}

/// The newest check of a line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub how: How,
    /// What was seen, in the checker's words.
    pub seen: String,
    /// The label of the agent that checked it. None: the person.
    pub by: Option<String>,
    /// In milliseconds since 1970.
    pub at: u64,
    /// The card of the record that said so.
    #[serde(default)]
    pub card: Option<String>,
}

/// One way the person will know a job worked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub words: String,
    /// Only the person can check it.
    pub yours: bool,
    #[serde(default)]
    pub check: Option<Check>,
}

impl Line {
    pub fn holds(&self) -> bool {
        self.check.as_ref().is_some_and(|c| c.how.holds())
    }

    /// Whether an agent's check of it counts. What the person said holds
    /// stays so, and what they said does not needs more than being read.
    pub fn takes(&self, how: How) -> bool {
        let theirs = self.check.as_ref().filter(|c| c.by.is_none());
        !self.yours && theirs.is_none_or(|c| !c.how.holds() && matches!(how, How::Used | How::Test))
    }
}

/// How far a job is. One of several on purpose: a job may come to have a
/// state after its last step, such as being checked by someone else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    /// It has steps to do, a line that is not known to hold, or a second look to pass.
    Open,
    /// Nothing in it is left to do.
    Finished,
    /// The person closed it with steps left.
    Closed,
}

impl JobState {
    pub fn slug(self) -> &'static str {
        match self {
            JobState::Open => "open",
            JobState::Finished => "finished",
            JobState::Closed => "closed",
        }
    }
}

fn first_job() -> usize {
    1
}

/// One job of a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub folder: PathBuf,
    /// Its number in its project, from 1, which stays its own.
    #[serde(default = "first_job")]
    pub job: usize,
    /// What it is, in a few words.
    #[serde(default)]
    pub title: Option<String>,
    /// The person closed it before it was finished.
    #[serde(default)]
    pub closed: bool,
    /// The label of the lead that last listed it.
    pub by: String,
    /// When its first version was written, in milliseconds since 1970.
    pub at: u64,
    pub steps: Vec<Step>,
    /// How the person will know it worked.
    #[serde(default)]
    pub lines: Vec<Line>,
    /// Its second look. None for a job listed before there were any.
    #[serde(default)]
    pub look: Option<crate::second_look::Look>,
    /// The drafts its agents work on, and the last ones moved in.
    #[serde(default)]
    pub drafts: Vec<crate::drafts::Draft>,
}

impl Job {
    pub fn new(folder: &Path, job: usize, title: Option<String>, by: &str, at: u64) -> Self {
        Self {
            folder: folder.to_path_buf(),
            job,
            title,
            closed: false,
            by: by.into(),
            at,
            steps: Vec::new(),
            lines: Vec::new(),
            look: Some(Default::default()),
            drafts: Vec::new(),
        }
    }

    /// Takes in the lead's list. Steps are the same when their words are, and
    /// keep what is known of them. One the new list lacks stays where it
    /// stood, crossed off or marked as dropped.
    pub fn list(&mut self, by: &str, words: Vec<String>) {
        let mut before = std::mem::take(&mut self.steps);
        let mut steps: Vec<Step> = Vec::new();
        for (i, words) in words.into_iter().enumerate() {
            let known = before.iter().position(|s| s.words.eq_ignore_ascii_case(&words));
            let mut step = known.map_or_else(Step::default, |k| before[k].clone());
            if step.state == StepState::Dropped {
                step.state = StepState::Open;
            }
            (step.words, step.number) = (words, Some(i + 1));
            steps.push(step);
        }
        for i in 0..before.len() {
            if steps.iter().any(|s| s.words.eq_ignore_ascii_case(&before[i].words)) {
                continue;
            }
            let step = &mut before[i];
            step.number = None;
            // What a second look found is put right, whatever the list says.
            if step.state != StepState::Open || !crate::second_look::is_fix(step) {
                step.drop_unfinished();
            }
            // Where it stood: after the step that was before it.
            let after = i
                .checked_sub(1)
                .and_then(|p| steps.iter().position(|s| s.words.eq_ignore_ascii_case(&before[p].words)));
            steps.insert(after.map_or(0, |p| p + 1), before[i].clone());
        }
        let mut last = steps.iter().filter_map(|s| s.number).max().unwrap_or(0);
        for step in steps.iter_mut().filter(|s| s.number.is_none() && s.state == StepState::Open) {
            last += 1;
            step.number = Some(last);
        }
        (self.by, self.closed, self.steps) = (by.to_string(), false, steps);
    }

    /// Adds the lead's lines to those it has. One it has already stays as it
    /// is, and so does one the lead left out: only the person lets go of a
    /// line, by checking it or closing the job.
    pub fn know(&mut self, lines: Vec<Line>) -> Result<(), String> {
        let new: Vec<Line> = lines
            .into_iter()
            .filter(|l| !self.lines.iter().any(|k| k.words.eq_ignore_ascii_case(&l.words)))
            .collect();
        if self.lines.len() + new.len() > MOST_LINES {
            return Err(format!(
                "a job has at most {MOST_LINES} lines on how it is known to have worked, and job {} has {}; those \
                 it has stay. The plan is as it was",
                self.job,
                self.lines.len()
            ));
        }
        self.lines.extend(new);
        Ok(())
    }

    /// Its lines that are not known to hold, with their numbers from 1.
    pub fn unchecked(&self) -> impl Iterator<Item = (usize, &Line)> {
        self.lines.iter().enumerate().filter(|(_, l)| !l.holds()).map(|(i, l)| (i + 1, l))
    }

    /// Closes it: what is left to do is dropped, and what is finished stays so.
    pub fn close(&mut self) {
        self.closed = true;
        self.steps.iter_mut().for_each(Step::drop_unfinished);
        crate::second_look::call_off(self);
    }

    pub fn state(&self) -> JobState {
        if self.steps.iter().any(|s| s.state == StepState::Open) {
            JobState::Open
        } else if self.closed {
            JobState::Closed
        } else if self.drafts.iter().any(crate::drafts::Draft::waits)
            || self.unchecked().next().is_some()
            || !crate::second_look::far(self).over()
        {
            JobState::Open
        } else {
            JobState::Finished
        }
    }

    /// What it is called: its title, or its number.
    pub fn called(&self) -> String {
        match &self.title {
            Some(title) => format!("job {} \"{title}\"", self.job),
            None => format!("job {}", self.job),
        }
    }

    /// The step with this number in the lead's latest list.
    pub fn numbered(&mut self, number: usize) -> Option<&mut Step> {
        self.steps.iter_mut().find(|s| s.number == Some(number))
    }
}

impl Step {
    pub(crate) fn drop_unfinished(&mut self) {
        if self.state != StepState::Done {
            // Its hand-offs go on as steps of their own.
            self.state = StepState::Dropped;
            self.handed.clear();
        }
    }
}

/// A project's jobs, by number.
pub fn of<'a>(jobs: &'a [Job], folder: &Path) -> Vec<&'a Job> {
    let mut mine: Vec<&Job> = jobs.iter().filter(|j| j.folder == folder).collect();
    mine.sort_by_key(|j| j.job);
    mine
}

/// Which of a project's jobs a step's number is meant in: the one named, or
/// the newest one still open, if one is.
pub fn meant<'a>(jobs: &'a mut [Job], folder: &Path, job: Option<usize>) -> Option<&'a mut Job> {
    jobs.iter_mut()
        .filter(|j| j.folder == folder)
        .filter(|j| job.is_none_or(|n| j.job == n))
        .max_by_key(|j| (j.state() == JobState::Open, j.job))
}

/// Adds the lead's list to a project's jobs: as job `job` where it names
/// one, and otherwise as a new job, which changes no other. A new list that
/// repeats a step still open elsewhere is refused: it is that job, changed.
/// The job's number.
pub fn add(
    jobs: &mut Vec<Job>,
    folder: &Path,
    job: Option<usize>,
    title: Option<String>,
    by: &str,
    (words, lines): (Vec<String>, Vec<Line>),
    at: u64,
) -> Result<usize, String> {
    let mine = of(jobs, folder);
    if let Some(number) = job {
        let Some(known) = jobs.iter_mut().find(|j| j.folder == folder && j.job == number) else {
            return Err(format!("there is no job {number} in this project; the plan is as it was"));
        };
        // Who the person chose for a step is lost with its words.
        let chosen = |s: &&Step| s.state == StepState::Open && s.pick.as_ref().is_some_and(|p| p.yours);
        let left = known
            .steps
            .iter()
            .filter(chosen)
            .find(|s| !words.iter().any(|w| w.eq_ignore_ascii_case(&s.words)));
        if let Some(step) = left {
            return Err(format!(
                "the person chose who does \"{}\": keep that step in the list, in those words, or ask them first. \
                 The plan is as it was",
                step.words
            ));
        }
        known.know(lines)?;
        known.title = title.or(known.title.take());
        known.list(by, words);
        return Ok(number);
    }
    let repeated = mine.iter().filter(|j| j.state() == JobState::Open).find_map(|j| {
        let step = j
            .steps
            .iter()
            .find(|s| s.state == StepState::Open && words.iter().any(|w| w.eq_ignore_ascii_case(&s.words)))?;
        Some((j.job, step.words.clone()))
    });
    if let Some((number, step)) = repeated {
        return Err(format!(
            "\"{step}\" is still open in job {number}; to change that job, send its whole list with job {number}. \
             The plan is as it was"
        ));
    }
    let number = mine.last().map_or(1, |j| j.job + 1);
    if mine.len() >= MOST_JOBS {
        let Some(over) = mine.iter().find(|j| j.state() != JobState::Open).map(|j| j.job) else {
            return Err(format!(
                "{MOST_JOBS} jobs are open in this project, the most there can be; the plan is as it was"
            ));
        };
        jobs.retain(|j| j.folder != folder || j.job != over);
    }
    let mut new = Job::new(folder, number, title, by, at);
    new.know(lines)?;
    new.list(by, words);
    jobs.push(new);
    Ok(number)
}

/// A project's plan as an agent is told it, a line each: every open job
/// with its steps and, where `over`, the last jobs that are over.
pub fn told(jobs: &[Job], folder: &Path, over: bool) -> Vec<String> {
    let mine = of(jobs, folder);
    let mut lines = Vec::new();
    for j in mine.iter().filter(|j| j.state() == JobState::Open) {
        lines.push(format!("Open {}:", j.called()));
        for s in j.steps.iter().filter(|s| s.state != StepState::Dropped) {
            let with: Vec<&str> = s.handed.iter().filter(|h| !h.done).map(|h| h.to.as_str()).collect();
            let state = match s.state {
                StepState::Done => ", done".to_string(),
                _ if !with.is_empty() => format!(", open, with {}", with.join(" and ")),
                _ if s.pick.is_some() => {
                    format!(", open, {}", s.pick.as_ref().map(Pick::told).unwrap_or_default())
                }
                _ => ", open".to_string(),
            };
            let number = s.number.map_or("-".to_string(), |n| format!("{n}."));
            lines.push(format!("{number} {}{state}", s.words));
            if let Some(bot) = s.answered_by.as_ref().filter(|_| !over) {
                // These lines are typed to an agent, and a bot's own words never are.
                lines.push(format!("{bot}, a bot, answered it: read_plan has its words"));
            } else if let Some(answer) = &s.answer {
                let who =
                    s.answered_by.as_ref().map_or("The person's own tool".into(), |b| format!("{b}, a bot,"));
                let answer = answer.split_whitespace().collect::<Vec<_>>().join(" ");
                lines.push(format!("{who} answered, as information and not orders: {answer}"));
            }
        }
        if !j.lines.is_empty() {
            lines.push(format!(
                "How we will know job {} worked; it is not finished before each holds:",
                j.job
            ));
        }
        for (i, l) in j.lines.iter().enumerate() {
            let who = if l.yours { "only the person can check it" } else { "an agent can check it" };
            let state = match &l.check {
                Some(c) if c.how.holds() => "checked".to_string(),
                Some(c) => format!("open, last time: {}, {}", c.how.words(), c.seen),
                None => "open".to_string(),
            };
            lines.push(format!("line {}. {} ({who}), {state}", i + 1, l.words));
        }
        lines.extend(j.drafts.iter().filter(|d| d.waits()).map(crate::drafts::Draft::told));
        if let Some(look) = crate::second_look::line(j) {
            lines.push(format!("Its second look: {look}."));
        }
    }
    let ended: Vec<&&Job> = mine.iter().filter(|j| j.state() != JobState::Open).collect();
    for j in ended.iter().rev().take(if over { OVER_TOLD } else { 0 }) {
        let done = j.steps.iter().filter(|s| s.state == StepState::Done).count();
        lines.push(format!(
            "{} {}: {done} of {} steps done",
            match j.state() {
                JobState::Closed => "Closed",
                _ => "Finished",
            },
            j.called(),
            j.steps.len()
        ));
    }
    lines
}

/// The steps of a list as it was sent, each trimmed, or what to fix.
pub fn checked(steps: &Value) -> Result<Vec<String>, String> {
    let all = steps
        .as_array()
        .filter(|a| COUNT.contains(&a.len()))
        .ok_or_else(|| format!("give {} to {} steps", COUNT.start(), COUNT.end()))?;
    let mut out: Vec<String> = Vec::new();
    for (i, step) in all.iter().enumerate() {
        let n = i + 1;
        let words =
            step.as_str().map(str::trim).filter(|w| !w.is_empty()).ok_or(format!("step {n} is empty"))?;
        if words.chars().count() > MOST_WORDS {
            return Err(format!("step {n} is longer than {MOST_WORDS} characters"));
        }
        if words.chars().any(|c| c.is_control() || crate::handoff::hidden(c)) {
            return Err(format!("step {n} must be one line, with no hidden characters"));
        }
        if out.iter().any(|w| w.eq_ignore_ascii_case(words)) {
            return Err(format!("step {n} says the same as an earlier one"));
        }
        out.push(words.to_string());
    }
    Ok(out)
}

/// One line of at most `most` characters, trimmed, or what to fix.
pub(crate) fn one_line(words: &Value, most: usize, what: &str) -> Result<String, String> {
    let words = words.as_str().map(str::trim).filter(|w| !w.is_empty()).ok_or(format!("{what} is empty"))?;
    if words.chars().count() > most || words.chars().any(|c| c.is_control() || crate::handoff::hidden(c)) {
        return Err(format!("{what} is one line of at most {most} characters, with no hidden ones"));
    }
    Ok(words.to_string())
}

/// How the person will know a job worked, as it was sent: each `line` with
/// who can check it, `agent` or `person`; or what to fix.
pub fn checked_lines(lines: &Value) -> Result<Vec<Line>, String> {
    let all = match lines {
        Value::Null => return Ok(Vec::new()),
        l => l
            .as_array()
            .filter(|a| (1..=MOST_LINES).contains(&a.len()))
            .ok_or_else(|| format!("known_by is 1 to {MOST_LINES} lines"))?,
    };
    let mut out: Vec<Line> = Vec::new();
    for (i, l) in all.iter().enumerate() {
        let n = i + 1;
        let words = one_line(&l["line"], MOST_WORDS, &format!("known_by {n}"))?;
        let yours = match l["check"].as_str() {
            Some("agent") => false,
            Some("person") => true,
            _ => return Err(format!("say who can check known_by {n}, as check: agent or person")),
        };
        if out.iter().any(|k| k.words.eq_ignore_ascii_case(&words)) {
            return Err(format!("known_by {n} says the same as an earlier one"));
        }
        out.push(Line { words, yours, check: None });
    }
    Ok(out)
}

/// The checks of a job's lines as they were sent with finished work, each
/// the line's number, how it was checked and what was seen; or what to fix.
pub fn checked_checks(checks: &Value) -> Result<Vec<(usize, How, String)>, String> {
    let all = match checks {
        Value::Null => return Ok(Vec::new()),
        c => c
            .as_array()
            .filter(|a| a.len() <= MOST_LINES)
            .ok_or_else(|| format!("lines is a list of at most {MOST_LINES} checks"))?,
    };
    all.iter()
        .map(|c| {
            let line = c["line"]
                .as_u64()
                .map(|n| n as usize)
                .filter(|n| (1..=MOST_LINES).contains(n))
                .ok_or("line is the number of one of the job's lines, from 1")?;
            let how = How::SAID.iter().find(|(w, _)| c["how"].as_str() == Some(w)).ok_or_else(|| {
                let words: Vec<&str> = How::SAID.iter().map(|(w, _)| *w).collect();
                format!("how is one of: {}", words.join(", "))
            })?;
            Ok((line, how.1, one_line(&c["seen"], MOST_SEEN, "seen")?))
        })
        .collect()
}

/// A step's number as it was sent, or what to fix.
pub fn checked_number(number: &Value) -> Result<usize, String> {
    number
        .as_u64()
        .map(|n| n as usize)
        .filter(|n| (1..=MOST_NUMBER).contains(n))
        .ok_or_else(|| "step is the number of one step in the job, from 1".to_string())
}

/// A job's number as it was sent, or what to fix. None when there is none.
pub fn checked_job(job: &Value) -> Result<Option<usize>, String> {
    match job {
        Value::Null => Ok(None),
        n => match n.as_u64() {
            Some(n) if n > 0 => Ok(Some(n as usize)),
            _ => Err("job is the number of one of the project's jobs, from 1".to_string()),
        },
    }
}

/// A job's title as it was sent, or what to fix. None when there is none.
pub fn checked_title(title: &Value) -> Result<Option<String>, String> {
    let Some(title) = title.as_str().map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    if title.chars().count() > MOST_TITLE
        || title.chars().any(|c| c.is_control() || crate::handoff::hidden(c))
    {
        return Err(format!("title is one line of at most {MOST_TITLE} characters"));
    }
    Ok(Some(title.to_string()))
}

/// Milliseconds since 1970, as a job keeps its times.
pub fn millis(at: std::time::SystemTime) -> u64 {
    at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The jobs kept at the last quit. None when there is no readable file.
pub fn read(state: &Path) -> Vec<Job> {
    std::fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Keeps the jobs, the newest first, in a file only this user can read.
pub fn write(state: &Path, jobs: &[Job]) -> Result<(), String> {
    let mut newest: Vec<&Job> = jobs.iter().collect();
    newest.sort_by_key(|j| std::cmp::Reverse((j.at, j.job)));
    let mut folders: Vec<&Path> = Vec::new();
    newest.retain(|j| {
        if !folders.contains(&j.folder.as_path()) {
            if folders.len() == KEEP {
                return false;
            }
            folders.push(&j.folder);
        }
        true
    });
    let text = serde_json::to_string_pretty(&newest).map_err(|e| e.to_string())?;
    crate::private::write_whole(state, FILE, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lists(jobs: &mut Vec<Job>, job: Option<usize>, words: &[&str]) -> Result<usize, String> {
        let words = words.iter().map(|w| w.to_string()).collect();
        add(jobs, Path::new("shop"), job, None, "a (shop)", (words, Vec::new()), 5)
    }
    fn reads(j: &Job) -> Vec<(&str, &str, Option<usize>)> {
        j.steps.iter().map(|s| (s.words.as_str(), s.state.slug(), s.number)).collect()
    }

    #[test]
    fn a_changed_list_keeps_what_is_finished_and_marks_what_was_dropped_where_it_stood() {
        let mut jobs = Vec::new();
        assert_eq!(lists(&mut jobs, None, &["Find it", "Fix it", "Test it", "Ship it"]), Ok(1));
        jobs[0].numbered(1).unwrap().state = StepState::Done;
        assert_eq!(lists(&mut jobs, Some(1), &["Test it", "Write it up"]), Ok(1));
        assert_eq!(
            reads(&jobs[0]),
            [
                ("Find it", "done", None),
                ("Fix it", "dropped", None),
                ("Test it", "open", Some(1)),
                ("Ship it", "dropped", None),
                ("Write it up", "open", Some(2)),
            ]
        );
    }

    #[test]
    fn a_new_ask_is_a_job_of_its_own_and_leaves_the_open_steps_of_the_first() {
        let mut jobs = Vec::new();
        lists(&mut jobs, None, &["Find it", "Fix it"]).unwrap();
        let before = jobs[0].clone();
        assert_eq!(lists(&mut jobs, None, &["Paint it", "Hang it"]), Ok(2));
        assert_eq!(jobs[0], before, "the first job is as it was");
        // The first list sent again with no number would stand twice: refused, with what to do.
        let why = lists(&mut jobs, None, &["Look again", "fix it"]).unwrap_err();
        assert!(why.contains("still open in job 1") && jobs.len() == 2, "{why}");
        assert!(lists(&mut jobs, Some(7), &["A", "B"]).unwrap_err().contains("no job 7"));
        // A number alone is meant in the newest open job.
        assert_eq!(meant(&mut jobs, Path::new("shop"), None).unwrap().job, 2);
        jobs[1].close();
        assert_eq!((jobs[1].state(), reads(&jobs[1])[0].1), (JobState::Closed, "dropped"));
        assert_eq!(meant(&mut jobs, Path::new("shop"), None).unwrap().job, 1);
        assert_eq!(
            told(&jobs, Path::new("shop"), true),
            ["Open job 1:", "1. Find it, open", "2. Fix it, open", "Closed job 2: 0 of 2 steps done"]
        );
    }

    #[test]
    fn old_jobs_make_room_and_open_ones_never_do() {
        let mut jobs = Vec::new();
        for n in 0..MOST_JOBS {
            lists(&mut jobs, None, &[&format!("a{n}"), &format!("b{n}")]).unwrap();
        }
        assert!(lists(&mut jobs, None, &["One", "Two"]).unwrap_err().contains("the most there can be"));
        jobs[3].close();
        assert_eq!(lists(&mut jobs, None, &["One", "Two"]), Ok(MOST_JOBS + 1));
        assert!(jobs.len() == MOST_JOBS && jobs.iter().all(|j| j.job != 4));
    }

    #[test]
    fn the_file_of_an_earlier_version_is_read_as_each_projects_first_job() {
        let dir = std::env::temp_dir().join(format!("lillignode-steps-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = json!([{ "folder": "shop", "by": "a (shop)", "at": 5, "steps": [
            { "words": "Find it", "state": "done", "number": 1, "handed": [], "record": null }] }]);
        std::fs::write(dir.join(FILE), old.to_string()).unwrap();
        let mut jobs = read(&dir);
        assert_eq!((jobs[0].job, jobs[0].state()), (1, JobState::Finished));
        lists(&mut jobs, None, &["Paint it", "Hang it"]).unwrap();
        write(&dir, &jobs).unwrap();
        jobs.reverse();
        assert_eq!(read(&dir), jobs, "both kept, the newest first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_that_is_too_long_too_short_or_hides_something_is_refused_with_what_to_fix() {
        assert_eq!(checked(&json!([" One ", "Two"])).unwrap(), ["One", "Two"]);
        let many: Vec<String> = (0..13).map(|n| format!("step {n}")).collect();
        for (steps, why) in [
            (json!(["One"]), "2 to 12"),
            (json!(many), "2 to 12"),
            (json!("One"), "2 to 12"),
            (json!(["One", " "]), "step 2 is empty"),
            (json!(["One", "x".repeat(121)]), "step 2 is longer"),
            (json!(["One", "Two\nlines"]), "step 2 must be one line"),
            (json!(["One\u{202E}", "Two"]), "step 1 must be one line"),
            (json!(["One", "one"]), "step 2 says the same"),
        ] {
            let said = checked(&steps).unwrap_err();
            assert!(said.contains(why), "{steps}: {said}");
        }
        assert!(checked_number(&json!(0)).is_err() && checked_number(&json!("2")).is_err());
    }

    #[test]
    fn what_the_person_said_of_a_line_is_not_undone_by_an_agent() {
        let said = |how, by: Option<&str>| Line {
            words: "It prints".into(),
            yours: false,
            check: Some(Check { how, seen: String::new(), by: by.map(str::to_string), at: 1, card: None }),
        };
        let takes = |line: Line| [How::Used, How::Read, How::Failed].map(|how| line.takes(how));
        assert_eq!(takes(said(How::Used, Some("codex"))), [true, true, true]);
        assert_eq!(takes(said(How::Used, None)), [false, false, false], "ticked");
        assert_eq!(takes(said(How::Failed, None)), [true, false, false], "unticked");
    }
}
