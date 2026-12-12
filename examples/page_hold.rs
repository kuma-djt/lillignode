//! Development tool, not part of the product.
//!
//! Keeps a real Lillignode running in a terminal of its own, with no window,
//! for a check that drives its page in a browser
//! (`checks/page/next-check.mjs`). Stand-ins only (see `owned/mod.rs`).
//!
//!   page_hold <lillignode> <folder>
//!
//! The folder holds `state` (the settings and the saved workspace, written
//! by the check), `bin` (put first on PATH) and `work`. Prints
//! `READY <address>` once the page's address is on Lillignode's screen. Ends,
//! with everything it started, when its input closes: a check that crashes
//! leaves nothing running.

use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

const START: &str = "http://127.0.0.1:";

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(exe), Some(root)) = (args.next(), args.next()) else {
        eprintln!("page_hold <lillignode> <folder>");
        std::process::exit(2);
    };
    let sb = Sandbox {
        exe,
        state: root.join("state"),
        work: root.join("work"),
        launchers: root.join("bin"),
        root,
    };
    let none = |name: &str| sb.root.join(name).display().to_string();
    let (codex, grok) = (none("not-a-real-codex-home"), none("not-a-real-grok-home"));
    let env = [("CODEX_HOME", codex.as_str()), ("GROK_HOME", grok.as_str())];
    let mut s = Session::start_sized(&sb, &sb.state, &env, 220, 44);
    s.expect("the page's address is on screen", START);
    s.settle();
    let flat = s.flat();
    let address: String =
        flat[flat.find(START).unwrap()..].chars().take_while(|c| !c.is_whitespace()).collect();
    println!("READY {}/", address.trim_end_matches(['.', ',', ')', '/']));

    let (tx, closed) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        drop(tx);
    });
    while s.exit.is_none() && closed.try_recv() == Err(TryRecvError::Empty) {
        s.pump(Duration::from_millis(50));
    }

    // Through the menu, as a person quits, so its agents end with it.
    if s.exit.is_none() {
        s.raw(CTRL_Q);
        s.keys(b"q");
        s.pump_for(Duration::from_millis(800));
        if s.exit.is_none() && s.flat().contains("? y / n") {
            s.keys(b"y");
        }
        let end = Instant::now() + Duration::from_secs(15);
        while s.exit.is_none() && Instant::now() < end {
            s.pump(Duration::from_millis(100));
        }
    }
    if s.exit.is_none() {
        kill(&mut s);
    }
    println!("ENDED");
}
