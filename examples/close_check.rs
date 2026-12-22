//! Development tool, not part of the product.
//!
//! Closing the terminal window ends a sign-in that is waiting for its
//! person: the real `lillignode` in a terminal this check owns, a stand-in as
//! Codex, and the page's own request to start its sign-in. The window is then
//! closed, as its X does (on Mac and Linux, by the hang-up a closing terminal
//! sends), and the stand-in is looked at: it writes a count
//! to a file for as long as it runs. No real agent, no real settings (see
//! `owned/mod.rs`).
//!
//!   cargo build --release --all-targets && cargo run --release --example close_check

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

/// One request to the page, as the page itself would make it, and the answer's body.
fn ask(port: u16, word: &str, method: &str, path: &str, body: &str) -> String {
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) else { return String::new() };
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let request = format!(
        "{method} /{word}/{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Sec-Fetch-Site: same-origin\r\nContent-Type: application/json\r\nConnection: close\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default()
}

fn main() {
    println!("Closing the window ends a waiting sign-in");
    let (sb, standin) = sandbox("close");
    // The stand-in under Codex's own name, so that its notes sit beside it and nowhere else.
    let codex = sb.launchers.join(if cfg!(windows) { "codex.exe" } else { "codex" });
    std::fs::copy(&standin, &codex).unwrap();
    std::fs::write(codex.with_extension("sign-in"), "Not logged in").unwrap();
    let beat = codex.with_extension("sign-in-beat");
    std::fs::write(&beat, "0").unwrap();
    let beats = || std::fs::read_to_string(&beat).unwrap_or_default();

    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config =
        serde_json::json!({ "page": true, "page_port": port, "page_can_type": true, "page_can_start": true });
    std::fs::write(sb.state.join("config.json"), config.to_string()).unwrap();
    let mut s = Session::start(&sb);
    let address = format!("http://127.0.0.1:{port}/");
    s.expect("the page is on", &address);
    // A page that can type has a new word each start, shown and kept nowhere else.
    let shown = s.flat();
    let word: String = shown
        .split(&address)
        .nth(1)
        .unwrap_or_default()
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    let word = word.as_str();

    // The page's own token, once Codex has said it is not signed in.
    let end = Instant::now() + Duration::from_secs(40);
    let token = loop {
        let teams: serde_json::Value =
            serde_json::from_str(&ask(port, word, "GET", "teams", "")).unwrap_or_default();
        let codex = teams["agents"].as_array().and_then(|a| a.iter().find(|k| k["name"] == "Codex"));
        if codex.is_some_and(|k| k["sign_in"] == "not signed in") {
            break teams["signing_in"].as_str().unwrap_or_default().to_string();
        }
        if Instant::now() >= end {
            kill(&mut s);
            check("Codex says it is not signed in", false, &ask(port, word, "GET", "teams", ""));
        }
        s.pump(Duration::from_millis(250));
    };
    let body = serde_json::json!({ "token": token, "agent": "Codex", "action": "start" });
    let said = ask(port, word, "POST", "signin", &body.to_string());
    check("the page starts Codex's sign-in", said.contains("waiting"), &said);

    let end = Instant::now() + Duration::from_secs(20);
    while beats() == "0" && Instant::now() < end {
        s.pump(Duration::from_millis(100));
    }
    let running = beats();
    if running == "0" {
        kill(&mut s);
    }
    check("the sign-in is running", running != "0", &running);

    // The window's X: its terminal goes, and Lillignode is told so.
    let Session { master, writer, rx, mut killer, .. } = s;
    // Mac and Linux tell every program in front in that terminal to hang up. This check still reads
    // the terminal, which keeps it from closing by itself, so the same word is sent by hand.
    #[cfg(unix)]
    if let Some(group) = master.process_group_leader() {
        let _ = std::process::Command::new("kill").args(["-HUP", "--", &format!("-{group}")]).status();
    }
    drop(writer);
    drop(master);
    let end = Instant::now() + Duration::from_secs(15);
    let mut gone = false;
    while !gone && Instant::now() < end {
        let before = beats();
        std::thread::sleep(Duration::from_millis(700));
        gone = beats() == before;
    }
    // Whatever came of it, nothing of this check is left running.
    let _ = killer.kill();
    drop(rx);
    if !gone {
        let _ = std::fs::write(codex.with_extension("sign-in-goes"), "fail");
        std::thread::sleep(Duration::from_millis(500));
    }
    check("the sign-in ended with the window", gone, &format!("it went on counting: {}", beats()));
    let _ = std::fs::remove_dir_all(&sb.root);
    println!("all close checks passed");
}
