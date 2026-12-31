//! What Lillignode opens on the person's own desktop, and only because the
//! person asked: the page in their browser, a project in their Obsidian, and
//! the system's own folder dialog. Nothing here runs by itself.
//!
//! The folder dialog is the system's own: on Windows the standard folder
//! picker, through the system's own libraries (no other program is run); on
//! macOS `choose folder`, through `osascript`; on Linux `zenity` or
//! `kdialog`, if one is installed.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The dialog's title when the first start asks where new projects go.
pub const TITLE_PROJECTS_HOME: &str = "Choose where new projects go";
/// The dialog's title when a project's folder is being picked.
pub const TITLE_PROJECT_FOLDER: &str = "Choose the folder for this project";
/// What is said when the dialog was asked for but never appeared.
pub const NOT_SHOWN: &str =
    "The folder dialog could not be shown on this screen (Lillignode may have been started in a hidden window).";
/// How long a dialog has to appear before it is taken as never shown.
#[cfg_attr(not(windows), allow(dead_code))]
const SHOW_LIMIT: Duration = Duration::from_secs(10);

/// The program and arguments that open `url` in the default browser, for
/// this system (`os` as `std::env::consts::OS` names it). Only the page's
/// own address is opened: anything else is refused.
pub fn browser_command(url: &str, os: &str) -> Result<(String, Vec<String>), String> {
    let plain = url.starts_with("http://127.0.0.1:")
        && url.chars().all(|c| c.is_ascii_alphanumeric() || ":/.-_".contains(c));
    if !plain {
        return Err("only the page's own address is opened".to_string());
    }
    Ok(address_command(url, os))
}

/// The program and arguments that hand an address to whatever the system
/// opens its kind with. The caller has checked the address.
fn address_command(address: &str, os: &str) -> (String, Vec<String>) {
    match os {
        // No shell between: the address goes to the system's own URL handler as one argument.
        "windows" => {
            ("rundll32".to_string(), vec!["url.dll,FileProtocolHandler".to_string(), address.to_string()])
        }
        "macos" => ("open".to_string(), vec![address.to_string()]),
        _ => ("xdg-open".to_string(), vec![address.to_string()]),
    }
}

/// Opens the page's address in the default browser. Lillignode does not
/// wait for the browser, and nothing the opener says reaches the screen.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    start(browser_command(url, std::env::consts::OS)?)
}

/// Opens one of Obsidian's own addresses, as `vault.rs` makes them, in the
/// person's Obsidian. Any other is refused.
pub fn open_in_obsidian(address: &str) -> Result<(), String> {
    let plain = address.strip_prefix("obsidian://").is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || "?=%-_.~".contains(c))
    });
    if !plain {
        return Err("only Obsidian's own addresses are opened".to_string());
    }
    start(address_command(address, std::env::consts::OS))
}

/// Starts an opener. Lillignode does not wait for it.
fn start((program, args): (String, Vec<String>)) -> Result<(), String> {
    crate::private::not_from_here(&mut Command::new(&program))
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{program} could not be started ({e})"))
}

/// A path as the system's own programs take it: Windows' long-path form
/// (`\\?\C:\...`, as a full path is read back) written the ordinary way.
pub fn plain_path(path: &Path) -> PathBuf {
    let text = path.display().to_string();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

/// The program and arguments that open a file with the program the system
/// gives files of its kind. No shell between: the file goes as one argument.
pub fn file_command(file: &Path, os: &str) -> (PathBuf, Vec<String>) {
    let file = plain_path(file).display().to_string();
    match os {
        // Explorer from the Windows folder itself, never one found elsewhere first.
        "windows" => {
            let windows = std::env::var_os("SystemRoot")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
            (windows.join("explorer.exe"), vec![file])
        }
        "macos" => (PathBuf::from("open"), vec![file]),
        _ => (PathBuf::from("xdg-open"), vec![file]),
    }
}

/// Whether a file is a web page, which opens in the person's browser.
#[cfg(windows)]
fn is_web_page(file: &Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
}

/// The program and arguments that open `file` in the browser whose own
/// open command is `open` (as Windows keeps it for the browser chosen for
/// web addresses: `"C:\...\chrome.exe" --single-argument %1`). The file
/// takes the place of `%1`, or goes last; no shell between.
pub fn browser_open_command(open: &str, file: &str) -> Option<(PathBuf, Vec<String>)> {
    let mut words: Vec<String> = Vec::new();
    let (mut word, mut quoted, mut any) = (String::new(), false, false);
    for c in open.trim().chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => (word.push(c), any = true).1,
        }
    }
    if any {
        words.push(word);
    }
    let mut words = words.into_iter();
    let program = PathBuf::from(words.next().filter(|p| !p.is_empty())?);
    if !program.is_absolute() {
        return None;
    }
    let mut args: Vec<String> = Vec::new();
    let mut placed = false;
    for w in words {
        if w.contains("%1") || w.contains("%L") || w.contains("%l") {
            args.push(w.replace("%1", file).replace("%L", file).replace("%l", file));
            placed = true;
        } else if !w.starts_with('%') {
            args.push(w);
        }
    }
    if !placed {
        args.push(file.to_string());
    }
    Some((program, args))
}

/// On Windows, the open command of the browser the person chose for web
/// addresses: a web page goes there, not to whatever program `.html` files
/// were last given to (Word, on one machine).
#[cfg(windows)]
fn chosen_browser() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
    let choice = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations";
    let prog = ["https", "http"].iter().find_map(|scheme| {
        crate::local::registry_text(HKEY_CURRENT_USER, &format!(r"{choice}\{scheme}\UserChoice"), "ProgId")
    })?;
    crate::local::registry_text(HKEY_CLASSES_ROOT, &format!(r"{prog}\shell\open\command"), "")
}

/// Opens a file with its own program, and a web page in the person's
/// browser. Lillignode does not wait for it, and nothing it says reaches the
/// screen. The caller has checked the file.
pub fn open_file(file: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let (program, args) = is_web_page(file)
        .then(chosen_browser)
        .flatten()
        .and_then(|open| browser_open_command(&open, &plain_path(file).display().to_string()))
        .unwrap_or_else(|| file_command(file, std::env::consts::OS));
    // Elsewhere the system's own opener gives a web page to the browser.
    #[cfg(not(windows))]
    let (program, args) = file_command(file, std::env::consts::OS);
    let mut command = Command::new(&program);
    crate::private::not_from_here(&mut command)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    give(&mut command, &args);
    command.spawn().map(|_| ()).map_err(|e| format!("{} could not be started ({e})", program.display()))
}

/// Gives `command` its arguments. On Windows what follows
/// `--single-argument` goes as it is: Chrome and Edge take the rest of the
/// line for the page, and quotes around it would be part of its name.
fn give(command: &mut Command, args: &[String]) {
    #[cfg(windows)]
    if let [before @ .., flag, page] = args {
        if flag == "--single-argument" {
            use std::os::windows::process::CommandExt;
            command.args(before).arg(flag).raw_arg(page);
            return;
        }
    }
    command.args(args);
}

/// The nearest folder that is there, at or above `from`: where a folder
/// dialog opens.
fn nearest_folder(from: &Path) -> Option<PathBuf> {
    from.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf)
}

/// The command that shows the folder dialog on macOS or Linux, opened at
/// `from` where it can be said safely. None where there is none to try.
pub fn folder_dialog_commands(os: &str, from: Option<&Path>, title: &str) -> Vec<(String, Vec<String>)> {
    // The title goes into the script only if it has nothing that could end its string.
    let prompt: String = title.chars().filter(|c| !matches!(c, '"' | '\\') && !c.is_control()).collect();
    let from = from.map(|f| f.display().to_string());
    match os {
        "macos" => {
            // The folder is put into the script only if it has nothing that could end its string.
            let at = from
                .filter(|f| !f.contains(['"', '\\']) && !f.chars().any(char::is_control))
                .map(|f| format!(" default location POSIX file \"{f}\""))
                .unwrap_or_default();
            let script = format!("POSIX path of (choose folder with prompt \"{prompt}\"{at})");
            vec![("osascript".to_string(), vec!["-e".to_string(), script])]
        }
        "windows" => Vec::new(),
        _ => {
            let mut zenity =
                vec!["--file-selection".to_string(), "--directory".to_string(), format!("--title={prompt}")];
            if let Some(f) = &from {
                zenity.push(format!("--filename={f}/"));
            }
            let kdialog =
                vec!["--getexistingdirectory".to_string(), from.clone().unwrap_or_else(|| ".".to_string())];
            vec![("zenity".to_string(), zenity), ("kdialog".to_string(), kdialog)]
        }
    }
}

/// What waiting on a dialog came to.
#[derive(Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Waited<T> {
    /// The dialog answered.
    Answer(T),
    /// The dialog was never shown within the limit.
    NotShown,
    /// The dialog's thread ended without an answer.
    Gone,
}

/// Waits for the dialog's answer on `answers`. Until `shown` says it is on
/// the screen it has `limit` to appear; once seen, the person may take as
/// long as they like.
#[cfg_attr(not(windows), allow(dead_code))]
fn wait_for_shown<T>(
    answers: &Receiver<T>,
    shown: impl Fn() -> bool,
    limit: Duration,
    poll: Duration,
) -> Waited<T> {
    let began = Instant::now();
    let mut seen = false;
    loop {
        match answers.recv_timeout(poll) {
            Ok(answer) => return Waited::Answer(answer),
            Err(RecvTimeoutError::Disconnected) => return Waited::Gone,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !seen {
            if shown() {
                seen = true;
            } else if began.elapsed() >= limit {
                return Waited::NotShown;
            }
        }
    }
}

/// Shows the system's own folder dialog, titled `title` and opened at
/// `from` (or the nearest folder above it that is there), and waits for
/// the person. The folder chosen, None if they closed it without one, or
/// why there is no dialog: a dialog that never appears on the screen is
/// said to be so ([`NOT_SHOWN`]), never waited on.
pub fn choose_folder(from: Option<&Path>, title: &str) -> Result<Option<PathBuf>, String> {
    let from = from.and_then(nearest_folder);
    #[cfg(windows)]
    {
        use std::sync::atomic::{AtomicU32, Ordering};
        use std::sync::Arc;
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = Arc::new(AtomicU32::new(0));
        let its = Arc::clone(&thread);
        let title = title.to_string();
        // A thread of its own, so the dialog has the kind of thread it needs.
        std::thread::spawn(move || {
            its.store(windows::this_thread(), Ordering::SeqCst);
            let _ = tx.send(windows::choose(from.as_deref(), &title));
        });
        let shown = || windows::has_visible_window(thread.load(Ordering::SeqCst));
        match wait_for_shown(&rx, shown, SHOW_LIMIT, Duration::from_millis(50)) {
            Waited::Answer(answer) => answer,
            Waited::Gone => Err("The folder dialog stopped unexpectedly.".to_string()),
            Waited::NotShown => {
                // Whatever it made is closed, so nothing is left waiting unseen.
                windows::close_windows(thread.load(Ordering::SeqCst));
                Err(NOT_SHOWN.to_string())
            }
        }
    }
    #[cfg(not(windows))]
    {
        if std::env::consts::OS == "linux"
            && std::env::var_os("DISPLAY").is_none()
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
        {
            return Err(NOT_SHOWN.to_string());
        }
        let mut tried = Vec::new();
        for (program, args) in folder_dialog_commands(std::env::consts::OS, from.as_deref(), title) {
            let mut run = Command::new(&program);
            let out = match crate::private::not_from_here(&mut run).args(&args).stdin(Stdio::null()).output()
            {
                Ok(out) => out,
                Err(_) => {
                    tried.push(program);
                    continue;
                }
            };
            let said = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').to_string();
            // Closed without a folder: the dialogs end with a failure and say nothing.
            if !out.status.success() || said.is_empty() {
                return Ok(None);
            }
            return Ok(Some(PathBuf::from(said)));
        }
        Err(format!("No folder dialog was found on this computer ({}).", tried.join(" or ")))
    }
}

#[cfg(windows)]
mod windows {
    //! The standard folder picker, called through the system's own
    //! libraries. Every pointer is checked before use and released after.

    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::ptr::null_mut;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    const CLSID_FILE_OPEN_DIALOG: Guid =
        Guid(0xDC1C_5A9C, 0xE88A, 0x4DDE, [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7]);
    const IID_IFILE_OPEN_DIALOG: Guid =
        Guid(0xD57C_7288, 0xD4AD, 0x4768, [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60]);
    const IID_ISHELL_ITEM: Guid =
        Guid(0x4382_6D1E, 0xE718, 0x42EE, [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE]);
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const FOS_PICKFOLDERS: u32 = 0x20;
    const FOS_FORCEFILESYSTEM: u32 = 0x40;
    const FOS_PATHMUSTEXIST: u32 = 0x800;
    const SIGDN_FILESYSPATH: i32 = 0x8005_8000_u32 as i32;
    /// What Show answers when the person closes the dialog without a folder.
    const CANCELLED: i32 = 0x8007_04C7_u32 as i32;

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut c_void,
            context: u32,
            iid: *const Guid,
            out: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(p: *mut c_void);
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHCreateItemFromParsingName(
            path: *const u16,
            bind: *mut c_void,
            iid: *const Guid,
            out: *mut *mut c_void,
        ) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn EnumThreadWindows(
            thread: u32,
            each: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            data: isize,
        ) -> i32;
        fn IsWindowVisible(window: *mut c_void) -> i32;
        fn PostMessageW(window: *mut c_void, message: u32, w: usize, l: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    const WM_CLOSE: u32 = 0x0010;

    /// The thread this is called on, as the system numbers it.
    pub fn this_thread() -> u32 {
        // SAFETY: takes nothing and only reads.
        unsafe { GetCurrentThreadId() }
    }

    unsafe extern "system" fn note_visible(window: *mut c_void, seen: isize) -> i32 {
        if IsWindowVisible(window) != 0 {
            *(seen as *mut bool) = true;
            return 0;
        }
        1
    }

    /// Whether the thread numbered `thread` has a window on the screen.
    pub fn has_visible_window(thread: u32) -> bool {
        if thread == 0 {
            return false;
        }
        let mut seen = false;
        // SAFETY: `seen` outlives the call, which reads the thread's windows only.
        unsafe { EnumThreadWindows(thread, note_visible, &mut seen as *mut bool as isize) };
        seen
    }

    unsafe extern "system" fn close_one(window: *mut c_void, _: isize) -> i32 {
        PostMessageW(window, WM_CLOSE, 0, 0);
        1
    }

    /// Asks every window of the thread numbered `thread` to close.
    pub fn close_windows(thread: u32) {
        if thread != 0 {
            // SAFETY: only posts a close request to that thread's own windows.
            unsafe { EnumThreadWindows(thread, close_one, 0) };
        }
    }

    type Unused = usize;

    /// IFileOpenDialog, as far as it is used: the slots in their order.
    #[repr(C)]
    struct DialogTable {
        query_interface: Unused,
        add_ref: Unused,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        show: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
        set_file_types: Unused,
        set_file_type_index: Unused,
        get_file_type_index: Unused,
        advise: Unused,
        unadvise: Unused,
        set_options: unsafe extern "system" fn(*mut c_void, u32) -> i32,
        get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        set_default_folder: Unused,
        set_folder: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
        get_folder: Unused,
        get_current_selection: Unused,
        set_file_name: Unused,
        get_file_name: Unused,
        set_title: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
        set_ok_button_label: Unused,
        set_file_name_label: Unused,
        get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
    }

    /// IShellItem, as far as it is used.
    #[repr(C)]
    struct ItemTable {
        query_interface: Unused,
        add_ref: Unused,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        bind_to_handler: Unused,
        get_parent: Unused,
        get_display_name: unsafe extern "system" fn(*mut c_void, i32, *mut *mut u16) -> i32,
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn choose(from: Option<&Path>, title: &str) -> Result<Option<PathBuf>, String> {
        // SAFETY: COM is started on this thread, which is Lillignode's own and
        // does nothing else, and is ended on it after the dialog is released.
        unsafe {
            let started = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            if started < 0 {
                return Err(format!("The folder dialog could not be opened (code {started:#x})."));
            }
            let chosen = show(from, title);
            CoUninitialize();
            chosen
        }
    }

    /// SAFETY: called with COM started on this thread.
    unsafe fn show(from: Option<&Path>, title: &str) -> Result<Option<PathBuf>, String> {
        let failed = |code: i32| format!("The folder dialog could not be opened (code {code:#x}).");
        let mut dialog: *mut c_void = null_mut();
        let made = CoCreateInstance(
            &CLSID_FILE_OPEN_DIALOG,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IFILE_OPEN_DIALOG,
            &mut dialog,
        );
        if made < 0 || dialog.is_null() {
            return Err(failed(made));
        }
        let table = &**(dialog as *mut *const DialogTable);
        let mut options = 0u32;
        (table.get_options)(dialog, &mut options);
        (table.set_options)(dialog, options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        let title = wide(title);
        (table.set_title)(dialog, title.as_ptr());
        if let Some(from) = from {
            let path = wide(&from.display().to_string());
            let mut item: *mut c_void = null_mut();
            if SHCreateItemFromParsingName(path.as_ptr(), null_mut(), &IID_ISHELL_ITEM, &mut item) >= 0
                && !item.is_null()
            {
                (table.set_folder)(dialog, item);
                ((**(item as *mut *const ItemTable)).release)(item);
            }
        }
        // Over the window the person pressed Browse in, so it is not hidden behind it.
        let shown = (table.show)(dialog, GetForegroundWindow());
        let answer = if shown == CANCELLED {
            Ok(None)
        } else if shown < 0 {
            Err(failed(shown))
        } else {
            let mut item: *mut c_void = null_mut();
            let got = (table.get_result)(dialog, &mut item);
            if got < 0 || item.is_null() {
                Err(failed(got))
            } else {
                let item_table = &**(item as *mut *const ItemTable);
                let mut name: *mut u16 = null_mut();
                let named = (item_table.get_display_name)(item, SIGDN_FILESYSPATH, &mut name);
                let answer = if named < 0 || name.is_null() {
                    Err(failed(named))
                } else {
                    let mut len = 0;
                    while *name.add(len) != 0 {
                        len += 1;
                    }
                    let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, len));
                    CoTaskMemFree(name.cast());
                    Ok(Some(PathBuf::from(text)))
                };
                (item_table.release)(item);
                answer
            }
        };
        (table.release)(dialog);
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_own_address_is_opened_and_no_shell_reads_it() {
        let url = "http://127.0.0.1:7571/abcDEF123/";
        let (program, args) = browser_command(url, "windows").unwrap();
        assert_eq!(
            (program.as_str(), args.as_slice()),
            ("rundll32", &["url.dll,FileProtocolHandler".to_string(), url.to_string()][..])
        );
        assert_eq!(browser_command(url, "macos").unwrap().0, "open");
        assert_eq!(browser_command(url, "linux").unwrap().0, "xdg-open");
        for bad in
            ["https://example.com/", "http://127.0.0.1:7571/a&calc", "file:///C:/x", "http://127.0.0.1:1/\"x"]
        {
            assert!(browser_command(bad, "windows").is_err(), "{bad}");
        }
    }

    #[test]
    fn only_obsidians_own_addresses_are_opened_in_obsidian() {
        for bad in [
            "obsidian://",
            "https://example.com",
            "file:///C:/x",
            "obsidian://open?path=C:\\x",
            "obsidian://new?a=b&c=d",
            "obsidian://open?path=\"x",
            "obsidian://open?path=a b",
        ] {
            assert!(open_in_obsidian(bad).unwrap_err().contains("only Obsidian's own"), "{bad}");
        }
        let address = "obsidian://open?path=C%3A%5Cmy%20shop";
        assert_eq!(address_command(address, "macos"), ("open".to_string(), vec![address.to_string()]));
        assert_eq!(address_command(address, "linux").0, "xdg-open");
    }

    /// Windows hands an address with spelt-out letters on as it is, to the program that its
    /// kind is registered for. The kind here is made up, and taken away again.
    #[cfg(windows)]
    #[test]
    fn windows_hands_an_address_on_with_its_spelt_out_letters() {
        use std::ffi::OsString;
        let kind = format!("lillignode-check-{}", std::process::id());
        let folder = std::env::temp_dir().join(&kind);
        std::fs::create_dir_all(&folder).unwrap();
        // The script host has no window, so nothing shows and nothing takes the keyboard.
        let script = folder.join("heard.js");
        std::fs::write(
            &script,
            "var f = new ActiveXObject('Scripting.FileSystemObject').CreateTextFile(WScript.ScriptFullName + '.txt'); \
             f.Write(WScript.Arguments(0)); f.Close();",
        )
        .unwrap();
        let reg = |args: &[&str]| {
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();
            crate::private::system_tool("reg.exe", &args).unwrap();
        };
        let key = format!(r"HKCU\Software\Classes\{kind}");
        let opens = format!("wscript.exe //B \"{}\" \"%1\"", script.display());
        reg(&["add", &key, "/v", "URL Protocol", "/d", "", "/f"]);
        reg(&["add", &format!(r"{key}\shell\open\command"), "/ve", "/d", &opens, "/f"]);
        let address = format!("{kind}://open?path=C%3A%5Cmy%20shop%5CA%20%26%20B.md");
        let went = start(address_command(&address, "windows"));
        let heard = folder.join("heard.js.txt");
        let until = Instant::now() + Duration::from_secs(30);
        let read = || std::fs::read_to_string(&heard).unwrap_or_default();
        while read().is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
        reg(&["delete", &key, "/f"]);
        // Windows puts a slash after the first word, as in `open/?path=`. Obsidian takes that too.
        assert_eq!((went, read().replace("open/?", "open?")), (Ok(()), address));
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A file is opened by the system's own opener, with no shell between, and a
    /// full path read back in Windows' long form is given the ordinary way.
    #[test]
    fn a_file_is_opened_by_the_systems_own_opener_with_the_path_written_plainly() {
        assert_eq!(plain_path(Path::new(r"\\?\C:\work\cart.rs")), PathBuf::from(r"C:\work\cart.rs"));
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\server\share\a.md")),
            PathBuf::from(r"\\server\share\a.md")
        );
        assert_eq!(plain_path(Path::new("/home/x/a.md")), PathBuf::from("/home/x/a.md"));
        let (program, args) = file_command(Path::new(r"\\?\C:\work\a b.md"), "windows");
        assert!(program.ends_with("explorer.exe"), "{program:?}");
        // A whole path, so no other explorer.exe found first is run.
        #[cfg(windows)]
        assert!(program.is_absolute(), "{program:?}");
        assert_eq!(args, vec![r"C:\work\a b.md".to_string()]);
        assert_eq!(
            file_command(Path::new("/w/a.md"), "macos"),
            (PathBuf::from("open"), vec!["/w/a.md".to_string()])
        );
        assert_eq!(file_command(Path::new("/w/a.md"), "linux").0, PathBuf::from("xdg-open"));
    }

    /// A web page goes to the browser chosen for web addresses, by that browser's own open command,
    /// whatever program .html files were given to; the page takes the place of %1, as one argument.
    /// Windows only: these are Windows' own open commands, and their paths are whole only there.
    #[cfg(windows)]
    #[test]
    fn a_web_page_opens_in_the_chosen_browser_by_its_own_command() {
        assert!(is_web_page(Path::new(r"C:\w\report.HTML")) && is_web_page(Path::new("a.htm")));
        assert!(!is_web_page(Path::new("a.md")) && !is_web_page(Path::new("html")));
        let page = r"C:\work\a b\report.html";
        let chrome = r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --single-argument %1"#;
        let edge = r#""C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" --single-argument %1"#;
        let firefox = r#""C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1""#;
        assert_eq!(
            browser_open_command(chrome, page),
            Some((
                PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
                vec!["--single-argument".to_string(), page.to_string()]
            ))
        );
        assert_eq!(browser_open_command(edge, page).unwrap().1, ["--single-argument", page]);
        assert_eq!(browser_open_command(firefox, page).unwrap().1, ["-osint", "-url", page]);
        // Chrome and Edge take all after --single-argument for the page, quotes and all: a name
        // with a space goes with none. Another browser's is quoted as any argument is.
        let line = |open: &str| {
            let (program, args) = browser_open_command(open, page).unwrap();
            let mut command = Command::new(program);
            give(&mut command, &args);
            format!("{command:?}")
        };
        assert!(line(chrome).ends_with(&format!("--single-argument\" {page}")), "{}", line(chrome));
        assert!(line(firefox).ends_with(&format!("{page:?}")), "{}", line(firefox));
        // No %1: the page goes last. Another %word is left out, never passed on.
        assert_eq!(browser_open_command(r#""C:\b\b.exe" %*"#, page).unwrap().1, [page]);
        // Not a whole path to a program: not run.
        assert_eq!(browser_open_command("browser.exe %1", page), None);
        assert_eq!(browser_open_command("", page), None);
    }

    #[test]
    fn the_folder_dialog_is_the_systems_own_and_a_folder_is_put_in_only_when_safe() {
        let mac = folder_dialog_commands("macos", Some(Path::new("/srv/work")), TITLE_PROJECT_FOLDER);
        assert_eq!(mac[0].0, "osascript");
        assert!(mac[0].1[1].contains("choose folder") && mac[0].1[1].contains("POSIX file \"/srv/work\""));
        let odd = folder_dialog_commands(
            "macos",
            Some(Path::new("/tmp/a\" & do shell script \"x")),
            TITLE_PROJECT_FOLDER,
        );
        assert!(!odd[0].1[1].contains("do shell script"), "{:?}", odd[0].1);
        let linux = folder_dialog_commands("linux", Some(Path::new("/srv/work")), TITLE_PROJECT_FOLDER);
        assert_eq!((linux[0].0.as_str(), linux[1].0.as_str()), ("zenity", "kdialog"));
        assert!(linux[0].1.contains(&"--directory".to_string()));
        assert!(
            folder_dialog_commands("windows", None, TITLE_PROJECT_FOLDER).is_empty(),
            "Windows calls no other program"
        );
        // The title is the one asked for, on each system that shows one.
        let titled = folder_dialog_commands("linux", None, TITLE_PROJECTS_HOME);
        assert!(titled[0].1.contains(&format!("--title={TITLE_PROJECTS_HOME}")), "{titled:?}");
        let mac = folder_dialog_commands("macos", None, TITLE_PROJECT_FOLDER);
        assert!(mac[0].1[1].contains(&format!("with prompt \"{TITLE_PROJECT_FOLDER}\"")), "{mac:?}");
        let quoted = folder_dialog_commands("macos", None, "a\" & do shell script \"x");
        assert!(!quoted[0].1[1].contains("\" & do"), "{quoted:?}");
        for title in [TITLE_PROJECTS_HOME, TITLE_PROJECT_FOLDER] {
            assert!(!title.contains("crew"), "{title}");
        }
    }

    /// A dialog that never appears is not waited on past the limit.
    #[test]
    fn a_dialog_never_shown_is_given_up_on_and_one_shown_is_waited_for() {
        let (_keep, rx) = std::sync::mpsc::channel::<u8>();
        let began = Instant::now();
        let waited = wait_for_shown(&rx, || false, Duration::from_millis(200), Duration::from_millis(10));
        assert_eq!(waited, Waited::NotShown);
        assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());

        // Shown at once, answered later than the limit: the answer is waited for.
        let (tx, rx) = std::sync::mpsc::channel::<u8>();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            let _ = tx.send(7);
        });
        let waited = wait_for_shown(&rx, || true, Duration::from_millis(100), Duration::from_millis(10));
        assert_eq!(waited, Waited::Answer(7));

        let (tx, rx) = std::sync::mpsc::channel::<u8>();
        drop(tx);
        assert_eq!(
            wait_for_shown(&rx, || true, Duration::from_secs(1), Duration::from_millis(10)),
            Waited::Gone
        );
    }
}
