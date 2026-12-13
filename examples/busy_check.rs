//! Development tool, not part of the product.
//!
//! A window with sixteen agents, all writing as fast as they can: the real
//! `lillignode` in a terminal this check owns, with stand-in agents. A key
//! must be answered within two seconds, and every line must still arrive.
//! Once with the agents in the window, once with them in the background
//! host. No real agent, no real settings (see `owned/mod.rs`).
//!
//!   cargo build --release --all-targets && cargo run --release --example busy_check
//!
//! A file name after `--` keeps the screen that answered the key, as a page
//! a browser can show.

use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

const SEATS: usize = 16;
/// Enough for the agents to be writing still when the key is answered: on
/// Linux 40,000 lines were done within half a second of it.
const LINES: &str = if cfg!(windows) { "40000" } else { "200000" };
const ANSWERED_WITHIN: Duration = Duration::from_secs(2);

/// How long until the screen shows `what`, or None if it did not in `most`.
fn until(s: &mut Session, what: &str, most: Duration) -> Option<Duration> {
    let began = Instant::now();
    while began.elapsed() < most {
        if s.shows(what) {
            return Some(began.elapsed());
        }
        s.pump(Duration::from_millis(5));
    }
    None
}

fn press(s: &mut Session, key: &[u8]) {
    s.writer.write_all(key).unwrap();
    s.writer.flush().unwrap();
}

/// The screen as a page: its characters, colours and weight, nothing added.
fn as_page(s: &Session) -> String {
    let colour = |c: vt100::Color, none: &str| match c {
        vt100::Color::Default => none.to_string(),
        vt100::Color::Rgb(r, g, b) => format!("rgb({r},{g},{b})"),
        vt100::Color::Idx(n) if n < 16 => [
            "#0c0c0c", "#c50f1f", "#13a10e", "#c19c00", "#0037da", "#881798", "#3a96dd", "#cccccc",
            "#767676", "#e74856", "#16c60c", "#f9f1a5", "#3b78ff", "#b4009e", "#61d6d6", "#f2f2f2",
        ][n as usize]
            .to_string(),
        vt100::Color::Idx(n) if n >= 232 => {
            let v = 8 + 10 * (u32::from(n) - 232);
            format!("rgb({v},{v},{v})")
        }
        vt100::Color::Idx(n) => {
            let n = u32::from(n) - 16;
            let part = |p: u32| if p == 0 { 0 } else { 55 + 40 * p };
            format!("rgb({},{},{})", part(n / 36), part(n / 6 % 6), part(n % 6))
        }
    };
    let mut page = String::from(
        "<!doctype html><meta charset=utf-8><style>body{margin:0;background:#0c0c0c}\
         pre{margin:0;padding:8px;font:15px/18px Consolas,monospace}</style><pre>",
    );
    for row in 0..ROWS {
        for col in 0..COLS {
            let Some(cell) = s.term.screen().cell(row, col) else { continue };
            if cell.is_wide_continuation() {
                continue;
            }
            let (mut fg, mut bg) = (colour(cell.fgcolor(), "#cccccc"), colour(cell.bgcolor(), "#0c0c0c"));
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            let text = if cell.has_contents() { cell.contents().to_string() } else { " ".into() };
            let text = text.replace('&', "&amp;").replace('<', "&lt;");
            let weight = if cell.bold() { ";font-weight:bold" } else { "" };
            page.push_str(&format!("<span style=\"color:{fg};background:{bg}{weight}\">{text}</span>"));
        }
        page.push('\n');
    }
    page
}

fn busy(keep_running: bool, picture: Option<&str>) {
    let (sb, standin) = sandbox(if keep_running { "busy-host" } else { "busy" });
    let agents: Vec<_> = (0..SEATS)
        .map(|n| {
            let folder = sb.root.join(format!("project{n}"));
            std::fs::create_dir_all(&folder).unwrap();
            serde_json::json!({ "name": format!("seat{n}"), "command": standin, "kind": "program",
                                "args": ["stream", LINES], "folder": folder })
        })
        .collect();
    let text = serde_json::json!({ "version": 1, "focused": 0, "agents": agents }).to_string();
    std::fs::write(sb.state.join("workspace.json"), text).unwrap();
    std::fs::write(sb.state.join("config.json"), format!("{{\"keep_running\": {keep_running}}}")).unwrap();

    let mut s = Session::start(&sb);
    if until(&mut s, "Enter goes to your agents", Duration::from_secs(60)).is_none() {
        s.fail("the first screen is drawn while they start", "not within 60 s");
    }
    println!("  ok    the first screen is drawn while they start");
    press(&mut s, b"\r");
    s.pump_for(Duration::from_secs(2));
    press(&mut s, CTRL_Q);
    let menu = until(&mut s, "MENU", Duration::from_secs(120));
    if let Some(file) = picture {
        // "MENU" is seen as soon as its first bytes arrive, before the rest
        // of that frame: a picture taken then shows cells of the frame before.
        s.pump_for(Duration::from_millis(300));
        std::fs::write(file, as_page(&s)).unwrap();
    }
    press(&mut s, ESC);
    s.pump_for(Duration::from_millis(500));
    let still_busy = !s.shows("STREAM DONE");
    let done = until(&mut s, "STREAM DONE", Duration::from_secs(240));
    println!("        the menu key was answered after {menu:?}; the agent in front finished: {done:?} later");
    // With agents kept running, it is Shift+Q that stops them as well.
    press(&mut s, CTRL_Q);
    until(&mut s, "MENU", Duration::from_secs(20));
    s.keys(if keep_running { b"Q" } else { b"q" });
    until(&mut s, "? y / n", Duration::from_secs(20));
    s.keys(b"y");
    let end = Instant::now() + Duration::from_secs(60);
    while s.exit.is_none() && Instant::now() < end {
        s.pump(Duration::from_millis(50));
    }
    let closed = s.exit;
    if closed.is_none() {
        println!("{}", s.screen());
        kill(&mut s);
        stop_host(&sb);
    }
    check(
        "a key is answered within two seconds",
        menu.is_some_and(|m| m < ANSWERED_WITHIN),
        &format!("after {menu:?}"),
    );
    check("the agents were still writing when it was answered", still_busy, "they had finished");
    check("every line of the agent in front still arrived", done.is_some(), "its last line did not");
    check("it closes when asked", closed == Some(0), &format!("exit was {closed:?}"));
    let _ = std::fs::remove_dir_all(&sb.root);
}

fn main() {
    let picture = std::env::args().nth(1);
    println!("A. {SEATS} agents writing at once, in the window");
    busy(false, picture.as_deref());
    println!("\nB. The same, kept by the background host");
    busy(true, None);
    println!("\nAll busy checks passed.");
}
