//! A project's rules: answers the person gave once and keeps. When any agent
//! in the project, whichever program it is, asks the same question again,
//! Lillignode answers it from the rule and no card is raised.
//!
//! A rule is made only by the person, from a question they are answering.
//! None covers spending, sending, publishing or deleting: such a question is
//! never offered as a rule, and one whose words speak of it is asked even
//! where a rule has its name. The words are looked at both times, and more
//! widely than a hand-off's are: a question asked once too often costs less.
//!
//! A rule is not a note: notes are what agents found out (see `notes`), and
//! the two are never in one list. Rules are kept in the projects record.

use serde::{Deserialize, Serialize};

/// The most rules a project has.
pub const MOST: usize = 30;
/// How many of a rule's uses are kept, the newest.
const USES: usize = 10;
/// How many answers are looked back on for one given twice.
const ANSWERS: usize = 20;
/// A rule not used for this long is offered for removal, in milliseconds.
const IDLE: u64 = 30 * 24 * 60 * 60 * 1000;
/// What an agent is told with the rules.
pub const LIMIT: &str = "No rule lets you spend, send, publish or delete anything: ask the person each time.";

/// One time a rule answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Use {
    /// The label of the agent it answered.
    pub by: String,
    /// In milliseconds since 1970.
    pub at: u64,
    /// What it was for: the job's name or the finished work's.
    #[serde(default)]
    pub on: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// Its number in its project, which stays its own.
    pub number: usize,
    pub question: String,
    pub answer: String,
    /// When the person made it, in milliseconds since 1970.
    pub at: u64,
    #[serde(default)]
    pub used: usize,
    /// The newest uses, the last one last.
    #[serde(default)]
    pub uses: Vec<Use>,
}

/// An answer the person gave that no rule was made of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub question: String,
    pub answer: String,
}

/// A project's rules, and the last answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub answers: Vec<Answer>,
    /// The number the newest rule was given: none is given twice.
    #[serde(default)]
    pub last: usize,
}

/// A question as it is compared: its words, whatever their case, spacing and
/// end mark.
fn plain(question: &str) -> String {
    let words: Vec<String> = question.split_whitespace().map(str::to_lowercase).collect();
    words.join(" ").trim_end_matches(['?', '.', '!', ':', ' ']).to_string()
}

/// A card's question: its title, without the word for its kind in front.
pub fn question(words: &str) -> String {
    let title = words.lines().next().unwrap_or_default();
    ["Question: ", "Decision: ", "Blocked: "]
        .iter()
        .find_map(|k| title.strip_prefix(k))
        .unwrap_or(title)
        .trim()
        .to_string()
}

/// Whether words speak of spending, sending, publishing or deleting, in any
/// way: such a question is the person's each time.
pub fn always_asked<'a>(words: impl IntoIterator<Item = &'a str>) -> bool {
    const WORDS: &str = "spend spends spending spent buy buys buying bought pay pays paying paid payment \
        purchase purchases purchasing purchased subscribe subscription subscriptions donate donation \
        money dollar dollars euro euros usd credit credits price prices cost costs budget invoice refund \
        send sends sending sent email emails emailed mail mailed sms dm tweet tweets invite invites invited \
        notify contact share shared sharing submit submits submitted submitting upload uploads uploaded \
        publish publishes publishing published post posts posting posted push pushes pushing pushed \
        merge merges merging merged release releases releasing released deploy deploys deploying deployed \
        deployment ship ships shipping shipped launch launches live production public \
        delete deletes deleting deleted deletion remove removes removing removed removal erase erases erased \
        wipe wipes wiped drop drops dropped dropping discard discards overwrite overwrites overwritten \
        overwriting replace replaces replaced reset resets revert reverts force uninstall \
        purge destroy trash rm cancel cancels password passwords credential credentials \
        secret secrets token tokens";
    words.into_iter().any(|text| {
        let lower = text.to_lowercase();
        crate::crew_talk::needs_the_person(text).is_some()
            || lower.contains(['$', '€', '£'])
            || lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| !w.is_empty() && WORDS.split_whitespace().any(|k| k == w))
    })
}

impl Rules {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The rule for a question, where its answer is one of the options.
    pub fn answering(&self, question: &str, options: &[&str]) -> Option<&Rule> {
        self.rules
            .iter()
            .find(|r| plain(&r.question) == plain(question))
            .filter(|r| options.contains(&r.answer.as_str()))
    }

    /// What the person last answered to this question, with no rule made.
    pub fn answered(&self, question: &str) -> Option<&str> {
        let last = self.answers.iter().rev().find(|a| plain(&a.question) == plain(question))?;
        Some(&last.answer)
    }

    /// Looks back on an answer that no rule was made of.
    pub fn answer(&mut self, question: &str, answer: &str) {
        self.answers.retain(|a| plain(&a.question) != plain(question));
        self.answers.push(Answer { question: question.into(), answer: answer.into() });
        let over = self.answers.len().saturating_sub(ANSWERS);
        self.answers.drain(..over);
    }

    /// Makes an answer a rule. One for the same question is replaced, and
    /// starts anew. Its number, or why not.
    pub fn keep(&mut self, question: &str, answer: &str, at: u64) -> Result<usize, String> {
        let left = self.rules.iter().filter(|r| plain(&r.question) != plain(question)).count();
        if left >= MOST {
            return Err(format!(
                "the project has {MOST} rules, the most it can have; remove one on its page"
            ));
        }
        self.last += 1;
        let number = self.last;
        self.rules.retain(|r| plain(&r.question) != plain(question));
        self.answers.retain(|a| plain(&a.question) != plain(question));
        let (question, answer) = (question.to_string(), answer.to_string());
        self.rules.push(Rule { number, question, answer, at, used: 0, uses: Vec::new() });
        Ok(number)
    }

    /// Notes that a rule answered. Nothing when there is no such rule.
    pub fn used(&mut self, number: usize, by: Use) {
        let Some(rule) = self.rules.iter_mut().find(|r| r.number == number) else { return };
        rule.used += 1;
        rule.uses.push(by);
        let over = rule.uses.len().saturating_sub(USES);
        rule.uses.drain(..over);
    }
}

impl Rule {
    /// Never used, for long enough that it may as well go.
    pub fn idle(&self, now: u64) -> bool {
        self.used == 0 && now.saturating_sub(self.at) >= IDLE
    }

    /// The rule as an agent is told it.
    pub fn told(&self) -> String {
        format!("rule {}. {} {}", self.number, self.question, self.answer)
    }
}

/// A project's rules as an agent is told them, a line each. Nothing when it
/// has none.
pub fn told(rules: &[Rule]) -> Vec<String> {
    if rules.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![format!(
        "Rules the person set for this project. Go by them and do not ask again; name the ones you went by in \
         finished, as rules. {LIMIT}"
    )];
    lines.extend(rules.iter().map(Rule::told));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_answers_the_same_question_whoever_asks_it() {
        let mut r = Rules::default();
        assert_eq!(r.keep("Which colour for the header?", "Blue", 5), Ok(1));
        let options = ["Green", "Blue"];
        assert_eq!(r.answering("which  colour for the Header", &options).unwrap().number, 1);
        assert!(r.answering("Which colour for the footer?", &options).is_none(), "another question");
        assert!(r.answering("Which colour for the header?", &["Red", "Green"]).is_none(), "not an option");
        r.used(1, Use { by: "codex (shop)".into(), at: 9, on: None });
        assert_eq!((r.rules[0].used, r.rules[0].uses[0].by.as_str()), (1, "codex (shop)"));
        // The same question again replaces it, under a number no agent was told before.
        assert_eq!(r.keep("Which colour for the header?", "Green", 6), Ok(2));
        assert_eq!((r.rules.len(), r.rules[0].answer.as_str(), r.rules[0].used), (1, "Green", 0));
    }

    #[test]
    fn spending_sending_publishing_and_deleting_are_asked_each_time() {
        for asks in [
            "Buy the font for 12 dollars?",
            "Spend up to $5 on this?",
            "Should I send the email now?",
            "Post it to the forum?",
            "Can I push to main?",
            "Merge the pull request?",
            "Delete the old fixtures?",
            "Overwrite the file?",
            "Is it ready to go live?",
        ] {
            assert!(always_asked([asks]), "{asks}");
        }
        for free in ["Which colour for the header?", "Tabs or spaces?", "Feet or metres?"] {
            assert!(!always_asked([free]), "{free}");
        }
    }

    #[test]
    fn an_answer_given_twice_is_seen() {
        let mut r = Rules::default();
        r.answer("Tabs or spaces?", "Spaces");
        assert_eq!(r.answered("tabs or spaces"), Some("Spaces"));
        for i in 0..30 {
            r.answer(&format!("Question {i}"), "Yes");
        }
        assert_eq!((r.answers.len(), r.answered("Tabs or spaces?")), (ANSWERS, None));
        r.keep("Question 29", "Yes", 1).unwrap();
        assert_eq!(r.answered("Question 29"), None, "a rule now");
    }

    #[test]
    fn a_rule_never_used_is_offered_for_removal_after_a_month() {
        let mut r = Rules::default();
        r.keep("Feet or metres?", "Metres", 1000).unwrap();
        assert!(!r.rules[0].idle(IDLE));
        assert!(r.rules[0].idle(IDLE + 1000));
        r.used(1, Use { by: "a".into(), at: 1, on: None });
        assert!(!r.rules[0].idle(IDLE * 2));
        assert_eq!(told(&r.rules)[1], "rule 1. Feet or metres? Metres");
        assert!(told(&r.rules)[0].contains(LIMIT) && told(&[]).is_empty());
    }
}
