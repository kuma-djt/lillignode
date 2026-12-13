//! Open on a finished-work card opens only kinds of file known to be safe.
//! For any other kind, including ones Windows hands to a program that runs
//! them, the folder holding the file is shown instead.

mod common;

use common::{engine, Scratch};
use lillignode::engine::ToOpen;

#[test]
fn only_files_known_to_be_safe_are_opened_and_the_rest_show_their_folder() {
    let state = Scratch::new("finished-state");
    let work = Scratch::new("finished-work");
    let folder = std::fs::canonicalize(&*work).unwrap();
    for (ending, opens) in [
        ("pyz", false),
        ("pyzw", false),
        ("pyc", false),
        ("xll", false),
        ("bat", false),
        ("md", true),
        ("PDF", true),
        ("html", true),
        ("HTM", true),
    ] {
        let name = format!("report.{ending}");
        std::fs::write(work.join(&name), "not a program").unwrap();
        let (mut e, _) = engine(&work, false);
        let label = e.ws.entries()[0].label();
        let cards = serde_json::json!({ "version": 1, "cards": [{
            "id": "c1", "from": label, "to": "you", "words": "done", "made_at": 0, "state": "waiting",
            "tied": true,
            "extra": { "kind": "result", "title": "t",
                       "finished": { "asked": "a report", "path": name, "waits": true } } }] });
        std::fs::write(state.join(lillignode::handoff::KEPT), cards.to_string()).unwrap();
        let card = lillignode::handoff::read_kept(&state).unwrap();
        assert_eq!(card.len(), 1, "the card was not taken in");
        let check = card[0].0.check();
        e.allow_handoffs(state.to_path_buf());
        let file = folder.join(&name);
        let want =
            if opens { ToOpen::Itself(file) } else { ToOpen::ItsFolder { folder: folder.clone(), file } };
        assert_eq!(e.finished_file("c1", &check), Ok(want), "{name}");
    }
}
