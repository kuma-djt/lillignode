//! Hand-offs kept in files: what is kept at a quit, and what counts as one
//! waiting to be read.

mod common;

use std::time::SystemTime;

use common::Scratch;
use lillignode::handoff::{self, CardState};

/// A hand-off whose words are typed and whose Enter is still to come at the
/// quit is kept as not sent, with why, so the person hears it was not finished.
#[test]
fn a_hand_off_caught_between_its_words_and_its_enter_is_kept_as_not_sent() {
    let dir = Scratch::new("sending");
    handoff::propose(&dir, "Codex", None, None, "write the cases").unwrap();
    let mut card = handoff::take_in(&dir, SystemTime::now()).remove(0).unwrap();
    card.state = CardState::Sending { to_label: "Codex (api)".into() };
    let mut cards = handoff::Cards::default();
    cards.cards.push(card);
    let kept = handoff::kept_text(&cards, &|_| false);
    assert!(kept.contains("write the cases"), "the hand-off is gone with nothing said: {kept}");
    std::fs::write(dir.join(handoff::KEPT), kept).unwrap();
    let back = handoff::read_kept(&dir).unwrap();
    match &back[0].0.state {
        CardState::NotSent(why) => assert!(why.contains("before pressing Enter"), "{why}"),
        other => panic!("kept as {other:?}, not as not sent"),
    }
}
