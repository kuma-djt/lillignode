//! Words are said to be sent only when they reached the agent.

mod common;

use std::time::{Duration, Instant};

use common::{engine, Scratch};
use lillignode::engine::{Event, PageTyped};

/// A first message of several lines, for an agent that does not take a paste
/// whole, would go in line by line. Nobody agreed to that, so nothing is
/// typed: it is said not to be sent, and the words go back to the person.
#[test]
fn a_first_message_of_several_lines_is_not_said_to_be_sent_when_nothing_was() {
    let dir = Scratch::new("first");
    let (mut e, sent) = engine(&dir, false);
    let key = e.ws.entries()[0].key();
    let words = "Build a recipe tracker\nStart with the list";
    e.send_when_ready(key, words.into());
    let end = Instant::now() + Duration::from_secs(5);
    while e.first_waiting(key) && Instant::now() < end {
        e.settle();
        std::thread::sleep(Duration::from_millis(50));
    }
    let events = e.events_after(0).events;
    let typed = sent.borrow().concat();
    let said_sent = events.iter().any(|(_, ev)| matches!(ev, Event::FirstMessageSent { .. }));
    assert!(
        !said_sent || (typed.contains("recipe tracker") && typed.contains("Start with the list")),
        "said \"Sent your words\", but what was typed is {typed:?}"
    );
    let given_back =
        events.iter().any(|(_, ev)| matches!(ev, Event::FirstMessageNotSent { words: w, .. } if w == words));
    assert!(said_sent || given_back, "neither sent nor given back: {events:?}");
}
/// Words that could not be written to the agent are not said to be sent.
#[test]
fn words_that_did_not_reach_the_agent_are_not_said_to_be_sent() {
    let dir = Scratch::new("broken");
    let (mut e, _) = engine(&dir, true);
    let key = e.ws.entries()[0].key();
    let done = e.type_from_page(key, "hello".into(), Vec::new(), false);
    assert!(
        !matches!(done, Ok(PageTyped::Sent { .. })),
        "every write to the agent failed, and it was said to be sent: {done:?}"
    );
}
