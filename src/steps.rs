//! The lead's step list: what the agent leading a project says it will do,
//! in order, shown as the page's plan.
//!
//! The list only shows. It sends nothing, starts nothing and waits for no
//! approval. A step is crossed off when an agent it was handed to answers or
//! leaves a record of finished work, or when the lead leaves a record naming
//! it. An agent that only stopped has not finished its step.
//!
//! Lists are kept in `steps.json` in the state folder, one for each project,
//! so a plan reads the same after a quit and a start.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The file the lists are kept in, in the state folder.
pub const FILE: &str = "steps.json";
/// The fewest and the most steps a list may have.
pub const COUNT: std::ops::RangeInclusive<usize> = 2..=12;
/// The most characters one step may hold.
pub const MOST_WORDS: usize = 120;
/// Lists are kept for this many projects, the newest first.
const KEEP: usize = 50;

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
}

/// One project's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub folder: PathBuf,
    /// The label of the lead that wrote it.
    pub by: String,
    /// When its first version was written, in milliseconds since 1970.
    pub at: u64,
    pub steps: Vec<Step>,
}

impl Plan {
    /// The lead's list, taking over what `old` knows of the steps both have.
    /// Steps are the same when their words are. When `fresh`, the person has
    /// asked for something since `old`: what the new list lacks leaves the
    /// plan. Otherwise it stays, crossed off or marked as dropped.
    pub fn revised(
        old: Option<Plan>,
        folder: &Path,
        by: &str,
        words: Vec<String>,
        at: u64,
        fresh: bool,
    ) -> Plan {
        let mut before = old.as_ref().map_or_else(Vec::new, |p| p.steps.clone());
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
        let fresh = fresh || old.is_none();
        if !fresh {
            for i in 0..before.len() {
                if steps.iter().any(|s| s.words.eq_ignore_ascii_case(&before[i].words)) {
                    continue;
                }
                let step = &mut before[i];
                step.number = None;
                if step.state != StepState::Done {
                    // Its hand-offs go on as steps of their own.
                    step.state = StepState::Dropped;
                    step.handed.clear();
                }
                // Where it stood: after the step that was before it.
                let after = i
                    .checked_sub(1)
                    .and_then(|p| steps.iter().position(|s| s.words.eq_ignore_ascii_case(&before[p].words)));
                steps.insert(after.map_or(0, |p| p + 1), before[i].clone());
            }
        }
        let at = old.filter(|_| !fresh).map_or(at, |p| p.at);
        Plan { folder: folder.to_path_buf(), by: by.to_string(), at, steps }
    }

    /// The step with this number in the lead's latest list.
    pub fn numbered(&mut self, number: usize) -> Option<&mut Step> {
        self.steps.iter_mut().find(|s| s.number == Some(number))
    }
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

/// A step's number as it was sent, or what to fix.
pub fn checked_number(number: &Value) -> Result<usize, String> {
    number
        .as_u64()
        .map(|n| n as usize)
        .filter(|n| (1..=*COUNT.end()).contains(n))
        .ok_or_else(|| "step is the number of one step in your list, from 1".to_string())
}

/// Milliseconds since 1970, as a list keeps its times.
pub fn millis(at: std::time::SystemTime) -> u64 {
    at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The lists kept at the last quit. None when there is no readable file.
pub fn read(state: &Path) -> Vec<Plan> {
    std::fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Keeps the lists, in a file only this user can read.
pub fn write(state: &Path, plans: &[Plan]) -> Result<(), String> {
    let mut newest: Vec<&Plan> = plans.iter().collect();
    newest.sort_by_key(|p| std::cmp::Reverse(p.at));
    newest.truncate(KEEP);
    let text = serde_json::to_string_pretty(&newest).map_err(|e| e.to_string())?;
    crate::private::write_whole(state, FILE, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(old: Option<Plan>, words: &[&str], at: u64, fresh: bool) -> Plan {
        Plan::revised(
            old,
            Path::new("shop"),
            "a (shop)",
            words.iter().map(|w| w.to_string()).collect(),
            at,
            fresh,
        )
    }
    fn reads(p: &Plan) -> Vec<(&str, &str, Option<usize>)> {
        p.steps.iter().map(|s| (s.words.as_str(), s.state.slug(), s.number)).collect()
    }

    #[test]
    fn a_changed_list_keeps_what_is_finished_and_marks_what_was_dropped_where_it_stood() {
        let mut p = list(None, &["Find it", "Fix it", "Test it", "Ship it"], 5, false);
        p.numbered(1).unwrap().state = StepState::Done;
        let p = list(Some(p), &["Test it", "Write it up"], 9, false);
        assert_eq!(p.at, 5, "the same plan");
        assert_eq!(
            reads(&p),
            [
                ("Find it", "done", None),
                ("Fix it", "dropped", None),
                ("Test it", "open", Some(1)),
                ("Ship it", "dropped", None),
                ("Write it up", "open", Some(2)),
            ]
        );
        // Asked for something new since: only the new list, with what it repeats still crossed off.
        let p = list(Some(p), &["Find it", "Paint it"], 12, true);
        assert_eq!(
            (p.at, reads(&p)),
            (12, vec![("Find it", "done", Some(1)), ("Paint it", "open", Some(2))])
        );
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
}
