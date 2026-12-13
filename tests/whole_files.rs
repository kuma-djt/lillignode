//! A file of the person's that Lillignode changes is replaced whole or left
//! as it was: the new text is written beside it and renamed into place.
//!
//!   cargo test --test whole_files

use std::io::Read;
use std::path::{Path, PathBuf};

use lillignode::config::{set_projects_folder, set_trust_new_folders, write_projects_folder};
use lillignode::connector::write_project_file;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lg-whole-{name}-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The names in a folder, so that nothing half-written is left in it.
fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

const SETTINGS: &str = "{\n  \"cost\": true,\n  \"bell\": false\n}\n";
const OURS: &str = "# Written by Lillignode so the agent in this folder can reach its crew.\n";

/// One open on the file before the change still reads every word of the old
/// text after it: the file was replaced, at no moment emptied.
fn replaced_not_emptied(file: &Path, before: &str, change: impl FnOnce() -> Result<(), String>) {
    std::fs::write(file, before).unwrap();
    let mut open = std::fs::File::open(file).unwrap();
    change().unwrap();
    let mut old = String::new();
    open.read_to_string(&mut old).unwrap();
    assert_eq!(old, before, "{} was written over in place", file.display());
    assert_ne!(std::fs::read_to_string(file).unwrap(), before, "the change was made");
    assert_eq!(names(file.parent().unwrap()), [file.file_name().unwrap().to_string_lossy()]);
}

#[test]
fn each_settings_change_replaces_the_file_whole() {
    let dir = scratch("settings");
    let file = dir.join("config.json");
    let to = &dir.join("projects");
    replaced_not_emptied(&file, SETTINGS, || write_projects_folder(&dir, to));
    replaced_not_emptied(&file, "{\"projects_folder\": \"old\"}", || set_projects_folder(&dir, to));
    replaced_not_emptied(&file, SETTINGS, || set_trust_new_folders(&dir, true));
}

#[test]
fn a_projects_file_is_replaced_whole() {
    let file = scratch("project").join("config.toml");
    replaced_not_emptied(&file, OURS, || write_project_file(&file, &format!("{OURS}changed\n")));
}

/// A settings file marked read only is still refused, and kept.
#[test]
fn a_read_only_settings_file_is_left_alone() {
    let dir = scratch("readonly");
    let file = dir.join("config.json");
    std::fs::write(&file, SETTINGS).unwrap();
    let mut marked = std::fs::metadata(&file).unwrap().permissions();
    marked.set_readonly(true);
    std::fs::set_permissions(&file, marked).unwrap();
    assert!(set_trust_new_folders(&dir, true).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SETTINGS);
    assert_eq!(names(&dir), ["config.json"]);
}

/// A settings file kept elsewhere and linked to stays a link, and stays as
/// private as it was.
#[cfg(unix)]
#[test]
fn a_linked_settings_file_stays_linked_and_as_private_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("linked");
    let real = scratch("real").join("mine.json");
    std::fs::write(&real, SETTINGS).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, dir.join("config.json")).unwrap();
    set_trust_new_folders(&dir, true).unwrap();
    assert!(std::fs::symlink_metadata(dir.join("config.json")).unwrap().file_type().is_symlink());
    assert!(std::fs::read_to_string(&real).unwrap().contains("trust_new_folders"));
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
}

/// A change that cannot be written leaves the file as it was. The write is
/// made to fail as a full disk would, after the file is opened: bytes well
/// past what a read touches are locked, and the new text is long enough to
/// reach them.
#[cfg(windows)]
fn kept_when_the_write_fails(file: &Path, before: &str, change: impl FnOnce() -> Result<(), String>) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        LockFileEx, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
    };
    std::fs::write(file, before).unwrap();
    let held = std::fs::File::options().read(true).write(true).open(file).unwrap();
    let mut at: windows_sys::Win32::System::IO::OVERLAPPED = unsafe { std::mem::zeroed() };
    at.Anonymous.Anonymous.Offset = 20_000;
    let flags = LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY;
    // SAFETY: the handle is open for the whole call and `at` is a local.
    let locked = unsafe { LockFileEx(held.as_raw_handle(), flags, 0, 4096, 0, &mut at) };
    assert_ne!(locked, 0, "the stand-in for a full disk could not be set up");
    let done = change();
    drop(held);
    let read_first = done.as_ref().is_err_and(|why| why.contains("could not be read"));
    assert!(!read_first, "the stand-in for a full disk stopped the read, not the write: {done:?}");
    let after = std::fs::read_to_string(file).unwrap();
    assert!(
        (done.is_ok() && after.len() > 40_000) || after == before,
        "the change ended with {done:?} and the file now holds {} bytes",
        after.len()
    );
}

#[cfg(windows)]
#[test]
fn a_settings_change_that_fails_leaves_the_settings_as_they_were() {
    let dir = scratch("settings-full");
    let long = PathBuf::from(format!("C:/{}", "p".repeat(40_000)));
    kept_when_the_write_fails(&dir.join("config.json"), SETTINGS, || set_projects_folder(&dir, &long));
}

#[cfg(windows)]
#[test]
fn a_projects_file_that_cannot_be_written_is_left_as_it_was() {
    let file = scratch("project-full").join("config.toml");
    let long = format!("{OURS}{}\n", "p".repeat(40_000));
    kept_when_the_write_fails(&file, OURS, || write_project_file(&file, &long));
}
