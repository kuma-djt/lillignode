//! Files that only this user can read and write: the page's word, the
//! Board's outbox and the record of what waits.
//!
//! On macOS and Linux a file is made with room for its owner alone. On
//! Windows a new file is as open as its folder until it is told otherwise,
//! and a program that opened it in that moment keeps what it opened; so the
//! file is made inside a folder that is first made this user's alone, given
//! its own list of who may use it, then moved out. The system's own tools
//! (`whoami`, `icacls`) do that, named by their whole path.
//!
//! This is a reader's helper: it names nothing of the engine
//! (`tests/boundaries.rs`).

use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::sync::atomic::{AtomicUsize, Ordering};

/// True if `path` is a file that only this user can read and write. On
/// Windows the system and the machine's administrators may be named too:
/// they can read any file whatever its list says. Not being able to tell
/// is false.
pub fn is_private(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|found| found.permissions().mode() & 0o077 == 0)
    }
    #[cfg(windows)]
    {
        only_this_users(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        false
    }
}

/// Why others on this machine can change the file at `path`, or put another
/// in its place, if they can; with what to do about it. None: they cannot.
///
/// For a file the user keeps, such as the Board or the saved teams, which
/// may be readable by others but must be changed by this user alone. On
/// macOS and Linux: neither the file nor its folder may be written by its
/// group or by everyone (a shared folder that only lets each keep their own
/// files, as `/tmp` does, is allowed), and the file must be this user's. On
/// Windows: neither may be changed by everyone, by every signed-in account,
/// by every account on the machine, by guests or by every app; a right
/// given to one named account is not looked for. Not being able to tell is
/// a reason too.
pub fn others_can_change(path: &Path) -> Option<String> {
    let folder = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let fix = format!("To trust it, run: chmod go-w \"{}\" \"{}\"", path.display(), folder.display());
        let (Ok(file), Ok(dir)) = (std::fs::metadata(path), std::fs::metadata(folder)) else {
            return Some("who may change it could not be told".to_string());
        };
        if file.uid() != unsafe { libc::geteuid() } {
            return Some(
                "it belongs to another account on this machine. Replace it with a copy of your own".into(),
            );
        }
        if file.mode() & 0o022 != 0 {
            return Some(format!(
                "others on this machine may change it (its mode is {:o}). {fix}",
                file.mode() & 0o777
            ));
        }
        if dir.mode() & 0o022 != 0 && dir.mode() & 0o1000 == 0 {
            return Some(format!(
                "others on this machine may put another file in its place (its folder's mode is {:o}). {fix}",
                dir.mode() & 0o777
            ));
        }
        None
    }
    #[cfg(windows)]
    {
        windows_change::checked(path, folder)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = folder;
        Some("who may change it cannot be told on this system".to_string())
    }
}

/// Windows: reading who may change a file from the list the system keeps.
#[cfg(windows)]
mod windows_change {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::{Duration, Instant, SystemTime};

    /// A file's right to have its contents written or added to, or its
    /// list of who may use it or its owner changed.
    const CHANGES_FILE: u32 = 0x2 | 0x4 | 0x4_0000 | 0x8_0000 | 0x1000_0000 | 0x4000_0000 | 0x0200_0000;
    /// A folder's right to have a file made or taken away in it, or its
    /// list or owner changed.
    const CHANGES_FOLDER: u32 = CHANGES_FILE | 0x40;

    /// The groups that hold more than this user: everyone, every signed-in
    /// account, the machine's users, guests, anyone at this machine or over
    /// the network, anyone not signed in, every app package, and a domain's
    /// users and guests.
    fn broad(who: &str) -> Option<&'static str> {
        Some(match who {
            "WD" | "S-1-1-0" => "everyone",
            "AU" | "S-1-5-11" => "every signed-in account",
            "BU" | "S-1-5-32-545" => "every account on this machine",
            "BG" | "S-1-5-32-546" | "DG" => "guests",
            "IU" | "S-1-5-4" => "anyone signed in at this machine",
            "NU" | "S-1-5-2" => "anyone over the network",
            "AN" | "S-1-5-7" => "anyone not signed in",
            "AC" | "S-1-15-2-1" => "every app package",
            "S-1-15-2-2" => "every restricted app package",
            "DU" => "every account in the domain",
            _ => return None,
        })
    }

    /// What one right in the system's plain form allows, as a number.
    /// A right not known here is taken to allow everything.
    fn rights(text: &str) -> u32 {
        if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            return u32::from_str_radix(hex, 16).unwrap_or(u32::MAX);
        }
        if !text.len().is_multiple_of(2) {
            return u32::MAX;
        }
        let mut all = 0;
        for code in text.as_bytes().chunks(2) {
            all |= match code {
                b"GA" => 0x1000_0000,
                b"GR" => 0x8000_0000,
                b"GW" => 0x4000_0000,
                b"GX" => 0x2000_0000,
                b"RC" => 0x2_0000,
                b"SD" => 0x1_0000,
                b"WD" => 0x4_0000,
                b"WO" => 0x8_0000,
                b"RP" => 0x10,
                b"WP" => 0x20,
                b"CC" => 0x1,
                b"DC" => 0x2,
                b"LC" => 0x4,
                b"SW" => 0x8,
                b"LO" => 0x80,
                b"DT" => 0x40,
                b"CR" => 0x100,
                b"FA" => 0x1F_01FF,
                b"FR" => 0x12_0089,
                b"FW" => 0x12_0116,
                b"FX" => 0x12_00A0,
                b"KA" => 0xF_003F,
                b"KR" | b"KX" => 0x2_0019,
                b"KW" => 0x2_0006,
                _ => u32::MAX,
            };
        }
        all
    }

    /// The broad group the list lets do any of `what`, if one. `list` is
    /// as `who_may_use` gives it: `AI(A;ID;FA;;;SY)(A;ID;0x1301bf;;;AU)`.
    pub(super) fn broad_writer(list: &str, what: u32) -> Option<&'static str> {
        let entries = list.split_once('(')?.1.trim_end_matches(')');
        for entry in entries.split(")(") {
            let parts: Vec<&str> = entry.split(';').collect();
            let (kind, flags) = (parts[0], parts.get(1).copied().unwrap_or(""));
            // A refusal takes nothing away from what is looked for here.
            if matches!(kind, "D" | "OD" | "XD") {
                continue;
            }
            // Only handed down to what is made inside: not about this one.
            // The flags are two letters each ("CIOI" is not inheriting only).
            if flags.as_bytes().chunks(2).any(|flag| flag == b"IO") {
                continue;
            }
            // Any other kind of entry (for some objects, or with a condition
            // whose text hides whom it is for) is not read: it may allow
            // anyone anything.
            if kind != "A" || parts.len() != 6 {
                return Some("someone, by a rule Lillignode does not read,");
            }
            let Some(named) = broad(parts[5]) else { continue };
            if rights(parts[2]) & what != 0 {
                return Some(named);
            }
        }
        None
    }

    /// The list of who may use `path` can only be had by asking a tool of
    /// the system's, so each answer is kept a few seconds, and for no
    /// longer than the file stays the same size and age.
    type Kept = HashMap<PathBuf, (Instant, u64, Option<SystemTime>, Option<String>)>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    const KEEP_FOR: Duration = Duration::from_secs(5);

    pub(super) fn checked(path: &Path, folder: &Path) -> Option<String> {
        let meta = std::fs::metadata(path).ok();
        let (len, at) = (meta.as_ref().map_or(0, |m| m.len()), meta.as_ref().and_then(|m| m.modified().ok()));
        let mut kept = KEPT.lock().unwrap_or_else(|p| p.into_inner());
        let kept = kept.get_or_insert_with(HashMap::new);
        if let Some((when, l, t, answer)) = kept.get(path) {
            if when.elapsed() < KEEP_FOR && *l == len && *t == at {
                return answer.clone();
            }
        }
        let answer = ask(path, folder);
        kept.insert(path.to_path_buf(), (Instant::now(), len, at, answer.clone()));
        answer
    }

    fn ask(path: &Path, folder: &Path) -> Option<String> {
        let fix = "Keep Lillignode's folder where only you can change it, as the folder it uses unless told \
                   otherwise (in AppData) is, or take that right away in the folder's Security settings";
        let Some(file) = super::who_may_use(path) else {
            return Some("Windows could not say who may change it".to_string());
        };
        if let Some(who) = broad_writer(&file, CHANGES_FILE) {
            return Some(format!("Windows lets {who} change it. {fix}"));
        }
        let Some(dir) = super::who_may_use(folder) else {
            return Some("Windows could not say who may change its folder".to_string());
        };
        if let Some(who) = broad_writer(&dir, CHANGES_FOLDER) {
            return Some(format!("Windows lets {who} put another file in its place. {fix}"));
        }
        None
    }
}

/// Put `text` in `folder`/`name`, whole or not at all, in a file only this
/// user can read and write: at no moment is there a file with a letter of
/// it that anyone else could open. Whatever was at that name is replaced.
#[cfg(unix)]
pub fn write_whole(folder: &Path, name: &str, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let new = folder.join(format!("{name}.new"));
    match std::fs::remove_file(&new) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let written = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
        file.write_all(text.as_ref())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&new, folder.join(name))
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written
}

#[cfg(windows)]
pub fn write_whole(folder: &Path, name: &str, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    let staging = folder.join(format!("{name}.new"));
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&staging);
    let written = (|| {
        std::fs::create_dir(&staging)?;
        only_this_user(&staging, true)?;
        if !only_this_users(&staging) {
            return Err(std::io::Error::other(format!(
                "its folder could not be made this user's alone: Windows lists {}",
                who_may_use(&staging).unwrap_or_else(|| "nothing readable".into())
            )));
        }
        let inside = staging.join(name);
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&inside)?;
        file.write_all(text.as_ref())?;
        file.sync_all()?;
        drop(file);
        only_this_user(&inside, false)?;
        if !only_this_users(&inside) {
            return Err(std::io::Error::other(format!(
                "the file could not be made this user's alone: Windows lists {}",
                who_may_use(&inside).unwrap_or_else(|| "nothing readable".into())
            )));
        }
        std::fs::rename(&inside, folder.join(name))
    })();
    let _ = std::fs::remove_dir_all(&staging);
    written
}

/// Put `text` in the person's own file at `path`, whole or not at all: it
/// is written beside the file, then renamed into place, so a write that
/// fails leaves what was there. A link is followed, and the file it leads to
/// is the one replaced; a file marked read only is left alone.
pub fn write_over(path: &Path, text: &str) -> std::io::Result<()> {
    let path = match std::fs::canonicalize(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => path.to_path_buf(),
        found => found?,
    };
    let was = match std::fs::metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        found => Some(found?.permissions()),
    };
    if was.as_ref().is_some_and(|p| p.readonly()) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "it is marked read only"));
    }
    let mut part = path.clone().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    match std::fs::remove_file(&part) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let written = (|| {
        // Made new, so a link put at that name is not written through.
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        if let Some(was) = was {
            file.set_permissions(was)?;
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&part, &path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// Windows' command interpreter looks for a program in the folder it is in
/// before it looks on PATH, unless this is set. An agent installed as a
/// `.cmd` launcher runs in the project's folder and asks for `node` by name:
/// a project holding its own `node.bat` would be run. Set for every program
/// Lillignode starts, and passed on by it to what it starts.
pub const NOT_FROM_HERE: &str = "NoDefaultCurrentDirectoryInExePath";

/// Sets `NOT_FROM_HERE` for a program about to be started. After any
/// `env_clear`, which would take it out again.
pub fn not_from_here(run: &mut std::process::Command) -> &mut std::process::Command {
    if cfg!(windows) {
        run.env(NOT_FROM_HERE, "1");
    }
    run
}

/// As `not_from_here`, for one of the agents' own programs: run without the
/// variables named in `withheld`, as the agents are.
pub fn as_an_agent<'a>(
    run: &'a mut std::process::Command,
    withheld: &[String],
) -> &'a mut std::process::Command {
    for name in withheld {
        run.env_remove(name);
    }
    not_from_here(run)
}

/// Windows: one of the system's own tools, named whole so that nothing
/// else of that name on PATH is run. What it printed, if it succeeded.
#[cfg(windows)]
pub fn system_tool(program: &str, args: &[std::ffi::OsString]) -> std::io::Result<String> {
    use std::process::{Command, Stdio};
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let mut run = Command::new(system.join("System32").join(program));
    let out = not_from_here(&mut run).args(args).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        return Err(std::io::Error::other(format!("{program} could not do it")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Windows: the id the system knows this user by, asked once.
#[cfg(windows)]
fn this_user() -> std::io::Result<&'static str> {
    static ID: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let id = ID.get_or_init(|| {
        // "name","S-1-5-21-..."
        let who =
            system_tool("whoami.exe", &["/user".into(), "/fo".into(), "csv".into(), "/nh".into()]).ok()?;
        let id = who.trim().rsplit(',').next().unwrap_or("").trim_matches('"').to_string();
        (id.starts_with("S-1-") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).then_some(id)
    });
    id.as_deref().ok_or_else(|| std::io::Error::other("whoami did not say who this user is"))
}

/// Windows: take away what the folder above gave everyone else, and give
/// this to this user alone. `hands_down`: for a folder, what is made in it
/// afterwards is this user's alone too.
#[cfg(windows)]
fn only_this_user(path: &Path, hands_down: bool) -> std::io::Result<()> {
    let id = this_user()?;
    let grant = if hands_down { format!("*{id}:(OI)(CI)F") } else { format!("*{id}:F") };
    system_tool("icacls.exe", &[path.into(), "/inheritance:r".into(), "/grant:r".into(), grant.into()])?;
    Ok(())
}

/// Windows: the list of who may use `path`, as the system writes it out
/// in its own plain form, the same in every language: for a file that is
/// one user's alone, `P(A;;FA;;;S-1-5-21-…)`. None if it could not be read.
#[cfg(windows)]
pub fn who_may_use(path: &Path) -> Option<String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let list = std::env::temp_dir().join(format!(
        "lillignode-who-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let saved = system_tool("icacls.exe", &[path.into(), "/save".into(), list.clone().into()]);
    let bytes = std::fs::read(&list).unwrap_or_default();
    let _ = std::fs::remove_file(&list);
    saved.ok()?;
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let text = String::from_utf16_lossy(&units);
    // The file's name, then on the next line "D:" and the list. A part
    // that begins "S:" may follow: it is about records kept, not about who
    // may use the file.
    let line = text.lines().find(|line| line.starts_with("D:"))?;
    let list = line["D:".len()..].split("S:").next().unwrap_or("");
    Some(list.trim_end_matches('\u{0}').trim().to_string())
}

/// Windows: true if `path` takes nothing from the folder above and the
/// list of who may use it names nobody but this user, the system itself
/// and the machine's administrators. Anything else, or not being able to
/// tell, is false.
#[cfg(windows)]
pub fn only_this_users(path: &Path) -> bool {
    let (Ok(id), Some(list)) = (this_user(), who_may_use(path)) else { return false };
    // "P…" takes nothing from above. Then one "(A;…;…;;;who)" for each
    // entry: "A" allows, and the last part is whom. The system writes
    // itself as "SY", the administrators as "BA", and the machine's first
    // account, whose id ends in 500, as "LA".
    let Some((flags, entries)) = list.split_once('(') else { return false };
    let mine = |who: &str| who == id || (who == "LA" && id.ends_with("-500"));
    let mut this_user_is_named = false;
    for entry in entries.trim_end_matches(')').split(")(") {
        let parts: Vec<&str> = entry.split(';').collect();
        let (Some(&"A"), Some(who)) = (parts.first(), parts.last()) else { return false };
        this_user_is_named |= mine(who);
        if !mine(who) && !["SY", "BA"].contains(who) {
            return false;
        }
    }
    flags.starts_with('P') && this_user_is_named
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-private-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_written_whole_is_this_users_alone_and_replaces_what_was_there() {
        let dir = scratch("whole");
        write_whole(&dir, "kept", "one").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("kept")).unwrap(), "one");
        assert!(is_private(&dir.join("kept")));
        write_whole(&dir, "kept", "two").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("kept")).unwrap(), "two");
        assert!(is_private(&dir.join("kept")));
        assert!(!dir.join("kept.new").exists(), "nothing left beside it");
        // A file like any other, as its folder made it, is not.
        std::fs::write(dir.join("plain"), "x").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("plain"), std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        assert!(!is_private(&dir.join("plain")));
        assert!(!is_private(&dir.join("not there")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_others_can_change_is_said_and_one_they_can_only_read_is_not() {
        let dir = scratch("change");
        std::fs::write(dir.join("kept.json"), "{}").unwrap();
        // Made as this user makes any file: others may read, not change
        // (set, so a system that makes files open to the group does too).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::set_permissions(dir.join("kept.json"), std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        assert_eq!(others_can_change(&dir.join("kept.json")), None);
        std::fs::write(dir.join("open.json"), "{}").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("open.json"), std::fs::Permissions::from_mode(0o666)).unwrap();
            let why = others_can_change(&dir.join("open.json")).unwrap();
            assert!(why.contains("may change it") && why.contains("chmod go-w"), "{why}");
            // Its folder open to all, without the rule that keeps each to
            // their own: another file could be put in its place.
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
            let why = others_can_change(&dir.join("kept.json")).unwrap();
            assert!(why.contains("in its place"), "{why}");
            // With that rule, as /tmp has, it is not.
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o1777)).unwrap();
            assert_eq!(others_can_change(&dir.join("kept.json")), None);
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        #[cfg(windows)]
        {
            // Everyone given the right to change it, by the system's own tool.
            let open = dir.join("open.json");
            system_tool("icacls.exe", &[open.clone().into(), "/grant".into(), "*S-1-1-0:(M)".into()])
                .unwrap();
            let why = others_can_change(&open).unwrap();
            assert!(why.starts_with("Windows lets everyone change it."), "{why}");
            // Everyone given only to read it: not a reason.
            let read = dir.join("read.json");
            std::fs::write(&read, "{}").unwrap();
            system_tool("icacls.exe", &[read.clone().into(), "/grant".into(), "*S-1-1-0:(R)".into()])
                .unwrap();
            assert_eq!(others_can_change(&read), None);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn the_systems_list_is_read_for_broad_groups_that_may_change_a_file() {
        use windows_change::broad_writer;
        const FILE: u32 = 0x2;
        // As a file in the user's own folder: the user, the system, the
        // administrators, and one other named account that may change it,
        // as a sandbox tool sets: not a broad group.
        assert_eq!(
            broad_writer("AI(A;ID;0x1301bf;;;S-1-5-21-1-2-3-1004)(A;ID;FA;;;SY)(A;ID;FA;;;BA)", FILE),
            None
        );
        // As a file under C:\temp: every signed-in account may change it.
        assert_eq!(
            broad_writer("(A;ID;0x1301bf;;;AU)(A;ID;FA;;;SY)(A;ID;0x1200a9;;;BU)", FILE),
            Some("every signed-in account")
        );
        // Users may read and run it only: not a reason.
        assert_eq!(broad_writer("(A;ID;0x1200a9;;;BU)", FILE), None);
        // Handed down only to what is made inside, or refused: not a reason.
        assert_eq!(broad_writer("(A;OICIIOID;SDGXGWGR;;;AU)(D;;FA;;;WD)", FILE), None);
        // "CIOI" is two flags, neither inheriting only: it applies here.
        assert_eq!(broad_writer("(A;CIOI;FA;;;WD)", FILE), Some("everyone"));
        // A rule with a condition hides whom it is for: never read as safe.
        assert!(broad_writer("(XA;;FW;;;WD;(@User.x==1))", FILE).is_some());
        assert!(broad_writer("(OA;;FW;guid;;S-1-5-21-1-2-3-1004)", FILE).is_some());
        assert_eq!(broad_writer("(A;;FW;;;S-1-15-2-2)", FILE), Some("every restricted app package"));
        // Written as letters, or a right not known here: a reason.
        assert_eq!(broad_writer("(A;;FW;;;WD)", FILE), Some("everyone"));
        assert_eq!(broad_writer("(A;;ZZ;;;BG)", FILE), Some("guests"));
        // An allowing entry of another kind is taken to allow everything.
        assert_eq!(broad_writer("(XA;;FR;;;WD)", FILE), Some("someone, by a rule Lillignode does not read,"));
    }
}
