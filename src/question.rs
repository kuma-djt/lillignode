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
/// How many lines of text may stand under the options.
const NEAR_BOTTOM: usize = 12;
/// The longest option or question kept.
const TEXT_MAX: usize = 300;
/// How far up from its first option a folder trust question may be: its
/// own words sit well above its options.
const TRUST_WITHIN: usize = 20;
/// What a folder trust question is about (`Question::about`).
pub const TRUST_FOLDER: &str = "trust-folder";
/// What a question asked in an agent's own words, at the end of its turn, is
/// about: it is answered with a message, so a message is not held back.
pub const IN_ITS_WORDS: &str = "in-its-words";
/// What a card is about when an agent's own record says its turn ended with commands it could not
/// start: there is nothing on its screen to choose, and it is answered in its own screen.
pub const COULD_NOT_RUN: &str = "could-not-run";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// Which option it is: its number, or for a menu with none, its place
    /// from the top (1, 2 …). What the page sends back.
    pub key: String,
    /// The keys that choose it, typed one at a time: its number, or the
    /// arrow presses from the marked option to it and then Enter.
    #[serde(skip)]
    pub typed: Vec<Vec<u8>>,
    /// Its words, as the agent shows them: its name.
    pub label: String,
    /// The lines the agent shows under its name, set further in: what the
    /// option does ("Write the explanation to report.md"). Shown apart from
    /// its name, never run into it.
    pub detail: Option<String>,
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
    /// A menu without numbers: chosen by moving to an option and pressing
    /// Enter, as Claude Code 2.1.332 asks whether to trust a folder.
    pub by_arrows: bool,
    /// In a menu without numbers: which option its cursor is on now, as
    /// read from the screen. Lillignode presses Enter in such a menu only
    /// once this is the option it means to choose.
    #[serde(skip)]
    pub cursor: Option<usize>,
    /// Whether that menu's options stand side by side, so that its cursor
    /// moves left and right and not up and down.
    #[serde(skip)]
    pub across: bool,
}

/// A line without the box an agent draws around it.
fn plain(line: &str) -> String {
    line.trim()
        .trim_start_matches(['│', '|', '┃', '>', '›', '❯', '→', '▶', '●', ' '])
        // Qwen Code draws a scroll bar over the last column for a moment.
        .trim_end_matches(['│', '|', '┃', '█', ' '])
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

/// `screen` with the lines that only show `typed` back left empty.
pub fn without(screen: &str, typed: &str) -> String {
    let shown_back = |l: &&str| {
        let l = plain(l);
        !l.is_empty() && typed.contains(&l)
    };
    screen.lines().map(|l| if shown_back(&l) { "" } else { l }).collect::<Vec<_>>().join("\n")
}

/// Whether a menu line carries the agent's cursor mark.
fn cursor_on(l: &str) -> bool {
    l.trim_start_matches(['│', '|', '┃', ' ']).starts_with(['>', '›', '❯', '→', '▶'])
}

/// The arrow presses that move a menu's cursor from option `from` to option
/// `to`, and nothing else. `across`: its options stand side by side.
pub fn arrows(from: usize, to: usize, across: bool) -> Vec<Vec<u8>> {
    let arrow: &[u8] = match (to > from, across) {
        (true, false) => b"\x1b[B",
        (false, false) => b"\x1b[A",
        (true, true) => b"\x1b[C",
        (false, true) => b"\x1b[D",
    };
    vec![arrow.to_vec(); from.abs_diff(to)]
}

/// The keys that choose the `i`th option of a menu from its cursor: arrows to it, then Enter.
fn arrows_then_enter(i: usize, cursor: usize, across: bool) -> Vec<Vec<u8>> {
    let mut typed = arrows(cursor, i, across);
    typed.push(b"\r".to_vec());
    typed
}

/// Whether the agent waits on a menu: options keyed by letters under a
/// question, or numbered options near the bottom of its screen, one of them
/// marked as the one chosen ("❯ 1. Yes, proceed"), whether or not the
/// question above them can be read. A numbered list in
/// what an agent wrote carries no such mark.
pub fn asks(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().collect();
    let last_text = lines.iter().rposition(|l| !plain(l).is_empty()).unwrap_or(0);
    if arrow_menu(&lines).is_some() || read_letter_menu(&lines, last_text).is_some() {
        return true;
    }
    let Some(end) = lines.iter().rposition(|l| option(l).is_some()) else { return false };
    if texts(&lines[end + 1..]) > NEAR_BOTTOM {
        return false;
    }
    let from = end.saturating_sub(MOST_OPTIONS * 2);
    let options: Vec<(u32, bool)> =
        lines[from..=end].iter().filter_map(|l| option(l).map(|(n, _)| (n, cursor_on(l)))).collect();
    options.len() >= 2
        && options.iter().any(|(n, _)| *n == 1)
        && options.iter().filter(|(_, m)| *m).count() == 1
}

/// A question Grok Build ended its turn with, in its own words: the last
/// lines of its answer, just over its "Worked for …" line, are a line that
/// asks ("Should hello.txt say hi or hello?"), with any numbered answers it
/// listed under it. Read for the person to see; it is answered with a
/// message, so nothing in it is chosen or offered as a button.
pub fn asked_at_turn_end(screen: &str) -> Option<Question> {
    let lines: Vec<&str> = screen.lines().collect();
    let ended = lines.iter().rposition(|l| plain(l).starts_with("Worked for "))?;
    // Nothing after it but its input box and key line: its turn ended there, and it waits.
    if lines[ended + 1..].iter().filter(|l| !plain(l).is_empty() && !is_rule(l)).count() > 4 {
        return None;
    }
    // Its first line carries the time at its far right ("…two or 2?      5:12 AM"): not its words.
    let timeless = |l: &str| -> String {
        let t = plain(l);
        let Some((words, time)) = t.rsplit_once("  ") else { return t };
        let time = time.trim();
        let clock = time.strip_suffix(" AM").or_else(|| time.strip_suffix(" PM"));
        let is_clock = clock.and_then(|c| c.split_once(':')).is_some_and(|(h, m)| {
            (1..=2).contains(&h.len())
                && m.len() == 2
                && h.chars().chain(m.chars()).all(|c| c.is_ascii_digit())
        });
        if is_clock {
            words.trim_end().to_string()
        } else {
            t
        }
    };
    let said: Vec<String> = lines[..ended]
        .iter()
        .rev()
        .map(|l| timeless(l))
        .filter(|l| !l.is_empty())
        .take(QUESTION_WITHIN)
        .collect();
    let listed = said.iter().take_while(|l| option(l).is_some()).count();
    let asks = said.get(listed).filter(|l| l.ends_with('?'))?;
    Some(Question {
        certain: false,
        text: cut(asks),
        context: said[..listed].iter().rev().map(|l| cut(l)).collect(),
        choices: Vec::new(),
        check: String::new(),
        about: Some(IN_ITS_WORDS),
        folder: None,
        by_arrows: false,
        cursor: None,
        across: false,
    })
}

/// A radio option, as Grok Build draws one: its number if it shows one,
/// whether its mark is filled, and its words: "3 (●) Yes", "(○) Yes, and
/// don't ask again for anything (always-approve mode)".
fn radio(line: &str) -> Option<(Option<u32>, bool, String)> {
    let l = plain(line);
    let digits: String = l.chars().take_while(char::is_ascii_digit).collect();
    let rest = l[digits.len()..].trim_start();
    let (filled, label) = [("(\u{25cf})", true), ("(\u{2022})", true), ("(\u{25cb})", false)]
        .iter()
        .find_map(|(m, filled)| rest.strip_prefix(m).map(|r| (*filled, r.trim())))?;
    (!label.is_empty() && digits.len() <= 1).then(|| (digits.parse().ok(), filled, label.to_string()))
}

/// The block of radio options nearest the bottom of the screen, first and
/// last line, when it is a menu: two or more options, one filled, and no
/// more than a few lines of text under it.
fn radio_block(lines: &[&str]) -> Option<(usize, usize)> {
    let last_text = lines.iter().rposition(|l| !plain(l).is_empty()).unwrap_or(0);
    let end = lines.iter().rposition(|l| radio(l).is_some())?;
    if last_text.saturating_sub(end) > NEAR_BOTTOM {
        return None;
    }
    let mut first = end;
    while first > 0 && radio(lines[first - 1]).is_some() {
        first -= 1;
    }
    let marks: Vec<bool> = lines[first..=end].iter().filter_map(|l| radio(l)).map(|(_, f, _)| f).collect();
    (marks.len() >= 2 && marks.len() <= MOST_OPTIONS && marks.iter().filter(|f| **f).count() == 1)
        .then_some((first, end))
}

/// Whether the agent waits on a menu of radio options near the bottom of its
/// screen, one of them filled, as Grok Build asks before an edit or a
/// command: "Allow Edit to a.html?" over "2 (○) Yes, allow edits …", "3 (●)
/// Yes" and "4 (○) No, reject". A list an agent wrote has no such marks.
pub fn radio_menu(screen: &str) -> bool {
    radio_block(&screen.lines().collect::<Vec<_>>()).is_some()
}

/// Such a menu, read: its question, and each numbered option, chosen by its
/// number. An option with no number shown (Grok Build 2.0.21 lists its
/// always-approve last, unnumbered) is not offered: it is chosen in the
/// agent's own screen or not at all.
fn read_radio_menu(lines: &[&str]) -> Option<Question> {
    let (first, end) = radio_block(lines)?;
    let numbered: Vec<(u32, String)> = lines[first..=end]
        .iter()
        .filter_map(|l| radio(l))
        .filter_map(|(n, _, l)| n.map(|n| (n, l)))
        .collect();
    if numbered.len() < 2 || numbered.windows(2).any(|w| w[1].0 != w[0].0 + 1) {
        return None;
    }
    let q_at =
        (first.saturating_sub(QUESTION_WITHIN)..first).rev().find(|i| plain(lines[*i]).ends_with('?'))?;
    let context = context_above(lines, q_at);
    let text = cut(&plain(lines[q_at]));
    let yes: Vec<usize> =
        numbered.iter().enumerate().filter(|(_, (_, l))| is_one_time_yes(l)).map(|(i, _)| i).collect();
    let choices: Vec<Choice> = numbered
        .iter()
        .enumerate()
        .map(|(i, (n, label))| Choice {
            key: n.to_string(),
            typed: vec![n.to_string().into_bytes()],
            label: cut(label),
            detail: None,
            marked: yes.len() == 1 && yes[0] == i,
            stops_asking: stops_asking(label),
        })
        .collect();
    let check = check_of(&context, &text, &choices);
    Some(Question {
        certain: true,
        text,
        context,
        choices,
        check,
        about: None,
        folder: None,
        by_arrows: false,
        cursor: None,
        across: false,
    })
}

/// Where the option is that the last lines of `lines` carry on: going up
/// from the last line, lines with text, each set further in than that
/// option, and then the option. None when a blank line or a line not set
/// in comes first.
fn carried_on(lines: &[&str]) -> Option<usize> {
    let last = lines.len().checked_sub(1)?;
    if option(lines[last]).is_some() {
        return None;
    }
    let mut least = usize::MAX;
    for at in (0..=last).rev() {
        let line = lines[at];
        if plain(line).is_empty() {
            return None;
        }
        if option(line).is_some() {
            return (indent(line) < least).then_some(at);
        }
        least = least.min(indent(line));
    }
    None
}

/// How many of these lines hold text. Qwen Code keeps a line at the foot of
/// its window, with empty rows between it and its options.
fn texts(lines: &[&str]) -> usize {
    lines.iter().filter(|l| !plain(l).is_empty()).count()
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
    // Antigravity CLI's: "always allow in this conversation for commands that start with 'ls'".
    if t.contains("in this conversation") {
        return Some("session");
    }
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
    matches!(
        head.trim_end_matches(['.', '!']),
        "yes"
            | "allow"
            | "allow once"
            | "approve once"
            | "yes, allow once"
            | "yes, proceed"
            | "yes, i trust this folder"
            | "yes, run command"
            | "trust and continue"
    )
}

fn cut(s: &str) -> String {
    s.chars().take(TEXT_MAX).collect()
}

/// A question that could not be read: the person answers it in the agent's pane.
fn unreadable() -> Question {
    Question {
        certain: false,
        text: String::new(),
        context: Vec::new(),
        choices: Vec::new(),
        check: String::new(),
        about: None,
        folder: None,
        by_arrows: false,
        cursor: None,
        across: false,
    }
}

/// The question on `screen` (its text, line by line), if the agent shows one.
pub fn read(screen: &str) -> Question {
    let lines: Vec<&str> = screen.lines().collect();
    let last_text = lines.iter().rposition(|l| !plain(l).is_empty()).unwrap_or(0);
    if let Some(menu) = arrow_menu(&lines) {
        return read_arrow_menu(&lines, menu).unwrap_or_else(unreadable);
    }
    if let Some((numbered, most)) = numbered_in_brackets(&lines) {
        let q = read(&numbered);
        // With fewer than it says, the others are out of sight.
        return if q.choices.len() == most { q } else { unreadable() };
    }
    if let Some(q) = read_letter_menu(&lines, last_text) {
        return q;
    }
    if radio_block(&lines).is_some() {
        return read_radio_menu(&lines).unwrap_or_else(unreadable);
    }
    // The last option line on the screen, then its block upward from there.
    let Some(end) = lines.iter().rposition(|l| option(l).is_some()) else { return unreadable() };
    if texts(&lines[end + 1..]) > NEAR_BOTTOM {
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
        // Lines set further in than an option above them carry that option on, however many
        // lines it takes (a long command in Codex's "don't ask again" option wraps over four).
        if let Some(at) = carried_on(&lines[..i]) {
            first = at;
            i = at;
            continue;
        }
        break;
    }
    // Each option's name, and the lines set further in under it: the rest of a name too long for
    // its line (the line above had no room left for its first word), or else its description.
    let widest = lines.iter().map(|l| l.trim_end().chars().count()).max().unwrap_or(0);
    let wrapped = |above: &str, more: &str| {
        let word = more.split_whitespace().next().map_or(0, |w| w.chars().count());
        above.trim_end().chars().count() + 1 + word > widest
    };
    let mut choices: Vec<(u32, String, usize)> = Vec::new();
    let mut details: Vec<Vec<String>> = Vec::new();
    let carry_on =
        |line: &str, above: &str, choices: &mut Vec<(u32, String, usize)>, details: &mut Vec<Vec<String>>| {
            let more = plain(line);
            let (Some(last), Some(detail)) = (choices.last_mut(), details.last_mut()) else { return false };
            if more.is_empty() || indent(line) <= last.2 || option(line).is_some() {
                return false;
            }
            if detail.is_empty() && wrapped(above, &more) {
                last.1.push(' ');
                last.1.push_str(&more);
            } else {
                detail.push(more);
            }
            true
        };
    for (i, line) in lines.iter().enumerate().take(end + 1).skip(first) {
        if let Some((n, label)) = option(line) {
            choices.push((n, label, indent(line)));
            details.push(Vec::new());
        } else {
            carry_on(line, lines[i - 1], &mut choices, &mut details);
        }
    }
    // Lines below the last option that carry it on.
    for i in end + 1..lines.len() {
        if !carry_on(lines[i], lines[i - 1], &mut choices, &mut details) {
            break;
        }
    }
    let numbered_from_one = choices.iter().enumerate().all(|(i, (n, _, _))| *n as usize == i + 1);
    if choices.len() < 2 || choices.len() > MOST_OPTIONS || !numbered_from_one {
        return unreadable();
    }
    let below: Vec<String> =
        lines[end + 1..].iter().map(|l| plain(l).to_lowercase()).filter(|l| !l.is_empty()).collect();
    let keys = |start: &str| below.iter().find(|l| l.starts_with(start));
    // Kimi Code says there is more to scroll to, or takes a number typed now as words.
    let kimi = keys("↑/↓ select · 1");
    if kimi.is_some_and(|k| k.ends_with("scroll")) || keys("type feedback").is_some() {
        return unreadable();
    }
    let heads = kimi.map(|_| headed_at(&lines[..first]));
    if heads == Some(None) {
        return unreadable();
    }
    let heads = heads.flatten();
    // A folder trust question: its words name trust and the folder, well above its options.
    let trust_from = first.saturating_sub(TRUST_WITHIN);
    let trust = trust_asked(&lines[trust_from..first], &choices);
    // What it asks about, just over its options, counts as one line however far it wraps (a long
    // command under Codex's question).
    let mut gap = first;
    while gap > 0 && plain(lines[gap - 1]).is_empty() {
        gap -= 1;
    }
    let mut block = gap;
    while block > 0 && !plain(lines[block - 1]).is_empty() && !plain(lines[block - 1]).ends_with('?') {
        block -= 1;
    }
    let above = block.saturating_sub(QUESTION_WITHIN.saturating_sub(first - gap));
    let q_at = heads.or_else(|| (above..first).rev().find(|i| plain(lines[*i]).ends_with('?')));
    // With no line that asks, the heading over its options is shown as its words (Codex's update
    // menu), but the menu is not read with certainty: nothing in it is chosen for the person.
    let (q_at, certain) = match (q_at, &trust) {
        (Some(at), _) => (at, true),
        (None, Some((at, _))) => (*at + trust_from, true),
        (None, None) => match heading_above(&lines, first) {
            Some(at) => (at, false),
            None => return unreadable(),
        },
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
    if in_part(&lines, q_at) {
        return unreadable();
    }
    // What it asks about: the lines over a question and those between it and its options, as Codex
    // puts its command under its reason. For a heading, only the lines under it.
    let over = certain && heads.is_none();
    let mut context = if over { context_above(&lines, q_at) } else { Vec::new() };
    context.extend(context_of(&lines[q_at + 1..first]));
    let yes: Vec<usize> =
        choices.iter().enumerate().filter(|(_, c)| is_one_time_yes(&c.1)).map(|(i, _)| i).collect();
    let mut choices: Vec<Choice> = choices
        .iter()
        .zip(&details)
        .enumerate()
        .map(|(i, ((n, label, _), detail))| {
            let detail = (!detail.is_empty()).then(|| cut(&detail.join(" ")));
            let whole = detail.as_ref().map_or_else(|| label.clone(), |d| format!("{label} {d}"));
            Choice {
                key: n.to_string(),
                typed: vec![n.to_string().into_bytes()],
                label: cut(label),
                detail,
                marked: yes.len() == 1 && yes[0] == i,
                stops_asking: stops_asking(&whole),
            }
        })
        .collect();
    let text = cut(&text);
    let folder = trust.as_ref().and_then(|(_, folder)| folder.clone());
    // A trust menu whose footer says Enter continues (Codex 0.178.0's): its number only moves the
    // cursor, so it is chosen as a menu with no numbers is, arrows from its cursor then Enter, which
    // is pressed only once the cursor is seen on it. So is every menu of Copilot CLI, whose "No, and
    // tell Copilot what to do differently" is a box to type in: a number pressed there is typed.
    let marks: Vec<usize> = lines[first..=end]
        .iter()
        .filter(|l| option(l).is_some())
        .enumerate()
        .filter(|(_, l)| cursor_on(l))
        .map(|(i, _)| i)
        .collect();
    let footer = below.into_iter().next().unwrap_or_default();
    // Copilot CLI shows only part of what it asks about, and says it can be scrolled.
    if footer.starts_with("↑/↓ to navigate · pgup") {
        return unreadable();
    }
    let enter_continues = trust.is_some() && footer.starts_with("enter continue");
    let cursor = match marks.as_slice() {
        [at] if certain && (enter_continues || footer.starts_with("↑/↓ to navigate · enter")) => {
            Some(*at)
        }
        _ => None,
    };
    if let Some(cursor) = cursor {
        choices = choices
            .into_iter()
            .enumerate()
            .map(|(i, c)| Choice { typed: arrows_then_enter(i, cursor, false), ..c })
            .collect();
    }
    let check = if certain { check_of(&context, &text, &choices) } else { String::new() };
    Question {
        certain,
        text,
        context,
        choices,
        check,
        about: trust.is_some().then_some(TRUST_FOLDER),
        folder,
        by_arrows: cursor.is_some(),
        cursor,
        across: false,
    }
}

/// The line Kimi Code heads a question with ("▶ Run this command?"), under a
/// rule that starts further out: nothing in a command, which is set further
/// in, can pass for the two. What it asks about is all between this line and
/// its options.
fn headed_at(lines: &[&str]) -> Option<usize> {
    (1..lines.len()).rev().find(|i| {
        let (rule, head) = (lines[i - 1], lines[*i]);
        is_rule(rule) && indent(rule) < indent(head) && head.trim_start().starts_with("▶ ")
    })
}

/// A question Kimi Code asks in the model's words, with its options "[1] Red"
/// numbered as others are, and how many it says there are.
fn numbered_in_brackets(lines: &[&str]) -> Option<(String, usize)> {
    let at = lines.iter().rposition(|l| plain(l).starts_with("↑↓ select  1"))?;
    if texts(&lines[at + 1..]) > 1 {
        return None;
    }
    let keys = plain(lines[at]);
    let (numbers, _) = keys.strip_prefix("↑↓ select  ")?.split_once(' ')?;
    let most = numbers.chars().last()?.to_digit(10)? as usize;
    let numbered = |l: &&str| match l.split_once('[').and_then(|(b, r)| Some((b, r.split_once("] ")?))) {
        Some((before, (n, label))) if plain(before).is_empty() && n.parse::<u8>().is_ok() => {
            format!("{before}{n}. {label}")
        }
        _ => l.to_string(),
    };
    Some((lines[..at].iter().map(numbered).collect::<Vec<_>>().join("\n"), most))
}

/// What a question asks about: up to six lines above it, up to the rule the
/// agent draws over its question (what is above that rule is its
/// conversation, the person's own words among it). Where a box of its own
/// stands just over the question, as Copilot CLI draws a command, it is what
/// is in that box, whole; and where Qwen Code opens the question with a line
/// of its own, all between the two. Lines left out above the six are shown as "…".
fn context_above(lines: &[&str], q_at: usize) -> Vec<String> {
    if let Some(at) = opened_at(lines, q_at) {
        let end = lines[at..q_at].iter().position(|l| plain(l).is_empty()).unwrap_or(0);
        return context_of(&lines[at + end..q_at]);
    }
    let over = lines[..q_at].iter().rposition(|l| !plain(l).is_empty()).unwrap_or(0);
    if plain(lines[over]).starts_with('╰') {
        // Its top is at the same column: one further in is part of the command.
        let edge = |l: &str, corner| l.chars().position(|c| c == corner);
        let left = edge(lines[over], '╰');
        let top = lines[..over].iter().rposition(|l| edge(l, '╭') == left).map_or(0, |at| at + 1);
        return context_of(&lines[top..over]);
    }
    let from = q_at.saturating_sub(6);
    let rule = (from..q_at).rev().find(|i| is_rule(lines[*i]));
    let mut context = context_of(&lines[rule.map_or(from, |at| at + 1)..q_at]);
    let goes_on = |at: usize| !plain(lines[at]).is_empty() && !is_rule(lines[at]);
    if rule.is_none() && from > 0 && goes_on(from) && goes_on(from - 1) {
        context.insert(0, "…".into());
    }
    context
}

/// The line Qwen Code opens a question with ("? Shell rm old.txt ←"): it is
/// less far in than the question and than anything between them, so nothing in
/// a command can pass for it.
fn opened_at(lines: &[&str], q_at: usize) -> Option<usize> {
    lines[..q_at].iter().rposition(|l| {
        indent(l) < indent(lines[q_at]) && plain(l).starts_with("? ") && plain(l).ends_with('←')
    })
}

/// Whether Qwen Code shows only part of what the question at `q_at` is about:
/// it says so just over the question, or the line that opens the question is
/// above the screen.
fn in_part(lines: &[&str], q_at: usize) -> bool {
    let over = lines[..q_at].iter().map(|l| plain(l)).rfind(|l| !l.is_empty()).unwrap_or_default();
    (over.starts_with("... ") && over.ends_with(" hidden ..."))
        || (plain(lines[q_at]).starts_with("Allow execution of") && opened_at(lines, q_at).is_none())
}

/// These lines as the agent shows them, without the rules a box is drawn with.
fn context_of(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| plain(l)).filter(|l| !l.is_empty() && !is_rule(l)).map(|l| cut(&l)).collect()
}

/// Ties a press to the question as it was shown: what it asks about, its
/// words, and each option's key, name and description.
fn check_of(context: &[String], text: &str, choices: &[Choice]) -> String {
    let options = choices.iter().map(|c| match &c.detail {
        Some(d) => format!("{}={} {d}", c.key, c.label),
        None => format!("{}={}", c.key, c.label),
    });
    crate::handoff::check(&format!(
        "{}\n{text}\n{}",
        context.join("\n"),
        options.collect::<Vec<_>>().join("\n")
    ))
}

/// A line that is only a rule or a box's top or bottom: nothing in it to
/// read. An empty line between a box's sides is not one.
fn is_rule(line: &str) -> bool {
    let line = plain(line);
    !line.is_empty() && line.chars().all(|c| "─╌━═-_~╭╮╰╯ ".contains(c))
}

/// The first line of the lines just over a menu's options, set apart by a
/// blank line or a rule: the heading a menu sits under when no line asks.
fn heading_above(lines: &[&str], first: usize) -> Option<usize> {
    let text = |i: usize| {
        let t = plain(lines[i]);
        !t.is_empty() && !t.chars().all(|c| "─╌━═-_~╭╮╰╯ ".contains(c))
    };
    let from = first.saturating_sub(QUESTION_WITHIN);
    let mut top = (from..first).rev().find(|i| text(*i))?;
    while top > from && text(top - 1) {
        top -= 1;
    }
    Some(top)
}

/// What a question is about when its options are buttons on the agent's own
/// screen that Lillignode does not press (`Question::about`).
pub const ITS_SCREEN: &str = "its-screen";

/// How far up from the last line with text a question with buttons may be.
const BUTTONS_WITHIN: usize = 12;

/// A notice with its options as buttons at the end of its title line, as
/// Grok Build asks at its start: "Help improve Grok  [Opt out] [Opt in]",
/// then the lines that explain it. Read so the person sees it, in the
/// agent's own words. No keys are known that choose its buttons, so its
/// choices carry none: Lillignode chooses nothing in it.
pub fn button_question(screen: &str) -> Option<Question> {
    let lines: Vec<&str> = screen.lines().collect();
    let last = lines.iter().rposition(|l| !plain(l).is_empty())?;
    let from = last.saturating_sub(BUTTONS_WITHIN);
    let (at, text, labels) =
        (from..=last).find_map(|i| buttons(lines[i]).map(|(text, labels)| (i, text, labels)))?;
    let context: Vec<String> = lines[at + 1..]
        .iter()
        .map(|l| plain(l))
        .take_while(|l| !l.is_empty() && !l.starts_with(['╭', '╰', '─']))
        .take(4)
        .map(|l| cut(&l))
        .collect();
    let choices: Vec<Choice> = labels
        .iter()
        .enumerate()
        .map(|(i, label)| Choice {
            key: (i + 1).to_string(),
            typed: Vec::new(),
            label: cut(label),
            detail: None,
            marked: false,
            stops_asking: None,
        })
        .collect();
    let text = cut(&text);
    let check = crate::handoff::check(&format!(
        "{text}\n{}\n{}",
        context.join("\n"),
        choices.iter().map(|c| format!("{}={}", c.key, c.label)).collect::<Vec<_>>().join("\n")
    ));
    Some(Question {
        certain: true,
        text,
        context,
        choices,
        check,
        about: Some(ITS_SCREEN),
        folder: None,
        by_arrows: false,
        cursor: None,
        across: false,
    })
}

/// A title line ending in two or more buttons ("[Opt out] [Opt in]"), set
/// apart from its words by a wide gap and from each other by one space,
/// each a few words starting with a capital: its words and the buttons.
fn buttons(line: &str) -> Option<(String, Vec<String>)> {
    let line = line.trim_end();
    let mut rest = line;
    let mut labels = Vec::new();
    while let Some(r) = rest.strip_suffix(']') {
        let open = r.rfind('[')?;
        let label = &r[open + 1..];
        let fits = !label.is_empty()
            && label.chars().count() <= 24
            && label.starts_with(|c: char| c.is_uppercase())
            && !label.contains(['[', ']']);
        if !fits {
            return None;
        }
        labels.push(label.to_string());
        rest = &r[..open];
        if rest.ends_with("] ") {
            rest = &rest[..rest.len() - 1];
        }
    }
    labels.reverse();
    let gap = rest.chars().rev().take_while(|c| *c == ' ').count();
    let text = plain(rest);
    (labels.len() >= 2 && gap >= 2 && text.chars().any(char::is_alphabetic)).then_some((text, labels))
}

/// The options OpenCode gives before an action. It leaves out the second
/// where there is nothing it could allow from now on.
const PERMISSION: [&str; 3] = ["Allow once", "Always allow", "Reject"];

/// The rows OpenCode's permission panel is at its tallest. What it asks about
/// is cut off below that, with nothing to say so.
const PANEL_MOST: usize = 15;

/// The question OpenCode asks, in the panel at the foot of its conversation:
/// None where it shows no such panel.
///
/// It is read from the cells of the screen. Its options before an action
/// stand side by side, and only their colour says which one is chosen: the
/// one filled with the colour of the panel's own edge. A panel at its tallest
/// may hide part of what it asks about, so it is answered in the agent's pane.
pub fn in_panel(screen: &vt100::Screen) -> Option<Question> {
    const EDGE: &str = "┃";
    let (rows, cols) = screen.size();
    let (rows, cols) = (rows.get(), cols.get());
    let line = |row, from, to: u16| screen.contents_between(row, from, row, to);
    let foot = (0..rows).rev().find(|r| {
        let l = line(*r, 0, cols);
        l.contains(EDGE) && (l.contains("enter confirm") || l.contains("enter submit"))
    })?;
    let left = (0..cols).find(|c| screen.cell(foot, *c).is_some_and(|c| c.contents() == EDGE))?;
    let edge = screen.cell(foot, left)?.fgcolor();
    let is_edge =
        |r: &u16| screen.cell(*r, left).is_some_and(|c| c.contents() == EDGE && c.fgcolor() == edge);
    let top = (0..=foot).rev().take_while(is_edge).last()?;
    let end = (foot..rows).take_while(is_edge).last()?;
    // A list of its files may stand to the right of the panel, on another ground.
    let ground = screen.cell(foot, left + 1)?.bgcolor();
    let right = (left..cols).rev().find(|c| screen.cell(foot, *c).is_some_and(|c| c.bgcolor() == ground))?;
    let lines: Vec<String> = (top..=end).map(|r| line(r, left + 1, right + 1)).collect();

    if !lines.iter().any(|l| l.trim() == "△ Permission required") {
        // Its own questions: a number answers one that stands alone, and only
        // moves on in a form of several.
        let alone = lines.iter().any(|l| l.contains("select  enter submit"));
        return Some(if alone { read(&lines.join("\n")) } else { unreadable() });
    }
    let read = || {
        let title = lines.iter().position(|l| !l.trim().is_empty())?;
        let at = lines.iter().rposition(|l| l.trim_start().starts_with(PERMISSION[0]))?;
        let mut labels = Vec::new();
        let mut chosen = Vec::new();
        for label in PERMISSION {
            let Some(before) = lines[at].find(label) else { continue };
            let col = left + 1 + lines[at][..before].chars().count() as u16;
            if screen.cell(top + at as u16, col)?.bgcolor() == edge {
                chosen.push(labels.len());
            }
            labels.push(label);
        }
        let [cursor] = chosen[..] else { return None };
        if labels.last() != PERMISSION.last() || lines.len() >= PANEL_MOST {
            return None;
        }
        let body: Vec<&str> = lines[title + 1..at].iter().map(String::as_str).collect();
        let (text, context) = ("Permission required".to_string(), context_of(&body));
        let choices: Vec<Choice> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| Choice {
                key: (i + 1).to_string(),
                typed: arrows_then_enter(i, cursor, true),
                label: label.to_string(),
                detail: None,
                marked: is_one_time_yes(label),
                stops_asking: stops_asking(label),
            })
            .collect();
        let check = check_of(&context, &text, &choices);
        let cursor = Some(cursor);
        Some(Question {
            certain: true,
            text,
            context,
            choices,
            check,
            by_arrows: true,
            cursor,
            across: true,
            ..unreadable()
        })
    };
    Some(read().unwrap_or_else(unreadable))
}

/// The marks an agent puts before the option its cursor is on.
const CURSOR: [char; 5] = ['>', '›', '❯', '→', '▶'];

/// A numbered menu with the agent's own "Enter to confirm" line under it: a
/// question even when the agent does not say it waits, as Claude Code asks
/// before it switches a conversation to another model.
pub fn confirm_menu(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().collect();
    let Some(last) = lines.iter().rposition(|l| !plain(l).is_empty()) else { return false };
    menu_footer(lines[last]) && asks(screen)
}

/// A menu line without a number: whether the cursor is on it, the column
/// its words start at, and its words.
fn menu_line(line: &str) -> Option<(bool, usize, String)> {
    let inner = line.trim_start_matches(['│', '|', '┃']);
    let pad = line.chars().count() - inner.chars().count();
    let lead = inner.chars().take_while(|c| *c == ' ').count();
    let rest: String = inner.chars().skip(lead).collect();
    let (marked, words_at, words) = match rest.strip_prefix(CURSOR) {
        Some(after) if after.starts_with(' ') => {
            let gap = after.chars().take_while(|c| *c == ' ').count();
            (true, pad + lead + 1 + gap, after.trim().to_string())
        }
        _ => (false, pad + lead, rest.trim_end_matches(['│', '|', '┃', ' ']).trim().to_string()),
    };
    let words: String =
        words.trim_end_matches(['│', '|', '┃', ' ']).chars().filter(|c| !c.is_control()).collect();
    (!words.is_empty()).then_some((marked, words_at, words))
}

/// The footer an agent shows under a menu chosen with the arrows and Enter.
fn menu_footer(line: &str) -> bool {
    let t = plain(line).to_lowercase();
    t.starts_with("enter to confirm")
        || t.starts_with("enter to select")
        || t.starts_with("↑/↓ to")
        || t.starts_with("↑↓ to")
        // Pi 1.11.0's.
        || t.starts_with("↑↓ navigate")
        // Antigravity CLI 1.6.3's.
        || t.starts_with("↑/↓ navigate")
        // Copilot CLI 1.0.129's, under a question of its own.
        || t.starts_with("↑/↓ select")
}

/// The keys Kimi Code 2.11.0 keeps over its trust question's options.
const KEYS_OVER: &str = "↑↓ navigate · Enter select · Esc exit";

/// Whether these lines end with Kimi Code's trust question, which keeps its
/// keys over its options and a rule under them. Not where it shows only a part
/// of what it would start.
fn keys_over(lines: &[&str]) -> bool {
    let Some((last, above)) = lines.split_last() else { return false };
    let near = &above[above.len().saturating_sub(TRUST_WITHIN)..];
    is_rule(last)
        && near.iter().any(|l| plain(l) == KEYS_OVER)
        && !near.iter().any(|l| plain(l).starts_with("←→ page"))
}

/// A menu with no numbers, near the bottom: its first and last line and
/// which of them the cursor is on. Only one the agent says is chosen with
/// Enter (its footer), with the cursor on exactly one option and every
/// other option's words starting in the same column as that one's.
fn arrow_menu(lines: &[&str]) -> Option<(usize, usize, usize)> {
    let last_text = lines.iter().rposition(|l| !plain(l).is_empty())?;
    // Pi keeps a blank line, a rule, its folder and its usage under it.
    let footer = (last_text.saturating_sub(4)..=last_text).rev().find(|i| menu_footer(lines[*i]));
    let footer = footer.or_else(|| keys_over(&lines[..=last_text]).then_some(last_text))?;
    // Up from the footer, past blank lines, to the block of options.
    let end = (0..footer).rev().find(|i| !plain(lines[*i]).is_empty())?;
    if footer - end > 3 {
        return None;
    }
    let mut first = end;
    while first > 0 && !plain(lines[first - 1]).is_empty() && end - first + 1 < MOST_OPTIONS {
        first -= 1;
    }
    let read: Vec<(bool, usize, String)> =
        lines[first..=end].iter().map(|l| menu_line(l)).collect::<Option<_>>()?;
    let marked: Vec<usize> = read.iter().enumerate().filter(|(_, r)| r.0).map(|(i, _)| i).collect();
    let [at] = marked.as_slice() else { return None };
    let column = read[*at].1;
    // The block may start with words above the options: those are not options.
    let start = (0..=*at).rev().take_while(|i| read[*i].1 == column).last()?;
    let stop = (*at..read.len()).take_while(|i| read[*i].1 == column).last()?;
    if stop != read.len() - 1 || stop - start + 1 < 2 || read.iter().any(|r| option(&r.2).is_some()) {
        return None;
    }
    Some((first + start, first + stop, first + at))
}

fn read_arrow_menu(lines: &[&str], (first, end, at): (usize, usize, usize)) -> Option<Question> {
    let labels: Vec<String> =
        lines[first..=end].iter().filter_map(|l| menu_line(l)).map(|r| cut(&r.2)).collect();
    let numbered: Vec<(u32, String, usize)> =
        labels.iter().enumerate().map(|(i, l)| (i as u32 + 1, l.clone(), 0)).collect();
    let trust_from = first.saturating_sub(TRUST_WITHIN);
    let trust = trust_asked(&lines[trust_from..first], &numbered);
    // The question: a line asking one just above; a trust question's own
    // sentence; or else the heading the menu sits under.
    let asked =
        (first.saturating_sub(QUESTION_WITHIN)..first).rev().find(|i| plain(lines[*i]).ends_with('?'));
    let heading = || {
        let top = first.saturating_sub(TRUST_WITHIN);
        let rule = (top..first).rev().find(|i| {
            let t = plain(lines[*i]);
            !t.is_empty() && t.chars().all(|c| "─╌━═-_~╭╮╰╯ ".contains(c))
        });
        (rule.map_or(top, |r| r + 1)..first).find(|i| !plain(lines[*i]).is_empty())
    };
    let q_at = asked.or(trust.as_ref().map(|(at, _)| at + trust_from)).or_else(heading)?;
    let line = plain(lines[q_at]);
    let text = if trust.is_some() && !line.ends_with('?') {
        line.split_inclusive('?')
            .find(|part| part.to_lowercase().contains("trust"))
            .map(|part| part.rsplit_once(": ").map_or(part, |(_, q)| q).trim().to_string())
            .unwrap_or(line)
    } else {
        line
    };
    let mut context = context_above(lines, q_at);
    context.extend(context_of(&lines[q_at + 1..first]).into_iter().filter(|l| l != KEYS_OVER));
    if context.len() > 8 {
        context.truncate(7);
        context.push("…".into());
    }
    let cursor = at - first;
    let yes: Vec<usize> =
        labels.iter().enumerate().filter(|(_, l)| is_one_time_yes(l)).map(|(i, _)| i).collect();
    let choices: Vec<Choice> = labels
        .iter()
        .enumerate()
        .map(|(i, label)| Choice {
            key: (i + 1).to_string(),
            typed: arrows_then_enter(i, cursor, false),
            label: label.clone(),
            detail: None,
            marked: yes.len() == 1 && yes[0] == i,
            // "This session only" to a trust question lasts, and stops no later ask.
            stops_asking: if trust.is_some() { None } else { stops_asking(label) },
        })
        .collect();
    let text = cut(&text);
    let check = crate::handoff::check(&format!(
        "{}\n{text}\n{}\ncursor={cursor}",
        context.join("\n"),
        choices.iter().map(|c| format!("{}={}", c.key, c.label)).collect::<Vec<_>>().join("\n")
    ));
    Some(Question {
        certain: true,
        text,
        context,
        choices,
        check,
        about: trust.as_ref().map(|_| TRUST_FOLDER),
        folder: trust.and_then(|(_, f)| f),
        by_arrows: true,
        cursor: Some(cursor),
        across: false,
    })
}

/// An option keyed by a letter at the end of its line, set apart by
/// spaces, as Grok Build 2 asks: "Yes, proceed            y". With the
/// columns its label and its letter stand in.
fn letter_option(line: &str) -> Option<(char, String, (usize, usize))> {
    let l = plain(line);
    let (label, key) = l.rsplit_once("  ")?;
    let mut k = key.chars();
    let (Some(c), None) = (k.next(), k.next()) else { return None };
    let label = label.trim();
    if !c.is_ascii_lowercase() || label.is_empty() {
        return None;
    }
    let column = |at: usize| line[..at].chars().count();
    let columns = (column(line.find(label)?), column(line.rfind(c)?));
    Some((c, label.to_string(), columns))
}

/// A menu of two or more letter-keyed options in a row near the bottom of
/// the screen, each letter once, their labels in one column and their
/// letters in another, with a question above them and no numbered options
/// below. A menu in the middle of a tall pane is near the bottom too when no
/// more than one line of text is below it: the program's own line (Grok
/// Build's version).
fn read_letter_menu(lines: &[&str], last_text: usize) -> Option<Question> {
    let end = lines.iter().rposition(|l| letter_option(l).is_some())?;
    if lines[end + 1..].iter().any(|l| option(l).is_some()) {
        return None;
    }
    let text_below = lines[end + 1..].iter().filter(|l| !plain(l).is_empty()).count();
    if last_text.saturating_sub(end) > NEAR_BOTTOM && text_below > 1 {
        return None;
    }
    let first = (0..=end).rev().take_while(|i| letter_option(lines[*i]).is_some()).last()?;
    let found: Vec<_> = lines[first..=end].iter().filter_map(|l| letter_option(l)).collect();
    let keys: std::collections::HashSet<char> = found.iter().map(|(k, ..)| *k).collect();
    let aligned = found.iter().all(|f| f.2 == found[0].2);
    if found.len() < 2 || found.len() > MOST_OPTIONS || keys.len() != found.len() || !aligned {
        return None;
    }
    let numbered: Vec<(u32, String, usize)> =
        found.iter().enumerate().map(|(i, (_, l, _))| (i as u32 + 1, l.clone(), 0)).collect();
    let from = first.saturating_sub(TRUST_WITHIN);
    let trust = trust_asked(&lines[from..first], &numbered);
    let q_at = (from..first).rev().find(|i| plain(lines[*i]).ends_with('?'))?;
    let text = cut(&plain(lines[q_at]));
    let yes: Vec<usize> =
        found.iter().enumerate().filter(|(_, c)| is_one_time_yes(&c.1)).map(|(i, _)| i).collect();
    let choices: Vec<Choice> = found
        .iter()
        .enumerate()
        .map(|(i, (k, label, _))| Choice {
            key: k.to_string(),
            typed: vec![k.to_string().into_bytes()],
            label: cut(label),
            detail: None,
            marked: yes.len() == 1 && yes[0] == i,
            stops_asking: stops_asking(label),
        })
        .collect();
    let folder = trust.as_ref().and_then(|(_, f)| f.clone());
    let mut context = context_above(lines, q_at);
    context.extend(context_of(&lines[q_at + 1..first]));
    let check = check_of(&context, &text, &choices);
    Some(Question {
        certain: true,
        text,
        context,
        choices,
        check,
        about: trust.as_ref().map(|_| TRUST_FOLDER),
        folder,
        by_arrows: false,
        cursor: None,
        across: false,
    })
}

/// Whether the lines above a menu ask to trust a folder: they say trust,
/// and a folder (or files, a project, a workspace), and the menu is a Yes
/// and a No. The line it is asked on, counted in `above`, and the folder
/// they name, when one is written out in full.
fn trust_asked(above: &[&str], choices: &[(u32, String, usize)]) -> Option<(usize, Option<String>)> {
    // Its Yes may come first or after its No (Claude Code 2.1.332 puts "No, exit" first). Codex
    // 0.178.0's Yes is "Trust and continue" and its No "Back to Agent Command Center"; Pi
    // 1.11.0's five are three to trust and two that "Do not trust"; Kimi Code 2.11.0's No is "Exit".
    let starts =
        |words: &[&str]| choices.iter().any(|c| words.iter().any(|w| c.1.to_lowercase().starts_with(w)));
    let (yes, no) = (starts(&["yes", "trust"]), starts(&["no", "back", "do not", "exit"]));
    if !yes || !no || choices.len() > 5 {
        return None;
    }
    let at = above.iter().position(|l| {
        let t = plain(l).to_lowercase();
        t.contains("trust")
            && t.contains('?')
            && ["folder", "files", "project", "workspace", "directory"].iter().any(|w| t.contains(w))
    })?;
    // The folder written out nearest below the question, else above it. A
    // Windows path may hold spaces; a line starting with / or ~ may not, so
    // a sentence or a command is not taken for one.
    let path = |l: &String| {
        let b = l.as_bytes();
        let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
        (drive && b[2] == b'\\') || (!l.contains(' ') && (drive || l.starts_with('/') || l.starts_with('~')))
    };
    let folder = above[at..]
        .iter()
        .map(|l| plain(l))
        .find(path)
        .or_else(|| above[..at].iter().map(|l| plain(l)).find(path))
        .map(|l| cut(&l));
    Some((at, folder))
}

/// The card for an agent whose own record says its last turn ended with commands it could not
/// start: what happened, in plain words, and its own words for why.
pub fn could_not_run(name: &str, why: &str) -> Question {
    Question {
        certain: false,
        text: format!("{name} could not start the commands it tried. Nothing ran."),
        context: (!why.is_empty()).then(|| format!("{name} said: {}", cut(why))).into_iter().collect(),
        choices: Vec::new(),
        check: String::new(),
        about: Some(COULD_NOT_RUN),
        folder: None,
        by_arrows: false,
        cursor: None,
        across: false,
    }
}

/// Codex 0.175.0's update menu at its start, as its screen showed it.
#[cfg(test)]
pub(crate) const CODEX_UPDATE: &str = "\r\n  Update available \u{b7} 0.175.0 \u{2192} 0.177.0\r\n  Release notes: https://github.com/openai/codex/releases/latest\r\n\r\n\u{203a} 1. Update now (runs `powershell -ExecutionPolicy Bypass -c '$env:CODEX_NON_INTERACTIVE=1; irm https://chatgpt.com/codex/install.ps1 | iex'`)\r\n  2. Skip\r\n  3. Skip until next version\r\n\r\n  enter continue \u{b7} esc skip\r\n";

#[cfg(test)]
mod tests {

    /// Codex 0.177.4's permission question for a command too long for one line, as it showed it
    /// on Dec 16 at 120 columns: the command wraps over three lines and its second option over four.
    const CODEX_WRAPPED: &str = "    ▸ Running Set-Content -Path probe-wrap.txt -Value ('entry for the permission card wrapping check in the throwaway pr\n\n\n  Would you like to run the following command?\n\n  Environment: local\n\n  Reason: May I run the exact PowerShell command you provided to write probe-wrap.txt and print its completion marker?\n\n  $ Set-Content -Path probe-wrap.txt -Value ('entry for the permission card wrapping check in the throwaway probe\n  folder, written once ' + (Get-Date -Format o) + ' with a long tail of plain words so that the command is wide enough\n  to wrap over several lines'); Write-Output 'probe-wrap-done'\n\n\n› 1. Yes, proceed (y)\n  2. Yes, and don't ask again for commands that start with `Set-Content -Path probe-wrap.txt -Value ('entry for the\n     permission card wrapping check in the throwaway probe folder, written once ' + (Get-Date -Format o) + ' with a long\n     tail of plain words so that the command is wide enough to wrap over several lines'); Write-Output 'probe-wrap-\n     done'` (p)\n  3. No, and tell Codex what to do differently (esc)\n\n  Press enter to confirm or esc to cancel\n";

    #[test]
    fn codex_options_are_read_when_its_command_wraps() {
        let q = read(CODEX_WRAPPED);
        assert!(q.certain, "{q:?}");
        let keys: Vec<&str> = q.choices.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["1", "2", "3"]);
        assert!(q.choices[0].marked, "Yes, proceed is the one-time yes");
        let again = &q.choices[1];
        assert!(again
            .label
            .starts_with("Yes, and don't ask again for commands that start with `Set-Content"));
        assert!(
            again.label.contains("permission card wrapping check"),
            "its wrapped lines are its own: {again:?}"
        );
        assert_eq!(again.stops_asking, Some("session"));
        assert_eq!(q.choices[2].label, "No, and tell Codex what to do differently (esc)");
        // Its reason ends with a question mark, so it is what is asked; the command under it is shown
        // too, and an answer to one command is not one to another.
        assert!(q.context.iter().any(|l| l.starts_with("$ Set-Content")), "{:?}", q.context);
        let other =
            read(&CODEX_WRAPPED.replace("$ Set-Content -Path probe-wrap.txt", "$ Remove-Item -Path C:/w"));
        assert!(other.certain && other.choices == q.choices && other.check != q.check);
        // Its reason, when Codex words it without a question mark: the question over the
        // wrapped command is still found.
        let plain_reason = CODEX_WRAPPED.replace("completion marker?", "completion marker.");
        let q = read(&plain_reason);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.text, "Would you like to run the following command?");
        assert_eq!(q.choices.len(), 3);
    }
    use super::*;

    /// Grok Build 2.0.15 in a folder it has not seen: its options are keyed
    /// by a letter at the end of the line, not numbered.
    const GROK_TRUST: &str = "  C:\\w\\new-project\n\n\n                                      Do you trust the contents of this directory?\n\n                                            C:\\work\\new-project\n\n                                Grok Build may run or modify contents in this directory,\n                                                 posing security risks.\n\n                                             Yes, proceed                 y\n                                             No, quit                     n\n\n\n                                                                                          Grok Build  2.0.15 [unified]\n";

    #[test]
    fn grok_builds_trust_question_is_read_with_its_letter_keys() {
        let q = read(GROK_TRUST);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.text, "Do you trust the contents of this directory?");
        assert_eq!(q.about, Some(TRUST_FOLDER));
        assert_eq!(q.folder.as_deref(), Some(r"C:\work\new-project"));
        let got: Vec<(&str, &str, bool)> =
            q.choices.iter().map(|c| (c.key.as_str(), c.label.as_str(), c.marked)).collect();
        assert_eq!(got, [("y", "Yes, proceed", true), ("n", "No, quit", false)]);
        assert_eq!(q.choices[0].typed, vec![b"y".to_vec()]);
    }

    #[test]
    fn only_a_whole_letter_keyed_menu_is_read_as_one() {
        let menu = |rows: &str| read(&format!("Which do you want?\n\n{rows}"));
        assert!(menu("  Yes, all      y\n  No, quit      n\n").certain);
        // Lines of prose that end in a lone letter, under a question.
        assert!(!menu("written by an agent   a\nand more   b\n").certain);
        // A letter twice, side by side or apart.
        assert!(!menu("  Yes      y\n  Yeah     y\n").certain);
        assert!(!menu("  Yes      y\n  No       n\n  Yeah     y\n").certain);
        // A numbered box below such lines is the question.
        let q = read("Pick one?\n  Plan      a\n  Plot      b\n\nRun npm test?\n > 1. Yes\n   2. No\n");
        assert_eq!((q.certain, q.text.as_str()), (true, "Run npm test?"));
        assert_eq!(q.choices[0].key, "1");
    }

    #[test]
    fn the_same_question_about_another_folder_is_another_question() {
        let other = GROK_TRUST.replace(r"C:\work\new-project", r"C:\work\old-project");
        assert_ne!(read(GROK_TRUST).check, read(&other).check);
        assert_eq!(read(GROK_TRUST).check, read(GROK_TRUST).check);
    }

    /// The same question as a real seat shows it: a pane 41 rows high, the
    /// question in its middle and Grok Build's own line on its last row, 21
    /// rows below its options.
    #[test]
    fn grok_builds_trust_question_is_read_in_a_tall_pane() {
        let pad = |n: usize, t: &str| format!("{}{t}", " ".repeat(n));
        let mut rows = vec![String::new(), pad(2, r"C:\w\new-project")];
        rows.extend(std::iter::repeat_n(String::new(), 9));
        rows.push(pad(74, "Do you trust the contents of this directory?"));
        rows.push(pad(76, r"C:\work\new-project"));
        rows.push(String::new());
        rows.push(pad(68, "Grok Build may run or modify contents in this directory,"));
        rows.push(pad(85, "posing security risks."));
        rows.push(String::new());
        rows.push(pad(81, "Yes, proceed                 y"));
        rows.push(pad(81, "No, quit                     n"));
        rows.extend(std::iter::repeat_n(String::new(), 20));
        rows.push(pad(162, "Grok Build  2.0.15 [unified]"));
        rows.push(String::new());
        assert_eq!(rows.len(), 41);
        let q = read(&rows.join("\n"));
        assert!(q.certain, "{q:?}");
        assert_eq!(q.about, Some(TRUST_FOLDER));
        assert_eq!(q.folder.as_deref(), Some(r"C:\work\new-project"));
        assert_eq!(q.choices.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["y", "n"]);
        // A folder whose name has a space, as the page makes one from a project's name.
        let mut spaced = rows.clone();
        spaced[12] = pad(76, r"C:\work\seats two");
        assert_eq!(read(&spaced.join("\n")).folder.as_deref(), Some(r"C:\work\seats two"));
        // Letter-keyed lines high on a screen that has more text below them are not a menu.
        let mut busy = rows.clone();
        busy[30] = "an agent wrote this line".into();
        busy[34] = "and this one".into();
        assert!(!read(&busy.join("\n")).certain);
    }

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

    /// A question asked under the person's own message: the card shows the agent's question only, and
    /// each option's name apart from the line under it that says what it does.
    #[test]
    fn a_question_is_read_without_the_conversation_above_it_and_each_option_apart_from_its_description() {
        let screen = "> Explain hash maps in 40 lines, and ask me where it should go\n\n\u{25cf} I will ask where to put it.\n\u{2500}\u{2500}\u{2500}\u{2500}\n \u{2610} Output\n\nWhere should the explanation go?\n\n\u{276f} 1. report.md\n     Write the 40-line hash map explanation to report.md\n  2. Chat only\n     Answer here and write no file\n  3. Type something.\n\u{2500}\u{2500}\u{2500}\u{2500}\nEnter to select \u{b7} \u{2191}/\u{2193} to navigate \u{b7} Esc to cancel\n";
        let q = read(screen);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.text, "Where should the explanation go?");
        assert!(
            q.context.iter().all(|l| !l.contains("Explain hash maps") && !l.contains("I will ask")),
            "{q:?}"
        );
        let parts: Vec<(&str, Option<&str>)> =
            q.choices.iter().map(|c| (c.label.as_str(), c.detail.as_deref())).collect();
        assert_eq!(
            parts,
            [
                ("report.md", Some("Write the 40-line hash map explanation to report.md")),
                ("Chat only", Some("Answer here and write no file")),
                ("Type something.", None),
            ]
        );
        // A description is part of what the question was, as shown.
        let other = screen.replace("Answer here and write no file", "Answer here and write report.md");
        assert_ne!(read(screen).check, read(&other).check);
    }

    #[test]
    fn claude_codes_switch_model_question_is_a_question_though_it_does_not_say_it_waits() {
        for cursor in ['>', '\u{276f}'] {
            let screen = format!("> /model sonnet\n\u{2500}\u{2500}\u{2500}\n  Switch model?\n  Your next response will be slower and use more tokens\n  This conversation is cached for the current model. Switching to Sonnet 5.5 means the full history gets re-read.\n  {cursor} 1. Yes, switch to Sonnet 5.5\n    2. No, go back\n\n  Enter to confirm \u{b7} Esc to cancel\n");
            assert!(confirm_menu(&screen), "{screen}");
            let q = read(&screen);
            assert!(q.certain, "{q:?}");
            assert_eq!(
                q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
                ["Yes, switch to Sonnet 5.5", "No, go back"]
            );
        }
        assert!(
            !confirm_menu("Steps:\n 1. one\n 2. two\nEnter to confirm \u{b7} Esc to cancel\n"),
            "no option marked"
        );
        assert!(!confirm_menu("  > 1. Yes\n    2. No\n"), "no footer of its own");
    }

    /// Grok Build 2.0.21 at its own permission menu, as it was on the screen: its numbers start at 2,
    /// and its always-approve option comes last with no number.
    const GROK_EDIT: &str = "     \u{25c6} Create hello.txt +1\n       1  hi\n   \u{25c6} Running Write `C:\\w\\hello.txt` 1m34s\n  \u{2503}\n  \u{2503}  \u{203a}  Allow Edit to C:\\w\\hello.txt?\n  \u{2503}\n  \u{2503}  2 (\u{25cb}) Yes, allow edits in work/ and memory for this session\n  \u{2503}  3 (\u{25cf}) Yes\n  \u{2503}  4 (\u{25cb}) No, reject (type to add feedback)\n  \u{2503}    (\u{25cb}) Yes, and don't ask again for anything (always-approve mode)\n  \u{2503}\n  2/4:select  \u{2502}  Tab:next option  \u{2502}  Ctrl+c:cancel  \u{2502}  Esc:scrollback\n";

    #[test]
    fn grok_builds_permission_menu_is_read_with_its_own_numbers_and_no_always_approve() {
        assert!(radio_menu(GROK_EDIT));
        let q = read(GROK_EDIT);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.text, r"Allow Edit to C:\w\hello.txt?");
        let shown: Vec<(&str, &str, bool, Option<&str>)> =
            q.choices.iter().map(|c| (c.key.as_str(), c.label.as_str(), c.marked, c.stops_asking)).collect();
        assert_eq!(
            shown,
            [
                ("2", "Yes, allow edits in work/ and memory for this session", false, Some("session")),
                ("3", "Yes", true, None),
                ("4", "No, reject (type to add feedback)", false, None),
            ]
        );
        // None filled, or a list an agent wrote: not a menu.
        assert!(!radio_menu(&GROK_EDIT.replace('\u{25cf}', "\u{25cb}")));
        assert!(!radio_menu("Steps:\n 1. one\n 2. two\n"));
    }

    /// Grok Build 2.0.21 ending its turn with a question in its own words, as it was on the screen.
    #[test]
    fn a_question_grok_build_ends_its_turn_with_is_read_in_its_words() {
        let rule = "\u{2500}".repeat(40);
        let screen = format!("     \u{276f} Ask me one question\n     I do not have that tool here.\n     Should hello.txt say hi or hello?                                5:12 AM\n\n     1. hi\n     2. hello\n\n     Worked for 9.7s\n  \u{256d}{rule}\u{256e}\n  \u{2502} \u{276f}  \u{2502}\n  \u{2570}{rule} Grok 4.5 (high) \u{2500}\u{256f}\n  Shift+Tab:mode  \u{2502}  Ctrl+x:shortcuts   [unified]\n");
        let q = asked_at_turn_end(&screen).expect("its question");
        assert_eq!((q.text.as_str(), q.about), ("Should hello.txt say hi or hello?", Some(IN_ITS_WORDS)));
        assert_eq!(q.context, ["1. hi", "2. hello"]);
        assert!(!q.certain && q.choices.is_empty(), "answered with a message: nothing offered as a button");
        // An answer that ends without asking, or a turn still going: nothing.
        assert!(asked_at_turn_end(&screen.replace("hi or hello?", "hi.")).is_none());
        assert!(asked_at_turn_end(&screen.replace("Worked for 9.7s", "Working 9.7s")).is_none());
        // A question with no list under it.
        let plain_ask = screen.replace("\n     1. hi\n     2. hello\n", "");
        assert_eq!(
            asked_at_turn_end(&plain_ask).map(|q| q.text),
            Some("Should hello.txt say hi or hello?".into())
        );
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

    /// Codex 0.178.0's first screen in a folder it has never seen, as the real program drew it:
    /// its Yes is "Trust and continue" and its No goes back, with no Yes or No in either.
    const CODEX_TRUST_0_178: &str = "\n  Folder access\n\n  C:\\work\\new-app\n\n  Trust this folder? Codex can read, edit, and run files here, subject to your permission settings. Folder settings can run code automatically, even without a model request. Continue only if\n  you trust these files. Your trust decision will be saved.\n\n\u{203a} 1. Trust and continue\n  2. Back to Agent Command Center\n\n  enter continue \u{b7} esc back \u{b7} ctrl+c quit\n";

    #[test]
    fn codexs_trust_question_with_no_yes_or_no_is_read_as_a_trust_question() {
        let q = read(CODEX_TRUST_0_178);
        assert!(q.certain, "{q:?}");
        assert_eq!(q.about, Some(TRUST_FOLDER));
        assert_eq!(q.folder.as_deref(), Some("C:\\work\\new-app"));
        assert_eq!(
            q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["Trust and continue", "Back to Agent Command Center"]
        );
        // Its Yes is the one-time Yes, as every agent's is: the page draws it as the main button.
        assert_eq!(q.choices.iter().map(|c| c.marked).collect::<Vec<_>>(), [true, false]);
        // Its number only moves its cursor: chosen by arrows from the cursor, then Enter.
        assert!(q.by_arrows && q.cursor == Some(0), "{q:?}");
        assert_eq!(q.choices[0].typed, [b"\r".to_vec()]);
        assert_eq!(q.choices[1].typed, [b"\x1b[B".to_vec(), b"\r".to_vec()]);
        // A menu that only goes back, with nothing to trust, is not one.
        let other = "  Pick a folder?\n\u{203a} 1. Continue\n  2. Back\n";
        assert_eq!(read(other).about, None);
    }

    /// Claude Code 2.1.332's first screen in a folder it has never seen, as
    /// captured from the real program (120 columns): no numbers, the cursor
    /// on "No, exit", and "Yes, I trust this folder" under it.
    const TRUST_2_1_332: &str = "────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────\n Accessing workspace:\n\n C:\\work\\new-app\n\n Quick safety check: Is this a project you created or one you trust? (Like your own code, a well-known open source\n project, or work from your team). If not, take a moment to review what's in this folder first.\n\n Claude Code'll be able to read, edit, and execute files here.\n\n Security guide\n\n > No, exit\n   Yes, I trust this folder\n\n Enter to confirm · Esc to cancel\n";

    #[test]
    fn claude_codes_trust_menu_without_numbers_is_read_with_its_own_options() {
        assert!(asks(TRUST_2_1_332), "a menu waits");
        let q = read(TRUST_2_1_332);
        assert!(q.certain, "{q:?}");
        assert!(q.by_arrows);
        assert_eq!(q.about, Some(TRUST_FOLDER));
        assert_eq!(q.folder.as_deref(), Some("C:\\work\\new-app"));
        assert_eq!(q.text, "Is this a project you created or one you trust?");
        assert_eq!(
            q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["No, exit", "Yes, I trust this folder"]
        );
        // Its one-time Yes is the second, under the cursor's No.
        assert_eq!(q.choices.iter().filter(|c| c.marked).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["2"]);
        // Chosen by moving to it and pressing Enter, one key at a time; never by its number.
        assert_eq!(q.choices[1].typed, [b"\x1b[B".to_vec(), b"\r".to_vec()]);
        assert_eq!(q.choices[0].typed, [b"\r".to_vec()]);
        // The cursor moved is another question as shown.
        let moved = TRUST_2_1_332.replace(" > No, exit\n   Yes,", "   No, exit\n > Yes,");
        let m = read(&moved);
        assert!(m.certain);
        assert_ne!(m.check, q.check);
        assert_eq!(m.choices[1].typed, [b"\r".to_vec()]);
        assert_eq!(m.choices[0].typed, [b"\x1b[A".to_vec(), b"\r".to_vec()]);
    }

    #[test]
    fn any_menu_chosen_with_enter_is_read_and_only_its_one_time_yes_is_marked() {
        let chrome = "─────────────────\n Claude in Chrome extension detected\n\n Let Claude Code use your browser through the extension.\n\n > Yes, use it in this session\n   Not now\n   Don't ask again\n\n Enter to confirm · Esc to cancel\n";
        let q = read(chrome);
        assert!(q.certain && q.by_arrows, "{q:?}");
        assert_eq!(q.about, None, "not a folder trust question");
        assert_eq!(q.text, "Claude in Chrome extension detected");
        assert_eq!(q.choices.len(), 3);
        assert_eq!(q.choices[2].stops_asking, Some("session"));
        // Arrows before the menu, a quoted list in an answer, or no footer: not a menu.
        assert!(!asks("Here is a list:\n > one\n   two\n"));
        assert!(!read("Pick:\n > one\n > two\n\n Enter to confirm\n").certain);
        assert!(!asks(" > only one\n\n Enter to confirm\n"));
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

    /// Codex 0.175.0's update menu at its start, as it was seen: no line ends in "?". Its words are
    /// shown, from the lines over its options; it is not read with certainty, so nothing in it is
    /// chosen from the page.
    #[test]
    fn a_menu_with_no_question_mark_still_shows_its_words() {
        let q = read(&CODEX_UPDATE.replace("\r\n", "\n"));
        assert_eq!(q.text, "Update available \u{b7} 0.175.0 \u{2192} 0.177.0");
        assert_eq!(q.context, ["Release notes: https://github.com/openai/codex/releases/latest"]);
        assert!(!q.certain, "not certain: no line asks a question");
        let labels: Vec<&str> = q.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels.len(), 3);
        assert!(labels[0].starts_with("Update now"), "{labels:?}");
        assert_eq!(labels[1..], ["Skip", "Skip until next version"]);
        // A numbered list with nothing over it still has no words.
        assert_eq!(read("1. Yes\n2. No\n").text, "");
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

    /// Grok Build 1.0.77's screen at its start, as recorded: a notice with
    /// two buttons on its title line. Read as a question, with no keys for
    /// its options, so nothing can be chosen in it from Lillignode.
    #[test]
    fn grok_builds_help_improve_notice_is_a_question_with_its_own_buttons() {
        let gap = " ".repeat(93);
        let screen = [
            "      │  Resume session                                ctrl+r  │".to_string(),
            String::new(),
            String::new(),
            format!("  Help improve Grok{gap}[Opt out] [Opt in]"),
            "  Off by default. Opt-in to allow SpaceXAI to retain coding data, e.g., prompts, traces, & metrics, for"
                .to_string(),
            "  training and debugging purposes. Change anytime via settings.".to_string(),
            "  Read Terms and Privacy Policy.".to_string(),
            String::new(),
            "  ╭──────────────────────────╮".to_string(),
            "  │ >                        │".to_string(),
            "  ╰── Weekly limit left: 9% · Grok 4.7 (high) ─╯".to_string(),
        ]
        .join("\n");
        let q = button_question(&screen).expect("read as a question");
        assert!(q.certain);
        assert_eq!(q.text, "Help improve Grok");
        assert_eq!(q.about, Some(ITS_SCREEN));
        assert_eq!(q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Opt out", "Opt in"]);
        assert!(
            q.choices.iter().all(|c| c.typed.is_empty() && !c.marked),
            "Lillignode has no keys to choose with"
        );
        assert_eq!(q.context.len(), 3);
        assert!(q.context[0].starts_with("Off by default."));
        // Its notice gone: no question.
        assert!(button_question("  Help improve Grok\n  ╭──╮\n  │ > │\n").is_none());
    }

    #[test]
    fn brackets_in_what_an_agent_wrote_are_not_buttons() {
        for line in [
            "See the docs [api] [guide]",       // lower case
            "Read [Docs] [Guide]",              // no gap before them
            "  Pick one  [Yes]",                // one only
            "  [Opt out] [Opt in]",             // no words
            "  - [x] done  [Fix] [Later] more", // not at the end
        ] {
            assert!(button_question(line).is_none(), "{line}");
        }
    }

    /// Pi 1.11.0 asking what Lillignode's add-on asks, over its folder and usage lines.
    const PI_ASKS: &str = "\
 The heading of an earlier answer\n
 $ rm old.txt
────────────────────────────────────────────────────────────
 rm old.txt
\u{20}
 This would delete something. Run it?

 → No
   Yes

 ↑↓ navigate  enter select  escape/ctrl+c cancel

────────────────────────────────────────────────────────────
/home/me/work
↑10 ↓2 0.0%/128k (auto)                    (madeup) made-up
";

    #[test]
    fn pis_question_is_read_with_the_command_it_is_about() {
        let q = read(PI_ASKS);
        assert!(q.certain && q.by_arrows, "{q:?}");
        assert_eq!(q.text, "This would delete something. Run it?");
        assert_eq!(q.context, ["rm old.txt"], "nothing from the conversation above its rule");
        assert_eq!(q.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["No", "Yes"]);
        assert_eq!(q.choices.iter().filter(|c| c.marked).map(|c| &*c.label).collect::<Vec<_>>(), ["Yes"]);
        assert_eq!(q.choices[0].typed, [b"\r".to_vec()], "a stray Enter refuses");
    }

    #[test]
    fn pis_trust_question_is_read_with_its_folder_and_its_five_answers() {
        let q = read(
            "\
────────────────────────────────────────
 Trust project folder?
 /home/me/work

 This allows pi to load .pi settings and resources, install missing project packages, and execute project extensions.

 → Trust
   Trust parent folder (/home/me)
   Trust (this session only)
   Do not trust
   Do not trust (this session only)

 ↑↓ navigate  enter select  escape/ctrl+c cancel

────────────────────────────────────────
",
        );
        assert!(q.certain, "{q:?}");
        assert_eq!((q.about, q.folder.as_deref()), (Some(TRUST_FOLDER), Some("/home/me/work")));
        assert_eq!(q.choices.len(), 5);
        assert!(q.choices.iter().all(|c| !c.marked && c.stops_asking.is_none()), "{q:?}");
    }

    /// As Antigravity CLI 1.6.3 asks before a command. No rests on the last
    /// line of the menu, and its last line of all is its usual one.
    #[test]
    fn antigravitys_question_before_a_command_offers_one_yes_that_answers_once() {
        let q = read(
            "\
> second line, delete it

● Ran (rm old.txt) (ctrl+o to expand)

Command
────────────────────────────────────────

Requesting permission for:
   rm old.txt

Run this command?
> 1. Yes, run command
  2. Yes, and always allow in this conversation for commands that start with 'rm old.txt'
  3. Yes, and always allow for commands that start with 'rm old.txt' (Persist to settings.json)
  4. No, cancel

  ↑/↓ Navigate · tab Amend · ctrl+g edit/expand command
esc to cancel                  Gemini 4 Neon · high · ⚑ 1 needs you · alt+[ agents
",
        );
        assert!(q.certain, "{q:?}");
        assert_eq!(q.text, "Run this command?");
        assert_eq!(q.context, ["Requesting permission for:", "rm old.txt"]);
        let choices: Vec<_> = q.choices.iter().map(|c| (c.marked, c.stops_asking)).collect();
        assert_eq!(
            choices,
            [(true, None), (false, Some("session")), (false, Some("always")), (false, None)],
            "only the first is a Yes for this command alone"
        );
    }

    #[test]
    fn antigravitys_trust_question_is_read_and_its_terms_screen_is_never_a_menu() {
        let trust = read(
            "\
Accessing workspace:

/home/me/work

Do you trust the contents of this project?

Antigravity CLI requires permission to read, edit, and execute files here.

> Yes, I trust this folder
  No, exit

  ↑/↓ Navigate · enter Confirm
",
        );
        assert!(trust.certain && trust.by_arrows, "{trust:?}");
        assert_eq!(
            trust.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["Yes, I trust this folder", "No, exit"]
        );
        // Enter here would agree to share what the person writes.
        let terms = read(
            "\
Terms of Service & Data Use
----------------------------------------
  > [ ] Yes, I agree to help improve Antigravity CLI by allowing
      Google to collect and use my Interactions data,
      subject to the Google Antigravity CLI Terms of Service
      settings.

    [Previous]      [Done]

  ↑/↓ Navigate · enter Toggle
",
        );
        assert!(!terms.certain && terms.choices.is_empty(), "{terms:?}");
    }

    fn parser(rows: u16, cols: u16) -> vt100::Parser {
        let nz = |n| std::num::NonZeroU16::new(n).unwrap();
        vt100::Parser::new(nz(rows), nz(cols), 0)
    }

    /// Copilot CLI 1.0.129 before a command, as it draws it, its cursor on option `at`.
    fn copilot_asks(body: &[&str], at: usize, footer: &str) -> String {
        let options = [
            "1. Yes",
            "2. Yes, and don't ask again for `rm` in this directory (/home/me/work)",
            "3. No, and tell Copilot what to do differently (Esc to stop)",
        ];
        let mut lines: Vec<String> = ["made up", "────"].iter().chain(body).map(|l| l.to_string()).collect();
        lines.extend(["", "Do you want to run this command?", ""].map(String::from));
        lines.extend(
            options.iter().enumerate().map(|(i, o)| format!("{} {o}", if i == at { "❯" } else { " " })),
        );
        lines.extend(["", footer].map(String::from));
        let lines: Vec<String> = lines.iter().map(|l| format!("│ {l:<90} │")).collect();
        format!(" ❯ remove it\n\n╭────╮\n{}\n╰────╯\n", lines.join("\n"))
    }

    #[test]
    fn copilot_is_asked_with_its_whole_command_and_answered_with_the_arrows() {
        let whole = "↑/↓ to navigate · enter to select · esc to cancel";
        let mut long: Vec<String> = (0..9).map(|i| format!("│ echo {i}   │")).collect();
        // A box drawn by the command itself hides nothing above it.
        long[7] = "│ ╭────╮   │".into();
        let mut body = vec!["╭────╮"];
        body.extend(long.iter().map(String::as_str));
        body.extend(["│ rm old.txt   │", "╰────╯"]);
        let q = read(&copilot_asks(&body, 0, whole));
        assert_eq!((q.context[0].as_str(), q.context.last().unwrap().as_str()), ("echo 0", "rm old.txt"));
        assert!(q.certain && q.by_arrows && q.choices[0].marked);
        // A number pressed while its cursor is on No is typed as what to do differently.
        let q = read(&copilot_asks(&body, 2, whole));
        assert_eq!(q.choices[0].typed, [b"\x1b[A".to_vec(), b"\x1b[A".to_vec(), b"\r".to_vec()]);

        // A command it shows only part of is answered in its own pane, wherever that is scrolled to.
        let part = "↑/↓ to navigate · pgup/pgdn to scroll · enter to select · esc to cancel";
        assert!(!read(&copilot_asks(&body, 0, part)).certain);
    }

    #[test]
    fn a_question_of_copilots_own_is_read() {
        let screen = "────\n Copilot needs information.\n\n Which colour?\n\n colour:\n ❯ Red\n   Blue\n   Other (type your answer)\n\n ↑/↓ select · enter accept · ctrl+d decline · esc cancel\n────\n";
        let q = read(screen);
        let labels: Vec<_> = q.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            (q.text.as_str(), labels),
            ("Which colour?", vec!["Red", "Blue", "Other (type your answer)"])
        );
    }

    /// Qwen Code 0.31.0 before the command `body`, as it draws it at the foot of a tall window.
    fn qwen_asks(body: &[&str]) -> String {
        let mut lines = vec!["  > an earlier message".to_string(), String::new()];
        lines.extend(body.iter().enumerate().map(|(i, l)| match i {
            0 => format!("  ? Shell {l}   ←"),
            _ => format!("    {l}"),
        }));
        lines.push(String::new());
        lines.extend(body.iter().map(|l| format!("     {l}   █")));
        let menu = ["", "   Allow execution of: 'rm'?", "", "   › 1. Yes, allow once"];
        lines.extend(menu.map(String::from));
        lines.push("     2. Switch to Default Mode and allow once (recommended)".into());
        lines.push("     3. No, suggest changes (esc)   █".into());
        lines.extend(std::iter::repeat_n(String::new(), 30));
        lines.push("  ⠏ Waiting for user confirmation...".into());
        lines.join("\n")
    }

    #[test]
    fn qwen_is_asked_with_its_whole_command_however_far_above_the_foot_it_is() {
        let long: Vec<String> = (0..12).map(|i| format!("echo {i}")).collect();
        let mut body: Vec<&str> = long.iter().map(String::as_str).collect();
        // A line of the command that looks like the one a question opens with hides nothing above it.
        body[9] = "? Shell ls ←";
        body.push("rm old.txt");
        let q = read(&qwen_asks(&body));
        assert_eq!(q.context, body);
        let labels: Vec<_> = q.choices.iter().map(|c| (c.label.as_str(), c.marked)).collect();
        let want = [
            ("Yes, allow once", true),
            ("Switch to Default Mode and allow once (recommended)", false),
            ("No, suggest changes (esc)", false),
        ];
        assert!(q.certain && labels == want, "{q:?}");
    }

    #[test]
    fn a_command_qwen_shows_only_part_of_is_answered_in_its_pane() {
        assert!(!read(&qwen_asks(&["echo 1", "... last 40 lines hidden ..."])).certain);
        let whole = qwen_asks(&["echo 1", "rm old.txt"]);
        assert!(read(&whole).certain);
        let scrolled = whole.lines().skip(3).collect::<Vec<_>>().join("\n");
        assert!(!read(&scrolled).certain);
    }

    /// Kimi Code 2.11.0 at the foot of its conversation, over the rule it ends with.
    fn kimi(rows: &[&str]) -> String {
        let rule = format!(" {}", "─".repeat(70));
        let rows: Vec<String> = rows.iter().map(|r| format!("   {r}")).collect();
        format!(" ❯ Shall we?\n\n   Running commands\n\n{rule}\n{}\n{rule}\n", rows.join("\n"))
    }

    const KIMI_KEYS: &str = "↑/↓ select · 1/2/3/4 choose · ↵ confirm";

    fn kimi_command(command: &[&str], keys: &str) -> String {
        let options = [
            "",
            "▶ 1. Approve once",
            "  2. Approve for this session",
            "  3. Reject",
            "  4. Reject with feedback",
        ];
        kimi(&[&["▶ Run this command?", "", "cwd: /work"], command, &options, &["", keys]].concat())
    }

    #[test]
    fn kimis_question_before_a_command_shows_all_that_stands_under_it() {
        // A command cannot pass for the question, nor for the options.
        let rule = "─".repeat(40);
        // The end of a long line is drawn on a line of its own, with no "·".
        let (line, end) = (format!("· {rule}"), format!("  {rule}"));
        let command =
            ["Dangerous: recursive delete", "$ rm -rf old.txt", &line, &end, "  ▶ Run it?", "· echo ok?"];
        let q = read(&kimi_command(&command, KIMI_KEYS));
        assert_eq!(q.text, "Run this command?");
        assert_eq!(q.context[..4], ["cwd: /work", "Dangerous: recursive delete", "$ rm -rf old.txt", &line]);
        assert_eq!(q.context.last().unwrap(), "· echo ok?");
        let choices: Vec<_> =
            q.choices.iter().map(|c| (c.label.as_str(), c.marked, c.stops_asking, c.typed[0][0])).collect();
        let want = [
            ("Approve once", true, None, b'1'),
            ("Approve for this session", false, Some("session"), b'2'),
            ("Reject", false, None, b'3'),
            ("Reject with feedback", false, None, b'4'),
        ];
        assert!(q.certain && choices == want, "{q:?}");
    }

    #[test]
    fn a_question_kimi_shows_only_part_of_is_answered_in_its_pane() {
        let whole = kimi_command(&["$ rm old.txt"], &format!("{KIMI_KEYS} · ctrl+e preview"));
        assert!(read(&whole).certain);
        let more = kimi_command(&["$ rm old.txt   ┃"], &format!("{KIMI_KEYS} · shift+↑/↓ scroll"));
        assert!(!read(&more).certain);
        let headless = whole.lines().skip(6).collect::<Vec<_>>().join("\n");
        assert!(!read(&headless).certain);
        // A number typed here would be part of the words sent to it.
        assert!(!read(&kimi_command(&["$ rm old.txt"], "Type feedback · ↵ submit.")).certain);
    }

    #[test]
    fn kimis_own_questions_are_read_with_every_option() {
        let asked = |options: &[&str], keys: &str| {
            let head = ["question", "", " Colour    Submit", "", "? Which colour?", ""];
            read(&kimi(&[&head, options, &["", keys]].concat()))
        };
        let options = ["→ [1] Red", "      Warm", "  [2] Blue", "      Cool", "  [3] Other"];
        let keys = "↑↓ select  1-3 / ↵ choose  ←/→/tab switch  esc cancel";
        let q = asked(&options, keys);
        let choices: Vec<_> =
            q.choices.iter().map(|c| (c.label.as_str(), c.detail.as_deref(), c.typed[0][0])).collect();
        let want = [("Red", Some("Warm"), b'1'), ("Blue", Some("Cool"), b'2'), ("Other", None, b'3')];
        assert!(q.certain && q.text == "? Which colour?" && choices == want, "{q:?}");
        assert!(!asked(&options[..4], keys).certain, "its third option is out of sight");
        assert!(!asked(&["→ [ ] Red", "  [✓] Blue"], "↑↓ select  1-2 / ↵ toggle  esc cancel").certain);
        let last = asked(&["→ [1] Submit", "  [2] Cancel"], "↑↓ select  1/2 choose  ↵ confirm  esc cancel");
        assert!(last.certain && last.choices.len() == 2, "{last:?}");
    }

    #[test]
    fn kimis_trust_question_is_read_whole_or_not_at_all() {
        let trust = |rows: &[&str]| {
            let head = ["Trust this project?", "↑↓ navigate · Enter select · Esc exit", "", "/work", ""];
            let foot = [
                "",
                "Tool approvals follow your permission settings.",
                "",
                "  ❯ Trust and continue",
                "    Exit",
            ];
            read(&kimi(&[&head, rows, &foot].concat()))
        };
        let q = trust(&["Start 1 MCP server automatically", "  Config: .kimi-code/mcp.json"]);
        assert_eq!((q.about, q.folder.as_deref(), q.cursor), (Some(TRUST_FOLDER), Some("/work"), Some(0)));
        assert!(q.certain && q.text == "Trust this project?", "{q:?}");
        let above = ["/work", "Start 1 MCP server automatically", "Config: .kimi-code/mcp.json"];
        assert_eq!(q.context[..3], above, "not its keys, which are no part of the question");
        let long = trust(&["one", "two", "three", "four", "five", "six", "seven"]);
        assert_eq!((long.context.len(), long.context[7].as_str()), (8, "…"), "what is cut is shown as cut");
        let labels: Vec<_> = q.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Trust and continue", "Exit"]);
        assert!(!trust(&["Start 9 MCP servers automatically", "←→ page · 1 / 2"]).certain);
    }

    #[test]
    fn a_question_with_more_above_it_than_is_shown_says_so() {
        let screen = |lines: usize| {
            let above: Vec<String> = (0..lines).map(|i| format!("  line {i}")).collect();
            format!("{}\n  Run it?\n  1. Yes\n  2. No\n", above.join("\n"))
        };
        assert_eq!(read(&screen(6)).context[0], "line 0");
        assert_eq!(read(&screen(9)).context[..2], ["…", "line 3"]);
    }

    /// OpenCode 2.6.7's panel, as it draws it: `chosen` is filled with the
    /// colour of the edge, and a list of files stands to the right.
    fn opencode(body: &[&str], options: &[&str], chosen: usize) -> vt100::Parser {
        opencode_at(body, options, chosen, false)
    }

    fn opencode_at(body: &[&str], options: &[&str], chosen: usize, narrow: bool) -> vt100::Parser {
        let mut p = parser(40, 120);
        let mut row = |inner: &str| {
            let text = format!("  \x1b[38;2;35;52;75m┃\x1b[39;48;2;32;32;32m  {inner}\x1b[48;2;32;32;32m\x1b[100G \x1b[48;2;20;20;20m work/file.rs\x1b[0m\r\n");
            p.process(text.as_bytes());
        };
        row("");
        row("△ Permission required");
        row("");
        body.iter().for_each(|l| row(l));
        row("");
        row("");
        let options: Vec<String> = options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                if i == chosen {
                    format!("\x1b[48;2;35;52;75m {o} \x1b[48;2;32;32;32m")
                } else {
                    format!(" {o} ")
                }
            })
            .collect();
        // In a narrow window the keys stand on a line of their own.
        if narrow {
            row(&options.join(" "));
            row("ctrl+f fullscreen  ⇆ select  enter confirm");
        } else {
            row(&format!("{}     ctrl+f fullscreen  ⇆ select  enter confirm", options.join(" ")));
        }
        row("");
        p
    }

    #[test]
    fn opencodes_permission_panel_is_read_with_the_option_its_colour_shows() {
        for (chosen, narrow) in [(0, false), (1, false), (2, false), (1, true)] {
            let drawn = opencode_at(&["$ rm old.txt"], &PERMISSION, chosen, narrow);
            let q = in_panel(drawn.screen()).unwrap();
            assert!(q.certain && q.by_arrows && q.across, "{q:?}");
            assert_eq!((q.text.as_str(), q.cursor), ("Permission required", Some(chosen)));
            assert_eq!(q.context, ["$ rm old.txt"], "and nothing of the list beside it");
            let read: Vec<_> =
                q.choices.iter().map(|c| (c.label.as_str(), c.marked, c.stops_asking)).collect();
            let want = [
                ("Allow once", true, None),
                ("Always allow", false, Some("always")),
                ("Reject", false, None),
            ];
            assert_eq!(read, want);
        }
        let q = in_panel(opencode(&["$ x"], &PERMISSION, 0).screen()).unwrap();
        assert_eq!(q.choices[2].typed, [b"\x1b[C".to_vec(), b"\x1b[C".to_vec(), b"\r".to_vec()]);
        let two = in_panel(opencode(&["$ x"], &["Allow once", "Reject"], 1).screen()).unwrap();
        assert_eq!((two.choices.len(), two.cursor), (2, Some(1)));
        assert_eq!(two.choices[0].typed, [b"\x1b[D".to_vec(), b"\r".to_vec()]);
    }

    #[test]
    fn an_opencode_panel_that_is_not_all_seen_is_answered_in_its_pane() {
        let seen = |body: &[&str], options: &[&str], chosen| {
            in_panel(opencode(body, options, chosen).screen()).unwrap().certain
        };
        assert!(seen(&["$ x"; 7], &PERMISSION, 0));
        assert!(!seen(&["$ x"; 8], &PERMISSION, 0), "at its tallest, the rest of the command may be cut off");
        assert!(!seen(&["$ x"], &PERMISSION, 9), "no option is seen chosen");
        assert!(!seen(&["$ x"], &["Allow once", "Always allow"], 0), "no option it could be refused by");
        let mut p = parser(20, 80);
        p.process("  ┃  Build · Some Model\r\n".as_bytes());
        assert!(in_panel(p.screen()).is_none(), "its message box asks nothing");
    }

    #[test]
    fn a_question_of_opencodes_own_is_answered_by_its_number_only_when_it_stands_alone() {
        let ask = |foot: &str| {
            let mut p = parser(30, 80);
            for l in [
                "Questions",
                "",
                "Which colour?",
                "",
                "1. Red",
                "   Warm",
                "2. Blue",
                "   Cold",
                "3. Type your own answer",
                "",
                foot,
            ] {
                p.process(format!("  \x1b[34m┃\x1b[0m  {l}\r\n").as_bytes());
            }
            in_panel(p.screen()).unwrap()
        };
        let q = ask("↑↓ select  enter submit  esc dismiss");
        assert!(q.certain && !q.by_arrows, "{q:?}");
        assert_eq!((q.text.as_str(), q.choices.len()), ("Which colour?", 3));
        assert_eq!((q.choices[1].label.as_str(), q.choices[1].detail.as_deref()), ("Blue", Some("Cold")));
        assert_eq!(q.choices[1].typed, [b"2".to_vec()]);
        assert!(!ask("⇆ tab  enter submit  esc dismiss").certain, "one of several");
    }
}
