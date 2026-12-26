//! The door between a window and the background host (`host.rs`): a named
//! pipe for this account only on Windows, a socket in a folder only this
//! account can open on macOS and Linux. Neither is a network connection.
//!
//! Each end asks the system which process is at the other end and goes on
//! only if it runs the same Lillignode file as itself (`runs_this_file`), so
//! a program that has read `host.json` and speaks the host's lines is sent
//! nothing. The host also locks its own process against the account's other
//! programs (`lock_this_process`).
//!
//! What this does not close: a program running as you can start Lillignode
//! itself and type to it, change a Lillignode file it may write to, or reach
//! into a window, which is not locked. On Linux a locked process keeps its
//! file from being read, so there a program of this account that locks
//! itself the same way cannot be told from the host (`Runs::Locked`).

use std::io::{Read, Write};
use std::time::Instant;

/// At most this many connections at once: the attached window, and others
/// being let in or turned away.
const MOST: usize = 8;

/// What the process at the other end runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// The same file as this process.
    ThisFile,
    /// Another file.
    Other,
    /// A process of this account that keeps its file from being read, as
    /// the host does on Linux once it is locked. Never said elsewhere.
    Locked,
    /// The system would not say.
    Unknown,
}

/// One connection. Its clones are the same connection, and closing one
/// closes it for all of them, whatever each is waiting for.
#[derive(Clone)]
pub struct Conn(imp::Link);

impl Conn {
    /// The window's side: goes to the door `name`.
    pub fn connect(name: &str) -> std::io::Result<Conn> {
        imp::connect(name).map(Conn)
    }

    /// What the process at the other end runs.
    pub fn other_end(&self) -> Runs {
        self.0.peer().map_or(Runs::Unknown, runs_this_file)
    }

    /// Reads give up at `at`, or wait as long as it takes.
    pub fn read_until(&self, at: Option<Instant>) {
        self.0.read_until(at);
    }

    /// Ends the connection, for every clone of it, at once.
    pub fn close(&self) {
        self.0.close();
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The host's side: the door, held open.
pub struct Door {
    name: String,
    held: imp::Held,
}

impl Door {
    /// Opens a door with a new random name. It fails if another program has
    /// any part of that name.
    pub fn open(state: &std::path::Path) -> Result<Door, String> {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let (name, held) = imp::open(state, &id)?;
        Ok(Door { name, held })
    }

    /// The door's name, as `host.json` gives it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Answers each connection with `each`, in a thread of its own, until
    /// the program ends. The connection is closed when `each` returns.
    pub fn answer(&self, each: impl Fn(Conn) + Send + Sync + 'static) -> Result<(), String> {
        imp::answer(&self.held, std::sync::Arc::new(move |link| each(Conn(link))))
            .map_err(|e| format!("the host's door could not be answered ({e})"))
    }
}

/// Whether the process `pid` runs the same file as this one: the file
/// itself, as the system knows it, not its name or place.
pub fn runs_this_file(pid: u32) -> Runs {
    if pid == std::process::id() {
        return Runs::ThisFile;
    }
    imp::runs_this_file(pid)
}

/// Whether this process can be told from others by its file. Read at the
/// start, before anything could be put in the file's place. Where it cannot,
/// the door is not used.
pub fn know_this_file() -> Result<(), String> {
    if imp::own_file().is_some() {
        Ok(())
    } else {
        Err("Lillignode could not tell its own program file (it may have been moved or replaced while running)"
            .into())
    }
}

/// Locks this process against other programs of the same account: they may
/// see it and end it, not read or write its memory or take what it holds
/// open. On macOS the system does this only for signed programs, so nothing
/// is done there.
pub fn lock_this_process() -> Result<(), String> {
    imp::lock_this_process()
}

#[cfg(windows)]
mod imp {
    use super::{Runs, MOST};
    use crate::seat_key::{instance, own_sid, security, wide};
    use std::sync::{Arc, Mutex, OnceLock, RwLock};
    use std::time::{Duration, Instant};
    use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessImageFileMapping};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_BUSY,
        ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE,
        INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::{
        SetKernelObjectSecurity, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_EXECUTE, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        READ_CONTROL, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, SYNCHRONIZE,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, DisconnectNamedPipe, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, GetCurrentProcess, OpenProcess, SetEvent, WaitForMultipleObjects, INFINITE,
        PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

    /// How long a window waits for a place at the door.
    const CONNECT_WITHIN: Duration = Duration::from_secs(2);

    const PREFIX: &str = r"\\.\pipe\lillignode-door-";

    pub type Link = Arc<End>;

    /// One end of a connection. Handles are kept as numbers: a handle is
    /// not Send. Each use holds `pipe` for reading, so closing waits for
    /// what `closing` has told to stop.
    pub struct End {
        pipe: RwLock<Option<isize>>,
        closing: isize,
        read_until: Mutex<Option<Instant>>,
        /// The host's end is used again for the next window, so it is let
        /// go of, not closed.
        hosts: bool,
    }

    impl End {
        fn new(pipe: HANDLE, hosts: bool) -> std::io::Result<Link> {
            let closing = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
            if closing.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            Ok(Arc::new(End {
                pipe: RwLock::new(Some(pipe as isize)),
                closing: closing as isize,
                read_until: Mutex::new(None),
                hosts,
            }))
        }

        pub fn peer(&self) -> Option<u32> {
            let pipe = self.pipe.read().unwrap_or_else(|p| p.into_inner());
            let h = (*pipe)? as HANDLE;
            let mut pid = 0u32;
            let ok = unsafe {
                if self.hosts {
                    GetNamedPipeClientProcessId(h, &mut pid)
                } else {
                    GetNamedPipeServerProcessId(h, &mut pid)
                }
            };
            (ok != 0 && pid != 0).then_some(pid)
        }

        pub fn read_until(&self, at: Option<Instant>) {
            *self.read_until.lock().unwrap_or_else(|p| p.into_inner()) = at;
        }

        pub fn close(&self) {
            unsafe { SetEvent(self.closing as HANDLE) };
            if let Some(h) = self.pipe.write().unwrap_or_else(|p| p.into_inner()).take() {
                unsafe {
                    if self.hosts {
                        DisconnectNamedPipe(h as HANDLE);
                    } else {
                        CloseHandle(h as HANDLE);
                    }
                }
            }
        }

        pub fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
            let until = *self.read_until.lock().unwrap_or_else(|p| p.into_inner());
            let room = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            let got = self.transfer(until, |h, o| unsafe {
                ReadFile(h, buf.as_mut_ptr(), room, std::ptr::null_mut(), o)
            });
            match got {
                // The other end has gone.
                Err(e)
                    if [ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED]
                        .iter()
                        .any(|c| e.raw_os_error() == Some(*c as i32)) =>
                {
                    Ok(0)
                }
                other => other,
            }
        }

        pub fn write(&self, buf: &[u8]) -> std::io::Result<usize> {
            let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            self.transfer(None, |h, o| unsafe { WriteFile(h, buf.as_ptr(), len, std::ptr::null_mut(), o) })
        }

        /// One read or write, waited for until it is done, `until` passes or
        /// the connection is closed here.
        fn transfer(
            &self,
            until: Option<Instant>,
            start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32,
        ) -> std::io::Result<usize> {
            let pipe = self.pipe.read().unwrap_or_else(|p| p.into_inner());
            let h = pipe.ok_or(std::io::ErrorKind::NotConnected)? as HANDLE;
            waited(h, Some(self.closing as HANDLE), until, start)
        }
    }

    impl Drop for End {
        fn drop(&mut self) {
            self.close();
            unsafe { CloseHandle(self.closing as HANDLE) };
        }
    }

    /// Starts one call on a pipe and waits for its end. The call's buffers
    /// are the caller's, so it never returns while the call still runs.
    fn waited(
        h: HANDLE,
        closing: Option<HANDLE>,
        until: Option<Instant>,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32,
    ) -> std::io::Result<usize> {
        unsafe {
            let done = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if done.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let mut o: OVERLAPPED = std::mem::zeroed();
            o.hEvent = done;
            let result = if start(h, &mut o) == 0 && GetLastError() != ERROR_IO_PENDING {
                Err(std::io::Error::last_os_error())
            } else {
                let on = [done, closing.unwrap_or(done)];
                let count = if closing.is_some() { 2 } else { 1 };
                let wait = until.map_or(INFINITE, |t| {
                    let left = t.saturating_duration_since(Instant::now()).as_millis();
                    u32::try_from(left).unwrap_or(INFINITE - 1)
                });
                if WaitForMultipleObjects(count, on.as_ptr(), 0, wait) != WAIT_OBJECT_0 {
                    CancelIoEx(h, &o);
                }
                let mut n = 0u32;
                if GetOverlappedResult(h, &o, &mut n, 1) == 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(n as usize)
                }
            };
            CloseHandle(done);
            result
        }
    }

    /// The door's instances, all made before its name is told to anyone.
    pub struct Held(Vec<isize>);

    pub fn open(_: &std::path::Path, id: &str) -> Result<(String, Held), String> {
        let name = format!("{PREFIX}{id}");
        Ok((name.clone(), take(&name)?))
    }

    /// Every instance the name may ever have. A program that had the name
    /// first, or took one in between, leaves one too few, and this fails.
    pub fn take(name: &str) -> Result<Held, String> {
        let sid = own_sid().ok_or("the host's door was not opened: this account could not be read")?;
        let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
        let name = wide(name);
        let mut held = Vec::new();
        for i in 0..MOST {
            let first = if i == 0 { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
            match instance(&name, &sddl, first | FILE_FLAG_OVERLAPPED, MOST as u32, 64 * 1024) {
                Ok(h) => held.push(h as isize),
                Err(why) => {
                    held.iter().for_each(|h| unsafe {
                        CloseHandle(*h as HANDLE);
                    });
                    return Err(format!(
                        "another program may have taken the host's door, so it was not used: {why}"
                    ));
                }
            }
        }
        Ok(Held(held))
    }

    pub fn answer(held: &Held, each: Arc<dyn Fn(Link) + Send + Sync>) -> std::io::Result<()> {
        for &pipe in &held.0 {
            let each = each.clone();
            std::thread::spawn(move || loop {
                let came = waited(pipe as HANDLE, None, None, |h, o| unsafe { ConnectNamedPipe(h, o) });
                let here = match &came {
                    Ok(_) => true,
                    Err(e) => e.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32),
                };
                match End::new(pipe as HANDLE, true) {
                    Ok(end) if here => {
                        each(end.clone());
                        end.close();
                    }
                    // It came and went, or could not be taken: ready for the next.
                    _ => {
                        unsafe { DisconnectNamedPipe(pipe as HANDLE) };
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            });
        }
        Ok(())
    }

    pub fn connect(name: &str) -> std::io::Result<Link> {
        if !name.starts_with(PREFIX) {
            return Err(std::io::Error::other("not the background host's door"));
        }
        let wname = wide(name);
        let end = Instant::now() + CONNECT_WITHIN;
        loop {
            // The host may learn who this is, never act as it.
            let h = unsafe {
                CreateFileW(
                    wname.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    std::ptr::null_mut(),
                )
            };
            if h != INVALID_HANDLE_VALUE {
                return End::new(h, false);
            }
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_PIPE_BUSY as i32) || Instant::now() >= end {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// This program's own file, held open, once the system has agreed that
    /// it is what this process runs.
    pub fn own_file() -> Option<isize> {
        static OWN: OnceLock<Option<isize>> = OnceLock::new();
        *OWN.get_or_init(|| {
            let me = std::env::current_exe().ok()?;
            let path = wide(me.to_str()?);
            let file = unsafe {
                CreateFileW(
                    path.as_ptr(),
                    FILE_EXECUTE | FILE_READ_ATTRIBUTES | READ_CONTROL | SYNCHRONIZE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            (file != INVALID_HANDLE_VALUE && is_image(unsafe { GetCurrentProcess() }, file))
                .then_some(file as isize)
        })
    }

    /// Whether `process` runs `file`: the system compares the file with the
    /// program it loaded, so a name or folder changed since does not matter.
    fn is_image(process: HANDLE, file: HANDLE) -> bool {
        let mut file = file;
        let status = unsafe {
            NtQueryInformationProcess(
                process,
                ProcessImageFileMapping,
                (&mut file as *mut HANDLE).cast(),
                std::mem::size_of::<HANDLE>() as u32,
                std::ptr::null_mut(),
            )
        };
        status == 0
    }

    pub fn runs_this_file(pid: u32) -> Runs {
        let Some(own) = own_file() else { return Runs::Unknown };
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
            if process.is_null() {
                return Runs::Unknown;
            }
            let same = is_image(process, own as HANDLE);
            CloseHandle(process);
            if same {
                Runs::ThisFile
            } else {
                Runs::Other
            }
        }
    }

    pub fn lock_this_process() -> Result<(), String> {
        let sid = own_sid().ok_or("this account could not be read")?;
        // Enough to see it, wait for it and end it. The owner of a process may
        // otherwise always change its list: the entry for OW takes that away.
        let may = PROCESS_QUERY_INFORMATION
            | PROCESS_QUERY_LIMITED_INFORMATION
            | PROCESS_TERMINATE
            | SYNCHRONIZE
            | READ_CONTROL;
        let list = wide(&format!("D:P(A;;{may:#x};;;{sid})(A;;{READ_CONTROL:#x};;;OW)(A;;GA;;;SY)"));
        let sd = security(&list).ok_or("its security list could not be made")?;
        let (ok, e) = unsafe {
            let ok = SetKernelObjectSecurity(
                GetCurrentProcess(),
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                sd,
            );
            let e = GetLastError();
            LocalFree(sd);
            (ok, e)
        };
        if ok == 0 {
            return Err(format!("Windows refused (error {e})"));
        }
        Ok(())
    }
}

#[cfg(unix)]
mod imp {
    use super::{Runs, MOST};
    use std::io::{Read, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    /// A socket's path has a small limit: 104 bytes on macOS, its end
    /// included.
    const PATH_MOST: usize = 100;

    pub type Link = Arc<End>;

    pub struct End {
        stream: UnixStream,
        read_until: Mutex<Option<Instant>>,
    }

    impl End {
        fn new(stream: UnixStream) -> Link {
            Arc::new(End { stream, read_until: Mutex::new(None) })
        }

        pub fn peer(&self) -> Option<u32> {
            crate::seat_key::peer(&self.stream)
        }

        pub fn read_until(&self, at: Option<Instant>) {
            *self.read_until.lock().unwrap_or_else(|p| p.into_inner()) = at;
            if at.is_none() {
                let _ = self.stream.set_read_timeout(None);
            }
        }

        /// For every clone, as this ends the socket itself, not a handle to it.
        pub fn close(&self) {
            let _ = self.stream.shutdown(std::net::Shutdown::Both);
        }

        pub fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
            let until = *self.read_until.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(t) = until {
                // Refused once the other end has gone (macOS): what it sent is still read.
                let left = t.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
                let _ = self.stream.set_read_timeout(Some(left));
            }
            match (&self.stream).read(buf) {
                // The other end has gone, without reading all it was sent.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => Ok(0),
                other => other,
            }
        }

        pub fn write(&self, buf: &[u8]) -> std::io::Result<usize> {
            (&self.stream).write(buf)
        }
    }

    pub struct Held {
        listener: UnixListener,
        path: PathBuf,
    }

    /// The socket goes when the host does, and its folder with it.
    impl Drop for Held {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
            if let Some(folder) = self.path.parent() {
                let _ = std::fs::remove_dir(folder);
            }
        }
    }

    /// Sockets left beside the workspace by hosts that were ended outright:
    /// those nothing answers at are taken away.
    fn clear_left(state: &Path) {
        for entry in std::fs::read_dir(state).into_iter().flatten().flatten() {
            let socket = entry.path().join("d");
            let left = entry.file_name().to_string_lossy().starts_with("lg-door-")
                && UnixStream::connect(&socket)
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused);
            if left {
                let _ = std::fs::remove_file(&socket);
                let _ = std::fs::remove_dir(entry.path());
            }
        }
    }

    pub fn open(state: &Path, id: &str) -> Result<(String, Held), String> {
        clear_left(state);
        // Beside the workspace where the path is short enough: a system may
        // clear its temporary folder while a host runs for days.
        let name = format!("lg-door-{}", &id[..16]);
        let near = std::path::absolute(state).unwrap_or_else(|_| state.to_path_buf()).join(&name);
        let folder = if near.join("d").as_os_str().len() <= PATH_MOST {
            near
        } else {
            std::env::temp_dir().join(&name)
        };
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&folder)
            .map_err(|e| format!("the host's door has no folder ({e})"))?;
        let meta = std::fs::symlink_metadata(&folder).map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.mode() & 0o077 != 0 || meta.uid() != unsafe { libc::getuid() } {
            return Err(
                "the folder of the host's door is not this account's alone, so it was not used".into()
            );
        }
        let path = folder.join("d");
        let listener =
            UnixListener::bind(&path).map_err(|e| format!("the host's door could not be opened ({e})"))?;
        Ok((path.display().to_string(), Held { listener, path }))
    }

    pub fn answer(held: &Held, each: Arc<dyn Fn(Link) + Send + Sync>) -> std::io::Result<()> {
        let listener = held.listener.try_clone()?;
        std::thread::spawn(move || {
            let here = Arc::new(AtomicUsize::new(0));
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                // Past the most, a new one is closed at once.
                if here.load(Ordering::SeqCst) >= MOST {
                    continue;
                }
                here.fetch_add(1, Ordering::SeqCst);
                let (each, place) = (each.clone(), here.clone());
                let started = std::thread::Builder::new().spawn(move || {
                    let end = End::new(stream);
                    each(end.clone());
                    end.close();
                    place.fetch_sub(1, Ordering::SeqCst);
                });
                if started.is_err() {
                    here.fetch_sub(1, Ordering::SeqCst);
                }
            }
        });
        Ok(())
    }

    pub fn connect(name: &str) -> std::io::Result<Link> {
        UnixStream::connect(name).map(End::new)
    }

    /// Device and number of this program's own file, read once.
    pub fn own_file() -> Option<(u64, u64)> {
        static OWN: OnceLock<Option<(u64, u64)>> = OnceLock::new();
        *OWN.get_or_init(|| file_of(std::process::id()).ok())
    }

    #[cfg(target_os = "linux")]
    fn file_of(pid: u32) -> std::io::Result<(u64, u64)> {
        std::fs::metadata(format!("/proc/{pid}/exe")).map(|m| (m.dev(), m.ino()))
    }

    #[cfg(target_os = "macos")]
    fn file_of(pid: u32) -> std::io::Result<(u64, u64)> {
        let path = crate::host::image_of(pid).ok_or_else(std::io::Error::last_os_error)?;
        std::fs::metadata(path).map(|m| (m.dev(), m.ino()))
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn file_of(_: u32) -> std::io::Result<(u64, u64)> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    pub fn runs_this_file(pid: u32) -> Runs {
        match (own_file(), file_of(pid)) {
            (Some(own), Ok(other)) if own == other => Runs::ThisFile,
            (Some(_), Ok(_)) => Runs::Other,
            (Some(_), Err(e))
                if cfg!(target_os = "linux") && e.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                Runs::Locked
            }
            _ => Runs::Unknown,
        }
    }

    /// Not dumpable: no other program of this account may attach to it, read
    /// its memory or its open files, and it leaves no core file. Programs it
    /// starts are not changed by this.
    #[cfg(target_os = "linux")]
    pub fn lock_this_process() -> Result<(), String> {
        let no: libc::c_ulong = 0;
        if unsafe { libc::prctl(libc::PR_SET_DUMPABLE, no, no, no, no) } != 0 {
            return Err(format!("the system refused ({})", std::io::Error::last_os_error()));
        }
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn lock_this_process() -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    /// A folder beside this test's own program, so a file there can be a
    /// second name for it.
    pub fn beside(name: &str) -> PathBuf {
        let me = std::env::current_exe().unwrap();
        let dir = me.parent().unwrap().join(format!("lg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Another program, for the checks: the same bytes in a file of its own.
    pub fn copy_into(dir: &Path) -> PathBuf {
        let me = std::env::current_exe().unwrap();
        let copy = dir.join(me.file_name().unwrap());
        std::fs::copy(&me, &copy).unwrap();
        copy
    }

    /// Runs one helper test of `program` as a process of its own.
    pub fn run(program: &Path, helper: &str, dir: &Path) -> Child {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let started = Command::new(program)
                .args([helper, "--exact"])
                .env("LG_TEST_HELPER_DIR", dir)
                .stdout(Stdio::null())
                .spawn();
            match started {
                Ok(child) => return child,
                // On Linux a file just written may still count as being written.
                Err(e) if Instant::now() >= end => panic!("{} did not start: {e}", program.display()),
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    pub fn wait_for(file: &Path) -> String {
        let end = Instant::now() + Duration::from_secs(20);
        while !file.exists() {
            assert!(Instant::now() < end, "{} was not written", file.display());
            std::thread::sleep(Duration::from_millis(20));
        }
        std::fs::read_to_string(file).unwrap()
    }

    /// Written whole before it has its name.
    pub fn put(file: &Path, text: &str) {
        let part = file.with_extension("part");
        std::fs::write(&part, text).unwrap();
        std::fs::rename(part, file).unwrap();
    }

    pub fn stop(mut child: Child) {
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn waiting_helper() {
        let Ok(dir) = std::env::var("LG_TEST_HELPER_DIR") else { return };
        if Path::new(&dir).join("lock").exists() {
            lock_this_process().unwrap();
        }
        put(&Path::new(&dir).join(format!("up-{}", std::process::id())), "");
        std::thread::sleep(Duration::from_secs(60));
    }

    fn waiting(program: &Path, dir: &Path) -> Child {
        let child = run(program, "door::tests::waiting_helper", dir);
        wait_for(&dir.join(format!("up-{}", child.id())));
        child
    }

    /// The same file is known by the file itself. A copy is another file,
    /// and stays one when this file is put where the copy was started from.
    #[test]
    fn a_process_is_known_by_its_file_not_its_name() {
        let dir = beside("file");
        let me = std::env::current_exe().unwrap();
        know_this_file().unwrap();
        let same = waiting(&me, &dir);
        let second_name = dir.join("second-name.exe");
        std::fs::hard_link(&me, &second_name).unwrap();
        let linked = waiting(&second_name, &dir);
        let place = dir.join("place");
        std::fs::create_dir(&place).unwrap();
        let copy = copy_into(&place);
        let other = waiting(&copy, &dir);
        let before = runs_this_file(other.id());
        std::fs::rename(&place, dir.join("moved")).unwrap();
        std::fs::create_dir(&place).unwrap();
        std::fs::hard_link(&me, &copy).unwrap();
        let after = runs_this_file(other.id());
        let found = (runs_this_file(same.id()), runs_this_file(linked.id()), before, after);
        [same, linked, other].into_iter().for_each(stop);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(found, (Runs::ThisFile, Runs::ThisFile, Runs::Other, Runs::Other));
    }

    /// Closing one clone ends a read another clone waits in, and the other
    /// end learns of it.
    #[test]
    fn closing_one_clone_ends_the_connection_for_all() {
        let dir = beside("close");
        let door = Door::open(&dir).unwrap();
        let (tx, ended) = std::sync::mpsc::channel();
        door.answer(move |mut conn| {
            let got = conn.read(&mut [0u8; 8]);
            let _ = tx.send(got.unwrap_or(0));
        })
        .unwrap();
        let window = Conn::connect(door.name()).unwrap();
        assert_eq!(window.other_end(), Runs::ThisFile);
        let mut reader = window.clone();
        let reading = std::thread::spawn(move || reader.read(&mut [0u8; 8]).unwrap_or(0));
        std::thread::sleep(Duration::from_millis(100));
        window.close();
        assert_eq!(ended.recv_timeout(Duration::from_secs(5)), Ok(0), "the host's end is told");
        assert_eq!(reading.join().unwrap(), 0, "the waiting read ends");
        drop(door);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The door is refused when another program has its name, and once it is
    /// open no other program can add itself to it.
    #[cfg(windows)]
    #[test]
    fn a_name_another_program_has_is_not_used() {
        let name = format!(r"\\.\pipe\lillignode-door-test-{}", std::process::id());
        let held = imp::take(&name).unwrap();
        assert!(imp::take(&name).is_err(), "the name is taken");
        let sid = crate::seat_key::own_sid().unwrap();
        let sddl = crate::seat_key::wide(&format!("D:P(A;;GA;;;{sid})"));
        let more = crate::seat_key::instance(&crate::seat_key::wide(&name), &sddl, 0, MOST as u32, 512);
        assert!(more.is_err(), "no instance is left to take");
        drop(held);
    }

    /// Puts down this process's debug privilege. An administrator who has it
    /// on may open any process whatever its list says, and the machines that
    /// run these checks have it on.
    #[cfg(windows)]
    fn without_debug_privilege() {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::Security::{
            AdjustTokenPrivileges, LookupPrivilegeValueW, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        let none = std::ptr::null_mut();
        unsafe {
            // All zero: one privilege, with no attribute, is one that is off.
            let mut off: TOKEN_PRIVILEGES = std::mem::zeroed();
            off.PrivilegeCount = 1;
            let name = crate::seat_key::wide("SeDebugPrivilege");
            assert_ne!(
                LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut off.Privileges[0].Luid),
                0
            );
            let mut token = std::ptr::null_mut();
            assert_ne!(OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token), 0);
            assert_ne!(AdjustTokenPrivileges(token, 0, &off, 0, none, std::ptr::null_mut()), 0);
            CloseHandle(token);
        }
    }

    /// An end that goes without reading what it was sent is read as the end
    /// of the connection, on every system, not as an error.
    #[test]
    fn an_end_gone_with_words_unread_is_the_end() {
        let dir = beside("unread");
        let door = Door::open(&dir).unwrap();
        door.answer(|_conn| std::thread::sleep(std::time::Duration::from_millis(300))).unwrap();
        let mut window = Conn::connect(door.name()).unwrap();
        window.write_all(b"not read\n").unwrap();
        window.read_until(Some(Instant::now() + std::time::Duration::from_secs(10)));
        let got = window.read(&mut [0u8; 8]).map_err(|e| e.to_string());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(got, Ok(0));
    }

    /// A locked process can be seen and told by its file where the system
    /// allows, and not reached into.
    #[cfg(windows)]
    #[test]
    fn a_locked_process_cannot_be_reached_into() {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_CREATE_THREAD, PROCESS_DUP_HANDLE, PROCESS_VM_READ, PROCESS_VM_WRITE,
        };
        const WRITE_DAC: u32 = 0x0004_0000;
        let opens = |pid: u32, right: u32| unsafe {
            let h = OpenProcess(right, 0, pid);
            !h.is_null() && CloseHandle(h) != 0
        };
        without_debug_privilege();
        let dir = beside("lock");
        let me = std::env::current_exe().unwrap();
        let open = waiting(&me, &dir);
        std::fs::write(dir.join("lock"), "").unwrap();
        let locked = waiting(&me, &dir);
        let rights =
            [PROCESS_VM_READ, PROCESS_VM_WRITE, PROCESS_DUP_HANDLE, PROCESS_CREATE_THREAD, WRITE_DAC];
        let before = rights.map(|r| opens(open.id(), r));
        let after = rights.map(|r| opens(locked.id(), r));
        let known = runs_this_file(locked.id());
        [open, locked].into_iter().for_each(stop);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(before, [true; 5], "unlocked, each is given");
        assert_eq!(after, [false; 5], "locked, none is");
        assert_eq!(known, Runs::ThisFile);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_locked_process_cannot_be_reached_into() {
        if unsafe { libc::getuid() } == 0 {
            return; // root may read any process
        }
        let dir = beside("lock");
        let me = std::env::current_exe().unwrap();
        let reads = |pid: u32| std::fs::read(format!("/proc/{pid}/environ")).is_ok();
        let open = waiting(&me, &dir);
        std::fs::write(dir.join("lock"), "").unwrap();
        let locked = waiting(&me, &dir);
        let found = (reads(open.id()), reads(locked.id()), runs_this_file(locked.id()));
        [open, locked].into_iter().for_each(stop);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(found, (true, false, Runs::Locked));
    }
}
