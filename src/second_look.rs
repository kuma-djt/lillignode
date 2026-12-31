//! The second look: before a big job is over, an agent that did none of it
//! checks what came of it. It is given the result, not how it was reached;
//! it sends back only what it can show is wrong; and after two looks that
//! each found something, the person says what is to happen.
//!
//! Who looks, what they are asked, and how far a job's look is, are decided
//! here. The engine types the words and takes the answer in.

use crate::picks::{name, Able, Left};
use crate::projects::Care;
use crate::steps::{Job, Step, StepState};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A job of this many steps is a big one.
pub const BIG: usize = 4;
/// Looks in a row that may each find something before the person is asked.
pub const ROUNDS: usize = 2;
/// The most faults, and the most remarks, one look may name.
pub const MOST_FOUND: usize = 5;
/// The most characters a fault or a remark is named in.
const MOST_WHAT: usize = 200;
/// The most characters that show a fault: a command and what it printed, or a source.
const MOST_SHOWN: usize = 800;
/// The step a look that found something adds to the job.
const FIX: &str = "Fix what the second look found";

/// Something wrong, with what shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub what: String,
    /// The command and what it printed, or the source.
    pub shown: String,
}

/// What a look found. No faults is as good an answer as any.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub faults: Vec<Fault>,
    /// Matters of taste, and what was wrong before the job: sent back to nobody.
    pub remarks: Vec<String>,
}

/// One look, asked of one agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    /// The label of the agent that was asked.
    pub by: String,
    /// The finished steps it was asked about.
    pub steps: Vec<String>,
    /// None until it has answered.
    pub found: Option<Found>,
}

impl Round {
    fn faulty(&self) -> bool {
        self.found.as_ref().is_some_and(|f| !f.faults.is_empty())
    }
}

/// What is kept of a job's second look.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// What the person said: that there is to be one, or that there is not.
    #[serde(default)]
    pub asked: Option<bool>,
    /// How much care the project's jobs were to be done with, while this one was open.
    #[serde(default, skip_serializing_if = "Care::is_normal")]
    pub care: Care,
    /// The lead said the result is to be sent, published or spent on.
    #[serde(default)]
    pub goes_out: bool,
    #[serde(default)]
    pub rounds: Vec<Round>,
    /// Looks the person allowed beyond `ROUNDS`.
    #[serde(default)]
    pub more: usize,
    /// The lead has been told that nobody here can look.
    #[serde(default)]
    pub nobody: bool,
}

impl Look {
    /// Goes by the project's setting from now on. One that has begun is
    /// finished as it began: what it found is not dropped by a setting.
    /// Whether that changed it.
    pub fn go_by(&mut self, care: Care) -> bool {
        let new = self.rounds.is_empty() && self.care != care;
        if new {
            self.care = care;
        }
        new
    }

    /// What the job made has changed since: a look that found nothing in what
    /// was there before, or has not answered yet, has seen none of it.
    pub fn unsee_all(&mut self) {
        self.rounds.iter_mut().filter(|r| !r.faulty()).for_each(|r| r.steps.clear());
    }

    /// A step is done anew: what any look saw of it is not what is there now.
    pub fn unsee(&mut self, step: &str) {
        self.rounds.iter_mut().for_each(|r| r.steps.retain(|s| s != step));
    }
}

/// How far a job's second look is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Far {
    /// The job is to have none.
    Off,
    /// It comes once the steps are done.
    ToCome,
    /// Its steps are done and it is to be asked for, and nobody here can.
    Nobody,
    /// An agent has been asked and has not answered.
    With,
    /// It found something, which is being put right.
    Fixing,
    /// Every look it may have found something: the person says what now.
    Yours,
    Passed,
}

impl Far {
    pub fn slug(self) -> &'static str {
        match self {
            Far::Off => "off",
            Far::ToCome => "to-come",
            Far::Nobody => "nobody",
            Far::With => "with",
            Far::Fixing => "fixing",
            Far::Yours => "yours",
            Far::Passed => "passed",
        }
    }

    /// Whether the job may be over as far as its look goes.
    pub fn over(self) -> bool {
        matches!(self, Far::Off | Far::Passed)
    }
}

fn done(job: &Job) -> Vec<&Step> {
    job.steps.iter().filter(|s| s.state == StepState::Done).collect()
}

/// Whether a job is to have a second look. What the person said of this job
/// comes first; then the project's setting: on Light none has one, on Normal a
/// big one and one whose result goes out, and on Thorough every one.
fn wanted(job: &Job) -> bool {
    let Some(look) = &job.look else { return false };
    let steps = job.steps.iter().filter(|s| s.state != StepState::Dropped).count();
    look.asked.unwrap_or(match look.care {
        Care::Light => false,
        Care::Normal => look.goes_out || steps >= BIG,
        Care::Thorough => steps > 0,
    })
}

pub fn far(job: &Job) -> Far {
    let Some(look) = job.look.as_ref().filter(|_| wanted(job)) else { return Far::Off };
    let left = job.steps.iter().any(|s| s.state == StepState::Open);
    let failed = look.rounds.iter().rev().take_while(|r| r.faulty()).count();
    match look.rounds.last() {
        Some(r) if r.found.is_none() => Far::With,
        Some(_) if failed >= ROUNDS + look.more => Far::Yours,
        Some(r) if r.faulty() && left => Far::Fixing,
        // Steps finished since it passed have not been looked at.
        Some(r) if !r.faulty() && !left && done(job).iter().all(|s| r.steps.contains(&s.words)) => {
            Far::Passed
        }
        _ if left => Far::ToCome,
        _ if look.nobody => Far::Nobody,
        _ => Far::ToCome,
    }
}

/// Whether an agent is to be asked for a look now.
pub fn due(job: &Job) -> bool {
    !job.closed
        && !job.steps.iter().any(|s| s.state == StepState::Open)
        // What it is to look at is not in the project yet.
        && !job.drafts.iter().any(crate::drafts::Draft::waits)
        && matches!(far(job), Far::ToCome | Far::Nobody)
}

/// Whether a step is one a look added.
pub fn is_fix(step: &Step) -> bool {
    step.words.starts_with(FIX)
}

/// Calls off a look that nobody has answered, with what the last one found
/// that is not put right yet. Whom it was asked of.
pub fn call_off(job: &mut Job) -> Option<String> {
    job.steps.iter_mut().filter(|s| is_fix(s) && s.state == StepState::Open).for_each(Step::drop_unfinished);
    let rounds = &mut job.look.as_mut()?.rounds;
    rounds.pop_if(|r| r.found.is_none()).map(|r| r.by)
}

/// Who did a step: as it was noted when it was done, or else those it was
/// handed to, or the one that leads the job.
fn did<'a>(job: &'a Job, step: &'a Step) -> Vec<&'a str> {
    if !step.did.is_empty() {
        return step.did.iter().map(String::as_str).collect();
    }
    let handed: Vec<&str> = step.handed.iter().map(|h| h.to.as_str()).collect();
    match step.pick.as_ref().filter(|p| p.agent.is_none()) {
        // The person did it with a tool of their own.
        Some(_) if handed.is_empty() => Vec::new(),
        _ if handed.is_empty() => vec![&job.by],
        _ => handed,
    }
}

/// Who is to look: never one that did any of it. The one that looked before
/// knows what it found, so it checks the fix. Else another maker's agent,
/// then one on another model, then any; and of those one that is free, and
/// one that does not lead.
pub fn who<'a>(job: &Job, crew: &'a [Able]) -> Option<&'a Able> {
    let done = done(job);
    let did: Vec<&str> = done.iter().flat_map(|s| did(job, s)).collect();
    let builders: Vec<&Able> = crew.iter().filter(|c| did.contains(&c.label.as_str())).collect();
    let before = job.look.as_ref().and_then(|l| l.rounds.last()).map(|r| r.by.as_str());
    crew.iter()
        .filter(|c| !did.contains(&c.label.as_str()) && !matches!(c.left, Left::Nothing(_)))
        .min_by_key(|c| {
            let same_maker = builders.iter().any(|b| b.kind == c.kind);
            let same_model = builders.iter().any(|b| b.kind == c.kind && b.model == c.model);
            (before != Some(c.label.as_str()), same_maker, same_model, !c.free, c.lead)
        })
}

/// What the one that looks is given: what was asked for, and where what came
/// of it is. Not how or why it was done, which would only talk it round.
pub fn asks(goal: Option<&str>, job: &Job, results: &[String]) -> String {
    let mut words = format!("A second look at {}, which you did not work on.", job.called());
    if let Some(goal) = goal {
        words.push_str(&format!(" The project's goal: {goal}."));
    }
    let last = job.look.as_ref().and_then(|l| l.rounds.iter().rev().find(|r| r.found.is_some()));
    match last.filter(|r| r.faulty()).and_then(|r| r.found.as_ref()) {
        Some(found) => {
            let faults: Vec<String> =
                found.faults.iter().map(|f| format!("{} (shown by: {})", f.what, f.shown)).collect();
            words.push_str(&format!(
                " Check only whether this was put right, and that putting it right broke nothing: {}.",
                faults.join("; ")
            ));
            // What was done since for another reason has not been looked at.
            let seen = &last.map(|r| r.steps.as_slice()).unwrap_or_default();
            let new: Vec<&str> = done(job)
                .into_iter()
                .filter(|s| !is_fix(s) && !seen.contains(&s.words))
                .map(|s| s.words.as_str())
                .collect();
            if !new.is_empty() {
                words.push_str(&format!(" And look at what was done since: {}.", new.join("; ")));
            }
        }
        None => {
            let steps: Vec<&str> = done(job).iter().map(|s| s.words.as_str()).collect();
            words.push_str(&format!(" What was to be done: {}.", steps.join("; ")));
        }
    }
    if !results.is_empty() {
        words.push_str(&format!(" What came of it: {}.", results.join("; ")));
    }
    let lines: Vec<String> = (1..)
        .zip(&job.lines)
        .filter(|(_, l)| !l.yours)
        .map(|(n, l)| format!("line {n}: {}", l.words))
        .collect();
    if !lines.is_empty() {
        words.push_str(&format!(" In the end this has to be so, and you check each: {}.", lines.join("; ")));
    }
    words.push_str(&format!(
        " Use it or run it where you can, rather than only read it. A fault is something wrong that you can show: the \
         command and what it printed, or the source. What was wrong before this job, and what is a matter of taste, \
         is a remark. Finding nothing is a good answer. Change nothing. Then call second_look with job {}.",
        job.job
    ));
    words
}

/// A look's answer as it was sent, or what to fix.
pub fn checked(faults: &Value, remarks: &Value) -> Result<Found, String> {
    let list = |v: &Value, what: &str| match v {
        Value::Null => Ok(Vec::new()),
        v => v
            .as_array()
            .filter(|a| a.len() <= MOST_FOUND)
            .cloned()
            .ok_or(format!("{what} is a list of at most {MOST_FOUND}: the worst first")),
    };
    let mut found = Found::default();
    for (n, f) in (1..).zip(list(faults, "faults")?) {
        let what = crate::steps::one_line(&f["what"], MOST_WHAT, &format!("what of fault {n}"))?;
        let shown = f["shown"].as_str().map(str::trim).unwrap_or_default();
        if shown.is_empty() {
            return Err(format!(
                "fault {n} has nothing that shows it. Give the command and what it printed, or the source, as \
                 shown; or make it a remark"
            ));
        }
        if shown.chars().count() > MOST_SHOWN || crate::handoff::bad_words(shown).is_some() {
            return Err(format!(
                "shown of fault {n} is text of at most {MOST_SHOWN} characters, with no control characters"
            ));
        }
        found.faults.push(Fault { what, shown: shown.into() });
    }
    for (n, r) in (1..).zip(list(remarks, "remarks")?) {
        found.remarks.push(crate::steps::one_line(&r, MOST_WHAT, &format!("remark {n}"))?);
    }
    Ok(found)
}

/// Adds the step that puts right what the last look found.
pub fn add_fix(job: &mut Job) {
    let mut words = FIX.to_string();
    let mut nth = 2;
    while job.steps.iter().any(|s| s.words.eq_ignore_ascii_case(&words)) {
        words = format!("{FIX} ({nth})");
        nth += 1;
    }
    let number = job.steps.iter().filter_map(|s| s.number).max().unwrap_or(0) + 1;
    job.steps.push(Step { words, number: Some(number), ..Step::default() });
}

/// What the lead is told of a look that has answered.
pub fn told(job: &Job, by: &str, found: &Found) -> String {
    let (who, called) = (name(by), job.called());
    let remarks = match found.remarks.is_empty() {
        true => String::new(),
        false => format!(" It remarks, for you to weigh: {}.", found.remarks.join("; ")),
    };
    let faults: Vec<String> =
        found.faults.iter().map(|f| format!("{} (shown by: {})", f.what, f.shown)).collect();
    match far(job) {
        Far::Yours => format!(
            "{who} looked at {called} again and it is still wrong: {}. Stop changing it. Ask yourself whether the \
             approach is right, and tell the person with raise_card what you would do differently. They say what \
             happens next.{remarks}",
            faults.join("; ")
        ),
        _ if !faults.is_empty() => {
            let step = job.steps.iter().rev().find(|s| s.state == StepState::Open).and_then(|s| s.number);
            let step = step.map_or(String::new(), |n| format!(" That is step {n}: have it done and recorded as such,"));
            format!(
                "{who} looked at {called} and found: {}. Find out why, and put that right.{step} and it is looked at \
                 once more.{remarks}",
                faults.join("; ")
            )
        }
        _ => format!("{who} looked at {called} and found nothing wrong.{remarks}"),
    }
}

/// A job's look in a few words, for an agent that reads the plan.
pub fn line(job: &Job) -> Option<String> {
    let look = job.look.as_ref()?;
    let by = look.rounds.last().map_or("", |r| name(&r.by));
    Some(match far(job) {
        Far::Off => return None,
        Far::ToCome if due(job) => "waits for an agent to be free".into(),
        Far::ToCome => "to come, once the steps are done".into(),
        Far::Nobody => "nobody here can be asked: each did some of the work, or cannot answer".into(),
        Far::With => format!("{by} is looking"),
        Far::Fixing => format!("{by} found something, which is being put right"),
        Far::Yours => format!("{by} found it wrong again; the person says what happens next"),
        Far::Passed => format!("{by} found nothing wrong"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn able(label: &str, kind: &str, model: &str) -> Able {
        Able {
            label: label.into(),
            kind: kind.into(),
            model: Some(model.into()),
            left: Left::Unknown,
            lead: label == "claude (shop)",
            free: true,
        }
    }

    fn job(steps: &[(&str, &str)]) -> Job {
        let mut job = Job::new(std::path::Path::new("/shop"), 1, None, "claude (shop)", 1);
        job.list("claude (shop)", steps.iter().map(|(w, _)| w.to_string()).collect());
        for (step, (_, to)) in job.steps.iter_mut().zip(steps) {
            step.state = StepState::Done;
            if !to.is_empty() {
                let to = to.to_string();
                step.handed = vec![crate::steps::Handed {
                    card: "c".into(),
                    to,
                    at: Some(1),
                    record: None,
                    done: true,
                }];
            }
        }
        job
    }

    fn answered(job: &mut Job, faults: Value) {
        let steps = job.steps.iter().map(|s| s.words.clone()).collect();
        let found = checked(&faults, &Value::Null).unwrap();
        let bad = !found.faults.is_empty();
        job.look.as_mut().unwrap().rounds.push(Round {
            by: "codex (shop)".into(),
            steps,
            found: Some(found),
        });
        if bad && far(job) != Far::Yours {
            add_fix(job);
        }
    }

    #[test]
    fn a_big_job_is_looked_at_and_a_small_one_only_where_it_goes_out_or_the_person_asks() {
        let small = [("Write it", ""), ("Send it", "")];
        let big = [("Find it", ""), ("Fix it", ""), ("Test it", ""), ("Tell them", "")];
        assert_eq!(far(&job(&small)), Far::Off);
        assert!(due(&job(&big)));
        let mut out = job(&small);
        out.look.as_mut().unwrap().goes_out = true;
        assert!(due(&out));
        out.look.as_mut().unwrap().asked = Some(false);
        assert_eq!(far(&out), Far::Off);
        // One listed before there were second looks is left as it was.
        let mut old = job(&big);
        old.look = None;
        assert_eq!(far(&old), Far::Off);
    }

    #[test]
    fn whoever_did_any_of_it_does_not_look_and_another_maker_comes_first() {
        let crew = [
            able("claude (shop)", "Claude Code", "Opus"),
            able("claude 2 (shop)", "Claude Code", "Opus"),
            able("haiku (shop)", "Claude Code", "Haiku"),
            able("codex (shop)", "Codex", "GPT"),
        ];
        let label = |j: &Job, crew: &[Able]| who(j, crew).map(|c| c.label.clone());
        let mine = job(&[("Write it", "")]);
        assert_eq!(label(&mine, &crew).as_deref(), Some("codex (shop)"));
        assert_eq!(label(&mine, &crew[..3]).as_deref(), Some("haiku (shop)"), "then another model");
        assert_eq!(label(&mine, &crew[..2]).as_deref(), Some("claude 2 (shop)"), "then a fresh one");
        assert_eq!(label(&mine, &crew[..1]), None, "never the one that did it");
        let both = job(&[("Write it", ""), ("Fix it", "codex (shop)")]);
        assert_eq!(label(&both, &[crew[0].clone(), crew[3].clone()]), None);
        let given = job(&[("Write it", "codex (shop)")]);
        assert_eq!(label(&given, &[crew[0].clone(), crew[3].clone()]).as_deref(), Some("claude (shop)"));
    }

    #[test]
    fn a_fault_needs_what_shows_it_and_nothing_found_is_an_answer() {
        assert!(checked(&json!([{ "what": "The price is wrong" }]), &Value::Null)
            .unwrap_err()
            .contains("shows it"));
        assert!(checked(&json!([{ "what": "The price is wrong", "shown": " " }]), &Value::Null).is_err());
        let found = checked(&json!([]), &json!(["The title could be shorter"])).unwrap();
        assert!(found.faults.is_empty() && found.remarks.len() == 1);
    }

    #[test]
    fn after_two_looks_that_found_something_the_person_says_what_now() {
        let mut j = job(&[("Find it", ""), ("Fix it", ""), ("Test it", ""), ("Tell them", "")]);
        let fault = json!([{ "what": "The price is 5, not 4", "shown": "price.txt says 5" }]);
        answered(&mut j, fault.clone());
        assert_eq!((far(&j), j.steps.len(), j.steps[4].number), (Far::Fixing, 5, Some(5)));
        j.steps[4].state = StepState::Done;
        assert!(due(&j));
        let words = asks(None, &j, &[]);
        assert!(
            words.contains("Check only whether this was put right") && words.contains("price.txt says 5")
        );
        assert!(!words.contains("What was to be done"), "only the fix");
        answered(&mut j, fault);
        assert_eq!((far(&j), j.steps.len()), (Far::Yours, 5));
        assert!(!due(&j), "no third look by itself");
        let look = j.look.clone().unwrap();
        assert!(told(&j, "codex (shop)", look.rounds[1].found.as_ref().unwrap()).contains("Stop changing it"));
    }

    #[test]
    fn a_step_added_after_a_fault_is_named_in_the_next_look() {
        let mut j = job(&[("Find it", ""), ("Fix it", ""), ("Test it", ""), ("Tell them", "")]);
        answered(&mut j, json!([{ "what": "The price is 5, not 4", "shown": "price.txt says 5" }]));
        j.steps[4].state = StepState::Done;
        j.steps.push(Step { words: "Print the list".into(), state: StepState::Done, ..Step::default() });
        let words = asks(None, &j, &[]);
        assert!(words.contains("done since: Print the list."), "{words}");
    }

    #[test]
    fn a_full_list_sent_again_keeps_the_step_that_puts_a_fault_right() {
        let words: Vec<String> = (1..=12).map(|n| format!("Step {n}")).collect();
        let mut j = job(&[]);
        j.list("claude (shop)", words.clone());
        j.steps.iter_mut().for_each(|s| s.state = StepState::Done);
        answered(&mut j, json!([{ "what": "The price is 5, not 4", "shown": "price.txt says 5" }]));
        j.list("claude (shop)", words);
        let fix = j.steps.iter().find(|s| is_fix(s)).unwrap();
        assert_eq!((fix.state, fix.number, far(&j)), (StepState::Open, Some(13), Far::Fixing));
    }

    #[test]
    fn a_step_finished_after_a_look_that_passed_is_looked_at_too() {
        let mut j = job(&[("Find it", ""), ("Fix it", ""), ("Test it", ""), ("Tell them", "")]);
        answered(&mut j, json!([]));
        assert_eq!(far(&j), Far::Passed);
        j.steps.push(Step { words: "One more".into(), state: StepState::Done, ..Step::default() });
        assert!(due(&j));
    }
}
