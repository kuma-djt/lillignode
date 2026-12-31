pub mod abilities;
pub mod action;
pub mod adapter;
pub mod agent;
pub mod agent_settings;
pub mod alerts;
pub mod app;
pub mod attached;
pub mod background;
pub mod board;
pub mod bot_connector;
pub mod bot_runner;
pub mod bots;
pub mod config;
pub mod connector;
pub mod cost;
pub mod crew_talk;
pub mod desktop;
pub mod door;
pub mod drafts;
pub mod engine;
pub mod feeds;
pub mod fit;
pub mod found;
pub mod guide;
pub mod handoff;
pub mod helper;
pub mod host;
pub mod hub;
pub mod input;
pub mod keys;
pub mod kind;
pub mod lead_gnomes;
pub mod local;
pub mod look;
pub mod mods;
pub mod notes;
pub mod page;
pub mod phone_door;
pub mod phone_setup;
pub mod picks;
pub mod private;
pub mod projects;
pub mod question;
pub mod remote;
pub mod rules;
pub mod seat_key;
pub mod second_look;
pub mod setup;
pub mod sign_in;
pub mod skill_files;
pub mod skill_switch;
pub mod snapshot;
pub mod stage;
pub mod state;
pub mod status;
pub mod steps;
pub mod supervisor;
pub mod teams;
pub mod terminal;
pub mod ui;
pub mod vault;
pub mod view;
pub mod workspace;

/// A folder for one test, under the system's temporary folder, removed
/// with everything in it when the test is done with it.
#[cfg(test)]
pub(crate) struct Scratch(std::path::PathBuf);

#[cfg(test)]
impl Scratch {
    /// A new, empty folder whose name starts with `name`.
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

#[cfg(test)]
impl std::ops::Deref for Scratch {
    type Target = std::path::PathBuf;
    fn deref(&self) -> &std::path::PathBuf {
        &self.0
    }
}

#[cfg(test)]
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

#[cfg(test)]
impl AsRef<std::path::Path> for Scratch {
    fn as_ref(&self) -> &std::path::Path {
        &self.0
    }
}

#[cfg(test)]
impl AsRef<std::ffi::OsStr> for Scratch {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.0.as_os_str()
    }
}
