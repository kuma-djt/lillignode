//! Where things go on screen.
//!
//!   +-------------+-------------------------+
//!   | Lillignode  |                         |
//!   |>/\+ name    |   the agent in front    |
//!   |  folder  status                       |
//!   | /\= name    |                         |
//!   |  folder  status                       |
//!   | ALL AGENTS  |                         |
//!   +-------------+-------------------------+
//!   | notice: the latest thing to know (2)  |
//!   | bar: what can be done right now  (1)  |
//!   +---------------------------------------+
//!
//! The notice and bar rows are always reserved, so an agent's area does not
//! change size (and the agent does not redraw) when a message appears.
//!
//! Lillignode colours its own sidebar, notice and bar. It never colours an
//! agent's screen: that is drawn exactly as the agent sent it (`view`).
//!
//! The sidebar, the headings over two agents and which agents are on screen
//! are drawn from the engine's plain copy of its state (`snapshot`), taken
//! once for each draw. An agent's own screen is the one thing read from the
//! engine directly, because it is the emulator's.

use crate::config::WelcomeLook;
use ratatui::backend::Backend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

use crate::agent::{AgentBackend, Size};
use crate::app::{App, BarPart, FirstAsk, Mode};
use crate::background::{BgList, BgState};
use crate::cost::Cost;
use crate::fit;
use crate::look::{self, Palette, Tone};
use crate::snapshot::{AgentCopy, StateCopy};
use crate::status::AgentStatus;
use crate::view;
use crate::workspace::{printable, Entry, Status};

pub const MIN_COLS: u16 = 80;
pub const MIN_ROWS: u16 = 12;
const SIDEBAR: u16 = 28;
const NOTICE_ROWS: u16 = 2;
/// Drawn in place of the cost total when the sidebar has no room for it.
const TOTAL_POINTER: &str = " Total: menu key, then s";

/// Where an agent's name starts on its row: the marker for the agent in
/// front, the hat, the sign, and a space.
const NAME_AT: usize = 5;

/// Where the lines under the name start. Less than the name's indent: the
/// folder and the status share one narrow line and need the room.
const DETAIL_AT: usize = 2;

/// The least of a folder's name kept beside a long status.
const FOLDER_KEPT: usize = 6;

pub struct Areas {
    pub sidebar: Rect,
    pub agent: Rect,
    pub notice: Rect,
    pub bar: Rect,
}

/// None when the window is too small to show an agent and the sidebar together.
pub fn areas(window: Rect) -> Option<Areas> {
    if window.width < MIN_COLS || window.height < MIN_ROWS {
        return None;
    }
    let body = window.height - NOTICE_ROWS - 1;
    Some(Areas {
        sidebar: Rect::new(window.x, window.y, SIDEBAR, body),
        agent: Rect::new(window.x + SIDEBAR, window.y, window.width - SIDEBAR, body),
        notice: Rect::new(window.x, window.y + body, window.width, NOTICE_ROWS),
        bar: Rect::new(window.x, window.y + body + NOTICE_ROWS, window.width, 1),
    })
}

/// The least width each agent gets when two are side by side.
pub const PAIR_MIN_COLS: u16 = 40;

/// The narrowest window that shows two agents side by side: the sidebar,
/// two agents, and the rule between them.
pub const TWO_MIN_COLS: u16 = SIDEBAR + 2 * PAIR_MIN_COLS + 1;

/// Where two agents side by side go. Each has a heading row saying which
/// agent it is and whether typing goes to it.
pub struct Panes {
    pub left_head: Rect,
    pub left: Rect,
    pub rule: Rect,
    pub right_head: Rect,
    pub right: Rect,
}

/// True when the window has room for two agents side by side.
pub fn fits_two(window: Rect) -> bool {
    window.width >= TWO_MIN_COLS && areas(window).is_some()
}

/// Both agents get the same width, so one size does for every agent. A
/// column left over goes unused on the right.
pub fn panes(agent: Rect) -> Panes {
    let half = agent.width.saturating_sub(1) / 2;
    let below = agent.height.saturating_sub(1);
    let right_x = agent.x + half + 1;
    Panes {
        left_head: Rect::new(agent.x, agent.y, half, 1),
        left: Rect::new(agent.x, agent.y + 1, half, below),
        rule: Rect::new(agent.x + half, agent.y, 1, agent.height),
        right_head: Rect::new(right_x, agent.y, half, 1),
        right: Rect::new(right_x, agent.y + 1, half, below),
    }
}

/// The size agents are given: the whole agent area, or with `two`, one of
/// the two side by side. When the window is too small to draw, agents keep
/// a minimal size rather than being told to squeeze into nothing. When two
/// are asked for and do not fit, agents get the size for one.
pub fn agent_size(window: Rect, two: bool) -> Size {
    match areas(window) {
        Some(a) if two && fits_two(window) => {
            let panes = panes(a.agent);
            Size { rows: panes.left.height, cols: panes.left.width }
        }
        Some(a) => Size { rows: a.agent.height, cols: a.agent.width },
        None => Size { rows: MIN_ROWS - NOTICE_ROWS - 1, cols: MIN_COLS - SIDEBAR },
    }
}

/// `text` in at most `width` columns, the cut marked. Counted in columns:
/// a double-width letter takes two.
fn clip(text: &str, width: usize) -> String {
    fit::clip(text, width)
}

/// The words for an agent's status on the second line of its row: the
/// short status only. Its reason is in the notice and the status report.
fn status_words(agent: &AgentCopy) -> String {
    match &agent.status {
        // In capitals: with its block, the loudest thing on screen.
        Some(AgentStatus::NeedsYou(_)) => "NEEDS YOU".to_string(),
        // A helper's guess, marked as one: never the agent's own word.
        Some(AgentStatus::Unknown(_)) if agent.guess.is_some() => {
            format!("Unknown ({}?)", agent.guess.map_or("", |g| g.word()))
        }
        Some(reported) => reported.short(),
        None => agent.program.text(),
    }
}

/// An agent's two lines: its gnome mark and name, then its folder and
/// status. `width` is the whole sidebar row.
fn agent_rows(entry: &AgentCopy, focused: bool, width: usize, clock: u64, p: Palette) -> [Line<'static>; 2] {
    let (sign, tone) = look::sign(entry.status.as_ref(), &entry.program, clock);
    let room = width.saturating_sub(NAME_AT);
    // The agent in front: a marker, and its name in copper.
    let name_style = if focused { p.copper() } else { Style::default() };
    let first = Line::from(vec![
        Span::styled(if focused { ">" } else { " " }, p.copper()),
        Span::styled(look::HAT, p.copper()),
        Span::styled(sign.to_string(), p.tone(tone)),
        Span::raw(" "),
    ]);
    // The lead says so after its name, with as much of the name as fits.
    let first = if entry.lead {
        let name = clip(&entry.name, room.saturating_sub(5));
        let mut spans = first.spans;
        spans.push(Span::styled(name, name_style));
        spans.push(Span::styled(" lead", p.dim()));
        Line::from(spans)
    } else {
        let mut spans = first.spans;
        spans.push(Span::styled(clip(&entry.name, room), name_style));
        Line::from(spans)
    };

    // The folder is how agents with the same name are told apart, so some
    // of it is always kept; the status has the rest of the line.
    let room = width.saturating_sub(DETAIL_AT);
    let folder = &entry.folder_name;
    let kept = fit::width(folder).min(FOLDER_KEPT);
    let status = clip(&status_words(entry), room.saturating_sub(kept + 2));
    let folder = clip(folder, room.saturating_sub(fit::width(&status) + 2));
    let indent = " ".repeat(DETAIL_AT);
    let second = if tone == Tone::NeedsYou {
        // A solid block across the sidebar, the only row ever drawn so.
        let text = format!("{indent}{folder}  {status}");
        Line::from(Span::styled(fit::pad(&clip(&text, width), width), p.needs_you_block()))
    } else {
        // Colour is never the only signal: the sign and the word say it too.
        Line::from(vec![
            Span::raw(indent),
            Span::styled(folder, p.dim()),
            Span::raw("  "),
            Span::styled(status, p.tone(tone)),
        ])
    };
    [first, second]
}

/// The rows that stand for agents the sidebar has no room for: how many,
/// and where, in words; and when any of them needs you, who, on a yellow
/// row, so an agent that needs you is never out of sight without a pointer.
fn more_rows(hidden: &[AgentCopy], where_: &str, width: usize, p: Palette) -> Vec<Line<'static>> {
    let mut rows =
        vec![Line::from(Span::styled(clip(&format!(" {} more {where_}", hidden.len()), width), p.dim()))];
    let waiting: Vec<&AgentCopy> = hidden.iter().filter(|e| e.needs_you.is_some()).collect();
    let who = match waiting.as_slice() {
        [] => return rows,
        [one] => format!("{}{} NEEDS YOU", " ".repeat(DETAIL_AT), one.label),
        many => format!("{}{} of them NEED YOU", " ".repeat(DETAIL_AT), many.len()),
    };
    rows.push(Line::from(Span::styled(fit::pad(&clip(&who, width), width), p.needs_you_block())));
    rows
}

/// The rows a "more" pointer takes for these hidden agents: none when
/// there are none, two when one of them needs you, otherwise one.
fn more_height(needs: &[bool]) -> usize {
    match (needs.is_empty(), needs.contains(&true)) {
        (true, _) => 0,
        (false, true) => 2,
        (false, false) => 1,
    }
}

/// Which agents the sidebar shows, first to last, in `room` rows, `per`
/// rows an agent. All of them when they fit. Otherwise the list scrolls only
/// as far as it must to keep the agent in front on screen (and, with two
/// side by side, the one `beside` it when there is room), starting as near
/// as it can to where it started last time (`top`). Hidden agents above and
/// below are pointed to by "more" rows, which take room too.
pub(crate) fn shown_agents(
    needs: &[bool],
    per: usize,
    room: usize,
    front: usize,
    beside: Option<usize>,
    top: usize,
) -> (usize, usize) {
    let count = needs.len();
    if count == 0 || count * per <= room {
        return (0, count.saturating_sub(1));
    }
    let fits = |a: usize, b: usize| {
        more_height(&needs[..a]) + (b - a + 1) * per + more_height(&needs[b + 1..]) <= room
    };
    // For each first row that keeps the front on screen, the most it can show.
    let windows: Vec<(usize, usize)> = (0..=front.min(count - 1))
        .filter_map(|a| (front..count).rev().find(|&b| fits(a, b)).map(|b| (a, b)))
        .collect();
    let with_beside: Vec<(usize, usize)> =
        windows.iter().copied().filter(|&(a, b)| beside.is_none_or(|i| a <= i && i <= b)).collect();
    let choices = if with_beside.is_empty() { windows } else { with_beside };
    choices.into_iter().min_by_key(|&(a, _)| (a.abs_diff(top), a)).unwrap_or((front, front))
}

/// Claude Code's own background sessions, under the agents: a heading,
/// then one row for each, its title and what its list says, in at most
/// `room` rows. A session that needs you is a yellow block, as an agent's
/// row is; one whose state is not known is dim and says Unknown.
fn background_rows(list: &BgList, width: usize, room: usize, p: Palette) -> Vec<Line<'static>> {
    if room == 0 {
        return Vec::new();
    }
    // Its own count of what needs you, apart from the agents': answered in
    // Claude Code, not here.
    let mut rows = vec![match list.needing_you() {
        0 => Line::from(Span::styled(clip(" Claude Code sessions", width), p.dim())),
        n => Line::from(vec![
            Span::styled(" Claude Code: ", p.dim()),
            Span::styled(clip(&format!("{n} NEEDS YOU"), width.saturating_sub(14)), p.needs_you_text()),
        ]),
    }];
    let indent = " ".repeat(DETAIL_AT);
    let plain = |text: String, style: Style| Line::from(Span::styled(clip(&text, width), style));
    if list.read_at.is_none() {
        rows.push(plain(format!("{indent}Unknown: not read yet"), p.dim()));
    } else if list.sessions.is_empty() {
        let text = match &list.unknown {
            Some(why) => format!("{indent}Unknown: {why}"),
            None => format!("{indent}none"),
        };
        rows.push(plain(text, p.dim()));
    } else {
        // Why, once, under the heading, when the list could not be read.
        let mut room = room;
        if let Some(why) = &list.unknown {
            rows.push(plain(format!("{indent}Unknown, because"), p.dim()));
            // Under a heading that already says Claude Code.
            let why = why.trim_start_matches("Claude Code's ");
            rows.push(plain(format!("{indent}{why}"), p.dim()));
            room = room.saturating_sub(2);
        }
        // Two rows each, as an agent has: its name, then what it is doing.
        let fits = room.saturating_sub(1) / 2;
        let hidden = list.sessions.len().saturating_sub(fits);
        let shown = if hidden > 0 { (room.saturating_sub(2)) / 2 } else { fits };
        for session in list.sessions.iter().take(shown) {
            rows.push(plain(format!("{indent}{}", session.title()), Style::default()));
            let text = format!("{indent}  {}", session.state.words());
            rows.push(match &session.state {
                BgState::NeedsYou(_) => plain(text, p.needs_you_text()),
                BgState::Failed => plain(text, Style::default().add_modifier(Modifier::BOLD)),
                BgState::Unknown(_) => plain(text, p.dim()),
                _ => plain(text, Style::default()),
            });
        }
        if hidden > 0 {
            let more = list.sessions.len() - shown;
            let waiting = list.sessions.iter().skip(shown).filter(|s| s.state.needs_you()).count();
            let text = match waiting {
                0 => format!("{indent}{more} more"),
                n => format!("{indent}{more} more, {n} NEED YOU"),
            };
            rows.push(plain(text, if waiting > 0 { p.needs_you_text() } else { p.dim() }));
        }
    }
    rows.truncate(room);
    rows
}

fn draw_sidebar<B: AgentBackend>(frame: &mut Frame, area: Rect, app: &App<B>, state: &StateCopy, p: Palette) {
    let panel = p.panel();
    let row = (area.width - 1) as usize;
    frame.render_widget(Block::default().style(panel), area);

    let mut heading = vec![Span::styled(" Lillignode", p.copper())];
    // Shown even when the row of the agent that needs you is off screen.
    let waiting = state.agents.iter().filter(|a| a.needs_you.is_some()).count();
    if waiting > 0 {
        heading.push(Span::raw("  "));
        heading.push(Span::styled(format!("{waiting} NEEDS YOU"), p.needs_you_text()));
    }
    let mut lines = vec![Line::from(heading)];
    if state.agents.is_empty() {
        lines.push(Line::from(Span::styled(" No agents yet. Press n.", p.dim())));
    }
    // Which agents fit. The total of cost at the foot gives way first.
    let entries = &state.agents;
    let per = if state.cost_on { 3 } else { 2 };
    let total = app.cost_total();
    let room = (area.height as usize).saturating_sub(1);
    // Claude Code's background sessions take what they need below the
    // agents, up to half the sidebar, and never less than their heading
    // and one row while there is room for them; first, so the total at the
    // foot never covers them.
    let background = state.background.as_ref().map(|list| {
        let want = 3 + 2 * list.sessions.len().max(1);
        background_rows(list, row, want.min((room / 2).max(2)), p)
    });
    let room = room.saturating_sub(background.as_ref().map_or(0, |b| b.len() + 1));
    let total_fits = entries.len() * per + total.len() <= room;
    // With no room for the total, one dim row at the foot says where it is.
    let pointer = !total.is_empty() && !total_fits;
    let agent_room = if pointer {
        room.saturating_sub(1)
    } else if total_fits {
        room.saturating_sub(total.len())
    } else {
        room
    };
    let needs: Vec<bool> = entries.iter().map(|e| e.needs_you.is_some()).collect();
    let front = state.front_index().unwrap_or(0);
    // With two on screen, the one beside the agent in front.
    let beside = state
        .shown_two
        .map(|(left, right)| if state.front == Some(left) { right } else { left })
        .and_then(|key| entries.iter().position(|e| e.key == key));
    let (first, last) = shown_agents(&needs, per, agent_room, front, beside, app.sidebar_top.get());
    app.sidebar_top.set(first);
    if first > 0 {
        lines.extend(more_rows(&entries[..first], "above", row, p));
    }
    for entry in entries.iter().take(last + 1).skip(first) {
        let focused = state.front == Some(entry.key);
        lines.extend(agent_rows(entry, focused, row, app.clock, p));
        if state.cost_on {
            // A third line, only when the user has switched cost on.
            let room = row.saturating_sub(DETAIL_AT);
            let known = matches!(entry.cost, Cost::Known(_));
            // Past the user's warning: PAST WARNING leads the figure, and
            // it is bold. Not yellow, which means only Needs you.
            let style = match (known, entry.over_cost_warning) {
                (_, Some(_)) => Style::default().add_modifier(Modifier::BOLD),
                (true, None) => Style::default(),
                (false, None) => p.dim(),
            };
            lines.push(Line::from(vec![
                Span::raw(" ".repeat(DETAIL_AT)),
                Span::styled(
                    clip(&app.cost_words(&entry.cost, entry.over_cost_warning.is_some()), room),
                    style,
                ),
            ]));
        }
    }
    if last + 1 < entries.len() {
        lines.extend(more_rows(&entries[last + 1..], "below", row, p));
    }
    if let Some(background) = background {
        lines.push(Line::from(""));
        lines.extend(background);
    }
    frame.render_widget(Paragraph::new(lines).style(panel), Rect { width: area.width - 1, ..area });
    // The total stays at the foot of the sidebar, below every agent row.
    // With no room for it there, a dim row says where it is: the status
    // report has it.
    let total: Vec<Line> = if total_fits {
        total.iter().map(|text| Line::from(fit::pad(&clip(text, row), row))).collect()
    } else if pointer && room > 0 {
        vec![Line::from(Span::styled(fit::pad(&clip(TOTAL_POINTER, row), row), p.dim()))]
    } else {
        Vec::new()
    };
    let rows = (total.len() as u16).min(area.height);
    frame.render_widget(
        Paragraph::new(total).style(panel),
        Rect { y: area.y + area.height - rows, height: rows, width: area.width - 1, ..area },
    );
    // A plain rule between the sidebar and the agent.
    let rule: Vec<Line> = (0..area.height).map(|_| Line::from(Span::styled("│", p.dim()))).collect();
    frame.render_widget(
        Paragraph::new(rule).style(panel),
        Rect::new(area.x + area.width - 1, area.y, 1, area.height),
    );
}

/// Where a message goes inside the agent's area: two columns in from each
/// side, one row down.
fn padded(area: Rect) -> Rect {
    Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), area.height.saturating_sub(1))
}

fn message(frame: &mut Frame, area: Rect, text: String) {
    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), padded(area));
}

/// The status report as it is drawn in this window: its lines, wrapped at
/// spaces, and how many of them are shown at once. When they do not all
/// fit, one row fewer is shown, for the line that says where the reader is.
/// None when the window is too small to draw it.
pub fn report_view(text: &str, window: Rect) -> Option<(Vec<String>, usize)> {
    let area = padded(areas(window)?.agent);
    let width = area.width as usize;
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let chars: Vec<char> = paragraph.chars().collect();
        let wrapped = wrap_at_spaces(&chars, width);
        if wrapped.is_empty() {
            lines.push(String::new());
        }
        lines.extend(wrapped.iter().map(|&(s, e)| chars[s..e].iter().collect::<String>()));
    }
    // The text ends with a line break, which leaves nothing to show.
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let rows = area.height as usize;
    let shown = if lines.len() > rows { rows.saturating_sub(1).max(1) } else { rows };
    Some((lines, shown))
}

/// The status report, from line `top`, with "line 21 of 46" at its foot
/// when it does not all fit.
fn draw_report<B: AgentBackend>(frame: &mut Frame, area: Rect, app: &App<B>, p: Palette) {
    let Some((lines, shown)) = report_view(&app.status_report_text(), frame.area()) else { return };
    let top = app.report_top.min(lines.len().saturating_sub(shown));
    let mut rows: Vec<Line> = lines.iter().skip(top).take(shown).map(|l| Line::from(l.clone())).collect();
    if lines.len() > shown {
        let last = (top + shown).min(lines.len());
        rows.push(Line::from(Span::styled(
            format!("lines {} to {last} of {}", top + 1, lines.len()),
            p.dim(),
        )));
    }
    frame.render_widget(Paragraph::new(rows), padded(area));
}

/// Draws a part of the welcome screen from a row; returns the row under it.
type DrawFrom = Box<dyn Fn(&mut Frame, u16) -> u16>;

/// The key drawn on the welcome screen: its rows and columns.
const KEY_H: u16 = look::START_KEY.len() as u16;
const KEY_W: u16 = 9;

/// No agents are open. Seen in this order, without reading: the gnome, the
/// name drawn large, and the key that starts an agent, drawn as a key. All
/// else is smaller and lower. Laid out one of three ways (the settings'
/// `welcome_look`). A window too small for everything gives up the large
/// name first, then the gnome, then the small text; never the key.
fn draw_welcome<B: AgentBackend>(frame: &mut Frame, area: Rect, app: &App<B>, p: Palette) {
    let area = Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), area.height.saturating_sub(1));
    let gnome_w = look::GNOME.iter().map(|row| row.len()).max().unwrap_or(0) as u16;
    let gnome_h = look::GNOME.len() as u16;
    let name_w = |wide: bool| fit::width(&look::block_name(wide)[0]) as u16;
    let key_w = KEY_W + 3 + "start an agent".len() as u16;
    // The small text goes at the foot of the screen; the gnome, the name and
    // the key are set in the middle of the room above it, so the screen is
    // used and the one action is where the eye lands.
    let small = small_lines(app, p);
    let small_h = wrapped_height(&small, area.width).min(area.height.saturating_sub(4));
    let above = area.height.saturating_sub(small_h + 1);
    let fits_tall = |h: u16| above >= h;
    // Decide what fits, give up the large name first, then the gnome.
    let (hero_h, draw): (u16, DrawFrom) = match app.config.welcome_look {
        WelcomeLook::Beside => {
            // Gnome | name over key.
            let gnome = area.width >= gnome_w + 4 + key_w && fits_tall(gnome_h);
            let right_x = if gnome { area.x + gnome_w + 4 } else { area.x };
            let room = (area.x + area.width).saturating_sub(right_x);
            let big = room >= name_w(false) && fits_tall(5 + 1 + KEY_H);
            let stack = if big { 5 } else { 1 } + 1 + KEY_H;
            let h = if gnome { stack.max(gnome_h) } else { stack };
            (
                h,
                Box::new(move |frame: &mut Frame, y: u16| {
                    if gnome {
                        draw_gnome(frame, area.x, y, area, p);
                    }
                    // The name and key level with the gnome's middle.
                    let top = y + h.saturating_sub(stack) / 2;
                    let under = draw_name_or_word(frame, right_x, top, room, big, false, p);
                    draw_key(frame, right_x, under + 1, area, p);
                    y + h
                }),
            )
        }
        WelcomeLook::Stacked => {
            // One column in the middle: gnome, name, key.
            let centre = move |w: u16| area.x + area.width.saturating_sub(w) / 2;
            // What fits, giving up the large name first, then the gnome.
            let room_for_name = area.width >= name_w(false);
            let (gnome, big) = if room_for_name && fits_tall(gnome_h + 1 + 5 + 1 + KEY_H) {
                (true, true)
            } else if fits_tall(gnome_h + 1 + 1 + 1 + KEY_H) && area.width >= gnome_w {
                (true, false)
            } else {
                (false, false)
            };
            let h = if gnome { gnome_h + 1 } else { 0 } + if big { 5 } else { 1 } + 1 + KEY_H;
            (
                h,
                Box::new(move |frame: &mut Frame, mut y: u16| {
                    if gnome {
                        draw_gnome(frame, centre(gnome_w), y, area, p);
                        y += gnome_h + 1;
                    }
                    let w = if big { name_w(false) } else { "Lillignode".len() as u16 };
                    let under = draw_name_or_word(frame, centre(w), y, area.width, big, false, p);
                    draw_key(frame, centre(key_w), under + 1, area, p)
                }),
            )
        }
        WelcomeLook::Wide => {
            // Down the left, read top to bottom: the gnome, the name twice
            // as wide where there is room, then the key.
            // What fits, giving up the large name first, then the gnome.
            let with_gnome = fits_tall(gnome_h + 1 + 5 + 1 + KEY_H);
            let wide = area.width >= name_w(true) && with_gnome;
            let big = wide || (area.width >= name_w(false) && with_gnome);
            let name_h = if big { 5 } else { 1 };
            let gnome = fits_tall(gnome_h + 1 + name_h + 1 + KEY_H) && area.width >= gnome_w;
            let h = if gnome { gnome_h + 1 } else { 0 } + name_h + 1 + KEY_H;
            (
                h,
                Box::new(move |frame: &mut Frame, mut y: u16| {
                    if gnome {
                        draw_gnome(frame, area.x, y, area, p);
                        y += gnome_h + 1;
                    }
                    let under = draw_name_or_word(frame, area.x, y, area.width, big, wide, p);
                    draw_key(frame, area.x, under + 1, area, p)
                }),
            )
        }
    };
    let top = area.y + above.saturating_sub(hero_h) / 2;
    let under = draw(frame, top);
    // At the foot, or right under the key where the window is short.
    let small_top = (area.y + area.height).saturating_sub(small_h).max(under + 1);
    let room = (area.y + area.height).saturating_sub(small_top);
    if room > 0 && area.width >= 20 {
        frame.render_widget(
            Paragraph::new(small).wrap(Wrap { trim: false }),
            Rect::new(area.x, small_top, area.width, room),
        );
    }
}

/// How many rows `lines` take when wrapped to `width` columns, near enough
/// to place them: a word that does not fit moves the rest down a row.
fn wrapped_height(lines: &[Line], width: u16) -> u16 {
    let width = usize::from(width.max(1));
    lines
        .iter()
        .map(|line| {
            let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            let (mut rows, mut col) = (1usize, 0usize);
            for word in text.split(' ') {
                let w = fit::width(word);
                if col > 0 && col + 1 + w > width {
                    rows += 1;
                    col = 0;
                }
                // A word wider than the line is split across rows.
                let at = col + if col > 0 { 1 } else { 0 } + w;
                rows += at.saturating_sub(1) / width;
                col = if at > width { at % width } else { at };
            }
            rows as u16
        })
        .sum()
}

/// The gnome, its hat in copper.
fn draw_gnome(frame: &mut Frame, x: u16, y: u16, bounds: Rect, p: Palette) {
    let width = look::GNOME.iter().map(|row| row.len()).max().unwrap_or(0) as u16;
    let rows: Vec<Line> = look::GNOME
        .iter()
        .enumerate()
        .map(|(i, row)| {
            Line::from(Span::styled(
                *row,
                if i < look::GNOME_HAT_ROWS { p.copper() } else { Style::default() },
            ))
        })
        .collect();
    let room = bounds;
    let height = (look::GNOME.len() as u16).min((room.y + room.height).saturating_sub(y));
    frame.render_widget(Paragraph::new(rows), Rect::new(x, y, width, height));
}

/// The name, drawn large in copper where `big`, or as one copper word.
/// Returns the row under it.
fn draw_name_or_word(frame: &mut Frame, x: u16, y: u16, room: u16, big: bool, wide: bool, p: Palette) -> u16 {
    let bold_copper = p.copper().add_modifier(Modifier::BOLD);
    if big {
        let rows: Vec<Line> =
            look::block_name(wide).into_iter().map(|r| Line::from(Span::styled(r, bold_copper))).collect();
        let width = fit::width(&look::block_name(wide)[0]) as u16;
        frame.render_widget(Paragraph::new(rows), Rect::new(x, y, width.min(room), 5));
        y + 5
    } else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled("Lillignode", bold_copper))),
            Rect::new(x, y, room.min(10), 1),
        );
        y + 1
    }
}

/// The key that starts an agent, drawn as a large key, and what it does
/// beside its middle row. Returns the row under it.
fn draw_key(frame: &mut Frame, x: u16, y: u16, bounds: Rect, p: Palette) -> u16 {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let rows: Vec<Line> = look::START_KEY
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut spans =
                vec![Span::styled(*row, p.key().add_modifier(Modifier::REVERSED | Modifier::BOLD))];
            if i == look::START_KEY.len() / 2 {
                spans.push(Span::raw("   "));
                spans.push(Span::styled("start an agent", bold));
            }
            Line::from(spans)
        })
        .collect();
    let room = bounds;
    let height = KEY_H.min((room.y + room.height).saturating_sub(y));
    let width = (KEY_W + 3 + "start an agent".len() as u16).min((room.x + room.width).saturating_sub(x));
    frame.render_widget(Paragraph::new(rows), Rect::new(x, y, width, height));
    y + KEY_H
}

fn small_lines<B: AgentBackend>(app: &App<B>, p: Palette) -> Vec<Line<'static>> {
    let mut text = Vec::new();
    // The page, first: its question with its keys, then its address on a row of its own.
    if let Some(address) = app.page_address() {
        let bold = Style::default().add_modifier(Modifier::BOLD);
        match app.first_ask() {
            Some(FirstAsk::OpenPage) => text.push(Line::from(vec![
                Span::styled("Open the page in your browser, or stay here?", bold),
                Span::raw("  "),
                Span::styled("o", p.key()),
                Span::raw(" open · "),
                Span::styled("Enter", p.key()),
                Span::raw(" stay"),
            ])),
            Some(FirstAsk::ProjectsFolder) => {
                let home = crate::config::default_projects_folder();
                text.push(Line::from(vec![
                    Span::styled("Where do new projects go?", bold),
                    Span::raw("  "),
                    Span::styled("Enter", p.key()),
                    Span::raw(" in this folder · "),
                    Span::styled("c", p.key()),
                    Span::raw(" choose another"),
                ]));
                text.push(Line::from(Span::styled(home.display().to_string(), bold)));
                text.push(Line::from(Span::styled(
                    "A new project named on the page gets a folder of its own in it, made when you press Start.",
                    p.dim(),
                )));
                text.push(Line::default());
                text.push(Line::from(Span::raw("Your agents on a page, in your browser:")));
            }
            Some(FirstAsk::ProjectsFolderTyped) => {
                text.push(Line::from(vec![
                    Span::styled("Type where new projects go", bold),
                    Span::raw("  "),
                    Span::styled("Enter", p.key()),
                    Span::raw(" keep · "),
                    Span::styled("Esc", p.key()),
                    Span::raw(" back"),
                ]));
                text.push(Line::from(vec![
                    Span::styled(app.typed_folder().to_string(), bold),
                    Span::styled("_", p.key()),
                ]));
                text.push(Line::from(Span::styled(
                    "The folder's full path, from the drive. It is made when you start a project.",
                    p.dim(),
                )));
                text.push(Line::default());
                text.push(Line::from(Span::raw("Your agents on a page, in your browser:")));
            }
            None => text.push(Line::from(Span::raw("Your agents on a page, in your browser:"))),
        }
        text.push(Line::from(Span::styled(address.to_string(), p.key().add_modifier(Modifier::BOLD))));
        if let Some(who) = app.page_who() {
            text.push(Line::from(Span::raw(who.to_string())));
        }
        text.push(Line::default());
    }
    text.push(Line::from(Span::raw(
        "Lillignode runs AI coding agents side by side and shows what each one is doing.",
    )));
    text.extend(first_agent_lines(app, p).into_iter().skip_while(|l| {
        // The key above says "start an agent"; the sentence that says the
        // same is not said twice.
        l.spans.iter().map(|s| s.content.as_ref()).collect::<String>()
            == "No agents yet. Press n to start one."
    }));
    text.push(Line::from(Span::raw(format!("{} opens Lillignode's menu.", app.config.menu_keys_label()))));
    text.push(Line::default());
    text.push(Line::from(Span::styled(
        "Each agent works in its own folder with the account it already has. Lillignode never asks \
         for your API keys or passwords.",
        p.dim(),
    )));
    if app.no_settings_file {
        text.push(Line::from(Span::styled(
            "No settings file: none is needed (lillignode --where says where one would go).",
            p.dim(),
        )));
    }
    text
}

/// The one step to take, which agents are on this machine, and what `n`
/// asks, naming the folder an agent would work in.
fn first_agent_lines<B: AgentBackend>(app: &App<B>, p: Palette) -> Vec<Line<'static>> {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let found = app.found_agents.as_deref();
    let mut lines = Vec::new();
    match found {
        // None found: one path, not two.
        Some([]) => {
            lines.push(Line::from(vec![
                Span::styled("No agents yet. ", bold),
                Span::raw("Press "),
                Span::styled("n", p.key()),
                Span::raw(
                    " to start any program by its name. No coding agent Lillignode knows by name was found on this \
                     machine. ",
                ),
                Span::styled("g", p.key()),
                Span::raw(" opens a guided setup: installing one, signing in, checking it and starting it, step by step."),
            ]));
            return lines;
        }
        Some(found) => {
            lines.push(Line::from(vec![
                Span::styled("No agents yet. ", bold),
                Span::raw("Press "),
                Span::styled("n", p.key()),
                Span::raw(" to start one."),
            ]));
            let names: Vec<String> =
                found.iter().map(|(command, name)| format!("{command} ({name})")).collect();
            lines.push(Line::from(Span::raw(format!("Found on this machine: {}.", names.join(", ")))));
        }
        None => lines.push(Line::from(vec![
            Span::styled("No agents yet. ", bold),
            Span::raw("Press "),
            Span::styled("n", p.key()),
            Span::raw(" to start one."),
        ])),
    }
    // What Enter alone starts, as the "Agent to start" question will offer it.
    let which = format!("Enter alone: {}", app.default_command());
    let folder = fit::clip(&app.launch_dir().display().to_string(), 60);
    lines.push(Line::from(Span::raw(format!(
        "n asks which agent ({which}), any options for it (Enter alone: none), and the folder it \
         works in (Enter alone: {folder}). Esc stops at any point."
    ))));
    lines.push(Line::from(vec![
        Span::styled("g", p.key()),
        Span::raw(": a guided setup for Claude Code, Codex or Grok Build: install, sign in, check, start."),
    ]));
    lines
}

/// What an agent that was not started shows in place of its screen. A
/// reason that already says what to do is not followed by a second, generic
/// way out that could contradict it.
fn not_started_text(entry: &Entry, why: &str) -> String {
    let next = if why.contains(crate::agent::NOTHING_RUN) {
        "It is still in your workspace."
    } else {
        "Nothing was changed, and it is still in your workspace.\n\n\
         Once the cause is fixed: the menu key, then r starts it again. Or the menu key, then x removes it."
    };
    format!(
        "{} was not started: {why}.\n\n{next}\n\nCommand: {}\nFolder:  {}",
        entry.label(),
        printable(&entry.saved.command),
        printable(&entry.saved.folder.display().to_string())
    )
}

/// One agent's own screen, or why it has none.
fn draw_entry(frame: &mut Frame, area: Rect, entry: &Entry) {
    match &entry.status {
        Status::NotStarted(why) => message(frame, area, not_started_text(entry, why)),
        // An exited agent keeps its last screen, so what it said before
        // stopping can still be read.
        _ => view::draw_screen(entry.term.screen(), area, frame.buffer_mut()),
    }
}

/// The row above one of two agents side by side. It says, before
/// anything else, whether typing goes to this agent: with two on screen the
/// slip to guard against is answering the one that is not listening. The
/// agent's name comes after, where a narrow heading may cut it.
///
/// "Typing goes here" is said only when it is true: the agent is in front,
/// it is running, and Lillignode is not showing its menu, a question or
/// history, when keys are Lillignode's.
fn pane_head(
    entry: &AgentCopy,
    front: bool,
    keys_go_to_agents: bool,
    width: usize,
    p: Palette,
) -> Line<'static> {
    let label = &entry.label;
    let typing = front && keys_go_to_agents && entry.is_running();
    let (text, style) = match (entry.needs_you.is_some(), front) {
        (true, false) => (" ! NEEDS YOU - you are NOT typing here", p.needs_you_block()),
        (true, true) if typing => (" > NEEDS YOU - you are typing here", p.needs_you_block()),
        (true, true) => (" > NEEDS YOU - in front, keys are Lillignode's now", p.needs_you_block()),
        (false, true) if typing => (" > TYPING GOES HERE", p.mode()),
        (false, true) if entry.start_again_cannot_help => (" > NOT STARTED - menu, then x remove", p.mode()),
        (false, true) if !entry.is_running() => (" > STOPPED - menu, then r start again, x remove", p.mode()),
        (false, true) => (" > IN FRONT - keys are Lillignode's now", p.mode()),
        (false, false) if !entry.is_running() => (" - stopped, its last screen", p.dim()),
        (false, false) => (" - not typing here", p.dim()),
    };
    let text = format!("{text}  {label}");
    Line::from(Span::styled(fit::pad(&clip(&text, width), width), style))
}

/// Where in the list the two agents side by side are, left then right:
/// the engine says which two are on screen. They are drawn only in a
/// window that has room for them now, which can differ for the moment
/// between a resize and the engine being told of it.
fn pair_shown(state: &StateCopy, window: Rect) -> Option<(usize, usize)> {
    let (left, right) = state.shown_two.filter(|_| fits_two(window))?;
    let at = |key| state.agents.iter().position(|a| a.key == key);
    Some((at(left)?, at(right)?))
}

fn draw_agent<B: AgentBackend>(frame: &mut Frame, area: Rect, app: &App<B>, state: &StateCopy, p: Palette) {
    if matches!(app.mode, Mode::StatusReport) {
        draw_report(frame, area, app, p);
        return;
    }
    if matches!(app.mode, Mode::Guide(_)) {
        let rows: Vec<Line> = app.guide_text().into_iter().map(Line::from).collect();
        frame.render_widget(Paragraph::new(rows).wrap(ratatui::widgets::Wrap { trim: false }), padded(area));
        return;
    }
    let Some(front) = app.engine.ws.focused() else {
        draw_welcome(frame, area, app, p);
        return;
    };
    let Some((left, right)) = pair_shown(state, frame.area()) else {
        draw_entry(frame, area, front);
        return;
    };
    let panes = panes(area);
    let sides = [(left, panes.left_head, panes.left), (right, panes.right_head, panes.right)];
    for (index, head, body) in sides {
        // The screen is the emulator's, so it is read from the engine: the
        // same agent, by its key.
        let Some(agent) = state.agents.get(index) else { continue };
        let Some(entry) = app.engine.ws.by_key(agent.key) else { continue };
        let in_front = state.front == Some(agent.key);
        let keys_go_to_agents = matches!(app.mode, Mode::Normal);
        let line = pane_head(agent, in_front, keys_go_to_agents, head.width as usize, p);
        frame.render_widget(Paragraph::new(line), head);
        draw_entry(frame, body, entry);
    }
    let rule: Vec<Line> = (0..panes.rule.height).map(|_| Line::from(Span::styled("│", p.dim()))).collect();
    frame.render_widget(Paragraph::new(rule), panes.rule);
}

/// Two rows. A notice too long for them has already had words taken out of
/// its middle (`App::notice_parts`), so what to do, which comes last, is
/// still there. The full reason for any agent that failed is also on that
/// agent's own screen.
///
/// The sentence about who needs you is yellow, the one meaning of yellow.
/// Everything else is plain text.
fn draw_notice<B: AgentBackend>(frame: &mut Frame, area: Rect, app: &App<B>, p: Palette) {
    // A start with agents back: the offer to open the page, its keys first, and the address bold.
    // With nothing running the offer is on the welcome screen, and the bar keeps the start's notice.
    let agents_back = !app.engine.ws.entries().is_empty();
    if let (true, Some(FirstAsk::OpenPage), Some(address)) =
        (agents_back, app.first_ask(), app.page_address())
    {
        let bold = Style::default().add_modifier(Modifier::BOLD);
        let lines = vec![
            Line::from(vec![
                Span::styled("Open the page in your browser, or stay here?", bold),
                Span::raw("  "),
                Span::styled("o", p.key()),
                Span::raw(" open · "),
                Span::styled("Enter", p.key()),
                Span::raw(" stay"),
            ]),
            // Who can read it goes with it: the offer covers the notice that says so.
            Line::from(vec![
                Span::styled(address.to_string(), p.key().add_modifier(Modifier::BOLD)),
                Span::raw(app.page_who().map(|w| format!("  {w}")).unwrap_or_default()),
            ]),
        ];
        frame.render_widget(Paragraph::new(lines), area);
        return;
    }
    let width = (area.width as usize).max(1);
    let rows = area.height as usize;
    let Some(Wrapped { chars, yellow, lines: ranges }) =
        notice_lines(width, rows, |room| app.notice_parts(room))
    else {
        return;
    };
    let lines: Vec<Line> = ranges
        .iter()
        .map(|&(start, end)| {
            let split = yellow.clamp(start, end);
            Line::from(vec![
                Span::styled(chars[start..split].iter().collect::<String>(), p.needs_you_text()),
                Span::raw(chars[split..end].iter().collect::<String>()),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// A notice as drawn: its characters, how many of them (from the start)
/// are yellow, and its lines as ranges of the characters.
struct Wrapped {
    chars: Vec<char>,
    yellow: usize,
    lines: Vec<(usize, usize)>,
}

/// The notice as it is drawn: its characters, how many of them are the
/// yellow sentence, and the lines, each a range of those characters,
/// broken at spaces. Breaking at spaces costs some room, so when the
/// words do not fit in `rows` lines the notice is asked for again, shorter,
/// until they do; it is shortened in its middle, as always, so what to do
/// is still at the end.
fn notice_lines(
    width: usize,
    rows: usize,
    parts: impl Fn(usize) -> Option<(String, String)>,
) -> Option<Wrapped> {
    let mut room = width * rows;
    loop {
        let (waiting, rest) = parts(room)?;
        let joined = match (waiting.is_empty(), rest.is_empty()) {
            (false, false) => format!("{waiting}  {rest}"),
            _ => format!("{waiting}{rest}"),
        };
        let chars: Vec<char> = clip(&joined, room).chars().collect();
        let mut lines = wrap_at_spaces(&chars, width);
        if lines.len() <= rows || room == 0 {
            lines.truncate(rows);
            return Some(Wrapped { yellow: waiting.chars().count(), chars, lines });
        }
        let cols = |&(s, e): &(usize, usize)| chars[s..e].iter().map(|c| fit::char_width(*c)).sum::<usize>();
        let over: usize = lines[rows..].iter().map(|line| cols(line) + 1).sum();
        room = room.saturating_sub(over.max(1));
    }
}

/// Lines of at most `width` columns, broken at spaces, as ranges of
/// `chars`. The spaces at a break are dropped. Only a word longer than a
/// whole line is broken inside itself. A double-width letter counts as two
/// columns.
pub(crate) fn wrap_at_spaces(chars: &[char], width: usize) -> Vec<(usize, usize)> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if !lines.is_empty() {
            while start < chars.len() && chars[start] == ' ' {
                start += 1;
            }
            if start == chars.len() {
                break;
            }
        }
        // `limit` is the first character that does not fit on this line.
        let mut used = 0;
        let fitting = chars[start..].iter().take_while(|c| {
            used += fit::char_width(**c);
            used <= width
        });
        // A letter wider than the whole line is still shown, alone.
        let limit = start + fitting.count().max(1);
        if limit >= chars.len() {
            lines.push((start, chars.len()));
            break;
        }
        match (start + 1..=limit).rev().find(|&i| chars[i] == ' ') {
            Some(space) => {
                let mut end = space;
                while end > start && chars[end - 1] == ' ' {
                    end -= 1;
                }
                lines.push((start, end));
                start = space;
            }
            None => {
                lines.push((start, limit));
                start = limit;
            }
        }
    }
    lines
}

/// The bar outside a question: the mode it is in, keys emphasised, what
/// each key does dim.
fn bar_line(parts: &[(BarPart, String)], width: usize, p: Palette) -> Line<'static> {
    let mut spans = Vec::new();
    let mut left = width;
    for (part, text) in parts {
        if left == 0 {
            break;
        }
        let shown = clip(text, left);
        left -= fit::width(&shown);
        let style = match part {
            BarPart::Mode => p.mode(),
            BarPart::Key => p.key(),
            BarPart::Label => p.dim(),
        };
        spans.push(Span::styled(shown, style));
    }
    spans.push(Span::raw(" ".repeat(left)));
    Line::from(spans)
}

pub fn draw<B: AgentBackend>(frame: &mut Frame, app: &App<B>) {
    if let Some(at) = render(frame, app) {
        frame.set_cursor_position(at);
    }
}

/// Puts a screen on the terminal only when it differs from the one already
/// there.
///
/// Lillignode draws after everything that happens, and most of what happens
/// changes nothing on screen: a key passed on to an agent, a second of
/// quiet. Writing even the cursor's place again for those is not free. On
/// Windows the terminal paints a frame for it, and what the agent says a
/// millisecond later waits for the frame after, about 16 ms on every key.
#[derive(Default)]
pub struct Painter {
    /// The cells and the cursor last put on the terminal.
    shown: Option<(Buffer, Option<Position>)>,
}

impl Painter {
    /// Draw with `render`, which returns where the cursor goes, if anywhere.
    /// Says whether anything was written to the terminal.
    pub fn paint<T: Backend>(
        &mut self,
        terminal: &mut Terminal<T>,
        render: impl FnOnce(&mut Frame) -> Option<Position>,
    ) -> Result<bool, T::Error> {
        // A window that changed size is cleared here, as `Terminal::draw`
        // would; its cells are then a different shape from those kept, so it
        // is always painted.
        terminal.autoresize()?;
        let mut frame = terminal.get_frame();
        let cursor = render(&mut frame);
        let cells = terminal.current_buffer_mut();
        if self.shown.as_ref().is_some_and(|(shown, at)| shown == cells && *at == cursor) {
            // Left blank for the next draw, as it is after a painted one.
            cells.reset();
            return Ok(false);
        }
        self.shown = Some((cells.clone(), cursor));
        terminal.apply_buffer_with_cursor(cursor)?;
        Ok(true)
    }
}

/// Draws everything but the cursor, and returns where the cursor goes.
pub fn render<B: AgentBackend>(frame: &mut Frame, app: &App<B>) -> Option<Position> {
    let window = frame.area();
    let p = Palette(app.colors);
    // One copy of the engine's state for the whole draw.
    let state = app.engine.copy(std::time::SystemTime::now());
    let Some(a) = areas(window) else {
        let running = state.agents.iter().filter(|a| a.is_running()).count();
        // The bar text is included so the way to the menu, and any question
        // Lillignode is asking, stay visible even here.
        let text = format!(
            "This window is too small for Lillignode ({} by {}). Make it at least {MIN_COLS} columns \
             by {MIN_ROWS} rows.{}\n\n{}",
            window.width,
            window.height,
            if running > 0 {
                " Your agents are still running. Typing is not passed to them until then."
            } else {
                ""
            },
            app.bar()
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), window);
        return None;
    };

    draw_sidebar(frame, a.sidebar, app, &state, p);
    draw_agent(frame, a.agent, app, &state, p);
    draw_notice(frame, a.notice, app, p);

    let width = a.bar.width as usize;
    // While text is being typed, keep the typing cursor in view even if what
    // was typed is wider than the window.
    let cursor = app.bar_cursor();
    let skip = cursor.map_or(0, |c| (c + 1).saturating_sub(width));
    if matches!(app.mode, Mode::NewAgent(_) | Mode::Confirm(_)) {
        // Lillignode is waiting for the user: make that hard to miss.
        let bar = clip(fit::skip(&app.bar(), skip), width);
        frame.render_widget(Paragraph::new(fit::pad(&bar, width)).style(p.question()), a.bar);
    } else {
        frame.render_widget(Paragraph::new(bar_line(&app.bar_parts(), width, p)).style(p.panel()), a.bar);
    }

    if let Some(cursor) = cursor {
        return Some(Position::new(a.bar.x + (cursor - skip) as u16, a.bar.y));
    } else if matches!(app.mode, Mode::Normal) {
        if let Some(entry) = app.engine.ws.focused().filter(|e| e.is_running()) {
            let screen = entry.term.screen();
            // While reading history the cursor's row is not on screen.
            if !screen.hide_cursor() && entry.term.scrolled_back() == 0 {
                // With two agents side by side, the cursor is in the one
                // that typing goes to.
                let at = match pair_shown(&state, window) {
                    Some((_, right)) if state.front_index() == Some(right) => panes(a.agent).right,
                    Some(_) => panes(a.agent).left,
                    None => a.agent,
                };
                let (row, col) = screen.cursor_position();
                if row < at.height && col < at.width {
                    return Some(Position::new(at.x + col, at.y + row));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A terminal whose every byte is kept, so a test can see what a draw
    /// wrote.
    #[derive(Clone, Default)]
    struct Written(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

    impl std::io::Write for Written {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Written {
        /// How many bytes were written since this was last asked.
        fn take(&self) -> usize {
            std::mem::take(&mut *self.0.borrow_mut()).len()
        }
    }

    fn terminal_of(cols: u16, rows: u16) -> (Terminal<ratatui::backend::CrosstermBackend<Written>>, Written) {
        let written = Written::default();
        let options =
            ratatui::TerminalOptions { viewport: ratatui::Viewport::Fixed(Rect::new(0, 0, cols, rows)) };
        let terminal =
            Terminal::with_options(ratatui::backend::CrosstermBackend::new(written.clone()), options)
                .unwrap();
        (terminal, written)
    }

    fn says(text: &'static str, cursor: Option<(u16, u16)>) -> impl FnOnce(&mut Frame) -> Option<Position> {
        move |frame| {
            frame.render_widget(Paragraph::new(text), frame.area());
            cursor.map(Position::from)
        }
    }

    #[test]
    fn a_screen_that_has_not_changed_writes_nothing_to_the_terminal() {
        let (mut terminal, written) = terminal_of(20, 3);
        let mut painter = Painter::default();
        assert!(painter.paint(&mut terminal, says("typing", Some((6, 0)))).unwrap());
        assert!(written.take() > 0, "the first screen is written");
        // The same again, as after a key passed on to an agent: not one
        // byte, the cursor's place included. Each write here made the
        // agent's answer wait for the terminal's next frame.
        for _ in 0..3 {
            assert!(!painter.paint(&mut terminal, says("typing", Some((6, 0)))).unwrap());
            assert_eq!(written.take(), 0);
        }
    }

    #[test]
    fn a_changed_cell_or_a_moved_or_hidden_cursor_is_written() {
        let (mut terminal, written) = terminal_of(20, 3);
        let mut painter = Painter::default();
        painter.paint(&mut terminal, says("typing", Some((6, 0)))).unwrap();
        written.take();
        assert!(painter.paint(&mut terminal, says("typing!", Some((6, 0)))).unwrap());
        assert!(written.take() > 0, "a cell changed");
        assert!(painter.paint(&mut terminal, says("typing!", Some((7, 0)))).unwrap());
        assert!(written.take() > 0, "only the cursor moved");
        assert!(painter.paint(&mut terminal, says("typing!", None)).unwrap());
        assert!(written.take() > 0, "only the cursor was hidden");
        assert!(!painter.paint(&mut terminal, says("typing!", None)).unwrap());
        assert_eq!(written.take(), 0);
    }

    #[test]
    fn a_draw_that_wrote_nothing_leaves_no_trace_in_the_next() {
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(12, 2)).unwrap();
        let mut painter = Painter::default();
        painter.paint(&mut terminal, says("long words", None)).unwrap();
        assert!(!painter.paint(&mut terminal, says("long words", None)).unwrap());
        // Shorter text after a draw that was not written: the rest of the
        // old text must go, not linger from the draw that was skipped.
        assert!(painter.paint(&mut terminal, says("no", None)).unwrap());
        terminal.backend().assert_buffer_lines(["no          ", "            "]);
        // And back: what was skipped earlier is not taken for what is shown.
        assert!(painter.paint(&mut terminal, says("long words", None)).unwrap());
        terminal.backend().assert_buffer_lines(["long words  ", "            "]);
    }

    #[test]
    fn a_window_that_changed_size_is_always_painted() {
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(12, 2)).unwrap();
        let mut painter = Painter::default();
        painter.paint(&mut terminal, says("same", None)).unwrap();
        terminal.backend_mut().resize(14, 2);
        assert!(painter.paint(&mut terminal, says("same", None)).unwrap());
        terminal.backend().assert_buffer_lines(["same          ", "              "]);
    }

    fn background_texts(list: &BgList, room: usize) -> Vec<String> {
        let p = Palette(crate::config::Depth::None);
        background_rows(list, 26, room, p)
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>().trim_end().to_string())
            .collect()
    }

    #[test]
    fn claude_codes_background_sessions_are_shown_as_its_list_says_and_unknown_when_it_cannot_be_read() {
        use crate::background::{read, Reading};
        use std::time::SystemTime;
        let mut list = BgList::default();
        assert_eq!(background_texts(&list, 5)[1].trim(), "Unknown: not read yet");
        let two = r#"[{"kind":"background","id":"a1","name":"tests","state":"working"},
                      {"kind":"background","id":"b2","name":"docs","state":"blocked","waitingFor":"permission prompt"}]"#;
        list.take(read(two.as_bytes()), SystemTime::UNIX_EPOCH);
        let rows = background_texts(&list, 5);
        assert_eq!(rows[0], " Claude Code: 1 NEEDS YOU");
        assert_eq!(rows[1].trim(), "tests");
        assert_eq!(rows[2].trim(), "Working");
        assert_eq!(rows[3].trim(), "docs");
        assert_eq!(rows[4].trim(), "Needs you: permission");
        list.take(Reading::Unknown("Claude Code's list could not be read".into()), SystemTime::UNIX_EPOCH);
        let rows = background_texts(&list, 7);
        assert_eq!(rows[1].trim(), "Unknown, because");
        assert_eq!(rows[2].trim(), "list could not be read");
        assert_eq!(rows[4].trim(), "Unknown");
        assert_eq!(rows[6].trim(), "Unknown");
        list.take(read(b"[]"), SystemTime::UNIX_EPOCH);
        assert_eq!(background_texts(&list, 5)[1].trim(), "none");
        list.take(Reading::Unknown("no claude".into()), SystemTime::UNIX_EPOCH);
        assert_eq!(background_texts(&list, 5)[1].trim(), "Unknown: no claude");
    }

    #[test]
    fn background_sessions_that_do_not_fit_are_counted_and_one_that_needs_you_is_said() {
        use crate::background::read;
        let mut list = BgList::default();
        let many = r#"[{"kind":"background","id":"a","state":"done"},{"kind":"background","id":"b","state":"done"},
                       {"kind":"background","id":"c","state":"done"},{"kind":"background","id":"d","state":"blocked"}]"#;
        list.take(read(many.as_bytes()), std::time::SystemTime::UNIX_EPOCH);
        let rows = background_texts(&list, 4);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].trim(), "a");
        assert_eq!(rows[2].trim(), "Done");
        assert_eq!(rows[3].trim(), "3 more, 1 NEED YOU");
    }

    fn wrapped(text: &str, width: usize) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        wrap_at_spaces(&chars, width).iter().map(|&(s, e)| chars[s..e].iter().collect()).collect()
    }

    #[test]
    fn the_sidebar_shows_every_agent_that_fits_and_otherwise_follows_the_one_in_front() {
        let calm = [false; 10];
        // All fit: all shown, from the first.
        assert_eq!(shown_agents(&calm[..4], 2, 8, 3, None, 0), (0, 3));
        // Ten agents in 8 rows, two rows each, the first in front: three,
        // then one row saying more are below.
        assert_eq!(shown_agents(&calm, 2, 8, 0, None, 0), (0, 2));
        // The front moves down: the list moves only as far as it must.
        assert_eq!(shown_agents(&calm, 2, 8, 3, None, 0), (1, 3));
        assert_eq!(shown_agents(&calm, 2, 8, 9, None, 1), (7, 9));
        // And back up: it keeps where it was while the front is in view.
        assert_eq!(shown_agents(&calm, 2, 8, 8, None, 7), (7, 9));
        assert_eq!(shown_agents(&calm, 2, 8, 5, None, 7), (5, 7));
        // An agent that needs you, hidden, takes a second row to be named.
        let mut needs = calm;
        needs[9] = true;
        let (first, last) = shown_agents(&needs, 2, 8, 0, None, 0);
        assert_eq!((first, last), (0, 2), "one more row below: 3 agents and 2 rows still fit");
        assert_eq!(2 * 3 + more_height(&needs[last + 1..]), 8);
        // With cost on, three rows an agent: the front is always shown.
        assert_eq!(shown_agents(&needs, 3, 8, 5, None, 0), (5, 5));
        // Two side by side: the one beside the front is kept too, when it fits.
        assert_eq!(shown_agents(&calm, 2, 8, 4, Some(5), 0), (3, 5));
        let (first, last) = shown_agents(&calm, 3, 8, 4, Some(9), 0);
        assert!(first <= 4 && (4..9).contains(&last), "no room for both: the front is kept");
        assert_eq!(shown_agents(&[], 2, 8, 0, None, 0), (0, 0));
    }

    #[test]
    fn notices_wrap_at_spaces_and_never_inside_a_word() {
        assert_eq!(
            wrapped("Nothing was changed. The window is too narrow.", 22),
            vec!["Nothing was changed.", "The window is too", "narrow."]
        );
        // A break that falls exactly on a space, and runs of spaces, drop
        // the spaces rather than starting a line with them.
        assert_eq!(wrapped("abc def", 3), vec!["abc", "def"]);
        assert_eq!(wrapped("needs you.  Nothing", 10), vec!["needs you.", "Nothing"]);
        // Only a word longer than a whole line is broken.
        assert_eq!(wrapped("abcdefgh ij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrapped("short", 40), vec!["short"]);
        assert!(wrapped("", 10).is_empty());
        // No line is ever wider than asked.
        let text = "Claude Code (b) needs you: permission. Ctrl+Q then Tab to go to it.  This window is \
                    too narrow for two agents side by side. Nothing was changed.";
        for width in 1..60 {
            for line in wrapped(text, width) {
                assert!(fit::width(&line) <= width, "{width}: {line:?}");
            }
        }
    }

    #[test]
    fn a_notice_that_no_longer_fits_once_wrapped_is_shortened_in_its_middle() {
        let long = "Claude Code (a) stopped with an error (exit code 3). Nothing was changed. It is still \
                    in your workspace. Switch to it, then r to start it again or x to remove it.";
        let parts = |room: usize| Some((String::new(), crate::app::keep_end(long, room)));
        let Wrapped { chars, lines, .. } = notice_lines(30, 3, parts).unwrap();
        assert!(lines.len() <= 3, "{lines:?}");
        let shown: Vec<String> = lines.iter().map(|&(s, e)| chars[s..e].iter().collect()).collect();
        assert!(shown.last().unwrap().ends_with("x to remove it."), "{shown:?}");
        for line in &shown {
            assert!(line.chars().count() <= 30, "{line:?}");
            assert!(!line.starts_with(' ') && !line.ends_with(' '), "{line:?}");
        }
    }
}
