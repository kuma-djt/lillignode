//! Stop on a guided install ends the install and every program it started.

mod common;

use std::time::{Duration, Instant};

use common::Scratch;

/// A stand-in install whose own child writes a line about each second.
fn stand_in(dir: &std::path::Path, beat: &std::path::Path) -> Vec<String> {
    if cfg!(windows) {
        let inner = dir.join("inner.cmd");
        let line = format!(
            "@for /l %%i in (1,1,12) do @(echo beat>>\"{}\" & ping -n 2 127.0.0.1 >nul)\r\n",
            beat.display()
        );
        std::fs::write(&inner, line).unwrap();
        let outer = dir.join("outer.cmd");
        std::fs::write(&outer, format!("@cmd /d /c \"{}\"\r\n", inner.display())).unwrap();
        vec![outer.display().to_string()]
    } else {
        let inner = dir.join("inner.sh");
        let line = format!(
            "i=0; while [ $i -lt 12 ]; do echo beat >> '{}'; sleep 1; i=$((i+1)); done\n",
            beat.display()
        );
        std::fs::write(&inner, line).unwrap();
        // `; true` keeps the outer shell waiting on the inner one, as an installer would.
        vec!["sh".into(), "-c".into(), format!("sh '{}'; true", inner.display())]
    }
}

#[test]
fn stopping_an_install_stops_what_it_started() {
    let dir = Scratch::new("install");
    let beat = dir.join("beat.txt");
    let setups = lillignode::setup::Setups::new(Vec::new()).with_stand_in(stand_in(&dir, &beat));
    setups.handle("Codex", "run").unwrap();
    let size = || std::fs::metadata(&beat).map_or(0, |m| m.len());
    let end = Instant::now() + Duration::from_secs(10);
    while size() == 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(size() > 0, "the stand-in install did not start");
    let said = setups.handle("Codex", "stop").unwrap();
    assert_eq!(said["state"], "stopped");
    std::thread::sleep(Duration::from_millis(500));
    let at_stop = size();
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(size(), at_stop, "the page says it was stopped, and it is still running");
}
