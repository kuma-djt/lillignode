//! Development tool, not part of the product.
//!
//! Agents that keep running after Lillignode closes (`"keep_running":
//! true`): the real `lillignode` in a terminal this check owns, with a
//! stand-in agent. Start it, type to it, quit; start Lillignode again and
//! the same agent is back with what it showed; stop the window outright
//! and it is back again; close the agent and the host ends itself. No
//! window, no real agent, no real settings (see `owned/mod.rs`).
//!
//!   cargo build --release --all-targets && cargo run --release --example keep_check

use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

fn host_file(sb: &Sandbox) -> std::path::PathBuf {
    sb.state.join("host.json")
}

fn host_pid(sb: &Sandbox) -> Option<u64> {
    let text = std::fs::read_to_string(host_file(sb)).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?["pid"].as_u64()
}

/// Ends the host this check started, and what it holds, so a failed run
/// leaves nothing behind.
fn stop_host(sb: &Sandbox) {
    if let Some(pid) = host_pid(sb) {
        let pid = pid.to_string();
        if cfg!(windows) {
            let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &pid]).output();
        } else {
            let _ = std::process::Command::new("kill").args(["-9", &pid]).output();
        }
    }
}

/// As `check`, but a failure first ends the host.
fn ok(sb: &Sandbox, step: &str, good: bool, detail: &str) {
    if !good {
        stop_host(sb);
    }
    check(step, good, detail);
}

fn main() {
    let (sb, standin) = sandbox("keep-check");
    launcher(&sb.launchers, &standin, "plain", "echo-plain");
    println!("lillignode: {}\nthrowaway folder: {}\n", sb.exe.display(), sb.root.display());

    println!("A. Off unless asked for");
    let mut s = Session::start(&sb);
    s.expect("Lillignode starts", "No agents yet.");
    s.new_agent("plain");
    s.expect("a stand-in starts", "STANDIN READY echo-plain");
    let said = s.quit("quit asks, as before", true);
    ok(&sb, "no background host", !host_file(&sb).exists(), "host.json is there");
    ok(&sb, "and it says it stopped the agent", said.contains("stopped 1 agent"), &said);

    println!("B. On: quit, and the agent keeps running");
    std::fs::write(sb.state.join("config.json"), "{\"keep_running\": true}").unwrap();
    let _ = std::fs::remove_file(sb.state.join("workspace.json"));
    let _ = std::fs::remove_file(sb.state.join("workspace.previous.json"));
    let mut s = Session::start(&sb);
    s.expect("Lillignode starts", "No agents yet.");
    s.new_agent("plain");
    s.expect("a stand-in starts, in the host", "STANDIN READY echo-plain");
    ok(&sb, "the host says where it listens", host_file(&sb).is_file(), &s.rows()[34..].join("\n"));
    let pid = host_pid(&sb);
    s.keys(b"before quitting");
    s.expect("what is typed reaches it", "before quitting");
    let said = s.quit("quit asks nothing: nothing is stopped", false);
    ok(
        &sb,
        "the closing line says it keeps running",
        said.contains("1 agent keeps running in the background") && !said.contains("stopped"),
        &said,
    );
    ok(&sb, "the host is still there", host_pid(&sb) == pid && pid.is_some(), "host.json changed or went");

    println!("C. Started again: the same agent, with what it showed");
    let mut s = Session::start(&sb);
    s.expect("the restore notice says it is still running", "(still running)");
    s.expect("its screen is back", "before quitting");
    s.never("it was not started again", "STANDIN READY echo-plain\nSTANDIN READY");
    ok(
        &sb,
        "its first screen line is there once, not twice",
        s.screen().matches("STANDIN READY echo-plain").count() == 1,
        &s.screen(),
    );
    s.keys(b" and after");
    s.expect("typing reaches the same agent", "before quitting and after");

    // A second connection with the right key is turned away, and does not
    // cut the attached window off when it goes.
    {
        use std::io::{BufRead, BufReader, Write};
        let text = std::fs::read_to_string(host_file(&sb)).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let port = v["port"].as_u64().unwrap_or(0) as u16;
        let mut other = std::net::TcpStream::connect(("127.0.0.1", port)).expect("the host listens");
        let _ = writeln!(other, "{}", serde_json::json!({ "hello": 1, "key": v["key"] }));
        let mut answer = String::new();
        let _ = other.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = BufReader::new(&other).read_line(&mut answer);
        ok(&sb, "a second window is told the host is busy", answer.contains("busy"), &answer);
        let _ = writeln!(other, "{}", serde_json::json!({ "send": 1, "b": "WFhY" }));
        drop(other);
        std::thread::sleep(Duration::from_millis(500));
    }
    s.never("what the turned-away connection sent reaches no agent", "XXX");
    s.keys(b" still");
    s.expect("the attached window still drives its agent", "before quitting and after still");

    println!("D. The window stopped outright: still there");
    kill(&mut s);
    std::thread::sleep(Duration::from_millis(500));
    let mut s = Session::start(&sb);
    s.expect("back again after the window was stopped outright", "(still running)");
    s.expect("with its screen", "before quitting and after");

    println!("E. The menu key, then Shift+Q, quits and stops it; then the host ends itself");
    s.raw(CTRL_Q);
    s.keys(b"Q");
    s.expect("quitting and stopping asks first", "Quit and stop 1 running agent? y / n");
    s.keys(b"y");
    let said = s.wait_for_exit("quit and stop");
    ok(&sb, "the closing line says it stopped the agent", said.contains("stopped 1 agent"), &said);
    let end = Instant::now() + Duration::from_secs(30);
    while host_file(&sb).exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(200));
    }
    ok(
        &sb,
        "with nothing running and no window, the host ends itself and takes its file away",
        !host_file(&sb).exists(),
        "host.json still there after 30 s",
    );

    println!("F. A host file left by a host that has ended is not trusted");
    // A port nothing listens on and a process that is not Lillignode.
    let free = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let stale = serde_json::json!({ "version": 1, "port": free, "key": "0".repeat(32), "pid": 1 });
    std::fs::write(host_file(&sb), stale.to_string()).unwrap();
    for file in ["workspace.json", "workspace.previous.json"] {
        let _ = std::fs::remove_file(sb.state.join(file));
    }
    let mut s = Session::start(&sb);
    s.expect("Lillignode starts", "No agents yet.");
    s.new_agent("plain");
    s.expect("an agent starts in a new host", "STANDIN READY echo-plain");
    let pid = host_pid(&sb);
    ok(&sb, "a new host was started in its place", pid.is_some_and(|p| p != 1), &format!("{pid:?}"));
    s.raw(CTRL_Q);
    s.keys(b"x");
    s.expect("closing asks", "? y / n");
    s.keys(b"y");
    s.expect("it is closed", "No agents yet.");
    drop(s.quit("quit", false));
    stop_host(&sb);

    let _ = std::fs::remove_dir_all(&sb.root);
    println!("\nAll checks passed.");
}
