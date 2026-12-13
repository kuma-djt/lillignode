//! The lead gnomes: two small scripts, no model, that help the person who
//! leads the crew. Off unless the settings name the folder they are in.
//!
//! - The re-entry gnome reads an agent's own status and the text on its
//!   screen, and says in one line what the agent needs now: the catch-up
//!   line the page shows when the person comes back.
//! - The hand-off gnome reads a Claude Code agent's conversation record
//!   and makes a checklist (asked, files changed, tests, refused steps)
//!   that the page shows on a hand-off card from that agent.
//!
//! Both only advise. Nothing they say is typed to an agent, changes a
//! status, rings, or holds anything up. An answer that is late, unsure or
//! cannot be read is no answer. Each is given only what its question needs:
//! an agent's name, status and screen text, or the path of a record to
//! read, never written.
//!
//! One line of JSON each way, over the script's own pipes, after it says
//! `{"ready": true, ...}`:
//!
//!   re-entry, to it:   {"id":7,"agent":"Claude Code (web)","status":"needs-you","screen":["line", ...]}
//!            from it:  {"id":7,"needs":"permission","need":"...","line":"It needs your yes or no: ..."}
//!   hand-off, to it:   {"id":3,"agent":"Claude Code (web)","record":"C:/.../<id>.jsonl","since":"2026-...Z"}
//!            from it:  {"id":3,"text":"Asked: ... Changed: ... Tests: ...", ...}  or  {"id":3,"error":"..."}

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long an answer may take. The scripts answer in under 0.1 s.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// How long a script may take to say it is ready.
const READY_WITHIN: Duration = Duration::from_secs(10);
/// How many screen lines the re-entry gnome is sent: it reads the last 40.
const SCREEN_LINES: usize = 40;
/// The longest line taken from a script.
const LINE_MAX: usize = 64 * 1024;
/// Questions waiting to be written; past this the script is not reading.
const QUEUE: usize = 16;
/// The longest catch-up line or checklist kept.
const TEXT_MAX: usize = 1200;

/// What a script is given of this machine's environment.
const BASE_ENV: &[&str] = &[
    "PATH",
    "PATHEXT",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "TEMP",
    "TMP",
    "TMPDIR",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
];

/// What the re-entry gnome said an agent needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatchUp {
    /// "permission", "answer", "nothing" or "unsure".
    pub needs: String,
    /// The line to show.
    pub line: String,
}

#[derive(Default)]
struct Inner {
    answers: HashMap<u64, (Value, Instant)>,
    open: Vec<u64>,
    ready: bool,
    stopped: Option<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// One running script.
pub struct Gnome {
    inner: Arc<Mutex<Inner>>,
    out: SyncSender<String>,
    child: Arc<Mutex<Option<Child>>>,
    started: Instant,
    name: &'static str,
}

fn give_up(inner: &Mutex<Inner>, child: &Mutex<Option<Child>>, why: String) {
    lock(inner).stopped.get_or_insert(why);
    if let Some(mut child) = lock(child).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Gnome {
    /// Starts `python` with `script`, in the script's own folder, with only
    /// the environment a program needs.
    pub fn start(name: &'static str, python: &[String], script: &Path) -> Result<Gnome, String> {
        let (program, before) = python.split_first().ok_or("no Python was found")?;
        let folder = script.parent().ok_or("the script has no folder")?;
        let mut run = Command::new(program);
        // -I: no PYTHON* variables, no user packages, no current folder on its path.
        run.args(before).arg("-I").arg(script).current_dir(folder).env_clear();
        for key in BASE_ENV {
            if let Some(value) = std::env::var_os(key) {
                run.env(key, value);
            }
        }
        // Python then writes UTF-8 whatever the console's code page.
        run.env("PYTHONIOENCODING", "utf-8").env("PYTHONDONTWRITEBYTECODE", "1");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            run.creation_flags(0x0800_0000);
        }
        let mut child = crate::private::not_from_here(&mut run)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("the {name} gnome could not be started ({})", e.kind()))?;
        let stdout = child.stdout.take().ok_or("no pipe from the gnome")?;
        let mut stdin = child.stdin.take().ok_or("no pipe to the gnome")?;
        let inner = Arc::new(Mutex::new(Inner::default()));
        let child = Arc::new(Mutex::new(Some(child)));
        let (out, out_rx): (SyncSender<String>, Receiver<String>) = mpsc::sync_channel(QUEUE);
        let (heard, its) = (inner.clone(), child.clone());
        std::thread::Builder::new()
            .name(format!("gnome-{name}-in"))
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                let why = loop {
                    let mut line = Vec::new();
                    match (&mut reader).take(LINE_MAX as u64 + 2).read_until(b'\n', &mut line) {
                        Ok(0) => break "it ended".to_string(),
                        Ok(_) if line.len() > LINE_MAX && !line.ends_with(b"\n") => {
                            break format!("it sent a line longer than {LINE_MAX} bytes")
                        }
                        Ok(_) => {
                            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                            let mut inner = lock(&heard);
                            if v["ready"] == true {
                                inner.ready = true;
                            } else if let Some(id) = v["id"].as_u64() {
                                if inner.open.contains(&id) {
                                    inner.open.retain(|o| *o != id);
                                    inner.answers.insert(id, (v, Instant::now()));
                                }
                            }
                        }
                        Err(e) => break format!("its words could not be read ({})", e.kind()),
                    }
                };
                give_up(&heard, &its, why);
            })
            .map_err(|e| format!("the {name} gnome could not be listened to ({})", e.kind()))?;
        let (said, its) = (inner.clone(), child.clone());
        std::thread::Builder::new()
            .name(format!("gnome-{name}-out"))
            .spawn(move || {
                for line in out_rx {
                    let ok = stdin
                        .write_all(line.as_bytes())
                        .and_then(|_| stdin.write_all(b"\n"))
                        .and_then(|_| stdin.flush());
                    if ok.is_err() {
                        give_up(&said, &its, "it stopped taking questions".to_string());
                        return;
                    }
                }
            })
            .map_err(|e| format!("the {name} gnome could not be spoken to ({})", e.kind()))?;
        Ok(Gnome { inner, out, child, started: Instant::now(), name })
    }

    /// Whether it has said it is ready. One that has not within
    /// `READY_WITHIN` is stopped.
    pub fn ready(&self) -> bool {
        if lock(&self.inner).ready {
            return true;
        }
        if self.started.elapsed() > READY_WITHIN {
            give_up(
                &self.inner,
                &self.child,
                format!("it did not say it was ready within {} s", READY_WITHIN.as_secs()),
            );
        }
        false
    }

    pub fn stopped(&self) -> Option<String> {
        lock(&self.inner).stopped.clone()
    }

    /// Asks question `id`: `request` gets the id added. Whether it was
    /// sent: not before the script is ready, and not while its queue is
    /// full (asked again next time).
    pub fn ask(&self, id: u64, mut request: Value) -> bool {
        if self.stopped().is_some() || !self.ready() {
            return false;
        }
        request["id"] = json!(id);
        match self.out.try_send(request.to_string()) {
            Ok(()) => {
                lock(&self.inner).open.push(id);
                true
            }
            Err(TrySendError::Full(_)) => false,
            Err(TrySendError::Disconnected(_)) => {
                give_up(&self.inner, &self.child, "it stopped taking questions".into());
                false
            }
        }
    }

    /// The answer to `id`, once it has come, with when. Taken.
    pub fn answer(&self, id: u64) -> Option<(Value, Instant)> {
        lock(&self.inner).answers.remove(&id)
    }

    pub fn forget_all_but(&self, keep: &[u64]) {
        let mut inner = lock(&self.inner);
        inner.answers.retain(|id, _| keep.contains(id));
        inner.open.retain(|id| keep.contains(id));
    }

    pub fn name(&self) -> &'static str {
        self.name
    }
}

impl Drop for Gnome {
    fn drop(&mut self) {
        give_up(&self.inner, &self.child, "Lillignode stopped it".into());
    }
}

/// Whether a word looks like a key or token: a known prefix, or a long
/// run of letters and digits mixed. Such words are never shown.
fn looks_like_key(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-');
    const PREFIXES: &[&str] =
        &["sk-", "sk_", "pk_", "rk_", "glpat-", "xoxb-", "xoxp-", "xapp-", "AKIA", "AIza", "eyJ"];
    if PREFIXES.iter().any(|p| w.starts_with(p) && w.len() >= p.len() + 8) {
        return true;
    }
    w.len() >= 32
        && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && w.chars().any(|c| c.is_ascii_digit())
        && w.chars().any(|c| c.is_ascii_alphabetic())
}

/// Text from a script, made safe to show: no control or direction-changing
/// characters, no word that looks like a key, cut short.
pub fn plain(s: &str) -> String {
    let s =
        &s.split(' ').map(|w| if looks_like_key(w) { "[hidden]" } else { w }).collect::<Vec<_>>().join(" ");
    let mut t: String = s
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
        .take(TEXT_MAX)
        .collect();
    if s.chars().count() > TEXT_MAX {
        t.push('…');
    }
    t
}

/// The re-entry gnome's answer, as kept. None for anything it did not say
/// plainly.
pub fn read_catch_up(answer: &Value) -> Option<CatchUp> {
    let needs = answer["needs"].as_str()?;
    if !matches!(needs, "permission" | "answer" | "nothing" | "unsure") {
        return None;
    }
    let line = plain(answer["line"].as_str().unwrap_or(""));
    Some(CatchUp { needs: needs.to_string(), line })
}

/// The hand-off gnome's answer: the checklist, or why there is none.
pub fn read_checklist(answer: &Value) -> Result<String, String> {
    if let Some(why) = answer["error"].as_str() {
        return Err(plain(why));
    }
    match answer["text"].as_str() {
        Some(text) if !text.trim().is_empty() => Ok(plain(text)),
        _ => Err("it gave no checklist".to_string()),
    }
}

/// A time as the hand-off gnome reads it: `2026-11-29T21:04:05Z`.
pub fn utc_text(at: std::time::SystemTime) -> String {
    let secs = at.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days to a date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// The last lines of a screen's text, as the re-entry gnome reads them.
pub fn screen_lines(screen: &str) -> Vec<String> {
    let mut lines: Vec<&str> = screen.lines().map(str::trim_end).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let from = lines.len().saturating_sub(SCREEN_LINES);
    lines[from..].iter().map(|l| l.to_string()).collect()
}

/// Python, as this machine runs it: `python`, or the `py -3` launcher.
pub fn find_python() -> Option<Vec<String>> {
    if let Some(p) = crate::local::resolve_command("python") {
        // The Microsoft Store's stand-in only offers to install Python.
        if !p.to_string_lossy().to_lowercase().contains("windowsapps") {
            return Some(vec![p.display().to_string()]);
        }
    }
    crate::local::resolve_command("py").map(|p| vec![p.display().to_string(), "-3".to_string()])
}

/// An agent's working folder that holds the gnomes' folder or lies inside
/// it: an agent there could change the scripts Lillignode runs.
pub fn folder_clash(gnomes: &Path, agent_folders: &[PathBuf]) -> Option<PathBuf> {
    let norm = |p: &Path| {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let s = p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_string();
        if cfg!(windows) {
            s.to_lowercase()
        } else {
            s
        }
    };
    let g = norm(gnomes);
    let inside = |a: &str, b: &str| a == b || a.starts_with(&format!("{b}\\"));
    agent_folders
        .iter()
        .find(|f| {
            let f = norm(f);
            inside(&g, &f) || inside(&f, &g)
        })
        .cloned()
}

/// The two scripts in the folder the settings name.
pub fn scripts(folder: &Path) -> Result<(PathBuf, PathBuf), String> {
    let reentry = folder.join("reentry").join("reentry_gnome.py");
    let handoff = folder.join("handoff").join("handoff_gnome.py");
    for s in [&reentry, &handoff] {
        if !s.is_file() {
            return Err(format!("{} is not there", s.display()));
        }
    }
    Ok((reentry, handoff))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_only_when_plain() {
        let a = json!({ "id": 7, "needs": "permission", "need": "x", "line": "It needs your yes or no:\u{1b}[31m Bash\u{202E}." });
        assert_eq!(
            read_catch_up(&a),
            Some(CatchUp { needs: "permission".into(), line: "It needs your yes or no:[31m Bash.".into() })
        );
        assert_eq!(read_catch_up(&json!({ "id": 7, "needs": "maybe", "line": "x" })), None);
        assert_eq!(read_catch_up(&json!({ "id": 7 })), None);
        assert_eq!(
            read_checklist(&json!({ "id": 3, "text": "Asked: x. Changed: a.py." })),
            Ok("Asked: x. Changed: a.py.".into())
        );
        assert!(read_checklist(&json!({ "id": 3, "error": "could not read the work" })).is_err());
        assert!(read_checklist(&json!({ "id": 3, "text": "  " })).is_err());
        assert_eq!(plain(&"a".repeat(TEXT_MAX + 5)).chars().count(), TEXT_MAX + 1);
    }

    #[test]
    fn times_are_written_as_the_gnome_reads_them() {
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_795_957_445);
        assert_eq!(utc_text(at), "2026-11-29T13:04:05Z");
        assert_eq!(utc_text(std::time::UNIX_EPOCH), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn key_shaped_words_are_hidden() {
        assert_eq!(plain("Asked: use key sk-abcdefghijklmnop now"), "Asked: use key [hidden] now");
        // A forge token of 40 letters and digits, no known prefix: the general rule.
        assert_eq!(plain("token ab12cd34ef56gh78ij90kl12mn34op56qr78st90"), "token [hidden]");
        assert_eq!(plain("hash 3f9a0c1b2d4e5f60718293a4b5c6d7e8f9"), "hash [hidden]");
        assert_eq!(
            plain("Changed: slug.py, test_slug.py. Tests: 7 tests, OK"),
            "Changed: slug.py, test_slug.py. Tests: 7 tests, OK"
        );
    }

    #[test]
    fn a_gnome_folder_an_agent_works_in_is_found() {
        let g = Path::new(r"C:\lab\gnome");
        assert_eq!(folder_clash(g, &[PathBuf::from(r"C:\lab")]), Some(PathBuf::from(r"C:\lab")));
        assert_eq!(
            folder_clash(g, &[PathBuf::from(r"C:\lab\gnome\reentry")]),
            Some(PathBuf::from(r"C:\lab\gnome\reentry"))
        );
        assert_eq!(folder_clash(g, &[PathBuf::from(r"C:\lab\gnomes2"), PathBuf::from(r"C:\work")]), None);
    }

    #[test]
    fn only_the_last_forty_lines_are_sent() {
        let screen = (0..60).map(|i| format!("line {i}  ")).collect::<Vec<_>>().join("\n") + "\n\n";
        let lines = screen_lines(&screen);
        assert_eq!(lines.len(), 40);
        assert_eq!(lines.first().unwrap(), "line 20");
        assert_eq!(lines.last().unwrap(), "line 59");
    }
}
