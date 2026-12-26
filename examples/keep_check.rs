//! Development tool, not part of the product.
//!
//! Agents that keep running after Lillignode closes (`"keep_running":
//! true`): the real `lillignode` in a terminal this check owns, with a
//! stand-in agent. Start it, type to it, quit; start Lillignode again and
//! the same agent is back with what it showed; stop the window outright
//! and it is back again; close the agent and the host ends itself. A seat
//! kept running stays tied: its connector's cards are tied in each window
//! that attaches, and a copy of one already taken in is refused. No
//! window, no real agent, no real settings (see `owned/mod.rs`).
//!
//!   cargo build --release --all-targets && cargo run --release --example keep_check

use std::time::{Duration, Instant};

#[path = "owned/mod.rs"]
mod owned;
use owned::*;

/// As `check`, but a failure first ends the host.
fn ok(sb: &Sandbox, step: &str, good: bool, detail: &str) {
    if !good {
        stop_host(sb);
    }
    check(step, good, detail);
}

/// Every file under a folder.
fn files_under(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    entries.flat_map(|p| if p.is_dir() { files_under(&p) } else { vec![p] }).collect()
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
    let said = s.quit_leaving("quit, and leave it running");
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
    s.enter_to_agents();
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

    // This check is another program than Lillignode: with everything host.json says, the
    // key too, it is sent nothing, and the attached window goes on.
    {
        use std::io::{Read, Write};
        let text = std::fs::read_to_string(host_file(&sb)).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let door = v["door"].as_str().unwrap_or_default();
        let mut other = lillignode::door::Conn::connect(door).expect("the host's door is there");
        other.read_until(Some(Instant::now() + Duration::from_secs(5)));
        let hello = serde_json::json!({ "hello": 1, "key": v["key"] });
        let asks = serde_json::json!({ "send": 1, "b": "WFhY" });
        let _ = other.write_all(format!("{hello}\n{asks}\n").as_bytes());
        let mut answer = [0u8; 256];
        let began = Instant::now();
        let n = other.read(&mut answer).unwrap_or(0);
        ok(
            &sb,
            "another program with the key is sent nothing, and let go at once",
            n == 0 && began.elapsed() < Duration::from_secs(4),
            &String::from_utf8_lossy(&answer[..n]),
        );
        std::thread::sleep(Duration::from_millis(500));
    }
    s.never("what it sent reaches no agent", "XXX");
    s.keys(b" still");
    s.expect("the attached window still drives its agent", "before quitting and after still");

    println!("D. The window stopped outright: still there, and not for another Lillignode file");
    kill(&mut s);
    std::thread::sleep(Duration::from_millis(500));
    {
        let place = sb.root.join("another copy");
        std::fs::create_dir_all(&place).unwrap();
        let exe = place.join(sb.exe.file_name().unwrap());
        std::fs::copy(&sb.exe, &exe).unwrap();
        let other = Sandbox {
            exe,
            root: sb.root.clone(),
            state: sb.state.clone(),
            work: sb.work.clone(),
            launchers: sb.launchers.clone(),
        };
        let pid = host_pid(&sb);
        let mut s = Session::start(&other);
        let end = Instant::now() + Duration::from_secs(20);
        while s.exit.is_none() && Instant::now() < end {
            s.pump(Duration::from_millis(100));
        }
        while s.pump(Duration::from_millis(300)) {}
        let said = s.flat();
        ok(
            &sb,
            "a copy of Lillignode says the host is another file's",
            said.contains("runs from another file"),
            &said,
        );
        ok(&sb, "it ends, and starts no second host", s.exit == Some(1) && host_pid(&sb) == pid, &said);
    }
    let mut s = Session::start(&sb);
    s.expect("back again after the window was stopped outright", "(still running)");
    s.enter_to_agents();
    s.expect("with its screen", "before quitting and after");

    println!("E. The menu key, then q, then o, quits and stops it; and the host ends itself");
    s.raw(CTRL_Q);
    s.keys(b"q");
    s.expect("quitting offers both", "o turn everything off");
    s.keys(b"o");
    s.expect("quitting and stopping asks first", "Quit and stop 1 running agent? y / n");
    s.keys(b"y");
    let said = s.wait_for_exit("quit and stop");
    ok(&sb, "the closing line says it stopped the agent", said.contains("stopped 1 agent"), &said);
    // macOS's runners are slow to let the host go: 90 s there, 30 s elsewhere, and how long it
    // took is said either way, so the slowness can be learned from.
    let allowed = if cfg!(target_os = "macos") { 90 } else { 30 };
    let began = Instant::now();
    let end = began + Duration::from_secs(allowed);
    while host_file(&sb).exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(200));
    }
    let gone = !host_file(&sb).exists();
    println!(
        "  (the host's file was {} after {:.1} s)",
        if gone { "gone" } else { "still there" },
        began.elapsed().as_secs_f32()
    );
    ok(
        &sb,
        "with nothing running and no window, the host ends itself and takes its file away",
        gone,
        &format!("host.json still there after {allowed} s"),
    );

    println!("F. A host file left by a host that has ended is not trusted");
    // A door nothing holds and a process that is not Lillignode.
    let stale = serde_json::json!({ "version": 1, "door": "gone", "key": "0".repeat(32), "pid": 1 });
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

    println!("G. A seat kept running stays tied: its connector's cards, across windows");
    // A stand-in Claude Code that raises cards through the connector it is given, from
    // inside itself; the real host, the real key pipe and the real connector process.
    launcher(&sb.launchers, &standin, "claude", "claude");
    let home = sb.root.join("standin-home");
    std::fs::create_dir_all(&home).unwrap();
    // Named: these checks give every setting a file leaves out its 0.3 value (off).
    std::fs::write(
        sb.state.join("config.json"),
        "{\"keep_running\": true, \"page\": true, \"page_port\": 7613, \"page_can_type\": true, \"handoffs\": true, \"connector\": true}",
    )
    .unwrap();
    for file in ["workspace.json", "workspace.previous.json", "cards.json"] {
        let _ = std::fs::remove_file(sb.state.join(file));
    }
    let home_value = home.to_string_lossy().to_string();
    // What the stand-in says goes to a file too, so what it said while no window
    // was attached can be read.
    let said_file = sb.root.join("standin.log");
    let said_value = said_file.to_string_lossy().to_string();
    let env = [("STANDIN_HOME", home_value.as_str()), ("STANDIN_LOG", said_value.as_str())];
    let handoffs = sb.state.join("handoffs");
    let mut s = Session::start_with(&sb, &sb.state, &env);
    s.expect("Lillignode starts", "No agents yet.");
    s.new_agent("claude");
    s.expect("a stand-in Claude Code starts, in the host", "STANDIN CLAUDE new");
    let pid = host_pid(&sb);
    ok(&sb, "in a new host", pid.is_some_and(|p| p != 1) && host_file(&sb).is_file(), &format!("{pid:?}"));
    s.keys(b"CARD 3 First\r");
    s.expect("it is asked to raise a card in three seconds", "CARD First asked");
    kill(&mut s);
    // Raised while no window is attached: the proposal waits in the folder, and is kept
    // here as it was written, for a copy later.
    let end = Instant::now() + Duration::from_secs(15);
    let mut first = None;
    while first.is_none() && Instant::now() < end {
        first = std::fs::read_dir(&handoffs).into_iter().flatten().flatten().find_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.ends_with(".json").then(|| std::fs::read(e.path()).ok().map(|t| (name, t))).flatten()
        });
        std::thread::sleep(Duration::from_millis(50));
    }
    ok(
        &sb,
        "the card is proposed with no window attached",
        first.is_some(),
        &std::fs::read_to_string(&said_file).unwrap_or_default(),
    );
    let (first_name, first_text) = first.unwrap();
    let kept = |sb: &Sandbox| -> Vec<serde_json::Value> {
        let text = std::fs::read_to_string(sb.state.join("cards.json")).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        v["cards"].as_array().cloned().unwrap_or_default()
    };
    let wait_kept = |sb: &Sandbox, n: usize| {
        let end = Instant::now() + Duration::from_secs(15);
        while kept(sb).len() < n && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
        }
        kept(sb)
    };

    let mut s = Session::start_with(&sb, &sb.state, &env);
    s.expect("a new window: the same agent is still running", "(still running)");
    s.enter_to_agents();
    let cards = wait_kept(&sb, 1);
    ok(
        &sb,
        "the new window takes the card in, tied to its seat",
        cards.len() == 1 && cards[0]["tied"] == true,
        &format!("{cards:?}"),
    );
    s.keys(b"CARD 0 Second\r");
    s.expect("the same stand-in raises another", "RAISED Second ok");
    let cards = wait_kept(&sb, 2);
    ok(
        &sb,
        "and the second is tied too",
        cards.len() == 2 && cards.iter().all(|c| c["tied"] == true),
        &format!("{cards:?}"),
    );
    // Renamed, its connector signs on under the name it was started with.
    s.raw(CTRL_Q);
    s.keys(b"e");
    s.expect("its name can be changed", "Name of ");
    s.keys(&[0x7f; 40]);
    s.keys(b"planner\r");
    s.expect("it is renamed", "to planner.");
    kill(&mut s);

    let mut s = Session::start_with(&sb, &sb.state, &env);
    s.expect("a third window", "(still running)");
    s.enter_to_agents();
    s.keys(b"CARD 0 Renamed\r");
    s.expect("the renamed stand-in raises another", "RAISED Renamed ok");
    let cards = wait_kept(&sb, 3);
    ok(
        &sb,
        "and it is tied, under the new name",
        cards.len() == 3
            && cards
                .iter()
                .all(|c| c["tied"] == true && c["from"].as_str().unwrap_or("").starts_with("planner")),
        &format!("{cards:?}"),
    );
    std::fs::write(handoffs.join(&first_name), &first_text).unwrap();
    s.expect("a copy of the first proposal is refused", "repeats one already taken in");
    std::thread::sleep(Duration::from_secs(2));
    let cards = kept(&sb);
    ok(&sb, "and it adds no card", cards.len() == 3, &format!("{cards:?}"));
    s.never("an agent taken back as it was started raises no notice", "with other options");

    println!("G2. lillignode --off, with no window: agents, host and connectors all end");
    let off = || {
        let out = std::process::Command::new(&sb.exe)
            .arg("--off")
            .env("LILLIGNODE_STATE_DIR", &sb.state)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string();
        (out.status.success(), said)
    };
    let (done, said) = off();
    ok(
        &sb,
        "with a window open it stops nothing and says where to",
        !done && said.contains("Shift+Q"),
        &said,
    );
    kill(&mut s);
    // A connector whose client keeps its standard input open after its agent has
    // ended, as Codex's background program does.
    let ticket = files_under(&sb.state)
        .into_iter()
        .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("ticket-")))
        .expect("the seat's ticket file");
    let mut left = std::process::Command::new(&sb.exe)
        .args(["connector", "--seat", "left", "--key-file"])
        .arg(&ticket)
        .arg("--state")
        .arg(&sb.state)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = host_pid(&sb);
    std::fs::remove_file(host_file(&sb)).unwrap();
    let wait = |until: &mut dyn FnMut() -> bool| {
        let end = Instant::now() + Duration::from_secs(if cfg!(target_os = "macos") { 90 } else { 30 });
        while !until() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
        }
        until()
    };
    let again = wait(&mut || host_pid(&sb) == pid);
    ok(&sb, "a host whose file was removed writes it again", again && pid.is_some(), &format!("{pid:?}"));
    let running = left.try_wait().unwrap().is_none();
    ok(&sb, "the connector goes on while the host does", running, "it ended early");
    // A window killed outright is noticed within moments; until then the host is in use.
    let mut last = (false, String::new());
    wait(&mut || {
        last = if last.0 { last.clone() } else { off() };
        last.0
    });
    ok(&sb, "it turns everything off and says so", last.1.contains("It stopped 1 agent."), &last.1);
    ok(&sb, "the host has gone, and its file", !host_file(&sb).exists(), "host.json still there");
    let ended = wait(&mut || left.try_wait().unwrap().is_some());
    if !ended {
        let _ = left.kill();
    }
    ok(&sb, "and the connector left behind ends by itself", ended, "it still ran after 30 s");
    let (done, said) = off();
    ok(&sb, "off already: it says so", done && said.contains("Nothing of Lillignode is running"), &said);
    // Its two cards would wait on the next section's first screen.
    let _ = std::fs::remove_file(sb.state.join("cards.json"));

    println!("H. Claude Code under its own supervisor (a stand-in claude: --bg, attach, stop, its list)");
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let fake = standin.with_file_name(format!("bg_standin{ext}"));
    launcher(&sb.launchers, &fake, "claude", "");
    let list = sb.root.join("claude-list.json");
    // One session of someone else's, already there: not Lillignode's, so not shown.
    std::fs::write(&list, r#"[{"kind":"background","id":"0ther000","name":"not-ours","state":"working"}]"#)
        .unwrap();
    std::fs::write(
        sb.state.join("config.json"),
        "{\"claude_supervisor\": true, \"claude_background\": true}",
    )
    .unwrap();
    for file in ["workspace.json", "workspace.previous.json"] {
        let _ = std::fs::remove_file(sb.state.join(file));
    }
    let list_value = list.to_string_lossy().to_string();
    let env = [("BG_STANDIN_FILE", list_value.as_str())];
    let mut s = Session::start_with(&sb, &sb.state, &env);
    s.expect("Lillignode starts", "No agents yet.");
    s.new_agent("claude");
    s.expect("a new Claude Code agent is started with --bg and shown by attach", "ATTACHED ");
    let sessions: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(&list).unwrap_or_default()).unwrap_or_default();
    let ours =
        sessions.iter().find(|x| x["name"].as_str().is_some_and(|n| n.starts_with("lillignode-"))).cloned();
    ok(
        &sb,
        "Claude Code's list has the session, under Lillignode's name",
        ours.is_some(),
        &format!("{sessions:?}"),
    );
    let id = ours.as_ref().and_then(|o| o["id"].as_str()).unwrap_or("").to_string();
    s.expect("it attached to that session's id, read from the list", &format!("ATTACHED {id}"));
    s.expect("the list section shows it", "Claude Code sessions");
    s.never("and not a session Lillignode did not start", "not-ours");
    s.keys(b"hello");
    s.expect("typing reaches the attached session", "hello");
    let said = s.quit_leaving("quit, and it goes on under Claude Code");
    ok(
        &sb,
        "the closing line says it keeps running",
        said.contains("1 agent keeps running in the background") && !said.contains("stopped"),
        &said,
    );
    let mut s = Session::start_with(&sb, &sb.state, &env);
    s.expect(
        "started again, the next start says it kept running",
        "1 agent kept running while Lillignode was closed",
    );
    s.enter_to_agents();
    s.expect("and it attaches to the same session", &format!("ATTACHED {id}"));
    s.raw(CTRL_Q);
    s.keys(b"x");
    s.expect("closing asks", "? y / n");
    s.keys(b"y");
    s.expect("it is closed", "No agents yet.");
    let end = Instant::now() + Duration::from_secs(10);
    let mut stopped = false;
    while !stopped && Instant::now() < end {
        let now: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&list).unwrap_or_default()).unwrap_or_default();
        stopped = now.iter().any(|x| x["id"] == id.as_str() && x["state"] == "stopped");
        std::thread::sleep(Duration::from_millis(200));
    }
    ok(&sb, "closing it asks Claude Code to stop the session", stopped, "the session was not marked stopped");
    drop(s.quit("quit", false));

    let _ = std::fs::remove_dir_all(&sb.root);
    println!("\nAll checks passed.");
}
