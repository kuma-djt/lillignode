//! Development tool, not part of the product.
//!
//! The lead and hand-offs (`"handoffs": true`): the real `lillignode` in a
//! terminal this check owns, three stand-in agents, and its page reached
//! over this machine's own address. An agent proposes a hand-off with
//! `lillignode handoff`; nothing is typed until the card is approved; Undo
//! within ten seconds sends nothing; approved, the words reach the agent
//! named, exactly. No window, no real agent, no real settings.
//!
//!   cargo build --release --all-targets && cargo run --release --example handoff_check

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

struct Page {
    port: u16,
    word: String,
}

fn ask(page: &Page, method: &str, path: &str, body: &str) -> String {
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", page.port)) else { return String::new() };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let request = format!(
        "{method} /{}/{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Sec-Fetch-Site: same-origin\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        page.word,
        body.len(),
        port = page.port
    );
    let _ = stream.write_all(request.as_bytes());
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

fn body_of(answer: &str) -> serde_json::Value {
    serde_json::from_str(answer.split_once("\r\n\r\n").map_or("", |(_, b)| b)).unwrap_or_default()
}

fn state(page: &Page) -> serde_json::Value {
    body_of(&ask(page, "GET", "state", ""))["state"].clone()
}

fn hand(page: &Page, body: serde_json::Value) -> (String, String) {
    let said = body_of(&ask(page, "POST", "handoff", &body.to_string()));
    (said["outcome"].as_str().unwrap_or("").to_string(), said["words"].as_str().unwrap_or("").to_string())
}

fn cards(page: &Page) -> Vec<serde_json::Value> {
    state(page)["handoffs"]["cards"].as_array().cloned().unwrap_or_default()
}

fn propose(sb: &Sandbox, args: &[&str]) -> (bool, String) {
    owned::settled_before_0_4(&sb.state);
    let out = std::process::Command::new(&sb.exe)
        .arg("handoff")
        .args(args)
        .env("LILLIGNODE_STATE_DIR", &sb.state)
        .output()
        .expect("lillignode runs");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.success(), said)
}

fn main() {
    let (sb, standin) = sandbox("handoff-check");
    println!("lillignode: {}\nthrowaway folder: {}\n", sb.exe.display(), sb.root.display());
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let agent = |name: &str, folder: &str| {
        let dir = sb.root.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        serde_json::json!({ "name": name, "command": standin, "kind": "program", "args": ["echo"], "folder": dir })
    };
    let workspace = serde_json::json!({ "version": 1, "focused": 0, "agents": [
        agent("Claude Code", "web"), agent("Codex", "api"), agent("Grok Build", "docs") ] });
    std::fs::write(sb.state.join("workspace.json"), workspace.to_string()).unwrap();

    println!("A. Off unless asked for");
    std::fs::write(sb.state.join("config.json"), format!("{{\"page\": true, \"page_port\": {port}}}"))
        .unwrap();
    let (ok_, said) = propose(&sb, &["--to", "Codex", "--text", "hello"]);
    check(
        "with hand-offs off, the command proposes nothing and says so",
        !ok_ && said.contains("Hand-offs are off"),
        &said,
    );
    check(
        "the setting needs the page to be able to type",
        {
            std::fs::write(sb.state.join("config.json"), "{\"page\": true, \"handoffs\": true}").unwrap();
            owned::settled_before_0_4(&sb.state);
            let out = std::process::Command::new(&sb.exe)
                .arg("--where")
                .env("LILLIGNODE_STATE_DIR", &sb.state)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).contains("page_can_type")
        },
        "no word of page_can_type",
    );

    println!("B. On: the lead, and a proposal from an agent");
    std::fs::write(
        sb.state.join("config.json"),
        format!("{{\"page\": true, \"page_port\": {port}, \"page_can_type\": true, \"handoffs\": true}}"),
    )
    .unwrap();
    let mut s = Session::start(&sb);
    let start = format!("http://127.0.0.1:{port}/");
    s.expect("the page is on", &start);
    let flat = s.flat();
    let word: String = flat[flat.find(&start).unwrap() + start.len()..]
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    let page = Page { port, word };
    s.enter_to_agents();
    s.expect("the three stand-ins start", "STANDIN READY echo");
    s.raw(CTRL_Q);
    s.keys(b"l");
    s.expect("the menu key, then l, makes the agent in front the lead", "Claude Code (web) is the lead");
    s.expect("its row says lead", " lead");
    let lead_row = state(&page)["agents"][0].clone();
    check("the page is told which is the lead", lead_row["lead"] == true, &lead_row.to_string());

    let (ok_, said) = propose(
        &sb,
        &["--to", "Codex", "--from", "Claude Code (web)", "--text", "WRITE THE TESTS FOR PARSE"],
    );
    check(
        "the command proposes it and says nothing is typed yet",
        ok_ && said.contains("Nothing is typed"),
        &said,
    );
    let (ok_, said) = propose(&sb, &["--to", "Codex", "--text", "bad \u{1b}[2J words"]);
    check(
        "words with a control character are refused by the command",
        !ok_ && said.contains("control character"),
        &said,
    );
    s.expect("the window says a hand-off waits, and where to approve it", "A hand-off for Codex is waiting");
    let end = Instant::now() + Duration::from_secs(5);
    let mut seen = cards(&page);
    while seen.is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(200));
        seen = cards(&page);
    }
    let card = seen.first().cloned().unwrap_or_default();
    check(
        "the page has the card: to whom, who it says it is from, and the words whole",
        card["to_label"] == "Codex (api)"
            && card["from"] == "Claude Code (web)"
            && card["words"] == "WRITE THE TESTS FOR PARSE"
            && card["state"] == "waiting",
        &card.to_string(),
    );
    s.never("nothing has been typed into Codex", "WRITE THE TESTS");
    let token = state(&page)["handoffs"]["token"].as_str().unwrap_or("").to_string();
    let id = card["id"].as_str().unwrap_or("").to_string();
    let check_ = card["check"].as_str().unwrap_or("").to_string();

    println!("C. Approve, undo, approve: sent after ten seconds, exactly");
    let (out, said) =
        hand(&page, serde_json::json!({ "token": "wrong", "action": "approve", "id": id, "check": check_ }));
    check("a press without the page's token does nothing", out.is_empty() || out == "refused", &said);
    let (out, said) = hand(
        &page,
        serde_json::json!({ "token": token, "action": "approve", "id": id, "check": "0000000000000000" }),
    );
    check("an approval of other words than those shown is refused", out == "refused", &said);
    let (out, said) =
        hand(&page, serde_json::json!({ "token": token, "action": "approve", "id": id, "check": check_ }));
    check("approved: it says ten seconds to undo", out == "sent" && said.contains("ten seconds"), &said);
    std::thread::sleep(Duration::from_secs(3));
    let (out, said) =
        hand(&page, serde_json::json!({ "token": token, "action": "undo", "id": id, "check": check_ }));
    check("undone within ten seconds", out == "sent" && said.contains("Undone"), &said);
    s.pump_for(Duration::from_secs(9));
    s.never("undone: nothing reached Codex", "WRITE THE TESTS");
    let (out, said) =
        hand(&page, serde_json::json!({ "token": token, "action": "approve", "id": id, "check": check_ }));
    check("approved again", out == "sent", &said);
    s.pump_for(Duration::from_secs(12));
    let sent = cards(&page).into_iter().find(|c| c["id"] == id.as_str()).unwrap_or_default();
    check(
        "the card says it was typed into Codex",
        sent["state"] == "sent" && sent["sent_to"] == "Codex (api)",
        &sent.to_string(),
    );
    s.raw(CTRL_Q);
    s.keys(b"\t");
    s.keys(ESC);
    s.expect("Codex was typed the words, exactly", "WRITE THE TESTS FOR PARSE");

    println!("D. From the page, by the person, to the lead; dismissed");
    let (out, said) = hand(
        &page,
        serde_json::json!({ "token": token, "action": "propose", "to": "lead", "from": "", "words": "REVIEW IT" }),
    );
    check("the person adds a card from the page", out == "sent", &said);
    let end = Instant::now() + Duration::from_secs(5);
    let mut added = serde_json::Value::Null;
    while added.is_null() && Instant::now() < end {
        added = cards(&page).into_iter().find(|c| c["words"] == "REVIEW IT").unwrap_or_default();
        std::thread::sleep(Duration::from_millis(200));
    }
    check("to lead names the lead", added["to_label"] == "Claude Code (web)", &added.to_string());
    let (out, said) = hand(
        &page,
        serde_json::json!({ "token": token, "action": "dismiss", "id": added["id"], "check": added["check"] }),
    );
    check("dismissed: nothing sent", out == "sent" && said.contains("Dismissed"), &said);

    drop(s.quit("quit", true));
    let saved = std::fs::read_to_string(sb.state.join("workspace.json")).unwrap_or_default();
    check(
        "the lead is saved with the workspace",
        saved.contains("\"lead\"") && saved.contains("\"name\": \"Claude Code\""),
        &saved,
    );
    owned::settled_before_0_4(&sb.state);
    let crew = std::process::Command::new(&sb.exe)
        .arg("crew")
        .env("LILLIGNODE_STATE_DIR", &sb.state)
        .output()
        .unwrap();
    let crew = String::from_utf8_lossy(&crew.stdout).to_string();
    check(
        "lillignode crew names the agents and the lead",
        crew.contains("Codex (api)") && crew.contains("(its crew's lead)"),
        &crew,
    );

    let _ = std::fs::remove_dir_all(&sb.root);
    println!("\nAll checks passed.");
}
