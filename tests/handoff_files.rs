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

/// What a stopped connector leaves half-written does not count as a hand-off
/// waiting to be read, and the window clears it once it is old.
#[test]
fn half_written_hand_offs_do_not_count_and_old_ones_are_cleared() {
    let dir = Scratch::new("parts");
    let folder = handoff::folder(&dir);
    std::fs::create_dir_all(&folder).unwrap();
    for n in 0..handoff::MOST_WAITING {
        std::fs::write(folder.join(format!("{n:032x}.part")), "{\"version\":1,").unwrap();
    }
    // Read as the window does each second: new ones are left, as they may still be written.
    assert!(handoff::take_in(&dir, SystemTime::now()).is_empty());
    let parts = || {
        std::fs::read_dir(&folder)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "part"))
            .count()
    };
    assert_eq!(parts(), handoff::MOST_WAITING, "a part still being written was cleared");
    let proposed = handoff::propose(&dir, "Codex", None, None, "hello");
    assert!(proposed.is_ok(), "no hand-off can be proposed any more: {proposed:?}");
    // Two minutes on, they are cleared; the whole one is taken in.
    let later = SystemTime::now() + std::time::Duration::from_secs(120);
    assert_eq!(handoff::take_in(&dir, later).len(), 1);
    assert_eq!(parts(), 0, "old half-written hand-offs are left");
}
