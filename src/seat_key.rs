//! How a seat's key reaches its connector without being written where
//! another program can read it.
//!
//! Lillignode opens one private pipe for the run (a named pipe for this
//! account on Windows; a socket in a folder only this account can open on
//! Linux and macOS). Each agent's launch gets a ticket, and the pipe's name
//! and the ticket go in a private file the connector is pointed at. It asks
//! for its key with the ticket; Lillignode answers only a process that is
//! that agent's own process or was started from inside it. The key is then
//! held in the connector's memory, and a proposal carries a proof made with
//! it (`proof`), never the key itself.
//!
//! What this does not close: a program running as you can still drive the
//! agent itself, or read the connector's memory. The seat guards against
//! mistakes, not against your own account.

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::sync::{Arc, Mutex};

/// The longest a ticket or key may be on the wire.
const MOST: u64 = 128;
/// How long an asker has to send its ticket before it is let go.
const WAIT: std::time::Duration = std::time::Duration::from_secs(5);
/// How far up from the asker the agent's process is looked for.
const MOST_STEPS: usize = 64;

/// What the background host answers when a seat's ticket is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostTicket {
    /// The pipe, the ticket and the launch mark. For a seat already running
    /// and free, its own: the start then gives that agent back. `asks`: the
    /// host will tell the window when the seat's connector asks for its key,
    /// so the window may wait on that ask. It is false for an agent given
    /// back, whose connector asked when it first started, and from a host
    /// older than the tell.
    Given { pipe: String, ticket: String, mark: String, asks: bool },
    /// The host gives no keys: one from an older Lillignode (None), or its
    /// desk could not open (why).
    NoTies(Option<String>),
    /// The seat is running and held by this window: a second launch of it
    /// gets no key.
    StillRunning,
}

/// The holder of a seat's key on a proposal's proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proven {
    /// Made with the seat's key for its launch with this mark.
    Mark(String),
    /// Not made with it.
    No,
    /// That proposal was proven before: this is a copy.
    Seen,
}

/// One launch's key, and the agent process it is for once started.
struct Ticket {
    seat: String,
    key: String,
    /// The agent's process id and when that process started.
    agent: Option<(u32, u64)>,
}

/// The desk's book: each ticket, and the seats whose connector asked with
/// a known ticket, each with whether it was refused, not yet taken.
#[derive(Default)]
struct Book {
    tickets: HashMap<String, Ticket>,
    asks: Vec<(String, bool)>,
}

type Tickets = Arc<Mutex<Book>>;

/// At most this many asks wait to be taken; older ones are let go.
const MOST_ASKS: usize = 16;

/// The run's private pipe and the tickets it answers.
pub struct KeyDesk {
    name: String,
    tickets: Tickets,
    #[cfg(unix)]
    folder: std::path::PathBuf,
}

impl KeyDesk {
    /// Opens the run's pipe, private to this account, and answers on it
    /// until the program ends.
    pub fn open() -> Result<KeyDesk, String> {
        let tickets: Tickets = Arc::default();
        let id = uuid::Uuid::new_v4().simple().to_string();
        let desk = imp::open(&id, tickets.clone())?;
        Ok(desk)
    }

    /// The pipe's name, as the connector is given it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A new ticket for one launch of `seat`, with its key. It answers
    /// nothing until the agent is started and `bind` names its process.
    pub fn issue(&self, seat: &str, key: &str) -> String {
        let ticket = uuid::Uuid::new_v4().simple().to_string();
        let t = Ticket { seat: seat.to_string(), key: key.to_string(), agent: None };
        self.tickets.lock().unwrap().tickets.insert(ticket.clone(), t);
        ticket
    }

    /// Seats whose connector asked with its ticket, so their program started
    /// it, each once since this was last asked, with whether it was refused
    /// (it did not run inside its agent, or the agent's process was not known).
    pub fn take_asks(&self) -> Vec<(String, bool)> {
        std::mem::take(&mut self.tickets.lock().unwrap().asks)
    }

    /// The agent's process for a ticket. A process whose start cannot be
    /// read is not bound, and its ticket then answers no one.
    pub fn bind(&self, ticket: &str, pid: u32) {
        let Some(start) = imp::started(pid) else { return };
        if let Some(t) = self.tickets.lock().unwrap().tickets.get_mut(ticket) {
            t.agent = Some((pid, start));
        }
    }

    /// The ticket answers no one from now on.
    pub fn forget(&self, ticket: &str) {
        self.tickets.lock().unwrap().tickets.remove(ticket);
    }
}

#[cfg(unix)]
impl Drop for KeyDesk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The key for `ticket`, for the process `asker` (its id and start, read
/// when it connected): Some only when that process is the agent's own or
/// was started from inside it.
/// Each ask with a known ticket has its seat noted, given or refused: a
/// refusal is said where the person looks, not only in the agent's own
/// log, and a seat whose connector asked waits on it no longer. An asker
/// inside another agent is not noted: agents in one folder share their
/// connector's settings, and each tries its folder's tickets for its own.
fn answer(tickets: &Tickets, ticket: &str, asker: Option<(u32, u64)>) -> Option<String> {
    let (seat, key, agent, others) = {
        let book = tickets.lock().unwrap();
        let t = book.tickets.get(ticket)?;
        let others: Vec<_> = book.tickets.values().filter_map(|t| t.agent).collect();
        (t.seat.clone(), t.key.clone(), t.agent, others)
    };
    let inside = |(agent, agent_start)| {
        asker.is_some_and(|asker| within(asker, agent, agent_start, imp::started, imp::parent))
    };
    let given = agent.is_some_and(inside);
    if !given && others.into_iter().any(inside) {
        return None;
    }
    let mut book = tickets.lock().unwrap();
    let ask = (seat, !given);
    if !book.asks.contains(&ask) {
        book.asks.push(ask);
    }
    let over = book.asks.len().saturating_sub(MOST_ASKS);
    book.asks.drain(..over);
    given.then_some(key)
}

/// The asking process as it connected: its id and when it started.
fn asker_at_connect(pid: Option<u32>) -> Option<(u32, u64)> {
    pid.and_then(|p| Some((p, imp::started(p)?)))
}

/// Whether `asker` (an id, and the start read when it connected) is `agent`
/// (started at `agent_start`) or a process started from inside it. The id
/// must still be that same process, and each step up must lead to a process
/// started no later than the one below it, so an id used again by a newer
/// process does not pass.
fn within(
    asker: (u32, u64),
    agent: u32,
    agent_start: u64,
    started: impl Fn(u32) -> Option<u64>,
    parent: impl Fn(u32) -> Option<(u32, u64)>,
) -> bool {
    let (mut pid, mut start) = asker;
    if started(pid) != Some(start) {
        return false;
    }
    for _ in 0..MOST_STEPS {
        if pid == agent {
            return start == agent_start;
        }
        let Some((up, up_start)) = parent(pid) else { return false };
        if up == 0 || up == pid || up_start > start {
            return false;
        }
        (pid, start) = (up, up_start);
    }
    false
}

/// Reads one line of at most `MOST` bytes.
fn read_line(from: impl Read) -> Option<String> {
    let mut line = String::new();
    std::io::BufReader::new(from.take(MOST)).read_line(&mut line).ok()?;
    let line = line.trim_end_matches(['\r', '\n']).to_string();
    (!line.is_empty() && line.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then_some(line)
}

/// Serves one asker: its ticket in, its key or "no" out.
fn serve_one(mut talk: impl Read + Write, tickets: &Tickets, asker: Option<(u32, u64)>) {
    let given = (&mut talk).take(MOST);
    let reply = read_line(given).and_then(|ticket| answer(tickets, &ticket, asker));
    let _ = talk.write_all(format!("{}\n", reply.as_deref().unwrap_or("no")).as_bytes());
    let _ = talk.flush();
}

/// The connector's side: asks the pipe `name` for the key of `ticket`.
pub fn fetch(name: &str, ticket: &str) -> Result<String, String> {
    let mut talk =
        connect_waiting(name).map_err(|e| format!("Lillignode's key pipe could not be reached ({e})"))?;
    talk.write_all(format!("{ticket}\n").as_bytes()).map_err(|e| e.to_string())?;
    talk.flush().map_err(|e| e.to_string())?;
    match read_line(talk) {
        Some(key) if key != "no" => Ok(key),
        _ => Err("Lillignode did not give this connector its seat's key".into()),
    }
}

/// Connects to the desk. On Windows its pipe is busy for the moment between
/// one asker and the next: that is waited out, as agents start together.
fn connect_waiting(name: &str) -> std::io::Result<impl Read + Write> {
    let until = std::time::Instant::now() + WAIT;
    loop {
        match imp::connect(name) {
            Err(e) if imp::busy(&e) && std::time::Instant::now() < until => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            done => return done,
        }
    }
}

/// Whether the desk that answered on `name` has ended: its pipe is no longer
/// there. A pipe that is only busy has not.
pub fn ended(name: &str) -> bool {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    imp::connect(name).is_err_and(|e| matches!(e.kind(), NotFound | ConnectionRefused))
}

// The proof a proposal carries: HMAC-SHA256 with the seat's key.

/// The proof, as hex, of `text` made with `key`.
pub fn proof(key: &str, text: &str) -> String {
    hmac_sha256(key.as_bytes(), text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `given` is the proof of `text` made with `key`, compared in a
/// time that does not depend on where they differ.
pub fn proves(key: &str, text: &str, given: &str) -> bool {
    let want = proof(key, text);
    want.len() == given.len() && want.bytes().zip(given.bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}

fn hmac_sha256(key: &[u8], text: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let inner: Vec<u8> = block.iter().map(|b| b ^ 0x36).chain(text.iter().copied()).collect();
    let inner = sha256(&inner);
    let outer: Vec<u8> = block.iter().map(|b| b ^ 0x5c).chain(inner).collect();
    sha256(&outer)
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            (hh, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

#[cfg(windows)]
pub(crate) use imp::{instance, own_sid, processes, security, started, wide};
#[cfg(unix)]
pub(crate) use imp::{peer, processes, started};

#[cfg(windows)]
mod imp {
    use super::{serve_one, KeyDesk, Tickets, WAIT};
    use std::io::{Read, Write};
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_PIPE_CONNECTED, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PeekNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    pub(crate) fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// This account's own security id, as text.
    pub(crate) fn own_sid() -> Option<String> {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut buf = vec![0u8; 256];
            let mut len = 0u32;
            let ok =
                GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), buf.len() as u32, &mut len);
            CloseHandle(token);
            if ok == 0 {
                return None;
            }
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut text: *mut u16 = std::ptr::null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
                return None;
            }
            let n = (0..).take_while(|&i| *text.add(i) != 0).count();
            let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
            LocalFree(text.cast());
            Some(sid)
        }
    }

    /// The security list `sddl` spells, to be let go of with `LocalFree`.
    pub(crate) fn security(sddl: &[u16]) -> Option<PSECURITY_DESCRIPTOR> {
        let mut sd = std::ptr::null_mut();
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(sd)
    }

    /// One instance of a pipe, for the accounts in `sddl` only, of at most
    /// `most`, with `room` bytes each way. With `FILE_FLAG_FIRST_PIPE_INSTANCE`
    /// it refuses a name some other program already holds.
    pub(crate) fn instance(
        name: &[u16],
        sddl: &[u16],
        flags: u32,
        most: u32,
        room: u32,
    ) -> Result<HANDLE, String> {
        let sd = security(sddl).ok_or("its security list could not be made")?;
        unsafe {
            let sa = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd,
                bInheritHandle: 0,
            };
            let h = CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | flags,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                most,
                room,
                room,
                0,
                &sa,
            );
            let e = GetLastError();
            LocalFree(sd);
            if h == INVALID_HANDLE_VALUE {
                return Err(format!("it could not be opened (error {e})"));
            }
            Ok(h)
        }
    }

    pub(super) fn open(id: &str, tickets: Tickets) -> Result<KeyDesk, String> {
        let name = format!(r"\\.\pipe\lillignode-key-{id}");
        let sid = own_sid().ok_or("Lillignode's key pipe was not opened: this account could not be read")?;
        let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
        let wname = wide(&name);
        // Kept as a number to cross into the thread; a handle is not Send.
        let mut next = instance(&wname, &sddl, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_UNLIMITED_INSTANCES, 512)
            .map_err(|e| format!("Lillignode's key pipe: {e}"))? as isize;
        let t = tickets.clone();
        std::thread::Builder::new()
            .name("seat keys".into())
            .spawn(move || loop {
                let h = next as HANDLE;
                let connected = unsafe {
                    ConnectNamedPipe(h, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED
                };
                // Who asks, as it connects: its id and when that process started.
                let mut pid = 0u32;
                let asker = super::asker_at_connect(
                    (connected && unsafe { GetNamedPipeClientProcessId(h, &mut pid) } != 0).then_some(pid),
                );
                // The next instance waits before this one is answered. If one cannot be
                // made, it is tried again: the desk never stops for the rest of the run.
                next = loop {
                    match instance(&wname, &sddl, 0, PIPE_UNLIMITED_INSTANCES, 512) {
                        Ok(n) => break n as isize,
                        Err(_) => std::thread::sleep(std::time::Duration::from_secs(1)),
                    }
                };
                if !connected {
                    unsafe { CloseHandle(h) };
                    continue;
                }
                let pipe = Timed {
                    pipe: unsafe { std::fs::File::from_raw_handle(h as _) },
                    until: Instant::now() + WAIT,
                };
                let t = t.clone();
                std::thread::spawn(move || serve_one(pipe, &t, asker));
            })
            .map_err(|e| format!("Lillignode's key pipe: {e}"))?;
        Ok(KeyDesk { name, tickets })
    }

    /// The desk's end of one connection. A read waits for what has arrived
    /// and gives up at `until`, so an asker that sends nothing is let go.
    struct Timed {
        pipe: std::fs::File,
        until: Instant,
    }

    impl Read for Timed {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            loop {
                let mut ready = 0u32;
                let h = self.pipe.as_raw_handle() as HANDLE;
                let ok = unsafe {
                    PeekNamedPipe(
                        h,
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                        &mut ready,
                        std::ptr::null_mut(),
                    )
                };
                if ok == 0 {
                    return Ok(0); // the asker has gone
                }
                if ready > 0 {
                    let n = buf.len().min(ready as usize);
                    return self.pipe.read(&mut buf[..n]);
                }
                if Instant::now() >= self.until {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }

    impl Write for Timed {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.pipe.write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.pipe.flush()
        }
    }

    pub(super) fn connect(name: &str) -> std::io::Result<std::fs::File> {
        if !name.starts_with(r"\\.\pipe\lillignode-key-") {
            return Err(std::io::Error::other("not Lillignode's key pipe"));
        }
        std::fs::OpenOptions::new().read(true).write(true).open(name)
    }

    pub(super) fn busy(e: &std::io::Error) -> bool {
        e.raw_os_error() == Some(windows_sys::Win32::Foundation::ERROR_PIPE_BUSY as i32)
    }

    /// When a process started, in 100-nanosecond steps.
    pub(crate) fn started(pid: u32) -> Option<u64> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut c, mut e, mut k, mut u) = (z, z, z, z);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
            CloseHandle(h);
            (ok != 0).then(|| (u64::from(c.dwHighDateTime) << 32) | u64::from(c.dwLowDateTime))
        }
    }

    /// Every process now: its id, the id of the one that started it, and its
    /// program's file name.
    pub(crate) fn processes() -> Vec<(u32, u32, String)> {
        let mut all = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return all;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap, &mut e) != 0;
            while more {
                let end = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                let exe = String::from_utf16_lossy(&e.szExeFile[..end]);
                all.push((e.th32ProcessID, e.th32ParentProcessID, exe));
                more = Process32NextW(snap, &mut e) != 0;
            }
            CloseHandle(snap);
        }
        all
    }

    /// The process that started `pid`, and when it started.
    pub(super) fn parent(pid: u32) -> Option<(u32, u64)> {
        let (_, up, _) = processes().into_iter().find(|(id, ..)| *id == pid)?;
        Some((up, started(up)?))
    }
}

#[cfg(unix)]
mod imp {
    use super::{serve_one, KeyDesk, Tickets, WAIT};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    use std::os::unix::io::AsRawFd;
    use std::os::unix::net::{UnixListener, UnixStream};

    pub(super) fn open(id: &str, tickets: Tickets) -> Result<KeyDesk, String> {
        // Kept short: a socket's path has a small limit on macOS.
        let folder = std::env::temp_dir().join(format!("lg-key-{}", &id[..16]));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&folder)
            .map_err(|e| format!("Lillignode's key folder could not be made ({e})"))?;
        let meta = std::fs::symlink_metadata(&folder).map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.mode() & 0o077 != 0 || meta.uid() != unsafe { libc::getuid() } {
            return Err("Lillignode's key folder is not this account's alone; no key is given".into());
        }
        let path = folder.join("k");
        let listener = UnixListener::bind(&path).map_err(|e| format!("Lillignode's key pipe: {e}"))?;
        let t = tickets.clone();
        std::thread::Builder::new()
            .name("seat keys".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    // Who asks, as it connects: its id and when that process started.
                    let asker = super::asker_at_connect(peer(&stream));
                    let _ = stream.set_read_timeout(Some(WAIT));
                    let t = t.clone();
                    std::thread::spawn(move || serve_one(stream, &t, asker));
                }
            })
            .map_err(|e| format!("Lillignode's key pipe: {e}"))?;
        Ok(KeyDesk { name: path.display().to_string(), tickets, folder })
    }

    pub(super) fn connect(name: &str) -> std::io::Result<UnixStream> {
        let s = UnixStream::connect(name)?;
        s.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
        Ok(s)
    }

    /// A socket queues its askers.
    pub(super) fn busy(_: &std::io::Error) -> bool {
        false
    }

    /// The asking process, when it runs as this account.
    #[cfg(target_os = "linux")]
    pub(crate) fn peer(s: &UnixStream) -> Option<u32> {
        let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let ok = unsafe {
            libc::getsockopt(
                s.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&mut cred as *mut libc::ucred).cast(),
                &mut len,
            )
        };
        (ok == 0 && cred.uid == unsafe { libc::getuid() } && cred.pid > 0).then_some(cred.pid as u32)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn peer(s: &UnixStream) -> Option<u32> {
        const SOL_LOCAL: libc::c_int = 0;
        const LOCAL_PEERPID: libc::c_int = 2;
        let (mut uid, mut gid) = (0, 0);
        if unsafe { libc::getpeereid(s.as_raw_fd(), &mut uid, &mut gid) } != 0
            || uid != unsafe { libc::getuid() }
        {
            return None;
        }
        let mut pid: libc::pid_t = 0;
        let mut len = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
        let ok = unsafe {
            libc::getsockopt(
                s.as_raw_fd(),
                SOL_LOCAL,
                LOCAL_PEERPID,
                (&mut pid as *mut libc::pid_t).cast(),
                &mut len,
            )
        };
        (ok == 0 && pid > 0).then_some(pid as u32)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub(crate) fn peer(_: &UnixStream) -> Option<u32> {
        None
    }

    #[cfg(target_os = "linux")]
    fn stat(pid: u32) -> Option<(u32, u64)> {
        let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest: Vec<&str> = text.get(text.rfind(')')? + 1..)?.split_whitespace().collect();
        Some((rest.get(1)?.parse().ok()?, rest.get(19)?.parse().ok()?))
    }

    #[cfg(target_os = "macos")]
    fn stat(pid: u32) -> Option<(u32, u64)> {
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let n = unsafe {
            libc::proc_pidinfo(
                pid as libc::c_int,
                libc::PROC_PIDTBSDINFO,
                0,
                (&mut info as *mut libc::proc_bsdinfo).cast(),
                size,
            )
        };
        (n == size).then(|| (info.pbi_ppid, info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec))
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn stat(_: u32) -> Option<(u32, u64)> {
        None
    }

    pub(crate) fn started(pid: u32) -> Option<u64> {
        stat(pid).map(|(_, s)| s)
    }

    /// Every process this account can see: its id, the one that started it,
    /// and its program's name.
    #[cfg(target_os = "linux")]
    pub(crate) fn processes() -> Vec<(u32, u32, String)> {
        let Ok(all) = std::fs::read_dir("/proc") else { return Vec::new() };
        all.flatten()
            .filter_map(|e| {
                let pid: u32 = e.file_name().to_str()?.parse().ok()?;
                let text = std::fs::read_to_string(e.path().join("stat")).ok()?;
                let name = text.get(text.find('(')? + 1..text.rfind(')')?)?.to_string();
                Some((pid, stat(pid)?.0, name))
            })
            .collect()
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn processes() -> Vec<(u32, u32, String)> {
        let mut pids = vec![0 as libc::pid_t; 16384];
        let size = std::mem::size_of_val(pids.as_slice()) as libc::c_int;
        // SAFETY: the buffer is as long as the size given, and so is `name` below.
        let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
        pids.truncate(usize::try_from(n).unwrap_or(0));
        pids.into_iter()
            .filter_map(|p| {
                let pid = u32::try_from(p).ok()?;
                let mut name = [0u8; 64];
                let len = unsafe { libc::proc_name(p, name.as_mut_ptr().cast(), name.len() as u32) };
                let name = String::from_utf8_lossy(&name[..usize::try_from(len).ok()?]).into_owned();
                Some((pid, stat(pid)?.0, name))
            })
            .collect()
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub(crate) fn processes() -> Vec<(u32, u32, String)> {
        Vec::new()
    }

    pub(super) fn parent(pid: u32) -> Option<(u32, u64)> {
        let (up, _) = stat(pid)?;
        Some((up, started(up)?))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_and_hmac_match_the_published_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hex(&sha256(long)), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        // RFC 4231, test case 2.
        assert_eq!(
            proof("Jefe", "what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert!(proves("k", "text", &proof("k", "text")));
        assert!(!proves("k", "text", &proof("k", "other")));
        assert!(!proves("other", "text", &proof("k", "text")));
    }

    /// The asker is the agent itself, or a process started from inside it;
    /// a reused id with a later start does not pass.
    #[test]
    fn only_the_agent_and_what_it_started_pass() {
        // 30 started 20 started 10; 99 is apart.
        let tree = |pid: u32| match pid {
            10 => Some((20, 200)),
            20 => Some((30, 100)),
            30 => Some((1, 50)),
            99 => Some((1, 50)),
            _ => None,
        };
        let starts = |p: u32| {
            Some(match p {
                10 => 300,
                20 => 200,
                30 => 100,
                _ => 400,
            })
        };
        let within_with = |asker, agent, agent_start| {
            within((asker, starts(asker).unwrap()), agent, agent_start, starts, tree)
        };
        assert!(within_with(10, 30, 100));
        assert!(within_with(30, 30, 100));
        assert!(!within_with(99, 30, 100));
        assert!(!within_with(10, 30, 999), "the agent's id used again by another process");
    }

    /// The asker is the process that connected: if its id now belongs to a
    /// process started later, the ticket that arrives is not answered.
    #[test]
    fn an_askers_id_used_again_after_it_connected_does_not_pass() {
        let tree = |pid: u32| match pid {
            10 => Some((30, 100)),
            30 => Some((1, 50)),
            _ => None,
        };
        let starts = |p: u32| Some(if p == 10 { 300 } else { 100 });
        assert!(within((10, 300), 30, 100, starts, tree), "the same process as at connect");
        assert!(!within((10, 250), 30, 100, starts, tree), "10 connected at 250; 10 now is a newer process");
    }

    /// A connection that never sends its ticket is closed within the limit,
    /// on every system, so it holds nothing for the rest of the run.
    #[test]
    fn a_silent_asker_is_let_go() {
        let desk = KeyDesk::open().unwrap();
        let mut talk = imp::connect(desk.name()).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut b = [0u8; 8];
            let _ = tx.send(talk.read(&mut b).map(|n| String::from_utf8_lossy(&b[..n]).to_string()));
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(9));
        assert!(got.is_ok(), "the desk still holds a connection that sent nothing after 9 seconds");
        assert_ne!(got.unwrap().ok().as_deref(), Some("key"), "nothing is given");
    }

    /// The real walk: this process binds a ticket to itself, a shell it starts
    /// runs this test binary again, and that grandchild asks for the key.
    #[test]
    fn a_real_grandchild_gets_the_key() {
        if let (Ok(name), Ok(ticket)) =
            (std::env::var("LG_TEST_KEY_PIPE"), std::env::var("LG_TEST_KEY_TICKET"))
        {
            // The grandchild's part.
            println!("GOT[{}]", fetch(&name, &ticket).unwrap_or_else(|e| format!("refused: {e}")));
            return;
        }
        let desk = KeyDesk::open().unwrap();
        let ticket = desk.issue("grand", "key-for-the-grandchild");
        desk.bind(&ticket, std::process::id());
        let me = std::env::current_exe().unwrap();
        let line = format!(
            "\"{}\" seat_key::tests::a_real_grandchild_gets_the_key --exact --nocapture",
            me.display()
        );
        #[cfg(windows)]
        let mut shell = {
            use std::os::windows::process::CommandExt;
            let mut c = std::process::Command::new("cmd");
            c.raw_arg("/d /s /c").raw_arg(format!("\"{line}\""));
            c
        };
        #[cfg(unix)]
        let mut shell = {
            let mut c = std::process::Command::new("sh");
            c.args(["-c", &line]);
            c
        };
        let out =
            shell.env("LG_TEST_KEY_PIPE", desk.name()).env("LG_TEST_KEY_TICKET", &ticket).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(said.contains("GOT[key-for-the-grandchild]"), "the grandchild was not given the key: {said}");
    }

    /// This test process asks for a ticket bound to itself, then for one
    /// bound to a process it started: only the first is answered.
    #[test]
    fn the_desk_answers_only_inside_the_agent() {
        let desk = KeyDesk::open().unwrap();
        let mine = desk.issue("mine", "key-mine");
        let unbound = desk.issue("unbound", "key-unbound");
        assert!(fetch(desk.name(), &unbound).is_err(), "not started yet: no one is answered");
        assert!(fetch(desk.name(), "0123").is_err(), "an unknown ticket");

        let mut child = sleeper();
        let theirs = desk.issue("theirs", "key-theirs");
        desk.bind(&theirs, child.id());
        assert!(fetch(desk.name(), &theirs).is_err(), "this process is not inside that agent");
        // Each known ticket asked with is noted once by its seat, with whether it
        // was refused; an unknown one names no seat.
        let asks = |list: &[(&str, bool)]| list.iter().map(|(s, r)| (s.to_string(), *r)).collect::<Vec<_>>();
        assert_eq!(desk.take_asks(), asks(&[("unbound", true), ("theirs", true)]));

        desk.bind(&mine, std::process::id());
        assert_eq!(fetch(desk.name(), &mine).unwrap(), "key-mine");
        // Inside an agent of its own: still refused another's key, and not noted against that seat.
        assert!(fetch(desk.name(), &theirs).is_err());
        assert_eq!(desk.take_asks(), asks(&[("mine", false)]));
        let _ = child.kill();
        let _ = child.wait();

        desk.forget(&mine);
        assert!(fetch(desk.name(), &mine).is_err(), "a forgotten ticket answers no one");
        assert!(desk.take_asks().is_empty(), "taken once");
    }

    pub(crate) fn sleeper() -> std::process::Child {
        #[cfg(windows)]
        let c = std::process::Command::new("cmd").args(["/c", "ping -n 30 127.0.0.1 >NUL"]).spawn();
        #[cfg(unix)]
        let c = std::process::Command::new("sleep").arg("30").spawn();
        c.unwrap()
    }
}
