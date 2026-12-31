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
/// How much of what a card said an agent is told with its rule, in characters.
const MOST_ABOUT: usize = 200;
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
    /// What the card said below its title: the same title over other words
    /// is another question.
    #[serde(default)]
    pub about: String,
    /// What there was to choose from.
    #[serde(default)]
    pub options: Vec<String>,
    /// The kind of work it says who does, for one made on the plan (see
    /// `picks`). Such a rule answers no card, and a card's gives no step away.
    #[serde(default)]
    pub work: Option<String>,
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

/// A question as a card asks it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub question: String,
    pub about: String,
    pub options: Vec<String>,
}

impl Asked {
    pub fn of(words: &str, options: &[&str]) -> Self {
        let about = words.split_once('\n').map_or("", |(_, rest)| rest).trim().to_string();
        let options = options.iter().map(|o| o.to_string()).collect();
        Self { question: question(words), about, options }
    }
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
        secret secrets token tokens \
        charge charges charged charging order orders ordered ordering transfer transfers transferred eur gbp \
        upgrade upgrades upgraded signup sign signs signed book books booked booking bid bids hire tip \
        pr prs reply replies replied message messages messaged forward forwards forwarded comment comments \
        commented call calls announce announces share visible unpublish clear clears cleared clean cleans \
        cleaned cleanup kill kills killed terminate stop shutdown bin migrate migrates migrated migration \
        migrations truncate prod agree agrees consent contract";
    // Words that are harmless in other places.
    const PHRASES: [&str; 3] = ["pull request", "format the", "format this"];
    words.into_iter().any(|text| {
        let lower = text.to_lowercase();
        crate::crew_talk::needs_the_person(text).is_some()
            || lower.contains(['$', '€', '£', '¥', '₹'])
            // The lists are of English words: what they cannot read is asked.
            || text.chars().any(|c| (c.is_alphabetic() && !c.is_ascii()) || crate::handoff::hidden(c))
            || PHRASES.iter().any(|p| lower.contains(p))
            || lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| !w.is_empty() && WORDS.split_whitespace().any(|k| k == w))
    })
}

impl Rules {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The rule for a question: made of the same one, with the same words
    /// below it and the same to choose from.
    pub fn answering(&self, asked: &Asked) -> Option<&Rule> {
        self.rules.iter().find(|r| r.answers(asked)).filter(|r| asked.options.contains(&r.answer))
    }

    /// Who the person set for a kind of work.
    pub fn doing(&self, work: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.does(work))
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
    pub fn keep(&mut self, asked: &Asked, answer: &str, at: u64) -> Result<usize, String> {
        let number = self.add(asked, None, answer, at, |r| r.answers(asked))?;
        self.answers.retain(|a| plain(&a.question) != plain(&asked.question));
        Ok(number)
    }

    /// Makes a rule of who does a kind of work.
    pub fn keep_doing(&mut self, work: &str, who: &str, at: u64) -> Result<usize, String> {
        let asked = Asked { question: crate::picks::question(work), ..Asked::default() };
        self.add(&asked, Some(work.to_string()), who, at, |r| r.does(work))
    }

    fn add(
        &mut self,
        asked: &Asked,
        work: Option<String>,
        answer: &str,
        at: u64,
        same: impl Fn(&Rule) -> bool,
    ) -> Result<usize, String> {
        if self.rules.iter().filter(|r| !same(r)).count() >= MOST {
            return Err(format!(
                "the project has {MOST} rules, the most it can have; remove one on its page"
            ));
        }
        self.last += 1;
        let number = self.last;
        self.rules.retain(|r| !same(r));
        let Asked { question, about, options } = asked.clone();
        let answer = answer.to_string();
        self.rules.push(Rule {
            number,
            question,
            about,
            options,
            work,
            answer,
            at,
            used: 0,
            uses: Vec::new(),
        });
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
    fn answers(&self, asked: &Asked) -> bool {
        let set = |of: &[String]| of.iter().map(|o| plain(o)).collect::<std::collections::BTreeSet<_>>();
        self.work.is_none()
            && plain(&self.question) == plain(&asked.question)
            && plain(&self.about) == plain(&asked.about)
            && set(&self.options) == set(&asked.options)
    }

    fn does(&self, work: &str) -> bool {
        self.work.as_deref().is_some_and(|w| plain(w) == plain(work))
    }

    /// Not used for long enough that it may as well go.
    pub fn idle(&self, now: u64) -> bool {
        now.saturating_sub(self.uses.last().map_or(self.at, |u| u.at)) >= IDLE
    }

    /// The rule as an agent is told it.
    pub fn told(&self) -> String {
        let about: String = self.about.split_whitespace().collect::<Vec<_>>().join(" ");
        let about = match about.chars().count() {
            0 => String::new(),
            n if n > MOST_ABOUT => format!(" ({}...)", about.chars().take(MOST_ABOUT).collect::<String>()),
            _ => format!(" ({about})"),
        };
        format!("rule {}. {}{about} {}", self.number, self.question, self.answer)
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
        let asked = |title: &str, options: &[&str]| Asked::of(title, options);
        let options = ["Green", "Blue"];
        let header = asked("Which colour for the header?\nIt is on every page.", &options);
        assert_eq!(r.keep(&header, "Blue", 5), Ok(1));
        let again =
            asked("Question: which  colour for the Header\n\nIt is on every  page", &["Blue", "Green"]);
        assert_eq!(r.answering(&again).unwrap().number, 1);
        for (other, why) in [
            (asked("Which colour for the footer?\nIt is on every page.", &options), "another question"),
            (
                asked("Which colour for the header?\nOnly on the letter.", &options),
                "the same name over other words",
            ),
            (
                asked("Which colour for the header?\nIt is on every page.", &["Blue", "Green", "Any"]),
                "other options",
            ),
        ] {
            assert!(r.answering(&other).is_none(), "{why}");
        }
        r.used(1, Use { by: "codex (shop)".into(), at: 9, on: None });
        assert_eq!((r.rules[0].used, r.rules[0].uses[0].by.as_str()), (1, "codex (shop)"));
        // The same question again replaces it, under a number no agent was told before.
        assert_eq!(r.keep(&header, "Green", 6), Ok(2));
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
            "Charge the card on file?",
            "Transfer 500 EUR to the supplier?",
            "Order 200 units now?",
            "Sign up for the Pro plan?",
            "Book the flight?",
            "Open a pull request on their repository?",
            "Reply to the customer?",
            "Message the client with the quote?",
            "Make the repo visible to everyone?",
            "Clear the database?",
            "Clean out old backups?",
            "Format the disk?",
            "Kill the running server?",
            "Apply the migration to prod?",
            "d\u{435}lete it all?",
            "\u{ff44}\u{ff45}\u{ff4c}\u{ff45}\u{ff54}\u{ff45} it?",
            "\u{bf}Borrar la tabla? S\u{ed}",
        ] {
            assert!(always_asked([asks]), "{asks}");
        }
        for free in
            ["Which colour for the header?", "Tabs or spaces?", "Feet or metres?", "Which date format?"]
        {
            assert!(!always_asked([free]), "{free}");
        }
    }

    #[test]
    fn a_rule_on_who_does_a_kind_of_work_and_one_from_a_card_never_stand_in_for_each_other() {
        let mut r = Rules::default();
        let card = Asked::of("Who does checking?\nJust for this typo.", &["codex", "claude"]);
        r.keep(&card, "codex", 1).unwrap();
        assert!(r.doing("checking").is_none());
        r.keep_doing("checking", "claude", 2).unwrap();
        assert_eq!((r.rules.len(), r.doing("Checking").unwrap().answer.as_str()), (2, "claude"));
        assert_eq!(r.answering(&card).unwrap().answer, "codex");
        assert!(r.answering(&Asked::of("Who does checking?", &["codex", "claude"])).is_none());
        assert!(told(&r.rules)[1].contains("Who does checking? (Just for this typo.) codex"));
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
        r.keep(&Asked::of("Question 29", &["Yes"]), "Yes", 1).unwrap();
        assert_eq!(r.answered("Question 29"), None, "a rule now");
    }

    #[test]
    fn a_rule_never_used_is_offered_for_removal_after_a_month() {
        let mut r = Rules::default();
        r.keep(&Asked::of("Feet or metres?", &["Feet", "Metres"]), "Metres", 1000).unwrap();
        assert!(!r.rules[0].idle(IDLE));
        assert!(r.rules[0].idle(IDLE + 1000));
        r.used(1, Use { by: "a".into(), at: IDLE, on: None });
        assert!(!r.rules[0].idle(IDLE + 1000) && r.rules[0].idle(IDLE * 2), "a month from its last use");
        assert_eq!(told(&r.rules)[1], "rule 1. Feet or metres? Metres");
        assert!(told(&r.rules)[0].contains(LIMIT) && told(&[]).is_empty());
    }
}
