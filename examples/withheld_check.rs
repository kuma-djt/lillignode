//! Development tool, not part of the product.
//!
//! A variable named for the Board's program is kept from the agents' own
//! commands that Lillignode runs for itself: the real `lillignode` in a
//! terminal this check owns, with stand-ins under the agents' names first on
//! PATH and a made-up value. No real agent, no real settings (see
//! `owned/mod.rs`).
//!
//!   cargo build --release --all-targets && cargo run --release --example withheld_check

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

const KEY: &str = "LG_CHECK_SERVICE_KEY";

/// The commands Lillignode runs for itself, as each stand-in notes them.
const ASKED: [&str; 4] = ["claude auth", "codex login", "claude agents", "grok mcp"];

fn main() {
    println!("What is withheld reaches none of the agents' own commands");
    let (sb, standin) = sandbox("withheld");
    let note = sb.root.join("seen.txt");
    for name in ["claude", "codex", "grok"] {
        if cfg!(windows) {
            let text = format!(
                "@if defined {KEY} (echo {name} %1 HANDED>>\"{0}\") else (echo {name} %1 clean>>\"{0}\")\r\n@echo []\r\n",
                note.display()
            );
            std::fs::write(sb.launchers.join(format!("{name}.cmd")), text).unwrap();
        } else {
            launcher(&sb.launchers, &standin, name, "");
            let text = format!(
                "#!/bin/sh\nif [ -n \"${KEY}\" ]; then echo {name} $1 HANDED; else echo {name} $1 clean; fi >> \"{}\"\necho '[]'\n",
                note.display()
            );
            std::fs::write(sb.launchers.join(name), text).unwrap();
        }
    }
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = serde_json::json!({
        "page": true, "page_port": port, "page_settings": true, "claude_background": "claude",
        "board_adapter": { "command": standin, "args": ["echo"], "env": [KEY] },
    });
    std::fs::write(sb.state.join("config.json"), config.to_string()).unwrap();
    let codex = sb.root.join("not-a-real-codex-home").display().to_string();
    let mut s = Session::start_with(&sb, &sb.state, &[(KEY, "a-made-up-value"), ("CODEX_HOME", &codex)]);
    s.expect("the page is on", &format!("http://127.0.0.1:{port}/"));

    // The page is asked for the tool servers, which runs the last of them.
    let word = std::fs::read_to_string(sb.state.join("page-word")).unwrap_or_default();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let ask = format!("GET /{}/settings HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n", word.trim());
    stream.write_all(ask.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    let listed = answer.starts_with("HTTP/1.1 200");

    let seen = || std::fs::read_to_string(&note).unwrap_or_default();
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end && !ASKED.iter().all(|a| seen().contains(a)) {
        s.pump(Duration::from_millis(100));
    }
    kill(&mut s);
    check("the page lists the tool servers", listed, &answer);
    let seen = seen();
    for asked in ASKED {
        check(&format!("\"{asked}\" was run"), seen.contains(asked), &seen);
    }
    check("and none was handed what is withheld", !seen.contains("HANDED"), &seen);
    let _ = std::fs::remove_dir_all(&sb.root);
    println!("all withheld checks passed");
}
