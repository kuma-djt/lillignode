//! What several test files share: a folder that is removed when the test
//! ends, and an engine whose agent is a stand-in that starts nothing.

#![allow(dead_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use lillignode::agent::{AgentBackend, AgentEvent, AgentId, AgentSpec, Size, StartError};
use lillignode::engine::Engine;
use lillignode::kind::AgentKind;
use lillignode::workspace::Workspace;

/// A new folder under the system's temporary folder, removed with all it
/// holds when this is dropped, whether the test passed or not.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lg-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    /// On Windows a folder cannot go while a program it started is still
    /// ending in it, so this tries again for a few seconds.
    fn drop(&mut self) {
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

pub type Sent = Rc<RefCell<Vec<String>>>;

/// Starts nothing: keeps what was typed, and can be told that typing fails.
#[derive(Default)]
pub struct Fake {
    next: u32,
    sent: Sent,
    broken: bool,
}

impl AgentBackend for Fake {
    fn start(&mut self, _: &AgentSpec, _: Size) -> Result<AgentId, StartError> {
        self.next += 1;
        Ok(AgentId(self.next))
    }
    fn send(&mut self, _: AgentId, bytes: &[u8]) -> std::io::Result<()> {
        if self.broken {
            return Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "the agent is gone"));
        }
        self.sent.borrow_mut().push(String::from_utf8_lossy(bytes).into_owned());
        Ok(())
    }
    fn resize(&mut self, _: AgentId, _: Size) {}
    fn close(&mut self, _: AgentId) {}
}

/// An engine with one idle agent working in `folder`. With `broken`, every
/// write to it fails, as when it has just gone.
pub fn engine(folder: &Path, broken: bool) -> (Engine<Fake>, Sent) {
    let sent = Sent::default();
    let fake = Fake { next: 0, sent: sent.clone(), broken };
    let mut ws = Workspace::new(fake, Size { rows: 24, cols: 80 });
    ws.start_new("plain", Vec::new(), AgentKind::Program, folder.to_path_buf()).unwrap();
    ws.handle(AgentEvent::Output(AgentId(1), b"\x1b]7501;state=idle\x1b\\> ".to_vec()));
    (Engine::new(ws), sent)
}
