//! An agent's question, read from its screen: the question, and its own
//! numbered options, word for word, so the page can show them as buttons
//! and a press can type that option's key to that agent.
//!
//! Only what can be read with certainty is offered: options numbered 1, 2,
//! 3 … with nothing missing, in one block near the bottom of the screen,
//! with a question above them. Anything else is said to be unreadable, and
//! the page offers to open the agent instead.
//!
//! The marked choice is the agent's one-time Yes: an option reading
//! "Yes", "Allow" or "Yes, proceed" (a key hint or a description after it
//! aside). An option that lasts beyond this one ask (always, don't ask
//! again, this session, auto mode, all edits) is shown as written, never
//! marked, and carries Lillignode's own warning beside it.

use serde::Serialize;

/// The most options a question is read with.
const MOST_OPTIONS: usize = 9;
/// How far up from its first option the question may be.
const QUESTION_WITHIN: usize = 8;
/// How near the bottom of the screen's text the options must end.
const NEAR_BOTTOM: usize = 12;
/// The longest option or question kept.
const TEXT_MAX: usize = 300;
/// How far up from its first option a folder trust question may be: its
/// own words sit well above its options.
const TRUST_WITHIN: usize = 20;
/// What a folder trust question is about (`Question::about`).
pub const TRUST_FOLDER: &str = "trust-folder";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// What to type to choose it: its number.
    pub key: String,
    /// Its words, as the agent shows them.
    pub label: String,
    /// The agent's one-time Yes.
    pub marked: bool,
    /// Lillignode's warning, shown under the option and never in it: set
    /// when choosing it stops future asks ("session": for this session;
    /// "always": from now on).
    pub stops_asking: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Question {
    /// Whether the options could be read with certainty. If not, `choices`
    /// is empty and the page offers to open the agent.
    pub certain: bool,
    /// The question, as the agent shows it ("" when unreadable).
    pub text: String,
    /// What it asks about: the lines just above the question (a command,
    /// a file), as the agent shows them. Part of the check.
    pub context: Vec<String>,
    pub choices: Vec<Choice>,
    /// Ties a press to the question as it was shown.
    pub check: String,
    /// What kind of question it is, when that is known: [`TRUST_FOLDER`]
    /// for an agent asking whether to trust the folder it was started in.
    pub about: Option<&'static str>,
    /// The folder a trust question names, as the agent shows it.
    pub folder: Option<String>,
}

/// A line without the box an agent draws around it.
fn plain(line: &str) -> String {
    line.trim()
        .trim_start_matches(['│', '|', '┃', '>', '›', '❯', '→', '▶', '●', ' '])
        .trim_end_matches(['│', '|', '┃', ' '])
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

/// A numbered option: "1. Yes", "2) No", "3 (•) Yes", "1 (○) Yes, and …".
fn option(line: &str) -> Option<(u32, String)> {
    let l = plain(line);
    let digits: String = l.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 1 {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    let rest = &l[digits.len()..];
    let rest = if let Some(r) = rest.strip_prefix(['.', ')']) {
        r
    } else {
        let r = rest.trim_start();
        let r = r.strip_prefix('(')?;
        r.split_once(')')?.1
    };
    let label = rest.trim();
    (!label.is_empty()).then(|| (n, label.to_string()))
}

/// Whether the agent waits on a menu: numbered options near the bottom of
/// its screen, one of them marked as the one chosen ("❯ 1. Yes, proceed"),
/// whether or not the question above them can be read. A numbered list in
/// what an agent wrote carries no such mark.
pub fn asks(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().collect();
    let last_text = lines.iter().rposition(|l| !plain(l).is_empty()).unwrap_or(0);
    let Some(end) = lines.iter().rposition(|l| option(l).is_some()) else { return false };
    if last_text.saturating_sub(end) > NEAR_BOTTOM {
        return false;
    }
    let marked = |l: &str| l.trim_start_matches(['│', '|', '┃', ' ']).starts_with(['>', '›', '❯', '→', '▶']);
    let from = end.saturating_sub(MOST_OPTIONS * 2);
    let options: Vec<(u32, bool)> =
        lines[from..=end].iter().filter_map(|l| option(l).map(|(n, _)| (n, marked(l)))).collect();
    options.len() >= 2
        && options.iter().any(|(n, _)| *n == 1)
        && options.iter().filter(|(_, m)| *m).count() == 1
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '│' || *c == '|').count()
}

/// How long choosing an option stops the agent asking, by the words each
/// vendor uses: None for a one-time answer.
fn stops_asking(label: &str) -> Option<&'static str> {
    let t = label.to_lowercase().replace('\u{2019}', "'");
    let forever = ["always", "don't ask again for anything", "never allow", "auto mode", "auto-accept"];
    let session = ["this session", "during this session", "don't ask again", "do not ask again", "all edits"];
    if forever.iter().any(|w| t.contains(w)) {
        Some("always")
    } else if session.iter().any(|w| t.contains(w)) {
        Some("session")
    } else {
        None
    }
}

/// Whether an option is the agent's one-time Yes: "Yes", "Allow" or
/// "Yes, proceed", with any key hint "(y)" or a description set apart by
/// two spaces after it.
fn is_one_time_yes(label: &str) -> bool {
    if stops_asking(label).is_some() {
        return false;
    }
    let t = label.to_lowercase();
    let head = t.split("  ").next().unwrap_or("").trim();
    let head = head.strip_suffix(')').and_then(|h| h.rsplit_once(" (")).map_or(head, |(h, _)| h).trim();
    matches!(head.trim_end_matches(['.', '!']), "yes" | "allow" | "yes, proceed" | "yes, i trust this folder")
}

fn cut(s: &str) -> String {
    s.chars().take(TEXT_MAX).collect()
}

/// The question on `screen` (its text, line by line), if the agent shows one.
pub fn read(screen: &str) -> Question {
    let unreadable = || Question {
        certain: false,
        text: String::new(),
        context: Vec::new(),
        choices: Vec::new(),
        check: String::new(),
        about: None,
        folder: None,
    };
    let lines: Vec<&str> = screen.lines().collect();
    let last_text = lines.iter().rposition(|l| !plain(l).is_empty()).unwrap_or(0);
    // The last option line on the screen, then its block upward from there.
    let Some(end) = lines.iter().rposition(|l| option(l).is_some()) else { return unreadable() };
    if last_text.saturating_sub(end) > NEAR_BOTTOM {
        return unreadable();
    }
    // Walk up: options, and lines that carry on the option above them.
    let mut first = end;
    let mut i = end;
    while i > 0 {
        let up = lines[i - 1];
        if option(up).is_some() {
            first = i - 1;
            i -= 1;
            continue;
        }
        // A line indented further than the option below it carries on the option above it.
        if !plain(up).is_empty()
            && i - 1 > 0
            && lines[..i - 1].iter().rev().take(3).any(|l| option(l).is_some())
            && indent(up) > indent(lines[i])
        {
            i -= 1;
            continue;
        }
        break;
    }
    let mut choices: Vec<(u32, String, usize)> = Vec::new();
    for line in &lines[first..=end] {
        if let Some((n, label)) = option(line) {
            choices.push((n, label, indent(line)));
        } else if let Some(last) = choices.last_mut() {
            let more = plain(line);
            if !more.is_empty() && indent(line) > last.2 {
                last.1.push(' ');
                last.1.push_str(&more);
            }
        }
    }
    // Lines below the last option that carry it on.
    for line in &lines[end + 1..] {
        let more = plain(line);
        let Some(last) = choices.last_mut() else { break };
        if more.is_empty() || indent(line) <= last.2 || option(line).is_some() {
            break;
        }
        last.1.push(' ');
        last.1.push_str(&more);
    }
    let numbered_from_one = choices.iter().enumerate().all(|(i, (n, _, _))| *n as usize == i + 1);
    if choices.len() < 2 || choices.len() > MOST_OPTIONS || !numbered_from_one {
        return unreadable();
    }
    // A folder trust question: its words name trust and the folder, well above its options.
    let trust_from = first.saturating_sub(TRUST_WITHIN);
    let trust = trust_asked(&lines[trust_from..first], &choices);
    let above = first.saturating_sub(QUESTION_WITHIN);
    let q_at = (above..first).rev().find(|i| plain(lines[*i]).ends_with('?'));
    let q_at = match (q_at, &trust) {
        (Some(at), _) => at,
        (None, Some((at, _))) => *at + trust_from,
        (None, None) => return unreadable(),
    };
    let text = match (&trust, plain(lines[q_at])) {
        // Its question inside a longer sentence: the sentence up to its question mark.
        (Some(_), line) if !line.ends_with('?') => line
            .split_inclusive('?')
            .find(|part| part.to_lowercase().contains("trust"))
            .map(|part| part.rsplit_once(": ").map_or(part, |(_, q)| q).trim().to_string())
            .unwrap_or(line),
        (_, line) => line,
    };
    // Up to six lines above the question, without the rules a box is drawn with.
    let context: Vec<String> = lines[q_at.saturating_sub(6)..q_at]
        .iter()
        .map(|l| plain(l))
        .filter(|l| !l.is_empty() && !l.chars().all(|c| "─╌━═-_~ ".contains(c)))
        .map(|l| cut(&l))
        .collect();
    let yes: Vec<usize> =
        choices.iter().enumerate().filter(|(_, c)| is_one_time_yes(&c.1)).map(|(i, _)| i).collect();
    let choices: Vec<Choice> = choices
        .iter()
        .enumerate()
        .map(|(i, (n, label, _))| Choice {
            key: n.to_string(),
            label: cut(label),
            marked: yes.len() == 1 && yes[0] == i,
            stops_asking: stops_asking(label),
        })
        .collect();
    let text = cut(&text);
    let folder = trust.as_ref().and_then(|(_, folder)| folder.clone());
    let check = crate::handoff::check(&format!(
        "{}\n{text}\n{}",
        context.join("\n"),
        choices.iter().map(|c| format!("{}={}", c.key, c.label)).collect::<Vec<_>>().join("\n")
    ));
    Question {
        certain: true,
        text,
        context,
        choices,
        check,
        about: trust.is_some().then_some(TRUST_FOLDER),
        folder,
    }
}

/// Whether the lines above a menu ask to trust a folder: they say trust,
/// and a folder (or files, a project, a workspace), and the menu is a Yes
/// and a No. The line it is asked on, counted in `above`, and the folder
/// they name, when one is written out in full.
fn trust_asked(above: &[&str], choices: &[(u32, String, usize)]) -> Option<(usize, Option<String>)> {
    let yes = choices.first().is_some_and(|c| c.1.to_lowercase().starts_with("yes"));
    let no = choices.iter().any(|c| c.1.to_lowercase().starts_with("no"));
    if !yes || !no || choices.len() > 3 {
        return None;
    }
    let at = above.iter().position(|l| {
        let t = plain(l).to_lowercase();
        t.contains("trust")
            && t.contains('?')
            && ["folder", "files", "project", "workspace"].iter().any(|w| t.contains(w))
    })?;
    let folder = above
        .iter()
        .map(|l| plain(l))
        .find(|l| {
            let b = l.as_bytes();
            !l.contains(' ')
                && (l.starts_with('/')
                    || l.starts_with('~')
                    || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':'))
        })
        .map(|l| cut(&l));
    Some((at, folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_codes_permission_box_is_read_word_for_word() {
        let screen = "  1 yes\n ╌╌╌╌\n Do you want to create yes.txt?\n > 1. Yes\n   2. Yes, and switch to accept edits (auto-approve file edits and common file commands) for this\n      session (shift+tab)\n   3. No\n\n Esc to cancel · Tab to amend\n";
        let q = read(screen);
        assert!(q.certain);
        assert_eq!(q.text, "Do you want to create yes.txt?");
        let labels: Vec<&str> = q.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Yes",
                "Yes, and switch to accept edits (auto-approve file edits and common file commands) for this session (shift+tab)",
                "No"
            ]
        );
        assert_eq!(q.choices.iter().filter(|c| c.marked).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["1"]);
    }

    #[test]
    fn always_and_dont_ask_again_are_shown_and_never_marked() {
        let grok = "│ Allow Edit to C:\\work\\a.html?\n│  1 (○) Yes, and don't ask again for anything (always-approve mode)\n│  2 (○) Yes, allow all edits during this session\n│  3 (•) Yes\n│  4 (○) No, reject (type to add feedback)\n";
        let q = read(grok);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.choices.len(), 4);
        assert_eq!(q.choices[0].label, "Yes, and don't ask again for anything (always-approve mode)");
        assert!(!q.choices[0].marked);
        assert!(q.choices[2].marked, "the plain Yes is the marked choice");
        let codex = "Would you like to run the following command?\n  $ ls\n› 1. Yes, proceed (y)\n  2. Yes, and don't ask again for this command (a)\n  3. No, and tell Codex what to do differently (esc)\n";
        let q = read(codex);
        assert!(q.certain);
        assert!(q.choices[0].marked, "Codex's one-time Yes, proceed is marked");
        assert_eq!(q.choices[0].label, "Yes, proceed (y)");
        assert_eq!(q.choices[1].stops_asking, Some("session"));
        assert!(!q.choices[1].marked);
        // Codex's tool menu, as recorded on Dec 1: Allow is the one-time choice.
        let tool = "  Allow the lillignode MCP server to run tool \"raise_card\"?\n\n  › 1. Allow                   Run the tool and continue\n    2. Allow for this session  Run the tool and remember this choice for this session\n    3. Always allow            Run the tool and remember this choice for future tool calls\n    4. Cancel                  Cancel this tool call\n";
        let q = read(tool);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.choices.iter().filter(|c| c.marked).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["1"]);
        assert_eq!(
            q.choices.iter().map(|c| c.stops_asking).collect::<Vec<_>>(),
            [None, Some("session"), Some("always"), None]
        );
        // Grok Build's: always-approve warns as always; all edits for this session as session.
        let q = read(grok);
        assert_eq!(q.choices[0].stops_asking, Some("always"));
        assert_eq!(q.choices[1].stops_asking, Some("session"));
        assert_eq!(q.choices[2].stops_asking, None);
    }

    #[test]
    fn a_folder_trust_question_is_read_with_its_own_options_however_far_above_it_is() {
        // As the stand-in and older Claude Code draw it: the question eight lines and more above.
        let older = "\u{256d}\u{2500}\u{2500}\r\n\u{2502} Do you trust the files in this folder?\r\n\u{2502}\r\n\u{2502} C:\\work\\shop\r\n\u{2502}\r\n\u{2502} The stand-in may read, write, or execute files contained in this\r\n\u{2502} directory. This can pose security risks, so only use files from\r\n\u{2502} trusted sources.\r\n\u{2502}\r\n\u{2502} Learn more\r\n\u{2502}\r\n\u{2502} \u{276f} 1. Yes, proceed\r\n\u{2502}   2. No, exit\r\n\u{2570}\u{2500}\u{2500}\r\n   Enter to confirm \u{b7} Esc to exit\r\n";
        let q = read(older);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.about, Some(TRUST_FOLDER));
        assert_eq!(
            q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["Yes, proceed", "No, exit"]
        );
        assert_eq!(q.choices.iter().filter(|c| c.marked).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["1"]);
        assert_eq!(q.folder.as_deref(), Some("C:\\work\\shop"));
        // As newer Claude Code draws it: its question inside a sentence that wraps.
        let newer = " Accessing workspace:\n\n C:\\work\\new-shop\n\n Quick safety check: Is this a project you created or one you trust? (Like your own code, a\n well-known open source project, or work from your team). If not, take a moment to review\n what's in this folder first.\n\n Claude Code'll be able to read, edit, and execute files here.\n\n Security guide\n\n \u{276f} 1. Yes, I trust this folder\n   2. No, exit\n\n Enter to confirm \u{b7} Esc to cancel\n";
        let q = read(newer);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.about, Some(TRUST_FOLDER));
        assert_eq!(
            q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["Yes, I trust this folder", "No, exit"]
        );
        assert!(q.choices[0].marked && !q.choices[1].marked);
        assert_eq!(q.folder.as_deref(), Some("C:\\work\\new-shop"));
        // An ordinary permission box is not a trust question, and a far-off question is still not read.
        let ask = " Do you want to create yes.txt?\n > 1. Yes\n   2. No\n";
        assert_eq!(read(ask).about, None);
        let far = "Proceed?\n\n\n\n\n\n\n\n\n\n > 1. Yes\n   2. No\n";
        assert!(!read(far).certain);
    }

    #[test]
    fn anything_unsure_is_unreadable() {
        // No question above.
        assert!(!read("1. Yes\n2. No\n").certain);
        // A gap in the numbers.
        assert!(!read("Proceed?\n1. Yes\n3. No\n").certain);
        // One option only.
        assert!(!read("Proceed?\n1. Yes\n").certain);
        // Options far above the bottom of the screen: an old list, not a question.
        let old = format!("Proceed?\n1. Yes\n2. No\n{}", "working…\n".repeat(20));
        assert!(!read(&old).certain);
        // No options at all.
        assert!(!read("It says it needs you.\n").certain);
    }

    #[test]
    fn what_is_asked_about_is_shown_and_checked() {
        let one = read("Bash command\n  npm test\n Do you want to proceed?\n > 1. Yes\n   2. No\n");
        let two = read("Bash command\n  rm -rf build\n Do you want to proceed?\n > 1. Yes\n   2. No\n");
        assert_eq!(one.context, ["Bash command", "npm test"]);
        assert_ne!(one.check, two.check, "the same question about another command is another question");
    }

    #[test]
    fn the_check_follows_the_question() {
        let a = read("Do it?\n1. Yes\n2. No\n");
        let b = read("Do it?\n1. Yes\n2. No, stop\n");
        assert!(a.certain && b.certain);
        assert_ne!(a.check, b.check);
        assert_eq!(a.check, read("Do it?\n1. Yes\n2. No\n").check);
    }
}
