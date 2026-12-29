//! The door a phone comes through: the only thing Tailscale hands a phone's
//! requests to. The page itself still answers this computer alone.
//!
//! A request is looked at only if it came to this computer's own Tailscale
//! address, from the one person signed in here, and not from the public
//! internet. Then it needs a visit, which only the PIN opens. Past that,
//! `/page/...` is passed to Lillignode's page, as if this computer asked.
//!
//! Whoever is let in can tell agents to do anything the page can. A program
//! on this computer can write Tailscale's headers itself, so the PIN is
//! asked for whatever they say.

use crate::page::{close_unread, listen_alone, same, MAX_FILE_BODY};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const MINUTE: u64 = 60_000;
/// A visit ends this long after the person last did something, and at the
/// latest after `VISIT_AT_MOST`. An open page asks for news by itself, so
/// only opening a page or sending something counts: a phone left behind does
/// not stay in.
const VISIT_IDLE: u64 = 30 * MINUTE;
const VISIT_AT_MOST: u64 = 12 * 60 * MINUTE;
/// This many wrong PINs in a row close the door to new visits: for
/// `SHUT_FOR`, then twice as long each time, to a day.
const WRONG_AT_MOST: u32 = 5;
const SHUT_FOR: u64 = 15 * MINUTE;
const SHUT_AT_MOST: u64 = 24 * 60 * MINUTE;
/// The `__Host-` name makes a browser keep it for this address alone, and
/// send it only over HTTPS.
const COOKIE: &str = "__Host-lillignode";
const MAX_OPEN: usize = 32;
const MAX_HEAD: u64 = 16 * 1024;
const MAX_PIN_BODY: u64 = 200;
const HEAD_WITHIN: Duration = Duration::from_secs(10);
/// How long what a phone sends may pause on its way, as it does between Wi-Fi and mobile data.
const BODY_PAUSE: Duration = Duration::from_secs(30);
const VISIT_OVER: &str = "This visit has ended. Reload the page and enter your PIN.";

/// The header by which the page is told the address a phone reads it at.
pub(crate) const SEEN_AT: &str = "Lillignode-Seen-At";

/// What a phone may send. Anything else is done at the computer: opening the
/// door, a dialog, an install or a sign-in, and turning Lillignode off, which
/// a phone could not turn on again. So is putting a file in a project's folder:
/// an agent there may run it, and asks nobody first. A project's name and
/// instructions are words to agents, which a phone may send anyway.
const FROM_A_PHONE: &[&str] = &[
    "send",
    "act",
    "start",
    "project",
    "project-page",
    "project-file",
    "handoff",
    "seat",
    "skill",
    "attach",
    "tabs",
    "mod",
    "setup",
    "folders",
    "alerts",
];

/// A PIN as it is kept, salted and slow to guess, and the wrong ones so far.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    salt: String,
    hash: String,
    rounds: u32,
    /// Wrong PINs in a row, how often that closed the door, and until when
    /// (milliseconds since 1970).
    wrong: u32,
    shuts: u32,
    until: u64,
}

const ROUNDS: u32 = if cfg!(test) { 2 } else { 600_000 };

fn slow_hash(pin: &str, salt: &str, rounds: u32) -> String {
    let key = pbkdf2::pbkdf2_hmac_array::<sha2::Sha256, 32>(pin.as_bytes(), salt.as_bytes(), rounds);
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Lock {
    /// A lock for `pin`, or why it is not good enough.
    pub fn new(pin: &str) -> Result<Lock, String> {
        if !is_a_pin(pin) {
            return Err("A PIN is 6 to 12 digits. Nothing was changed.".to_string());
        }
        let digits = pin.as_bytes();
        let step = i16::from(digits[1]) - i16::from(digits[0]);
        if digits.windows(2).all(|two| i16::from(two[1]) - i16::from(two[0]) == step) {
            return Err(
                "That PIN is too easy to guess, as 111111 or 123456 is. Nothing was changed.".to_string()
            );
        }
        let salt = secret();
        Ok(Lock { hash: slow_hash(pin, &salt, ROUNDS), salt, rounds: ROUNDS, ..Lock::default() })
    }

    fn opens_with(&self, pin: &str) -> bool {
        is_a_pin(pin) && same(&slow_hash(pin, &self.salt, self.rounds), &self.hash)
    }
}

fn is_a_pin(pin: &str) -> bool {
    (6..=12).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
}

/// 244 random bits, as letters and digits.
fn secret() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

/// Who may come in, and where they come to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tailnet {
    /// This computer's address there, as a browser names it:
    /// `my-computer.tail1234.ts.net`, with `:8443` if it is not at 443.
    pub address: String,
    /// The sign-in the phone must have: the one this computer has. Kept in
    /// memory only.
    pub person: String,
}

/// What the person at the computer is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    LetIn,
    /// Too many wrong PINs: no new visit for this many minutes.
    Shut(u64),
    /// A phone that is in asked to be sent alerts.
    Alerts,
}

/// Lillignode's page: its port, and the word in its address now.
pub type PageAt = Arc<dyn Fn() -> (u16, String) + Send + Sync>;

struct Visit {
    secret: String,
    began: u64,
    seen: u64,
}

#[derive(Default)]
struct Inside {
    /// None: the door is shut, and nothing is answered.
    open_to: Option<Tailnet>,
    lock: Lock,
    visits: Vec<Visit>,
}

pub struct Door {
    port: u16,
    inside: Mutex<Inside>,
    page: PageAt,
    /// Saves the lock, so that a restart does not forget wrong PINs.
    keep: Box<dyn Fn(&Lock) + Send + Sync>,
    tell: Box<dyn Fn(Told) + Send + Sync>,
    /// Milliseconds since 1970. The computer's clock runs on while it sleeps.
    now: Box<dyn Fn() -> u64 + Send + Sync>,
}

pub fn clock() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

impl Door {
    /// A door on this computer alone, shut. It answers nothing until `open`.
    pub fn listen(
        page: PageAt,
        keep: impl Fn(&Lock) + Send + Sync + 'static,
        tell: impl Fn(Told) + Send + Sync + 'static,
        now: impl Fn() -> u64 + Send + Sync + 'static,
    ) -> std::io::Result<Arc<Door>> {
        let listener = listen_alone(0)?;
        let door = Arc::new(Door {
            port: listener.local_addr()?.port(),
            inside: Mutex::default(),
            page,
            keep: Box::new(keep),
            tell: Box::new(tell),
            now: Box::new(now),
        });
        let taking = door.clone();
        std::thread::Builder::new().name("phone-door".into()).spawn(move || taking.take(listener))?;
        Ok(door)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens to one person at one address. Visits made before are ended.
    pub fn open(&self, to: Tailnet, lock: Lock) {
        *self.inside() = Inside { open_to: Some(to), lock, visits: Vec::new() };
    }

    /// Answers nothing from now on, and ends every visit.
    pub fn shut(&self) {
        *self.inside() = Inside::default();
    }

    /// Ends every visit, and leaves the door open to the PIN.
    pub fn end_visits(&self) {
        self.inside().visits.clear();
    }

    /// How many visits there are now.
    pub fn visits(&self) -> usize {
        let now = (self.now)();
        let mut inside = self.inside();
        inside.visits.retain(|visit| !visit.over(now));
        inside.visits.len()
    }

    /// Whole minutes until a PIN is taken again, if wrong ones shut the door.
    pub fn shut_for(&self) -> Option<u64> {
        let left = self.inside().lock.until.saturating_sub((self.now)());
        (left > 0).then(|| left.div_ceil(MINUTE))
    }

    fn take(self: Arc<Self>, listener: TcpListener) {
        let open = Arc::new(AtomicUsize::new(0));
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let place = Place(open.clone());
            if open.fetch_add(1, Ordering::SeqCst) >= MAX_OPEN {
                let _ = say(&stream, "503 Service Unavailable", "Too many pages are open. Close one.");
                continue;
            }
            let door = self.clone();
            let _ = std::thread::Builder::new().name("phone-request".into()).spawn(move || {
                let _place = place;
                let _ = door.answer(&stream);
                close_unread(&stream);
            });
        }
    }

    fn answer(&self, stream: &TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut reading = BufReader::new(stream);
        let Some(asked) = Asked::read(&mut reading) else {
            return say(stream, "400 Bad Request", "The request could not be read.");
        };
        // One that may not come in is not told why.
        if !self.inside().open_to.as_ref().is_some_and(|to| asked.may_come(to)) {
            return say(stream, "403 Forbidden", "Not here.");
        }
        let path = asked.target.split('?').next().unwrap_or("");
        if asked.post && path == "/pin" {
            return self.take_pin(stream, &mut reading, &asked);
        }
        // A page of a project that a mod shows is a stranger to the page around it, so a browser sends no cookie with
        // what it asks. Its address has a word that only a phone let in was given, and it is answered while one is in.
        if asked.comes_from_a_box() {
            return match self.visit(&asked).or_else(|| self.any_visit()) {
                Some(visit) => self.pass(stream, &mut reading, &asked, None, &visit),
                None => say(stream, "401 Unauthorized", VISIT_OVER),
            };
        }
        let Some(visit) = self.visit(&asked) else {
            if asked.post || (path.starts_with("/page/") && !asked.navigates) {
                return say(stream, "401 Unauthorized", VISIT_OVER);
            }
            return match self.shut_for() {
                Some(minutes) => show(stream, &closed_for_now(minutes)),
                None => show(stream, &ask_pin(asked.target == "/?wrong")),
            };
        };
        match asked.target.strip_prefix("/page/") {
            Some(rest) => self.pass(stream, &mut reading, &asked, Some(rest), &visit),
            None if asked.post => say(stream, "404 Not Found", "There is nothing here."),
            // A mod's frame has an address of its own, beside the page's.
            None if asked.framed => self.pass(stream, &mut reading, &asked, None, &visit),
            None => go(stream, "/page/", ""),
        }
    }

    fn take_pin(&self, stream: &TcpStream, reading: &mut impl Read, asked: &Asked) -> std::io::Result<()> {
        let mut body = String::new();
        reading.take(asked.length.min(MAX_PIN_BODY)).read_to_string(&mut body)?;
        match self.try_pin(body.strip_prefix("pin=").unwrap_or("")) {
            None => go(stream, "/?wrong", ""),
            Some(secret) => {
                (self.tell)(Told::LetIn);
                let age = VISIT_AT_MOST / 1000;
                let cookie = format!(
                    "Set-Cookie: {COOKIE}={secret}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={age}\r\n"
                );
                go(stream, "/page/", &cookie)
            }
        }
    }

    /// The new visit's secret, if the PIN is right and the door takes one now.
    /// One PIN is tried at a time.
    fn try_pin(&self, pin: &str) -> Option<String> {
        let now = (self.now)();
        let mut inside = self.inside();
        if inside.open_to.is_none() || now < inside.lock.until {
            return None;
        }
        // Counted and saved before it is compared: stopping Lillignode in
        // between does not give a guess back.
        inside.lock.wrong += 1;
        if inside.lock.wrong >= WRONG_AT_MOST {
            let shut = SHUT_FOR.saturating_mul(1 << inside.lock.shuts.min(10)).min(SHUT_AT_MOST);
            inside.lock.until = now + shut;
            inside.lock.shuts += 1;
            inside.lock.wrong = 0;
        }
        (self.keep)(&inside.lock);
        if !inside.lock.opens_with(pin) {
            let shut = inside.lock.until.saturating_sub(now);
            drop(inside);
            if shut > 0 {
                (self.tell)(Told::Shut(shut.div_ceil(MINUTE)));
            }
            return None;
        }
        (inside.lock.wrong, inside.lock.shuts, inside.lock.until) = (0, 0, 0);
        (self.keep)(&inside.lock);
        let secret = secret();
        inside.visits.push(Visit { secret: secret.clone(), began: now, seen: now });
        Some(secret)
    }

    /// The secret of the visit a request belongs to.
    fn visit(&self, asked: &Asked) -> Option<String> {
        let given = asked.cookie.split(';').find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))?;
        let now = (self.now)();
        let mut inside = self.inside();
        let visit = inside.visits.iter_mut().find(|v| !v.over(now) && same(&v.secret, given))?;
        // A frame is opened by the page, not by a press.
        if asked.post || (asked.navigates && !asked.framed) {
            visit.seen = now;
        }
        Some(visit.secret.clone())
    }

    /// The secret of a visit that goes on, whoever's it is.
    fn any_visit(&self) -> Option<String> {
        let now = (self.now)();
        self.inside().visits.iter().find(|v| !v.over(now)).map(|v| v.secret.clone())
    }

    fn goes_on(&self, secret: &str) -> bool {
        let now = (self.now)();
        self.inside().visits.iter().any(|v| v.secret == secret && !v.over(now))
    }

    /// Asks the page for `rest`, or without one for the very address asked,
    /// which is never one of the page's own, and hands back what it says for
    /// as long as the visit lasts.
    fn pass(
        &self,
        mut stream: &TcpStream,
        reading: &mut impl Read,
        asked: &Asked,
        rest: Option<&str>,
        visit: &str,
    ) -> std::io::Result<()> {
        let what = rest.unwrap_or("").split('?').next().unwrap_or("");
        if if asked.post { !FROM_A_PHONE.contains(&what) } else { what == "phone" } {
            return say(
                stream,
                "403 Forbidden",
                "That is done at the computer, not from a phone. Nothing was changed.",
            );
        }
        // All of it before the page is asked: the page waits only moments for a
        // request, and a file from a phone can take minutes.
        if asked.length > MAX_FILE_BODY as u64 {
            return say(stream, "413 Content Too Large", "That is too much to send. Nothing was changed.");
        }
        let mut body = Vec::new();
        stream.set_read_timeout(Some(BODY_PAUSE))?;
        if reading.take(asked.length).read_to_end(&mut body).is_err() || body.len() as u64 != asked.length {
            return say(stream, "400 Bad Request", "Not all of it arrived. Nothing was changed.");
        }
        if !self.goes_on(visit) {
            return say(stream, "401 Unauthorized", VISIT_OVER);
        }
        let (port, word) = (self.page)();
        let path = match rest {
            Some(rest) => format!("/{word}/{rest}"),
            None if asked.target[1..].split(['/', '?']).next().is_some_and(|given| same(given, &word)) => {
                return say(stream, "404 Not Found", "There is nothing here.");
            }
            None => asked.target.clone(),
        };
        let own = format!("127.0.0.1:{port}");
        // The page answers its own address only, so it is given that: the
        // phone's was judged above, and is told beside it. No other header is passed on.
        let mut head = format!(
            "{} {path} HTTP/1.1\r\nHost: {own}\r\n{SEEN_AT}: https://{}\r\nConnection: close\r\n",
            if asked.post { "POST" } else { "GET" },
            asked.host
        );
        if asked.post {
            head += &format!(
                "Origin: http://{own}\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
                asked.kind, asked.length
            );
        }
        let Ok(mut page) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) else {
            return say(stream, "502 Bad Gateway", "Lillignode did not answer. Nothing was changed.");
        };
        page.set_read_timeout(Some(Duration::from_secs(1)))?;
        page.write_all(format!("{head}\r\n").as_bytes())?;
        // A page that refuses may stop reading: what it says is still passed on.
        let _ = page.write_all(&body);
        let mut piece = [0; 16 * 1024];
        while self.goes_on(visit) {
            match page.read(&mut piece) {
                Ok(0) => break,
                Ok(read) => stream.write_all(&piece[..read])?,
                // Nothing said for a second: look again whether the visit goes on.
                Err(e)
                    if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        stream.flush()
    }
}

impl Visit {
    fn over(&self, now: u64) -> bool {
        now >= self.seen + VISIT_IDLE || now >= self.began + VISIT_AT_MOST
    }
}

/// Gives its place back when the request is done, however it ends.
struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A request's first line and the headers the door judges by.
#[derive(Default)]
struct Asked {
    post: bool,
    target: String,
    host: String,
    login: String,
    funnel: bool,
    origin: Option<String>,
    site: Option<String>,
    /// The person opened an address, rather than a page asking by itself.
    navigates: bool,
    /// It is for a frame in a page.
    framed: bool,
    cookie: String,
    kind: String,
    length: u64,
}

impl Asked {
    /// None for anything a browser through Tailscale does not send: too long,
    /// too slow, another method, a header twice, a body with a GET or of unsaid length.
    fn read(reading: &mut BufReader<&TcpStream>) -> Option<Asked> {
        let until = Instant::now() + HEAD_WITHIN;
        let mut left = MAX_HEAD;
        let mut next = || {
            let mut line = String::new();
            let read = reading.by_ref().take(left).read_line(&mut line).ok()?;
            left -= read as u64;
            (line.ends_with('\n') && Instant::now() < until).then(|| line.trim_end().to_string())
        };
        let first = next()?;
        let mut parts = first.split(' ');
        let post = match parts.next()? {
            "GET" => false,
            "POST" => true,
            _ => return None,
        };
        let mut asked = Asked { post, target: parts.next()?.to_string(), ..Asked::default() };
        // Written into the request to the page: nothing that could end its line.
        if !asked.target.starts_with('/') || !asked.target.bytes().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        let mut seen: Vec<String> = Vec::new();
        loop {
            let line = next()?;
            if line.is_empty() {
                return (asked.post || asked.length == 0).then_some(asked);
            }
            let (name, value) = line.split_once(':')?;
            let (name, value) = (name.to_ascii_lowercase(), value.trim());
            // A browser may send its cookies in more than one line.
            if name == "cookie" {
                asked.cookie = format!("{};{value}", asked.cookie);
                continue;
            }
            if seen.contains(&name) {
                // Which of the two to believe is not chosen here.
                if [
                    "host",
                    "origin",
                    "sec-fetch-site",
                    "tailscale-user-login",
                    "content-type",
                    "content-length",
                ]
                .contains(&name.as_str())
                {
                    return None;
                }
                continue;
            }
            match name.as_str() {
                "host" => asked.host = value.to_ascii_lowercase(),
                "tailscale-user-login" => asked.login = value.to_string(),
                "tailscale-funnel-request" => asked.funnel = true,
                "origin" => asked.origin = Some(value.to_ascii_lowercase()),
                "sec-fetch-site" => asked.site = Some(value.to_ascii_lowercase()),
                "sec-fetch-mode" => asked.navigates = value.eq_ignore_ascii_case("navigate"),
                "sec-fetch-dest" => asked.framed = value.eq_ignore_ascii_case("iframe"),
                "content-type" => asked.kind = value.chars().filter(|c| !c.is_control()).collect(),
                "content-length" => asked.length = value.parse().ok()?,
                "transfer-encoding" => return None,
                _ => {}
            }
            seen.push(name);
        }
    }

    /// Asked by a page in a closed box, which no browser takes for this one:
    /// beside the page's own addresses, and not opened by a person.
    fn comes_from_a_box(&self) -> bool {
        !self.post
            && self.site.as_deref() == Some("cross-site")
            && (self.framed || !self.navigates)
            && self.origin.as_ref().is_none_or(|origin| origin == "null")
            && self.target != "/"
            && !self.target.starts_with("/page/")
    }

    /// Whether the request may be looked at at all.
    fn may_come(&self, to: &Tailnet) -> bool {
        if self.funnel || self.host != to.address || to.person.is_empty() {
            return false;
        }
        if !self.login.eq_ignore_ascii_case(&to.person) {
            return false;
        }
        let own = format!("https://{}", to.address);
        if self.post {
            return self.origin.as_ref() == Some(&own)
                && self.site.as_ref().is_none_or(|site| site == "same-origin");
        }
        if self.comes_from_a_box() {
            return true;
        }
        // Another site may link to the first page, and no further.
        self.origin.as_ref().is_none_or(|origin| *origin == own)
            && (self.target == "/"
                || self.site.as_ref().is_none_or(|site| site == "same-origin" || site == "none"))
    }
}

// What a phone is shown before it is let in.

const STYLE: &str = "*{box-sizing:border-box}body{margin:0;min-height:100vh;display:grid;place-items:center;padding:24px;background:#0e1011;color:#f1efea;font:17px/1.45 system-ui,sans-serif}main{width:100%;max-width:380px}h1{font-size:28px;margin:0 0 8px}p{color:#b9b6ae;margin:0 0 20px}.bad{color:#f3a26b}input,button{display:block;width:100%;min-height:52px;border-radius:10px;font:inherit;text-align:center;border:1px solid #4a4d4f;background:#181b1c;color:inherit;padding:12px}input{font-size:24px;letter-spacing:.2em;margin-bottom:12px}button{background:#c97b3f;border-color:#c97b3f;color:#14100c;font-weight:600}:focus-visible{outline:3px solid #58b6a4;outline-offset:2px}";

fn ask_pin(wrong: bool) -> String {
    let words = if wrong {
        "<p class=\"bad\" role=\"alert\">That PIN is not right. Try again.</p>"
    } else {
        "<p>Enter the PIN you chose on your computer.</p>"
    };
    format!(
        "{words}<form method=\"post\" action=\"/pin\"><input name=\"pin\" type=\"password\" inputmode=\"numeric\" \
         autocomplete=\"off\" maxlength=\"12\" aria-label=\"PIN\" autofocus required><button>Open</button></form>"
    )
}

fn closed_for_now(minutes: u64) -> String {
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    format!(
        "<p class=\"bad\" role=\"alert\">Too many wrong PINs. Try again in {minutes} {unit}, or choose a new PIN \
         on your computer. Nothing there was changed.</p>"
    )
}

fn head(status: &str, kind: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: same-origin\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; \
         form-action 'self'; base-uri 'none'; frame-ancestors 'none'\r\nConnection: close\r\n"
    )
}

fn say(mut stream: &TcpStream, status: &str, words: &str) -> std::io::Result<()> {
    let head = head(status, "text/plain; charset=utf-8");
    stream.write_all(format!("{head}Content-Length: {}\r\n\r\n{words}", words.len()).as_bytes())
}

fn show(mut stream: &TcpStream, inside: &str) -> std::io::Result<()> {
    let page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width, initial-scale=1\"><meta name=\"apple-mobile-web-app-capable\" content=\"yes\"><title>Lillignode</title><style>{STYLE}</style>\
         <main><h1>Lillignode</h1>{inside}</main></html>"
    );
    let head = head("200 OK", "text/html; charset=utf-8");
    stream.write_all(format!("{head}Content-Length: {}\r\n\r\n{page}", page.len()).as_bytes())
}

fn go(mut stream: &TcpStream, to: &str, more: &str) -> std::io::Result<()> {
    let head = head("303 See Other", "text/plain; charset=utf-8");
    stream.write_all(format!("{head}{more}Location: {to}\r\nContent-Length: 0\r\n\r\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    const PIN: &str = "402917";
    const ADDRESS: &str = "my-computer.tail1.ts.net";
    const PERSON: &str = "me@example.com";
    const START: u64 = 1_000_000;

    /// A door open to `PERSON`, in front of a page that says back what it was asked.
    struct Stand {
        door: Arc<Door>,
        now: Arc<AtomicU64>,
        kept: Arc<Mutex<Vec<Lock>>>,
        told: Arc<Mutex<Vec<Told>>>,
    }

    fn stand_with(page: impl Fn(TcpStream) + Send + Sync + 'static) -> Stand {
        let listener = listen_alone(0).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                page(stream);
            }
        });
        let now = Arc::new(AtomicU64::new(START));
        let kept: Arc<Mutex<Vec<Lock>>> = Arc::default();
        let told: Arc<Mutex<Vec<Told>>> = Arc::default();
        let (keeps, tells, clock) = (kept.clone(), told.clone(), now.clone());
        let door = Door::listen(
            Arc::new(move || (port, "word".to_string())),
            move |lock| keeps.lock().unwrap().push(lock.clone()),
            move |what| tells.lock().unwrap().push(what),
            move || clock.load(Ordering::SeqCst),
        )
        .unwrap();
        let stand = Stand { door, now, kept, told };
        stand.open(Lock::new(PIN).unwrap());
        stand
    }

    fn stand() -> Stand {
        stand_with(|mut stream| {
            stream.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
            let mut heard = String::new();
            let _ = stream.read_to_string(&mut heard);
            let _ = stream.write_all(
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{heard}", heard.len()).as_bytes(),
            );
        })
    }

    impl Stand {
        fn open(&self, lock: Lock) {
            self.door.open(Tailnet { address: ADDRESS.into(), person: PERSON.into() }, lock);
        }

        fn raw(&self, request: &str) -> String {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, self.door.port())).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut said = String::new();
            let _ = stream.read_to_string(&mut said);
            said
        }

        /// A request as the person's own phone sends it, with `headers` in place of or beside its own.
        fn ask(&self, method: &str, target: &str, headers: &[(&str, &str)], body: &str) -> String {
            let (length, own) = (body.len().to_string(), format!("https://{ADDRESS}"));
            let mut all = vec![("Host", ADDRESS), ("Tailscale-User-Login", PERSON)];
            if method == "POST" {
                all.extend([
                    ("Origin", own.as_str()),
                    ("Sec-Fetch-Site", "same-origin"),
                    ("Content-Length", &length),
                ]);
            }
            all.retain(|(name, _)| !headers.iter().any(|(h, _)| h == name));
            all.extend(headers.iter().filter(|(_, value)| !value.is_empty()));
            let lines: String = all.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
            self.raw(&format!("{method} {target} HTTP/1.1\r\n{lines}\r\n{body}"))
        }

        fn pin(&self, pin: &str) -> String {
            self.ask("POST", "/pin", &[], &format!("pin={pin}"))
        }

        /// The cookie of a new visit.
        fn come_in(&self) -> String {
            let said = self.pin(PIN);
            let cookie = said.split("Set-Cookie: ").nth(1).expect("let in").split(';').next().unwrap();
            cookie.to_string()
        }

        fn later(&self, minutes: u64) {
            self.now.fetch_add(minutes * MINUTE, Ordering::SeqCst);
        }
    }

    fn status(said: &str) -> &str {
        said.split(' ').nth(1).unwrap_or("nothing")
    }

    #[test]
    fn the_pin_opens_a_visit_and_the_page_is_asked_as_this_computer_would() {
        let s = stand();
        assert!(s.ask("GET", "/", &[], "").contains("Enter the PIN"));
        let said = s.pin(PIN);
        assert!(said.starts_with("HTTP/1.1 303") && said.contains("Location: /page/\r\n"), "{said}");
        for part in ["__Host-lillignode=", "; Path=/", "; Secure", "; HttpOnly", "; SameSite=Lax"] {
            assert!(said.contains(part), "{part} is missing from {said}");
        }
        assert_eq!(*s.told.lock().unwrap(), [Told::LetIn]);
        let cookie = s.come_in();
        let page = s.ask("GET", "/page/state?agent=2", &[("Cookie", &cookie), ("X-Other", "1")], "");
        assert!(page.contains("GET /word/state?agent=2 HTTP/1.1\r\nHost: 127.0.0.1:"), "{page}");
        assert!(!page.contains("lillignode="), "the visit's secret stays at the door: {page}");
        assert!(!page.contains("X-Other") && !page.contains(PERSON), "{page}");
        let sent = s.ask(
            "POST",
            "/page/send",
            &[("Cookie", &cookie), ("Content-Type", "application/json")],
            "{\"a\":1}",
        );
        assert!(sent.contains("POST /word/send HTTP/1.1") && sent.ends_with("{\"a\":1}"), "{sent}");
        assert!(sent.contains("Origin: http://127.0.0.1:"), "{sent}");
    }

    #[test]
    fn nothing_is_said_to_one_who_may_not_come() {
        let s = stand();
        let cookie = s.come_in();
        for (what, header) in [
            ("another person", ("Tailscale-User-Login", "you@example.com")),
            ("nobody", ("Tailscale-User-Login", "")),
            ("the public internet", ("Tailscale-Funnel-Request", "?1")),
            ("another name", ("Host", "127.0.0.1")),
            ("another site's script", ("Origin", "https://evil.example")),
            ("another site's frame", ("Sec-Fetch-Site", "cross-site")),
            ("a neighbour on the same tailnet", ("Sec-Fetch-Site", "same-site")),
        ] {
            let got = s.ask("GET", "/page/state", &[("Cookie", &cookie), header], "");
            assert!(got.starts_with("HTTP/1.1 403") && got.ends_with("Not here."), "{what}: {got}");
        }
        for (what, header) in [
            ("no origin", ("Origin", "")),
            ("another origin", ("Origin", "https://evil.example")),
            ("another site", ("Sec-Fetch-Site", "cross-site")),
            ("the public internet", ("Tailscale-Funnel-Request", "?1")),
        ] {
            let got = s.ask("POST", "/page/send", &[("Cookie", &cookie), header], "{}");
            assert_eq!(status(&got), "403", "{what}: {got}");
            assert_eq!(status(&s.ask("POST", "/pin", &[header], &format!("pin={PIN}"))), "403", "{what}");
        }
        // A link to the first page, from anywhere, is how a phone comes.
        assert_eq!(status(&s.ask("GET", "/", &[("Sec-Fetch-Site", "cross-site")], "")), "200");
    }

    #[test]
    fn a_shut_door_says_nothing_and_ends_every_visit() {
        let s = stand();
        let cookie = s.come_in();
        assert_eq!(s.door.visits(), 1);
        s.door.shut();
        assert_eq!(s.door.visits(), 0);
        assert_eq!(status(&s.ask("GET", "/", &[], "")), "403");
        assert_eq!(status(&s.pin(PIN)), "403");
        s.open(Lock::new(PIN).unwrap());
        assert_eq!(status(&s.ask("GET", "/page/state", &[("Cookie", &cookie)], "")), "401");
    }

    #[test]
    fn without_a_visit_nothing_reaches_the_page() {
        let s = stand();
        s.come_in(); // someone else's visit lets nobody in
        for cookie in ["", "__Host-lillignode=", "__Host-lillignode=guess", "lillignode=x"] {
            let got = s.ask("GET", "/page/state", &[("Cookie", cookie)], "");
            assert_eq!(status(&got), "401", "{cookie}: {got}");
            assert_eq!(status(&s.ask("POST", "/page/send", &[("Cookie", cookie)], "{}")), "401");
        }
        let opened = s.ask("GET", "/page/", &[("Sec-Fetch-Mode", "navigate")], "");
        assert!(opened.contains("Enter the PIN"), "{opened}");
    }

    #[test]
    fn five_wrong_pins_close_the_door_even_to_the_right_one() {
        let s = stand();
        for _ in 0..4 {
            assert!(s.pin("402918").contains("Location: /?wrong"));
        }
        assert!(s.ask("GET", "/?wrong", &[], "").contains("not right"));
        assert_eq!(s.door.shut_for(), None);
        s.pin("");
        assert_eq!(s.door.shut_for(), Some(15));
        assert_eq!(s.told.lock().unwrap().last(), Some(&Told::Shut(15)));
        assert!(s.pin(PIN).contains("Location: /?wrong"), "not even the right one now");
        assert!(s.ask("GET", "/", &[], "").contains("Try again in 15 minutes"));
        // Kept: Lillignode started again takes no PIN either.
        s.open(s.kept.lock().unwrap().last().unwrap().clone());
        assert_eq!(s.door.shut_for(), Some(15));
        s.later(15);
        for _ in 0..5 {
            s.pin("402918");
        }
        assert_eq!(s.door.shut_for(), Some(30), "twice as long the second time");
        s.later(30);
        s.come_in();
        for _ in 0..5 {
            s.pin("402918");
        }
        assert_eq!(s.door.shut_for(), Some(15), "the right PIN starts the count again");
    }

    #[test]
    fn a_guess_is_counted_and_kept_before_it_is_judged() {
        let s = stand();
        s.pin(PIN);
        let wrong: Vec<u32> = s.kept.lock().unwrap().iter().map(|lock| lock.wrong).collect();
        assert_eq!(wrong, [1, 0]);
    }

    #[test]
    fn a_visit_ends_when_nobody_does_anything_and_within_a_day() {
        let s = stand();
        let cookie = s.come_in();
        let asks = |more: (&str, &str)| s.ask("GET", "/page/state", &[("Cookie", &cookie), more], "");
        s.later(29);
        assert_eq!(status(&asks(("X", ""))), "200", "the page asking by itself");
        s.later(1);
        assert_eq!(status(&asks(("X", ""))), "401", "which does not count as the person");
        let cookie = s.come_in();
        for _ in 0..24 {
            s.later(29);
            let sent = s.ask("POST", "/page/send", &[("Cookie", &cookie)], "{}");
            assert_eq!(status(&sent), "200", "sending something does");
        }
        s.later(24);
        assert_eq!(status(&s.ask("POST", "/page/send", &[("Cookie", &cookie)], "{}")), "401", "twelve hours");
    }

    #[test]
    fn what_opens_or_ends_things_is_done_at_the_computer() {
        let s = stand();
        let cookie = s.come_in();
        for path in ["phone", "folder", "signin", "off", "off?x", "", "send/../off", "made-up-later"] {
            let got = s.ask("POST", &format!("/page/{path}"), &[("Cookie", &cookie)], "{}");
            assert!(got.starts_with("HTTP/1.1 403") && got.contains("at the computer"), "{path}: {got}");
        }
        assert_eq!(status(&s.ask("GET", "/page/phone?x", &[("Cookie", &cookie)], "")), "403");
        for path in ["mod", "setup", "folders"] {
            assert_eq!(status(&s.ask("POST", &format!("/page/{path}"), &[("Cookie", &cookie)], "{}")), "200");
        }
    }

    /// A page that says on the channel that it was asked at all.
    fn stand_heard() -> (Stand, std::sync::mpsc::Receiver<usize>) {
        let (asked, heard) = std::sync::mpsc::channel();
        let asked = Mutex::new(asked);
        let stand = stand_with(move |mut stream| {
            let mut all = [0; 64];
            let read = stream.read(&mut all).unwrap_or(0);
            let _ = asked.lock().unwrap().send(read);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        });
        (stand, heard)
    }

    /// A file on its way from a phone, half of it sent: the connection it comes on.
    fn half_a_file(s: &Stand, cookie: &str) -> TcpStream {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, s.door.port())).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let head = format!(
            "POST /page/project-file HTTP/1.1\r\nHost: {ADDRESS}\r\nTailscale-User-Login: {PERSON}\r\n\
             Origin: https://{ADDRESS}\r\nSec-Fetch-Site: same-origin\r\nCookie: {cookie}\r\n\
             Content-Length: 8\r\n\r\nhalf"
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream
    }

    #[test]
    fn a_file_from_a_phone_is_passed_on_only_once_all_of_it_came() {
        let (s, heard) = stand_heard();
        let cookie = s.come_in();
        let mut said = String::new();
        let mut short = half_a_file(&s, &cookie);
        short.shutdown(std::net::Shutdown::Write).unwrap();
        short.read_to_string(&mut said).unwrap();
        assert!(said.contains("400 Bad Request") && said.contains("Nothing was changed"), "{said}");
        assert!(heard.try_recv().is_err(), "half a file reached the page");
        let too_long = (MAX_FILE_BODY + 1).to_string();
        let got =
            s.ask("POST", "/page/project-file", &[("Cookie", &cookie), ("Content-Length", &too_long)], "");
        assert_eq!(status(&got), "413", "{got}");
        assert_eq!(status(&s.ask("POST", "/page/project-file", &[("Cookie", &cookie)], "whole")), "200");
        assert!(heard.recv().unwrap() > 0);
    }

    #[test]
    fn a_file_still_coming_when_the_visit_is_ended_is_not_taken() {
        let (s, heard) = stand_heard();
        let cookie = s.come_in();
        s.later(1);
        let mut coming = half_a_file(&s, &cookie);
        // The door has let the request in once it has noted the press.
        while s.door.inside().visits[0].seen == START {
            std::thread::yield_now();
        }
        s.door.end_visits();
        coming.write_all(b"rest").unwrap();
        let mut said = String::new();
        coming.read_to_string(&mut said).unwrap();
        assert!(said.contains("401 Unauthorized"), "{said}");
        assert!(heard.try_recv().is_err(), "it was taken after the visit was ended");
    }

    #[test]
    fn a_mods_frame_is_read_at_its_own_address_and_is_no_press() {
        let s = stand();
        let cookie = s.come_in();
        let frame =
            [("Cookie", cookie.as_str()), ("Sec-Fetch-Dest", "iframe"), ("Sec-Fetch-Mode", "navigate")];
        let ask = |method: &str, target: &str| s.ask(method, target, &frame, "");
        assert!(ask("GET", "/box/tally?1").contains("GET /box/tally?1 HTTP/1.1\r\nHost: 127.0.0.1:"));
        assert_eq!(status(&ask("GET", "/word/phone")), "404", "the page itself, past what a phone may ask");
        assert_eq!(status(&ask("GET", "/word?x")), "404");
        assert_eq!(status(&s.ask("POST", "/box/tally", &frame, "{}")), "404");
        let bare = s.ask("GET", "/box/tally", &[("Cookie", &cookie)], "");
        assert_eq!(status(&bare), "303", "only as a frame: {bare}");
        assert_eq!(status(&s.ask("GET", "/box/tally", &frame[1..], "")), "200", "asks for the PIN");
        for _ in 0..4 {
            s.later(8);
            ask("GET", "/box/tally?2");
        }
        assert_eq!(
            status(&s.ask("GET", "/page/state", &[("Cookie", &cookie)], "")),
            "401",
            "frames kept it open"
        );
    }

    #[test]
    fn a_page_in_a_closed_box_reads_its_own_folder_while_a_phone_is_in() {
        let s = stand();
        let own = [("Sec-Fetch-Site", "cross-site"), ("Sec-Fetch-Mode", "cors"), ("Origin", "null")];
        let ask = |target: &str, headers: &[(&str, &str)]| s.ask("GET", target, headers, "");
        assert_eq!(status(&ask("/folder/look.css", &own)), "401", "nobody was let in");
        s.come_in();
        let got = ask("/folder/look.css", &own);
        assert!(got.contains("GET /folder/look.css HTTP/1.1\r\nHost: 127.0.0.1:"), "{got}");
        assert!(got.contains(&format!("{SEEN_AT}: https://{ADDRESS}\r\n")), "{got}");
        for target in ["/word/state", "/word"] {
            assert_eq!(status(&ask(target, &own)), "404", "{target}: the page itself");
        }
        for target in ["/", "/page/state"] {
            assert_eq!(status(&ask(target, &own)), "403", "{target}");
        }
        let with = |more: (&'static str, &'static str)| {
            let mut all: Vec<_> = own.iter().copied().filter(|(name, _)| *name != more.0).collect();
            all.push(more);
            status(&ask("/folder/look.css", &all)).to_string()
        };
        assert_eq!(with(("Origin", "https://evil.example")), "403");
        assert_eq!(with(("Sec-Fetch-Mode", "navigate")), "403", "a link on another site");
        assert_eq!(with(("Tailscale-User-Login", "someone@example.com")), "403");
        assert_eq!(status(&s.ask("POST", "/folder/look.css", &own, "{}")), "403");
        s.door.end_visits();
        assert_eq!(status(&ask("/folder/look.css", &own)), "401");
    }

    /// The answer goes on for as long as the visit does, and no longer.
    #[test]
    fn ending_the_visits_ends_an_open_page() {
        let s = stand_with(|mut stream| {
            std::thread::spawn(move || {
                stream.write_all(b"HTTP/1.1 200 OK\r\n\r\nfirst").unwrap();
                while stream.write_all(b".").is_ok() {
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
        });
        let cookie = s.come_in();
        let mut open = TcpStream::connect((Ipv4Addr::LOCALHOST, s.door.port())).unwrap();
        open.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        open.write_all(
            format!("GET /page/stream HTTP/1.1\r\nHost: {ADDRESS}\r\nTailscale-User-Login: {PERSON}\r\nCookie: {cookie}\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
        let mut first = [0; 24];
        open.read_exact(&mut first).unwrap();
        assert!(first.ends_with(b"first"));
        s.door.end_visits();
        let (ended, mut more) = (Instant::now(), [0; 64]);
        while open.read(&mut more).expect("the door ends it, not the reader's patience") > 0 {
            assert!(ended.elapsed() < Duration::from_secs(10), "the page still goes on");
        }
        assert_eq!(status(&s.ask("GET", "/page/state", &[("Cookie", &cookie)], "")), "401");
        assert_eq!(s.door.shut_for(), None, "the PIN still opens it");
    }

    #[test]
    fn a_request_no_browser_sends_is_not_read() {
        let s = stand();
        let own = format!("Host: {ADDRESS}\r\nTailscale-User-Login: {PERSON}\r\n");
        for (what, request) in [
            ("a header twice", format!("GET / HTTP/1.1\r\n{own}Host: evil.example\r\n\r\n")),
            ("two sign-ins", format!("GET / HTTP/1.1\r\n{own}Tailscale-User-Login: x\r\n\r\n")),
            ("another method", format!("DELETE / HTTP/1.1\r\n{own}\r\n")),
            ("a body in pieces", format!("POST /pin HTTP/1.1\r\n{own}Transfer-Encoding: chunked\r\n\r\n")),
            ("a length that is none", format!("POST /pin HTTP/1.1\r\n{own}Content-Length: -1\r\n\r\n")),
            ("a body with a GET", format!("GET / HTTP/1.1\r\n{own}Content-Length: 4\r\n\r\nmore")),
            ("a whole address", format!("GET http://evil.example/ HTTP/1.1\r\n{own}\r\n")),
            ("a line too long", format!("GET / HTTP/1.1\r\n{own}X: {}\r\n\r\n", "x".repeat(17_000))),
        ] {
            let got = s.raw(&request);
            assert_eq!(status(&got), "400", "{what}: {got}");
        }
    }

    #[test]
    fn a_pin_is_long_enough_and_not_a_run() {
        for bad in ["", "12345", "1234567890123", "12345a", "111111", "123456", "987654"] {
            assert!(Lock::new(bad).is_err(), "{bad}");
        }
        let lock = Lock::new(PIN).unwrap();
        assert!(!serde_json::to_string(&lock).unwrap().contains(PIN), "the PIN itself is not kept");
        assert_ne!(lock.hash, Lock::new(PIN).unwrap().hash, "nor the same for two who chose the same");
    }
}
