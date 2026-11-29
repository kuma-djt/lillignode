//! Development tool, not part of the product.
//!
//! The guided setup, timed: the real `lillignode` in a terminal this check
//! owns, from the first screen with no agent to one agent running, for
//! Codex, with a stand-in for it. "Installing" it puts the stand-in where
//! the guide's check will look; "signing in" makes the file the stand-in
//! reads as signed in. Nothing real is installed, signed in to or run.
//!
//!   cargo build --release --all-targets && cargo run --release --example guide_check [folder for screens]
//!
//! It prints how long each step took Lillignode and the stand-in. A person
//! also reads, types the install command and signs in in a browser: those
//! minutes are the person's and the vendor's, and are not measured here.

use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

fn main() {
    let (sb, standin) = sandbox("guide-check");
    let out = std::env::args().nth(1).map(std::path::PathBuf::from);
    if let Some(o) = &out {
        std::fs::create_dir_all(o).unwrap();
    }
    println!("lillignode: {}\nthrowaway folder: {}\n", sb.exe.display(), sb.root.display());
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let fake = standin.with_file_name(format!("bg_standin{ext}"));
    let signed_in = sb.root.join("signed-in");
    let signed_in_value = signed_in.to_string_lossy().to_string();
    let env = [("GUIDE_SIGNED_IN", signed_in_value.as_str())];
    let mut steps: Vec<(&str, Duration)> = Vec::new();
    let mut shot = 0;
    let mut save = |s: &Session, name: &str| {
        shot += 1;
        if let Some(o) = &out {
            let _ = std::fs::write(o.join(format!("{shot:02}-{name}.txt")), s.screen());
        }
    };
    let began = Instant::now();
    let mut s = Session::start_with(&sb, &sb.state, &env);
    s.expect(
        "the first screen offers the guided setup",
        "a guided setup for Claude Code, Codex or Grok Build",
    );
    save(&s, "first-screen");
    steps.push(("Lillignode opens on the first screen", began.elapsed()));

    let t = Instant::now();
    s.keys(b"g");
    s.expect("g opens it, and says no key is asked for", "Lillignode never asks for your keys or passwords");
    s.keys(b"2");
    s.expect("2 chooses Codex, with what to type to install it", "1. Install it. Leave Lillignode open");
    s.expect("and where to sign in", "codex login");
    save(&s, "guide-codex");
    steps.push(("open the guide, choose Codex", t.elapsed()));

    // A real codex on this machine's PATH would be run by a check now: then
    // this step is passed over, and nothing real is run.
    let real = lillignode::local::resolve_command("codex");
    if let Some(found) = &real {
        println!(
            "  skip  a codex is on this machine ({}): the not-installed step is passed over",
            found.display()
        );
    } else {
        let t = Instant::now();
        s.keys(b"c");
        s.expect("checked before it is installed: not yet, and what to do", "Not yet:");
        s.expect("including opening a new terminal", "open a new terminal");
        save(&s, "check-not-installed");
        steps.push(("check, not installed yet", t.elapsed()));
    }

    // "Installing": the stand-in, under Codex's name, where the check looks.
    let t = Instant::now();
    launcher(&sb.launchers, &fake, "codex", "");
    steps.push(("install (stand-in: a launcher written)", t.elapsed()));

    let t = Instant::now();
    s.keys(b"c");
    s.expect("checked: found, with what its version command said", "Found:");
    s.expect("and not signed in yet, with what to do", "Not signed in yet");
    save(&s, "check-not-signed-in");
    steps.push(("check, installed, not signed in", t.elapsed()));

    // "Signing in": in the agent's own program; Lillignode sees none of it.
    let t = Instant::now();
    std::fs::write(&signed_in, "yes").unwrap();
    steps.push(("sign in (stand-in: a file written)", t.elapsed()));

    let t = Instant::now();
    s.keys(b"c");
    s.expect("checked: signed in, and what to do next", "Now press n to start it.");
    save(&s, "check-signed-in");
    steps.push(("check, signed in", t.elapsed()));

    let t = Instant::now();
    s.keys(b"n");
    s.expect("n starts it: the new-agent form, with codex given", "codex");
    s.keys(b"\r");
    s.keys(b"\r");
    s.keys(b"\r");
    s.expect("one working agent", "STAND-IN AGENT READY");
    s.keys(b"hello");
    s.expect("that answers", "hello");
    save(&s, "agent-running");
    steps.push(("start it with n, and it answers", t.elapsed()));
    drop(s.quit("quit", true));

    let total: Duration = began.elapsed();
    println!("\nHow long each step took (Lillignode and the stand-in; not the person's reading or typing):");
    for (what, took) in &steps {
        println!("  {:>6.2} s  {what}", took.as_secs_f64());
    }
    println!("  {:>6.2} s  in all", total.as_secs_f64());
    if let Some(o) = &out {
        let table: Vec<String> = steps.iter().map(|(w, t)| format!("{:.2}\t{w}", t.as_secs_f64())).collect();
        let _ = std::fs::write(o.join("timings.tsv"), table.join("\n"));
    }
    let _ = std::fs::remove_dir_all(&sb.root);
    println!("\nAll checks passed.");
}
