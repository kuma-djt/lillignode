//! How much of an agent's output waits in memory when it writes faster than
//! it is dealt with. A real program in a real pseudo-terminal, which is the
//! system's own shell printing a file: no agent.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use lillignode::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Size};
use lillignode::local::{LocalAgents, MOST_WAITING};
use lillignode::terminal::Terminal;

const SIZE: Size = Size { rows: 24, cols: 80 };

#[test]
fn output_waits_with_the_agent_past_a_limit_and_none_of_it_is_lost() {
    let dir = std::env::temp_dir().join(format!("lg-output-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    // Four times the limit, each line different, then a last one to look for.
    let mut text = String::new();
    while text.len() < 4 * MOST_WAITING {
        text.push_str(&format!("line {:08} {}\r\n", text.len(), "x".repeat(50)));
    }
    text.push_str("THE LAST LINE\r\n");
    std::fs::write(dir.join("long.txt"), &text).unwrap();
    let (command, args) = if cfg!(windows) {
        ("cmd", ["/d", "/c", "type long.txt"])
    } else {
        ("sh", ["-e", "-c", "cat long.txt"])
    };
    let spec = AgentSpec {
        command: command.into(),
        args: args.iter().map(ToString::to_string).collect(),
        folder: dir.clone(),
        env: vec![],
    };

    let (tx, rx) = mpsc::channel::<AgentEvent>();
    let mut agents = LocalAgents::new(tx);
    let id = agents.start(&spec, SIZE).unwrap();
    let mut term = Terminal::new(SIZE.rows, SIZE.cols);
    let mut answer = |agents: &mut LocalAgents<AgentEvent>, id: AgentId, bytes: &[u8]| {
        let reply = term.feed(bytes);
        if !reply.is_empty() {
            agents.send(id, &reply).unwrap();
        }
        term.screen().contents().contains("THE LAST LINE")
    };

    // Received, and never said to be dealt with: it stops at the limit.
    let mut pieces = Vec::new();
    loop {
        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(AgentEvent::Output(_, bytes)) => {
                assert!(!answer(&mut agents, id, &bytes), "all of it came, with none dealt with");
                pieces.push(bytes.len());
            }
            Ok(AgentEvent::Exited(..)) => panic!("its end was said before its last words"),
            Err(RecvTimeoutError::Timeout) => break,
            Err(e) => panic!("{e}"),
        }
    }
    let waiting: usize = pieces.iter().sum();
    // A reader that is past the question may still add the piece it holds,
    // and one more for each time the loop was busy sending an answer.
    assert!(waiting > 0 && waiting < MOST_WAITING + 64 * 1024, "{waiting} bytes are waiting");

    // Dealt with now, piece by piece: the rest comes, the end after it.
    pieces.drain(..).for_each(|n| agents.took(n));
    let end = Instant::now() + Duration::from_secs(60);
    let mut last = false;
    loop {
        assert!(Instant::now() < end, "its end was not said; last line seen: {last}");
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(AgentEvent::Output(_, bytes)) => {
                agents.took(bytes.len());
                last |= answer(&mut agents, id, &bytes);
            }
            Ok(AgentEvent::Exited(..)) => break,
            Err(e) => panic!("{e}; last line seen: {last}"),
        }
    }
    assert!(last, "its end was said before its last line");
    let _ = std::fs::remove_dir_all(&dir);
}

/// While the window is sending to an agent it deals with no output. An agent
/// that is itself waiting to write must not be what it waits for.
#[test]
fn a_reader_does_not_wait_for_room_while_the_window_is_busy_with_an_agent() {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    let room: Arc<lillignode::local::Room> = Arc::default();
    let held = Arc::new(AtomicU64::new(0));
    let (tx, rx) = mpsc::channel();
    let (reader_room, reader_held) = (room.clone(), held.clone());
    std::thread::spawn(move || loop {
        reader_room.take(8192, &reader_held);
        if tx.send(()).is_err() {
            return;
        }
    });
    let quiet = Duration::from_millis(500);
    while rx.recv_timeout(quiet).is_ok() {}
    assert_eq!(held.load(Ordering::SeqCst), 1, "it waits for room");
    let busy = room.while_busy();
    assert!(rx.recv_timeout(quiet).is_ok(), "it still waits, and so would the window");
    drop(busy);
    while rx.recv_timeout(quiet).is_ok() {}
    assert_eq!(held.load(Ordering::SeqCst) % 2, 1, "it waits again once the window is back");
}
