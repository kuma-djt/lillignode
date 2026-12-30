//! Which agent does each step of a job, and why. The lead picks; Lillignode
//! checks that the agent is there and that the reason is so, and says the
//! reason in its own words. The person changes a pick on the plan, or does
//! the step with a tool of their own, and what they chose stands.
//!
//! A reason is one of a few that can be shown to be true. Only that a
//! lighter model is enough cannot: that is the lead's to judge, and is said
//! to be its judgment.

use crate::steps::{Job, Pick, Step, StepState};
use serde_json::Value;

/// The most characters of an answer brought from a tool of the person's own.
pub const MOST_ANSWER: usize = 4000;
/// The most characters a kind of work may hold.
const MOST_WORK: usize = 40;

/// How much of its plan an agent has left.
#[derive(Clone, Debug, PartialEq)]
pub enum Left {
    /// In percent, of the window with the least left.
    Percent(f64),
    /// Nothing, and when that window starts again, where that is known.
    Nothing(Option<String>),
    Unknown,
}

impl Left {
    /// What a vendor's plan has left. A window that has started again since
    /// it was read says nothing of now.
    pub fn of(plan: Option<&crate::hub::Plan>, now: u64) -> Self {
        let Some(crate::hub::Plan::Read { windows, .. }) = plan else { return Left::Unknown };
        let least = windows
            .iter()
            .filter(|w| w.resets_at.is_none_or(|at| at > now))
            .max_by(|a, b| a.used_percent.total_cmp(&b.used_percent));
        match least {
            None => Left::Unknown,
            Some(w) if w.used_percent >= 100.0 => Left::Nothing(w.resets_at.map(crate::notes::minute)),
            Some(w) => Left::Percent((100.0 - w.used_percent).floor()),
        }
    }

    pub fn words(&self) -> String {
        match self {
            Left::Percent(n) => format!("{n}% of its plan left"),
            Left::Nothing(Some(at)) => format!("at its plan's limit until {at}"),
            Left::Nothing(None) => "at its plan's limit".into(),
            Left::Unknown => "plan left unknown".into(),
        }
    }
}

/// An agent of the project that may be given a step.
#[derive(Clone, Debug, PartialEq)]
pub struct Able {
    pub label: String,
    /// Its program's name.
    pub kind: String,
    pub model: Option<String>,
    pub left: Left,
    /// It leads, and so may do a step itself between its other work.
    pub lead: bool,
    /// It is not at work, and has been given nothing it has not finished.
    pub free: bool,
}

/// An agent's name, without its folder.
pub fn name(label: &str) -> &str {
    label.rsplit_once(" (").map_or(label, |(name, _)| name)
}

/// Whether `asked` names the agent with this label.
pub fn names(asked: &str, label: &str) -> bool {
    asked.eq_ignore_ascii_case(label) || asked.eq_ignore_ascii_case(name(label))
}

/// Why an agent was picked, as a lead says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It checks a step that another program did.
    AnotherMaker,
    /// It did, or will do, the step this one goes on from.
    KnowsThisPart,
    MostPlanLeft,
    LighterIsEnough,
    /// It has nothing to do now.
    FreeNow,
}

impl Why {
    pub const SAID: [(&'static str, Why); 5] = [
        ("another maker", Why::AnotherMaker),
        ("knows this part", Why::KnowsThisPart),
        ("most plan left", Why::MostPlanLeft),
        ("lighter model is enough", Why::LighterIsEnough),
        ("free now", Why::FreeNow),
    ];
}

/// A pick as the lead sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub step: usize,
    pub agent: String,
    pub work: String,
    pub why: Why,
    /// The step the reason is about.
    pub of: Option<usize>,
}

/// The picks of a list as they were sent, or what to fix.
pub fn checked(picks: &Value, steps: usize) -> Result<Vec<Asked>, String> {
    let all = match picks {
        Value::Null => return Ok(Vec::new()),
        p => p.as_array().filter(|a| a.len() <= steps).ok_or("picks is a list, one for each step at most")?,
    };
    let mut out: Vec<Asked> = Vec::new();
    for p in all {
        let number = |v: &Value| v.as_u64().map(|n| n as usize).filter(|n| (1..=steps).contains(n));
        let step = number(&p["step"]).ok_or("each pick names a step of this list, from 1")?;
        if out.iter().any(|a| a.step == step) {
            return Err(format!("step {step} is picked for twice"));
        }
        let why = Why::SAID.iter().find(|(w, _)| p["why"].as_str() == Some(w)).ok_or_else(|| {
            let words: Vec<&str> = Why::SAID.iter().map(|(w, _)| *w).collect();
            format!("why, for step {step}, is one of: {}", words.join(", "))
        })?;
        let of = match &p["of"] {
            Value::Null => None,
            // An earlier one: two steps cannot each be the reason for the other.
            v => Some(
                number(v).filter(|n| *n < step).ok_or(format!("of, for step {step}, is a step before it"))?,
            ),
        };
        let agent = crate::steps::one_line(&p["agent"], 200, &format!("the agent for step {step}"))?;
        let work = crate::steps::one_line(&p["work"], MOST_WORK, &format!("work, for step {step},"))?;
        out.push(Asked { step, agent, work, why: why.1, of });
    }
    Ok(out)
}

/// The question a rule on who does a kind of work answers.
pub fn question(work: &str) -> String {
    format!("Who does {}?", work.trim())
}

/// The reason for a pick that a rule made.
pub fn by_rule(work: &str) -> String {
    format!("Your rule for {work}")
}

/// Who does a step, or did: the agent it was handed to, or the one picked.
fn doer(step: &Step) -> Option<&str> {
    step.handed.last().map(|h| h.to.as_str()).or_else(|| step.pick.as_ref()?.agent.as_deref())
}

/// Puts the lead's picks on the job it just listed, each checked, with its
/// reason in words. `rules` says who the person set for a kind of work, with
/// the rule's number. Err: what is not so, and nothing may be kept of it.
/// What the person chose themselves stays. What to tell the lead of those.
pub fn put(
    asked: &[Asked],
    job: &mut Job,
    before: &[Job],
    crew: &[Able],
    rules: impl Fn(&str) -> Option<(usize, String)>,
) -> Result<(Vec<String>, Vec<usize>), String> {
    let (mut told, mut used) = (Vec::new(), Vec::new());
    let mut why = Vec::new();
    for a in asked {
        let Some(step) = job.numbered(a.step).filter(|s| s.state == StepState::Open) else { continue };
        if let Some(theirs) = step.pick.as_ref().filter(|p| p.yours) {
            told.push(format!("Step {}: {}.", a.step, theirs.told()));
            continue;
        }
        let ruled = rules(&question(&a.work));
        let set = ruled.and_then(|(n, who)| Some((n, crew.iter().find(|c| names(&who, &c.label))?)));
        let agent = match set {
            Some((_, able)) => able,
            None => crew.iter().find(|c| names(&a.agent, &c.label)).ok_or_else(|| {
                let all: Vec<&str> = crew.iter().map(|c| name(&c.label)).collect();
                format!(
                    "step {}: no agent you can give work to is named {}; there is {}. Pick one of them, or ask for \
                     more with propose_agents first",
                    a.step,
                    a.agent,
                    all.join(", ")
                )
            })?,
        };
        let because = match set {
            Some((n, _)) => {
                used.push(n);
                if !names(&a.agent, &agent.label) {
                    told.push(format!(
                        "Step {}: the person's rule {n} gives it to {}.",
                        a.step,
                        name(&agent.label)
                    ));
                }
                Some(by_rule(&a.work))
            }
            None => {
                if let Left::Nothing(_) = agent.left {
                    let limit = agent.left.words();
                    return Err(format!("step {}: {} is {limit}; pick another", a.step, name(&agent.label)));
                }
                None
            }
        };
        step.pick = Some(Pick {
            agent: Some(agent.label.clone()),
            work: a.work.clone(),
            because: because.clone().unwrap_or_default(),
            ..Pick::default()
        });
        if because.is_none() {
            why.push((a, agent));
        }
    }
    // Once every step has its agent: a reason may be about another step's.
    for (a, agent) in why {
        // A rule or the person may have given the step it is about to another: that is said with it.
        let said = reason(a, agent, job, before, crew)
            .map_err(|w| [vec![format!("step {}: {w}", a.step)], told.clone()].concat().join(". "))?;
        if let Some(pick) = job.numbered(a.step).and_then(|s| s.pick.as_mut()) {
            pick.because = said;
        }
    }
    Ok((told, used))
}

/// The reason in words, if it is so.
fn reason(a: &Asked, agent: &Able, job: &mut Job, before: &[Job], crew: &[Able]) -> Result<String, String> {
    let who = name(&agent.label);
    let of = a.of.and_then(|n| Some((n, job.numbered(n)?.clone())));
    match a.why {
        Why::AnotherMaker => {
            let (n, step) = of.ok_or("\"another maker\" names the step it checks, as of")?;
            let other = doer(&step).ok_or(format!("nobody is picked for step {n} yet"))?;
            let other = crew
                .iter()
                .find(|c| c.label == other)
                .ok_or(format!("{} did step {n} and is not here now", name(other)))?;
            if other.kind == agent.kind {
                return Err(format!("{who} and {} both run {}", name(&other.label), agent.kind));
            }
            Ok(format!("It checks what {} did, which is {}", name(&other.label), other.kind))
        }
        Why::KnowsThisPart => match of {
            Some((n, step)) if doer(&step) == Some(agent.label.as_str()) => {
                let did = if step.state == StepState::Done { "did" } else { "does" };
                Ok(format!("It {did} step {n} too"))
            }
            Some((n, _)) => Err(format!("{who} is not the one with step {n}")),
            None => before
                .iter()
                .chain([&*job])
                .rev()
                .flat_map(|j| j.steps.iter().rev())
                .find(|s| s.handed.iter().any(|h| h.done && h.to == agent.label))
                .map(|s| format!("It did \"{}\"", s.words))
                .ok_or(format!("{who} has finished no step here; name the step it goes on from, as of")),
        },
        Why::MostPlanLeft => {
            let Left::Percent(left) = agent.left else {
                return Err(format!("how much of its plan {who} has left is not known"));
            };
            let more = crew.iter().find(|c| matches!(c.left, Left::Percent(n) if n > left));
            match more {
                Some(c) => Err(format!("{} has more left: {}", name(&c.label), c.left.words())),
                None => Ok(format!("{left}% of its plan is left")),
            }
        }
        Why::FreeNow if agent.lead => Ok("The lead does it itself".into()),
        Why::FreeNow if agent.free => Ok("It was free".into()),
        Why::FreeNow => Err(format!("{who} is at work or has a step to finish")),
        Why::LighterIsEnough => {
            let model = agent.model.as_ref().ok_or(format!("the model {who} runs is not known"))?;
            Ok(format!("The lead judges that {model} is enough"))
        }
    }
}

/// What the person gives a tool of their own to do a step with.
pub fn prompt(goal: Option<&str>, job: &Job, step: &Step) -> String {
    let mut lines = Vec::new();
    if let Some(goal) = goal {
        lines.push(format!("The goal of the whole project: {goal}"));
    }
    if let Some(title) = &job.title {
        lines.push(format!("This is one step of: {title}"));
    }
    let done: Vec<&str> =
        job.steps.iter().filter(|s| s.state == StepState::Done).map(|s| s.words.as_str()).collect();
    if !done.is_empty() {
        lines.push(format!("Done before it: {}", done.join("; ")));
    }
    lines.push(format!("Do only this step: {}", step.words));
    let known: Vec<&str> = job.lines.iter().filter(|l| !l.yours).map(|l| l.words.as_str()).collect();
    if !known.is_empty() {
        lines.push(format!("In the end this has to be so: {}", known.join("; ")));
    }
    lines.push(
        "Then say what you did, what you found and where it is. If you could not do it, say why.".into(),
    );
    lines.join("\n")
}

/// Whether a hand-off or a record of a step goes against what the person
/// chose for it: what to say, if so. `open` is the labels of the agents
/// there, since one that has gone holds nobody up.
pub fn against(step: &Step, to: &str, open: &[&str]) -> Option<String> {
    let pick = step.pick.as_ref().filter(|p| p.yours && step.state == StepState::Open)?;
    match &pick.agent {
        None => {
            Some("the person does this step with a tool of their own, and its answer comes to you".into())
        }
        Some(agent) if names(to, agent) || !open.contains(&agent.as_str()) => None,
        Some(agent) => Some(format!("the person chose {} for this step", name(agent))),
    }
}

impl Pick {
    /// Whether who does this kind of work can be kept as a rule, and is not yet.
    pub fn may_rule(&self) -> bool {
        self.agent.is_some()
            && self.because.is_empty()
            && !self.work.is_empty()
            && !crate::rules::always_asked([self.work.as_str()])
    }

    /// Who does the step, as an agent is told it.
    pub fn told(&self) -> String {
        match &self.agent {
            None => "the person does it with a tool of their own".into(),
            Some(agent) if self.yours => format!("the person chose {}", name(agent)),
            Some(agent) => format!("picked for {}", name(agent)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn able(label: &str, kind: &str, left: Left) -> Able {
        Able {
            label: label.into(),
            kind: kind.into(),
            model: None,
            left,
            lead: label.starts_with("claude"),
            free: label.starts_with("second"),
        }
    }

    fn crew() -> Vec<Able> {
        vec![
            able("claude (shop)", "Claude Code", Left::Percent(20.0)),
            able("second (shop)", "Claude Code", Left::Unknown),
            able("codex (shop)", "Codex", Left::Percent(60.0)),
            able("grok (shop)", "Grok Build", Left::Nothing(None)),
        ]
    }

    fn job() -> Job {
        let mut job = Job::new(std::path::Path::new("/shop"), 1, None, "claude (shop)", 1);
        job.list("claude (shop)", vec!["Write it".into(), "Check it".into()]);
        job
    }

    /// The second step's pick after both were sent, or why they were refused.
    fn second(first: &str, agent: &str, why: &str, of: Value) -> Result<Pick, String> {
        let sent = json!([
            { "step": 1, "agent": first, "work": "writing", "why": "most plan left" },
            { "step": 2, "agent": agent, "work": "checking", "why": why, "of": of }
        ]);
        let mut asked = checked(&sent, 2)?;
        asked[0].why = Why::KnowsThisPart;
        let (mut job, mut old) = (job(), job());
        old.steps[0].handed = ["claude (shop)", "codex (shop)", "second (shop)"]
            .map(|to| crate::steps::Handed {
                card: "c".into(),
                to: to.into(),
                at: Some(1),
                record: None,
                done: true,
            })
            .to_vec();
        put(&asked, &mut job, &[old], &crew(), |_| None)?;
        Ok(job.steps[1].pick.clone().unwrap())
    }

    #[test]
    fn a_pick_names_an_agent_that_is_there_and_a_reason_that_is_so() {
        let ok = second("claude", "codex", "another maker", json!(1)).unwrap();
        assert_eq!(ok.because, "It checks what claude did, which is Claude Code");
        let same = second("claude", "second", "another maker", json!(1)).unwrap_err();
        assert_eq!(same, "step 2: second and claude both run Claude Code");
        assert!(second("claude", "codex", "another maker", Value::Null)
            .unwrap_err()
            .contains("names the step"));
        assert!(second("claude", "gemini", "another maker", json!(1))
            .unwrap_err()
            .contains("is named gemini"));
        assert_eq!(
            second("claude", "claude", "knows this part", json!(1)).unwrap().because,
            "It does step 1 too"
        );
        assert!(second("claude", "codex", "knows this part", json!(1))
            .unwrap_err()
            .contains("is not the one"));
        let left = second("claude", "codex", "most plan left", Value::Null).unwrap();
        assert_eq!(left.because, "60% of its plan is left");
        assert!(second("codex", "claude", "most plan left", Value::Null)
            .unwrap_err()
            .contains("codex has more"));
        assert!(second("codex", "second", "most plan left", Value::Null).unwrap_err().contains("not known"));
        assert!(second("claude", "grok", "another maker", json!(1))
            .unwrap_err()
            .contains("at its plan's limit"));
        assert!(second("claude", "codex", "lighter model is enough", Value::Null)
            .unwrap_err()
            .contains("model"));
        assert_eq!(second("claude", "second", "free now", Value::Null).unwrap().because, "It was free");
        assert!(second("claude", "codex", "free now", Value::Null).unwrap_err().contains("is at work"));
        assert!(second("claude", "codex", "another maker", json!(2))
            .unwrap_err()
            .contains("a step before it"));
        assert!(second("claude", "codex", "it is the best", Value::Null).unwrap_err().contains("is one of"));
    }

    #[test]
    fn what_the_person_chose_stands_over_the_lead_and_a_rule_over_its_pick() {
        let asked = checked(
            &json!([{ "step": 1, "agent": "codex", "work": "writing", "why": "most plan left" },
                    { "step": 2, "agent": "codex", "work": "checking", "why": "most plan left" }]),
            2,
        )
        .unwrap();
        let mut job = job();
        job.steps[0].pick =
            Some(Pick { agent: Some("claude (shop)".into()), yours: true, ..Pick::default() });
        let rule = |q: &str| (q == "Who does checking?").then(|| (4, "claude".to_string()));
        let (told, used) = put(&asked, &mut job, &[], &crew(), rule).unwrap();
        let who = |n: usize| job.steps[n].pick.as_ref().unwrap().agent.as_deref();
        assert_eq!((who(0), who(1)), (Some("claude (shop)"), Some("claude (shop)")));
        assert_eq!(used, [4]);
        assert_eq!(
            told,
            ["Step 1: the person chose claude.", "Step 2: the person's rule 4 gives it to claude."]
        );
        let open = ["claude (shop)", "codex (shop)"];
        assert!(against(&job.steps[0], "codex", &open).is_some());
        assert!(against(&job.steps[0], "claude", &open).is_none());
        assert!(against(&job.steps[0], "codex", &open[1..]).is_none(), "claude has gone");
        assert!(against(&job.steps[1], "codex", &open).is_none(), "the lead may change its own");
    }

    #[test]
    fn what_is_left_is_of_the_window_with_the_least_and_never_of_one_that_is_over() {
        let window =
            |used, resets_at| crate::hub::Window { name: "5 hours".into(), used_percent: used, resets_at };
        let read =
            |windows| crate::hub::Plan::Read { windows, as_of: 1, read_from: String::new(), tier: None };
        let left = |windows| Left::of(Some(&read(windows)), 1000);
        assert_eq!(left(vec![window(10.0, Some(2000)), window(70.5, None)]), Left::Percent(29.0));
        assert_eq!(left(vec![window(100.0, Some(900)), window(30.0, Some(2000))]), Left::Percent(70.0));
        assert_eq!(left(vec![window(100.0, Some(900))]), Left::Unknown);
        assert_eq!(
            left(vec![window(100.0, Some(1_796_600_000))]).words(),
            "at its plan's limit until 2026-12-06 23:33 UTC"
        );
        assert_eq!(Left::of(None, 1).words(), "plan left unknown");
    }
}
