//! A plain download: no settings file. From 0.4 the page and the crew are
//! on: the page (on this machine only), typing and starting from it, the
//! agents' tool servers shown read only, hand-offs with your approval, the
//! connector, and crew talk within 20, 4 and 6, in the new look. From 0.5
//! the hub is on too, with the token counts it shows. What acts on a Board,
//! starts another program, notifies or keeps agents running after the window closes stays off until asked for.

use lillignode::config::{self, Colors, Config, PageLook};
use lillignode::crew_talk::Bounds;

#[test]
fn a_plain_download_has_the_page_and_the_crew_on_and_every_outside_program_off() {
    // As a plain download starts: a state folder with no settings file in it.
    let dir = std::env::temp_dir().join(format!("lillignode-defaults-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (loaded, problem) = config::load(&dir);
    std::fs::remove_dir_all(&dir).ok();
    assert!(problem.is_none(), "no settings file is not a problem: {problem:?}");

    for c in [&loaded, &Config::default()] {
        // On: the 0.4 page and crew.
        assert!(c.page, "the page is on");
        assert_eq!(c.page_port, config::DEFAULT_PAGE_PORT);
        assert!(c.page_can_type, "typing from the page is on");
        assert!(c.page_can_start, "starting from the page is on");
        assert!(c.page_settings, "the agents' tool servers are shown");
        assert!(c.handoffs && c.connector, "hand-offs and the connector are on");
        assert!(c.crew_talk, "crew talk is on");
        assert_eq!(c.crew_bounds, Bounds { messages: 20, turns: 4, no_progress: 6 });
        assert_eq!(c.page_look, PageLook::Next);
        assert!(c.hub && c.hub_edits, "the hub is on, and can edit skills");
        assert!(c.cost, "the hub's token counts are read");
        // Off until asked for.
        assert!(!c.page_can_act, "acting on the Board from the page is off");
        assert!(!c.page_notify, "notifications are off");
        assert!(!c.tell_sender, "telling the sender is off");
        assert!(!c.keep_running && !c.claude_supervisor, "nothing keeps running after the window closes");
        assert!(c.claude_background.is_none(), "Claude Code's background sessions are not read");
        // No program of anyone else's is started or sent anything.
        assert!(c.board_adapter.is_none(), "no Board program is started");
        assert!(c.helper.is_none(), "no helper is started or sent a screen");
        assert!(c.withheld_from_agents().is_empty(), "nothing is named, so nothing is withheld");
        assert_eq!(c.colors, Colors::default());
    }
}
