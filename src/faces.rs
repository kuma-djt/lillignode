//! Pictures for agents' round slots on the page, from a folder of the
//! user's own: `faces`, beside the workspace. A picture named after an
//! agent's name or its kind (`claude-code.png`, `bartlebey.png`) is shown
//! for that agent; any other agent keeps its initials.
//!
//! The folder is the switch: until you make it, nothing is read. Only PNG,
//! JPEG and WebP files, at most 512 KB each, whose first bytes say they are
//! what their name says; nothing is ever fetched from the web. The folder
//! is read once, and again only when what is in it changes.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// The folder's name, beside the workspace.
pub const FOLDER: &str = "faces";
/// The largest picture taken.
pub const MOST_BYTES: u64 = 512 * 1024;
/// At most this many pictures are kept.
const MOST_FILES: usize = 64;
/// The folder is looked at no more often than this.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// One picture, and what kind of picture it is.
pub struct Face {
    pub bytes: Vec<u8>,
    pub kind: &'static str,
}

/// A file's name, size and time, for each plain file in the folder.
type Seen = Vec<(String, u64, Option<SystemTime>)>;

/// What the folder held when it was last read.
pub struct Faces {
    folder: Option<PathBuf>,
    seen: Seen,
    faces: HashMap<String, Arc<Face>>,
    looked: Option<Instant>,
}

/// The name a picture is found by: lower case, spaces as hyphens.
pub fn stem(name: &str) -> String {
    name.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-")
}

/// A stem may hold letters, digits, hyphens, dots and underscores only.
fn plain(stem: &str) -> bool {
    !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// What the first bytes say the picture is, if it is one of the three.
fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// The kind a file's name promises.
fn kind_named(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

impl Faces {
    /// Pictures from `folder`, read when first asked for.
    pub fn new(folder: Option<PathBuf>) -> Faces {
        Faces { folder, seen: Vec::new(), faces: HashMap::new(), looked: None }
    }

    /// The pictures from beside the workspace in `dir`.
    pub fn beside(dir: Option<&Path>) -> Faces {
        Faces::new(dir.map(|d| d.join(FOLDER)))
    }

    /// Read the folder again if what is in it has changed: names, sizes or
    /// times. At most once every two seconds.
    pub fn refresh(&mut self) {
        let Some((folder, seen)) = self.due() else { return };
        let listed = list(&folder);
        if listed != seen {
            let faces = read_all(&folder, &listed);
            self.take(listed, faces);
        }
    }

    /// The folder and what it last held, if it is time to look again.
    fn due(&mut self) -> Option<(PathBuf, Seen)> {
        if self.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
            return None;
        }
        self.looked = Some(Instant::now());
        Some((self.folder.clone()?, self.seen.clone()))
    }

    fn take(&mut self, listed: Seen, faces: HashMap<String, Arc<Face>>) {
        self.seen = listed;
        self.faces = faces;
    }

    /// The picture for an agent: by its name first, then by its kind.
    pub fn for_agent(&self, name: &str, kind: &str) -> Option<String> {
        [stem(name), stem(kind)].into_iter().find(|s| self.faces.contains_key(s))
    }

    /// A picture by the name the page was given.
    pub fn get(&self, stem: &str) -> Option<Arc<Face>> {
        self.faces.get(stem).cloned()
    }
}

/// As `Faces::refresh`, for pictures shared between threads: the folder is
/// read with the lock let go, so no other reader waits on a slow file.
pub fn refresh(shared: &Mutex<Faces>) {
    let lock = || shared.lock().unwrap_or_else(|p| p.into_inner());
    let Some((folder, seen)) = lock().due() else { return };
    let listed = list(&folder);
    if listed != seen {
        let faces = read_all(&folder, &listed);
        lock().take(listed, faces);
    }
}

/// The plain files in the folder. The folder itself must be a folder
/// there, not a link to one elsewhere; a link inside it is not followed.
fn list(folder: &Path) -> Seen {
    if !std::fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir()) {
        return Vec::new();
    }
    let mut listed: Seen = match std::fs::read_dir(folder) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter_map(|e| {
                let meta = std::fs::symlink_metadata(e.path()).ok()?;
                meta.is_file()
                    .then(|| (e.file_name().to_string_lossy().to_string(), meta.len(), meta.modified().ok()))
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    listed.sort();
    listed
}

/// Every picture that may be taken from what was listed.
fn read_all(folder: &Path, listed: &Seen) -> HashMap<String, Arc<Face>> {
    let mut faces = HashMap::new();
    for (file, len, _) in listed {
        if faces.len() >= MOST_FILES {
            break;
        }
        let path = Path::new(file);
        let (Some(name), Some(extension)) = (path.file_stem(), path.extension()) else { continue };
        let (name, Some(named)) = (stem(&name.to_string_lossy()), kind_named(&extension.to_string_lossy()))
        else {
            continue;
        };
        if !plain(&name) || *len > MOST_BYTES || faces.contains_key(&name) {
            continue;
        }
        let Some(bytes) = read_picture(&folder.join(file)) else { continue };
        if kind_of(&bytes) != Some(named) {
            continue;
        }
        faces.insert(name, Arc::new(Face { bytes, kind: named }));
    }
    faces
}

/// A file's bytes, at most `MOST_BYTES`, if it is a plain file there
/// itself. It is opened once and judged by what was opened: a link put in
/// its place is not followed, and a pipe is not waited on.
fn read_picture(path: &Path) -> Option<Vec<u8>> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: a link or junction is opened as
        // itself, and so is not a plain file below.
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MOST_BYTES).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10];
    const WEBP: &[u8] = b"RIFF\0\0\0\0WEBPVP8 ";

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lillignode-faces-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
        dir
    }

    #[test]
    fn a_picture_is_found_by_the_agents_name_then_its_kind_and_otherwise_none() {
        let dir = folder("names");
        let faces_dir = dir.join(FOLDER);
        std::fs::write(faces_dir.join("bartlebey.png"), PNG).unwrap();
        std::fs::write(faces_dir.join("claude-code.JPG"), JPEG).unwrap();
        std::fs::write(faces_dir.join("codex.webp"), WEBP).unwrap();
        let mut faces = Faces::beside(Some(&dir));
        faces.refresh();
        assert_eq!(faces.for_agent("Bartlebey", "claude-code").as_deref(), Some("bartlebey"));
        assert_eq!(faces.for_agent("Claude Code", "program").as_deref(), Some("claude-code"));
        assert_eq!(faces.for_agent("helper", "claude-code").as_deref(), Some("claude-code"));
        assert_eq!(faces.for_agent("shell", "program"), None);
        assert_eq!(faces.get("codex").unwrap().kind, "image/webp");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn only_small_pictures_that_are_what_their_name_says_are_taken() {
        let dir = folder("limits");
        let faces_dir = dir.join(FOLDER);
        // A page, not a picture, named as one; a picture too large; a
        // picture of another kind than its name; a name with a space in it
        // is found as its hyphened stem; a text file.
        std::fs::write(faces_dir.join("page.png"), b"<html>").unwrap();
        let mut big = PNG.to_vec();
        big.resize(MOST_BYTES as usize + 1, 0);
        std::fs::write(faces_dir.join("big.png"), &big).unwrap();
        std::fs::write(faces_dir.join("liar.png"), JPEG).unwrap();
        std::fs::write(faces_dir.join("night runner.png"), PNG).unwrap();
        std::fs::write(faces_dir.join("notes.txt"), PNG).unwrap();
        let mut faces = Faces::beside(Some(&dir));
        faces.refresh();
        for refused in ["page", "big", "liar", "notes"] {
            assert!(faces.get(refused).is_none(), "{refused}");
        }
        assert!(faces.get("night-runner").is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pictures_shared_between_threads_are_read_the_same_way() {
        let dir = folder("shared");
        std::fs::write(dir.join(FOLDER).join("a.png"), PNG).unwrap();
        let shared = Mutex::new(Faces::beside(Some(&dir)));
        refresh(&shared);
        assert!(shared.lock().unwrap().get("a").is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A pipe named as a picture is not waited on, and a link in a
    /// picture's place, or in the folder's, is not followed.
    #[cfg(unix)]
    #[test]
    fn a_pipe_or_a_link_is_never_read() {
        use std::os::unix::ffi::OsStrExt;
        let dir = folder("pipe");
        let faces_dir = dir.join(FOLDER);
        let pipe = std::ffi::CString::new(faces_dir.join("pipe.png").as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
        std::fs::write(dir.join("elsewhere.png"), PNG).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere.png"), faces_dir.join("linked.png")).unwrap();
        std::fs::write(faces_dir.join("plain.png"), PNG).unwrap();
        // Read on another thread: a reader that waited on the pipe would
        // never answer.
        let (tx, rx) = std::sync::mpsc::channel();
        let looking = dir.clone();
        std::thread::spawn(move || {
            let mut faces = Faces::beside(Some(&looking));
            faces.refresh();
            let _ = tx.send(faces);
        });
        let faces = rx.recv_timeout(Duration::from_secs(10)).expect("the folder was read without waiting");
        assert!(faces.get("pipe").is_none() && faces.get("linked").is_none());
        assert!(faces.get("plain").is_some());
        // Swapped in after the listing, a pipe is judged by what is opened.
        assert!(read_picture(&faces_dir.join("pipe.png")).is_none());
        assert!(read_picture(&faces_dir.join("linked.png")).is_none());
        // The folder itself as a link: nothing is read through it.
        let other = folder("pipe-other");
        std::fs::remove_dir_all(other.join(FOLDER)).unwrap();
        std::os::unix::fs::symlink(&faces_dir, other.join(FOLDER)).unwrap();
        let mut through = Faces::beside(Some(&other));
        through.refresh();
        assert!(through.get("plain").is_none());
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&other).ok();
    }

    #[test]
    fn a_picture_is_read_only_up_to_its_limit() {
        let dir = folder("cap");
        let mut big = PNG.to_vec();
        big.resize(MOST_BYTES as usize + 10, 0);
        std::fs::write(dir.join("big.png"), &big).unwrap();
        assert!(read_picture(&dir.join("big.png")).is_none());
        std::fs::write(dir.join("small.png"), PNG).unwrap();
        assert_eq!(read_picture(&dir.join("small.png")).unwrap(), PNG);
        assert!(read_picture(&dir.join(FOLDER)).is_none(), "a folder is not a picture");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_folder_is_no_pictures_and_a_change_is_read_again() {
        let mut none = Faces::beside(None);
        none.refresh();
        assert_eq!(none.for_agent("a", "b"), None);
        let dir = folder("change");
        let mut faces = Faces::beside(Some(&dir));
        faces.refresh();
        assert!(faces.get("a").is_none());
        std::fs::write(dir.join(FOLDER).join("a.png"), PNG).unwrap();
        faces.looked = None;
        faces.refresh();
        assert!(faces.get("a").is_some());
        std::fs::remove_file(dir.join(FOLDER).join("a.png")).unwrap();
        faces.looked = None;
        faces.refresh();
        assert!(faces.get("a").is_none(), "a picture taken away is gone");
        std::fs::remove_dir_all(&dir).ok();
    }
}
