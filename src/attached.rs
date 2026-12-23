//! Files the user adds to a message on the page. A browser never says where
//! a file is on this machine, so the page sends what is in it; it is kept
//! here, in the `attached` folder beside the workspace, and the message
//! gives the agent its path.
//!
//! Each file is this user's alone (`private`), is never run or opened by
//! Lillignode, and is removed after [`KEPT`].

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The folder beside the workspace that files are kept in.
pub const FOLDER: &str = "attached";

/// The most one file may hold.
pub const MOST_BYTES: usize = 10 * 1024 * 1024;

/// How long a file is kept: an agent may be asked about it again days later.
pub const KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Keep `bytes` under a name made from `name`, and say where.
pub fn keep(state: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let folder = std::path::absolute(state)?.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let name = safe_name(name);
    crate::private::write_whole(&folder, &name, bytes)?;
    Ok(folder.join(name))
}

/// Remove the files last written before `now` less [`KEPT`]. One that
/// cannot be removed is left for the next time.
pub fn clear_old(state: &Path, now: SystemTime) {
    for file in std::fs::read_dir(state.join(FOLDER)).into_iter().flatten().flatten() {
        let written = file.metadata().and_then(|m| m.modified());
        if written.is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > KEPT)) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// `name` with only letters, digits, `.`, `-` and `_`, so it cannot leave
/// the folder or end the quotes around its path. Random letters go first:
/// two files of one name are both kept, and none is a name Windows reserves.
fn safe_name(name: &str) -> String {
    let plain: Vec<char> =
        name.chars().map(|c| if c.is_alphanumeric() || ".-_".contains(c) { c } else { '-' }).collect();
    // The end of a long name is kept: it says what kind of file it is.
    let end: String = plain[plain.len().saturating_sub(80)..].iter().collect();
    format!("{}-{}", &uuid::Uuid::new_v4().simple().to_string()[..8], end.trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_kept_whole_for_this_user_alone_under_a_name_that_stays_in_the_folder() {
        let state = crate::Scratch::new("lillignode-attached");
        for name in ["shot.png", "..\\..\\up.txt", "../../etc/x", "a \"b\"; rm.txt", "", "con.txt", "end."] {
            let at = keep(&state, name, b"\x00\xffpicture").unwrap();
            assert_eq!(at.parent().unwrap(), state.join(FOLDER), "{name}");
            assert_eq!(std::fs::read(&at).unwrap(), b"\x00\xffpicture");
            assert!(crate::private::is_private(&at), "{name}");
            let kept = at.file_name().unwrap().to_str().unwrap();
            assert!(!kept.contains(['"', ' ', '/', '\\', ';']) && !kept.ends_with('.'), "{kept}");
        }
        let (one, two) = (keep(&state, "same.png", b"1").unwrap(), keep(&state, "same.png", b"2").unwrap());
        assert_ne!(one, two);
        let long = keep(&state, &format!("{}.png", "x".repeat(300)), b"1").unwrap();
        assert!(long.to_str().unwrap().ends_with("xx.png") && long.file_name().unwrap().len() < 100);
    }

    #[test]
    fn only_a_file_kept_for_longer_than_its_time_is_removed() {
        let state = crate::Scratch::new("lillignode-attached-old");
        clear_old(&state, SystemTime::now());
        let at = keep(&state, "a.txt", b"a").unwrap();
        clear_old(&state, SystemTime::now() + KEPT - Duration::from_secs(60));
        assert!(at.exists());
        clear_old(&state, SystemTime::now() + KEPT + Duration::from_secs(60));
        assert!(!at.exists());
    }
}
