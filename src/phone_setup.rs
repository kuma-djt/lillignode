//! Using Lillignode from a phone, set up one step at a time from the page:
//! Tailscale on this computer, signed in, a name for it, a PIN, its secure
//! address, and then the phone.
//!
//! Lillignode runs Tailscale's own command for each step and looks at what is
//! already so: a step that is done is passed over. It never sees a password,
//! and keeps no account name. Tailscale serves the door (`phone_door`) only
//! while Lillignode runs, and nothing else of this computer; what Tailscale
//! already serves is left alone.

use crate::alerts::{self, Alerts, NotSent, Watch};
use crate::guide::answered;
use crate::phone_door::{clock, Door, Lock, PageAt, Tailnet, Told};
use crate::snapshot::{Read as Heard, Reader};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Where the choice and the PIN's lock are kept, beside the workspace.
const FILE: &str = "phone.json";
/// The ports a phone may be sent to, best first: the first is in no address.
const PORTS: [u16; 3] = [443, 8443, 10443];
/// When each phone is to be told, by its address at Apple.
type Watches = BTreeMap<String, Watch>;
const WITHIN: Duration = Duration::from_secs(10);
/// How long to wait before Tailscale is asked again to serve the door.
const AGAIN: Duration = Duration::from_secs(3);
/// How often what waits for the person is looked at, for the phones that asked to be told.
const LOOK: Duration = Duration::from_secs(1);
const PHONE_APP: &str = "https://apps.apple.com/app/tailscale/id1470499037";
/// The only pages a person is sent to: Tailscale's own.
const TAILSCALE: &str = "https://login.tailscale.com/";
const MACHINES: &str = "https://login.tailscale.com/admin/machines";
const INSTALL_LINUX: &str = "curl -fsSL https://tailscale.com/install.sh | sh";
const ALLOW_LINUX: &str = "sudo tailscale set --operator=$USER";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The person turned it on, and has not turned it off.
    on: bool,
    /// The person has said yes to this computer's name.
    named: bool,
    lock: Lock,
    alerts: Alerts,
}

/// What is going on now.
#[derive(Default)]
struct Now {
    /// Counts each turning on and off: what was begun before is over.
    turn: u64,
    /// Whether Tailscale says it serves the door, and to whom it is open.
    serving: bool,
    open_to: Option<Tailnet>,
    /// Tailscale's own page where the secure address is allowed.
    consent: Option<String>,
    problem: Option<String>,
    /// Why the last alert to a phone did not go.
    alert_problem: Option<String>,
    serve: Option<Child>,
    /// A sign-in begun here, and Tailscale's own page for it.
    signing_in: bool,
    sign_in: Option<Child>,
    sign_in_at: Option<String>,
    /// Tailscale takes orders on this computer only from an administrator.
    denied: bool,
}

/// This computer as Tailscale has it.
#[derive(Default)]
struct Seen {
    state: String,
    /// Its whole name there, `my-computer.tail1234.ts.net`.
    address: String,
    person: String,
    /// Whether a phone has the same sign-in. None: Tailscale did not say.
    phone: Option<bool>,
}

type Find = Box<dyn Fn() -> Option<PathBuf> + Send + Sync>;
type Tell = Arc<dyn Fn(Told) + Send + Sync>;

pub struct Phone(Arc<Inside>);

struct Inside {
    /// Where Tailscale's command is, looked for each time.
    find: Find,
    folder: Option<PathBuf>,
    withheld: Vec<String>,
    tell: Tell,
    page: Mutex<Option<PageAt>>,
    door: Mutex<Option<Arc<Door>>>,
    kept: Mutex<Kept>,
    now: Mutex<Now>,
    changed: Condvar,
}

fn hold<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tailscale's command: on PATH, or where its installer puts it. A Lillignode
/// open since before the install has a PATH without it.
pub fn find() -> Option<PathBuf> {
    let own = if cfg!(windows) {
        PathBuf::from(std::env::var_os("ProgramFiles")?).join("Tailscale").join("tailscale.exe")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/Applications/Tailscale.app/Contents/MacOS/Tailscale")
    } else {
        PathBuf::from("/usr/bin/tailscale")
    };
    crate::local::resolve_command("tailscale").or_else(|| own.is_file().then_some(own))
}

impl Phone {
    /// Runs nothing and listens nowhere until the person asks, or has turned
    /// it on before and `begin` is called.
    pub fn new(
        find: impl Fn() -> Option<PathBuf> + Send + Sync + 'static,
        folder: Option<&Path>,
        withheld: Vec<String>,
        tell: impl Fn(Told) + Send + Sync + 'static,
    ) -> Phone {
        let kept = folder
            .and_then(|folder| std::fs::read_to_string(folder.join(FILE)).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Phone(Arc::new(Inside {
            find: Box::new(find),
            folder: folder.map(Path::to_path_buf),
            withheld,
            tell: Arc::new(tell),
            page: Mutex::new(None),
            door: Mutex::new(None),
            kept: Mutex::new(kept),
            now: Mutex::default(),
            changed: Condvar::new(),
        }))
    }

    /// The page is served: a phone can be let in to it from now on, and told
    /// of what `state` says waits for the person.
    pub fn begin(&self, page: PageAt, state: Reader) {
        *hold(&self.0.page) = Some(page);
        if let Some(folder) = &self.0.folder {
            alerts::tidy(folder);
        }
        let inside = Arc::downgrade(&self.0);
        std::thread::spawn(move || {
            let mut watches = Watches::default();
            while let (Some(inside), false) =
                (inside.upgrade(), matches!(state.newer_than(u64::MAX, LOOK), Heard::Ended))
            {
                inside.tell_phones(&state, &mut watches, clock());
            }
        });
        if hold(&self.0.kept).on {
            self.0.start();
        }
    }

    /// Lillignode ends: so does everything begun here. What the person chose
    /// is kept for the next start.
    pub fn close(&self) {
        self.0.stop();
        end(hold(&self.0.now).sign_in.take());
    }

    /// How many phone visits there are now, and whether phones are let in.
    pub fn visits(&self) -> (bool, usize) {
        let on = hold(&self.0.kept).on;
        (on, hold(&self.0.door).as_ref().map_or(0, |door| door.visits()))
    }

    /// What the page asks. The answer is the whole picture, or what went
    /// wrong in words.
    pub fn handle(&self, action: &str, value: &str) -> Result<Value, String> {
        let inside = &self.0;
        match action {
            "status" => {}
            "check" => {
                crate::local::read_path_again();
                hold(&inside.now).denied = false;
            }
            "sign-in" => inside.sign_in()?,
            "name" => inside.name(value)?,
            "turn-on" => {
                let lock = Lock::new(value)?;
                // Whoever had only the PIN before is out, and their phone is told nothing more.
                let saved = inside.keep(|kept| {
                    (kept.on, kept.lock) = (true, lock);
                    kept.alerts.end();
                });
                inside.start();
                saved?;
            }
            "turn-off" => {
                // Shut first: a choice that cannot be saved still ends what is open now.
                inside.stop();
                inside.keep(|kept| {
                    kept.on = false;
                    kept.alerts.end();
                })?;
            }
            "end-visits" => {
                if let Some(door) = &*hold(&inside.door) {
                    door.end_visits();
                }
                inside.keep(|kept| kept.alerts.end())?;
            }
            "end-alerts" => inside.keep(|kept| kept.alerts.end())?,
            "alerts look" | "alerts on" | "alerts off" => return inside.alerts(action, value),
            other => return Err(format!("{other} is not something Lillignode does here.")),
        }
        Ok(inside.picture())
    }
}

impl Inside {
    fn keep(&self, change: impl FnOnce(&mut Kept)) -> Result<(), String> {
        let mut kept = hold(&self.kept);
        change(&mut kept);
        self.save(&kept)
    }

    fn save(&self, kept: &Kept) -> Result<(), String> {
        let Some(folder) = &self.folder else { return Ok(()) };
        let text = serde_json::to_string(kept).map_err(|e| e.to_string())?;
        crate::private::write_whole(folder, FILE, text).map_err(|e| {
            format!("This could not be saved ({e}). It holds until Lillignode is closed, and not after.")
        })
    }

    /// What a phone asks about alerts to itself: its own address at Apple, or
    /// for "on" all that its browser was given.
    fn alerts(&self, action: &str, value: &str) -> Result<Value, String> {
        let on = || {
            let kept = hold(&self.kept);
            let off = "Phone access is off, so no phone can get alerts. Nothing was changed.";
            kept.on.then_some(kept).ok_or(off.to_string())
        };
        drop(on()?);
        let mut endpoint = value.to_string();
        match action {
            "alerts on" => {
                let opens = hold(&self.now).open_to.as_ref().map(|to| format!("https://{}/", to.address));
                let opens =
                    opens.ok_or("Phone access is not ready yet. Alerts are not on. Try again soon.")?;
                let ready = on()?.alerts.first(value, &opens)?;
                let folder = self.folder.as_deref().ok_or("Lillignode has nowhere to keep this.")?;
                ready.send("Alerts are on.", folder, clock()).map_err(|why| match why {
                    NotSent::Gone => "Apple does not know this phone. Alerts are not on.".to_string(),
                    NotSent::Problem(why) => format!("Alerts are not on. {why}"),
                })?;
                let mut kept = hold(&self.kept);
                kept.alerts.add(&ready)?;
                self.save(&kept)?;
                drop(kept);
                endpoint = ready.endpoint().to_string();
                (self.tell)(Told::Alerts);
            }
            "alerts off" => self.keep(|kept| kept.alerts.remove(value))?,
            _ => {}
        }
        let mut kept = hold(&self.kept);
        let (key, made) = kept.alerts.public_key()?;
        if made {
            self.save(&kept)?;
        }
        Ok(json!({ "key": key, "on": kept.alerts.has(&endpoint) }))
    }

    /// Sends an alert to each phone that asked for them, where one is due.
    /// Each has a watch of its own: what reaches one phone says nothing of the next.
    fn tell_phones(&self, state: &Reader, watches: &mut Watches, at: u64) {
        let phones = {
            let kept = hold(&self.kept);
            if kept.on {
                kept.alerts.ready()
            } else {
                Vec::new()
            }
        };
        let (Some(folder), Some((_, now)), false) = (&self.folder, state.latest(), phones.is_empty()) else {
            watches.clear();
            return;
        };
        watches.retain(|endpoint, _| phones.iter().any(|phone| phone.endpoint() == endpoint));
        let waits = alerts::waiting(&now.state);
        let words = alerts::words(waits.len());
        for phone in phones {
            let watch = watches.entry(phone.endpoint().to_string()).or_default();
            // It may have been ended while the one before was on its way.
            if !watch.due(&waits, at) || !hold(&self.kept).alerts.has(phone.endpoint()) {
                continue;
            }
            let problem = match phone.send(&words, folder, clock()) {
                Ok(()) => None,
                Err(NotSent::Gone) => {
                    let _ = self.keep(|kept| kept.alerts.remove(phone.endpoint()));
                    None
                }
                Err(NotSent::Problem(why)) => Some(why),
            };
            watch.tried(&waits, problem, at);
        }
        hold(&self.now).alert_problem = watches.values().find_map(|watch| watch.problem.clone());
    }

    /// Runs one of Tailscale's commands that answers at once.
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let (worked, said) = answered(self.command(args)?, WITHIN)?;
        if worked {
            return Ok(said);
        }
        Err(self.refused(&said))
    }

    /// What a command that failed said, noting when only an administrator may.
    fn refused(&self, said: &str) -> String {
        let small = said.to_lowercase();
        if small.contains("access denied") || small.contains("permission denied") {
            hold(&self.now).denied = true;
            return "Tailscale takes this only from an administrator of this computer. Nothing was changed."
                .to_string();
        }
        said.lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or("It did not say why.")
            .to_string()
    }

    fn command(&self, args: &[&str]) -> Result<Command, String> {
        let mut run = Command::new((self.find)().ok_or("I can't find Tailscale on this computer.")?);
        crate::private::as_an_agent(&mut run, &self.withheld);
        run.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        ends_with_lillignode(&mut run);
        Ok(run)
    }

    fn look(&self) -> Result<Seen, String> {
        // Its warnings come after the JSON.
        let said = self.run(&["status", "--json"])?;
        let first = serde_json::Deserializer::from_str(&said).into_iter::<Value>().next();
        let Some(Ok(told)) = first else {
            return Err("Tailscale's answer could not be read.".to_string());
        };
        Ok(Seen::from(&told))
    }

    /// Asks Tailscale to sign in, or to go on with the sign-in it has. It
    /// gives the address of its own page, and ends once the person is done.
    fn sign_in(self: &Arc<Self>) -> Result<(), String> {
        let mut run = self.command(&["up", "--json"])?;
        {
            let mut now = hold(&self.now);
            if std::mem::replace(&mut now.signing_in, true) {
                return Ok(());
            }
            now.problem = None;
        }
        let inside = self.clone();
        // Started on the thread that waits for it: on Linux it ends with that thread.
        std::thread::spawn(move || {
            let worked = inside.signed_in(&mut run);
            let mut now = hold(&inside.now);
            (now.signing_in, now.sign_in_at) = (false, None);
            now.problem = worked.err().filter(|_| !now.denied);
        });
        Ok(())
    }

    fn signed_in(&self, run: &mut Command) -> Result<(), String> {
        let mut child = run.spawn().map_err(|e| format!("Tailscale would not start ({e})."))?;
        hold_to_lillignode(&child);
        let (out, mut err) = (child.stdout.take().expect("piped"), child.stderr.take().expect("piped"));
        hold(&self.now).sign_in = Some(child);
        let words = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = err.by_ref().take(64 * 1024).read_to_string(&mut text);
            text
        });
        for told in serde_json::Deserializer::from_reader(BufReader::new(out)).into_iter::<Value>() {
            let Ok(told) = told else { break };
            hold(&self.now).sign_in_at = told["AuthURL"].as_str().and_then(tailscales_own);
        }
        let words = words.join().unwrap_or_default();
        let child = hold(&self.now).sign_in.take();
        if child.is_some_and(|mut child| child.wait().is_ok_and(|status| status.success())) {
            return Ok(());
        }
        Err(format!("You're not signed in yet. Nothing changed. Tailscale said: {}", self.refused(&words)))
    }

    fn name(&self, name: &str) -> Result<(), String> {
        let fits = (1..=63).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !name.starts_with('-')
            && !name.ends_with('-');
        if !fits {
            return Err(
                "A name is small letters, digits and dashes, such as my-computer. Nothing was changed."
                    .to_string(),
            );
        }
        if self.look()?.name() != name {
            self.run(&["set", &format!("--hostname={name}")])?;
            // Tailscale takes a moment to give the name out.
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                let is = self.look()?.name().to_string();
                if is == name {
                    break;
                }
                if Instant::now() > until {
                    return Err(format!(
                        "Tailscale still calls this computer {is}. The name may be taken, or set on Tailscale's \
                         own page. Choose another, or keep {is}."
                    ));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        self.keep(|kept| kept.named = true)
    }

    /// Keeps Tailscale serving the door, asking again whenever it stops.
    fn start(self: &Arc<Self>) {
        let turn = self.stop();
        let inside = self.clone();
        std::thread::spawn(move || loop {
            let problem = inside.serve(turn).err();
            let mut now = hold(&inside.now);
            if now.turn != turn {
                return;
            }
            (now.serving, now.consent, now.problem) = (false, None, problem);
            let waited = inside.changed.wait_timeout_while(now, AGAIN, |now| now.turn == turn);
            if waited.unwrap_or_else(PoisonError::into_inner).0.turn != turn {
                return;
            }
        });
    }

    /// Shuts the door, ends every visit and stops Tailscale serving it.
    /// What is begun next is of the turn it gives.
    fn stop(&self) -> u64 {
        let (turn, serve) = {
            let mut now = hold(&self.now);
            now.turn += 1;
            (now.serving, now.open_to, now.consent, now.problem) = (false, None, None, None);
            (now.turn, now.serve.take())
        };
        if let Some(door) = &*hold(&self.door) {
            door.shut();
        }
        end(serve);
        self.changed.notify_all();
        turn
    }

    /// The door, made the first time it is needed.
    fn door(self: &Arc<Self>) -> Result<Arc<Door>, String> {
        let mut door = hold(&self.door);
        if let Some(door) = &*door {
            return Ok(door.clone());
        }
        let page = hold(&self.page).clone().ok_or("Lillignode's page is not open.")?;
        // Held weakly: the door is this one's, not the other way round.
        let keeper = Arc::downgrade(self);
        let tell = self.tell.clone();
        let made = Door::listen(
            page,
            move |lock| {
                if let Some(inside) = keeper.upgrade() {
                    let _ = inside.keep(|kept| kept.lock = lock.clone());
                }
            },
            move |what| tell(what),
            clock,
        )
        .map_err(|e| format!("The door could not be made ({e})."))?;
        *door = Some(made.clone());
        Ok(made)
    }

    /// Has Tailscale serve the door until it stops or this turn is over. The
    /// error is what the person is told while it is tried again.
    fn serve(self: &Arc<Self>, turn: u64) -> Result<(), String> {
        let seen = self.look()?;
        if seen.state != "Running" {
            return Err("Your phone can't reach this computer until Tailscale is on.".to_string());
        }
        if seen.person.is_empty() || seen.address.is_empty() {
            return Err(
                "This computer is not signed in to Tailscale as a person, so your phone can't be told \
                        from another. Sign in with your own account."
                    .to_string(),
            );
        }
        let port = free_port(&self.run(&["serve", "status", "--json"])?).ok_or(
            "Tailscale is already sharing other things at every address I could use. I left them alone.",
        )?;
        let (door, lock) = (self.door()?, hold(&self.kept).lock.clone());
        let to = Tailnet {
            address: if port == 443 { seen.address } else { format!("{}:{port}", seen.address) },
            person: seen.person,
        };
        let mut run = self.command(&[
            "serve",
            &format!("--https={port}"),
            &format!("http://127.0.0.1:{}", door.port()),
        ])?;
        let (out, err) = {
            // Under the lock, so that turning off meanwhile finds it to stop.
            let mut now = hold(&self.now);
            if now.turn != turn {
                return Ok(());
            }
            let mut child = run.spawn().map_err(|e| format!("Tailscale would not start ({e})."))?;
            hold_to_lillignode(&child);
            let pipes = (child.stdout.take().expect("piped"), child.stderr.take().expect("piped"));
            now.serve = Some(child);
            // The same address and person as before: visits go on.
            if now.open_to.as_ref() != Some(&to) {
                door.open(to.clone(), lock);
                now.open_to = Some(to);
            }
            pipes
        };
        let other = {
            let inside = self.clone();
            std::thread::spawn(move || inside.hear(turn, err))
        };
        let mut said = self.hear(turn, out);
        said += &other.join().unwrap_or_default();
        let mut now = hold(&self.now);
        if now.turn != turn {
            return Ok(()); // stopped, and what is kept there now is another turn's
        }
        let ended = now.serve.take();
        drop(now);
        end(ended);
        Err(format!(
            "Tailscale stopped sharing Lillignode, and is asked again. It said: {}",
            self.refused(&said)
        ))
    }

    /// Reads what `serve` prints: that the secure address must be allowed
    /// first, and where, and then that it is served.
    fn hear(&self, turn: u64, from: impl Read) -> String {
        let mut last = String::new();
        for line in BufReader::new(from.take(1024 * 1024)).lines().map_while(Result::ok) {
            let mut now = hold(&self.now);
            if now.turn != turn {
                break;
            }
            if let Some(at) = line.split_whitespace().find_map(tailscales_own) {
                now.consent = Some(at);
            }
            if line.contains("Available within") {
                (now.serving, now.consent, now.problem) = (true, None, None);
            }
            if !line.trim().is_empty() {
                last = line + "\n";
            }
        }
        last
    }

    fn picture(&self) -> Value {
        let found = (self.find)().is_some();
        let seen = if found { self.look() } else { Ok(Seen::default()) };
        let (on, named, alerts) = {
            let kept = hold(&self.kept);
            (kept.on, kept.named, kept.alerts.phones())
        };
        let door = hold(&self.door).clone();
        let now = hold(&self.now);
        let state = seen.as_ref().map(|seen| seen.state.as_str());
        let step = match state {
            _ if !found => "get",
            Err(_) => "open",
            Ok("NeedsMachineAuth") => "approve",
            Ok("Running") if on && now.serving => "phone",
            Ok("Running") if on && now.consent.is_some() => "secure",
            Ok("Running") if on => "opening",
            Ok("Running") if named => "pin",
            Ok("Running") => "name",
            Ok("Stopped" | "Starting") => "connect",
            Ok(_) => "sign-in",
        };
        let seen = seen.unwrap_or_default();
        let address = now.open_to.as_ref().filter(|_| on).map(|to| format!("https://{}/", to.address));
        // Its name was changed in Tailscale since: the address a phone knows is gone.
        let renamed = now.serving
            && now.open_to.as_ref().is_some_and(|to| {
                !seen.address.is_empty() && to.address.split(':').next() != Some(&seen.address)
            });
        let problem = if renamed {
            Some(
                "This computer has a new name in Tailscale, so your phone's address no longer works. Turn phone \
                 access off and on again, then scan the new code."
                    .to_string(),
            )
        } else {
            now.problem.clone()
        };
        json!({
            "step": step,
            "on": on,
            "system": std::env::consts::OS,
            "install": cfg!(target_os = "linux").then_some(INSTALL_LINUX),
            "allow": (cfg!(target_os = "linux") && now.denied).then_some(ALLOW_LINUX),
            "denied": now.denied,
            "name": seen.name(),
            "signing_in": now.signing_in,
            "sign_in_at": now.sign_in_at,
            "approve_at": MACHINES,
            "consent_at": now.consent,
            "address": address,
            "other_port": address.as_ref().is_some_and(|a| a.matches(':').count() > 1),
            "phone": seen.phone,
            "visits": door.as_ref().map_or(0, |door| door.visits()),
            "alerts": alerts,
            "alert_problem": now.alert_problem.as_ref().filter(|_| alerts > 0),
            "shut_for": door.as_ref().and_then(|door| door.shut_for()),
            "app_code": code(PHONE_APP),
            "open_code": address.as_deref().map(code),
            "problem": problem,
        })
    }
}

impl Seen {
    fn from(told: &Value) -> Seen {
        let me = &told["Self"];
        let user = &me["UserID"];
        let person = told["User"][user.to_string()]["LoginName"].as_str().unwrap_or("");
        let phone = told["Peer"].as_object().map(|peers| {
            peers.values().any(|peer| {
                let system = peer["OS"].as_str().unwrap_or("").to_lowercase();
                peer["UserID"] == *user && (system == "ios" || system == "android")
            })
        });
        Seen {
            state: told["BackendState"].as_str().unwrap_or("").to_string(),
            address: me["DNSName"].as_str().unwrap_or("").trim_end_matches('.').to_lowercase(),
            // A computer that belongs to no person has this name in place of one.
            person: if person == "tagged-devices" { String::new() } else { person.to_string() },
            // With no other device there is no list. A phone that is not there yet is not "not said".
            phone: phone.or_else(|| me.is_object().then_some(false)),
        }
    }

    fn name(&self) -> &str {
        self.address.split('.').next().unwrap_or("")
    }
}

/// An address of Tailscale's own that a person can be sent to.
fn tailscales_own(at: &str) -> Option<String> {
    let plain =
        at.starts_with(TAILSCALE) && at.bytes().all(|b| b.is_ascii_graphic() && !b"\"'<>\\`".contains(&b));
    plain.then(|| at.to_string())
}

/// The first port Tailscale serves nothing at, from what it says it serves:
/// for good, for as long as a command runs, or to the internet.
fn free_port(served: &str) -> Option<u16> {
    let all: Value = serde_json::Deserializer::from_str(served).into_iter().next()?.ok()?;
    let mut parts = vec![&all];
    parts.extend(all["Foreground"].as_object().into_iter().flat_map(|f| f.values()));
    let taken = |port: u16| {
        parts.iter().any(|part| {
            let at = |name: &str, key: &dyn Fn(&str) -> bool| {
                part[name].as_object().is_some_and(|all| all.keys().any(|k| key(k)))
            };
            let ends = format!(":{port}");
            at("TCP", &|k| k == port.to_string())
                || at("Web", &|k| k.ends_with(&ends))
                || at("AllowFunnel", &|k| k.ends_with(&ends))
        })
    };
    PORTS.into_iter().find(|port| !taken(*port))
}

/// A code a phone's camera reads: its size in squares, and the dark ones as
/// an SVG path.
fn code(text: &str) -> Value {
    let Ok(code) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else {
        return Value::Null;
    };
    let size = code.size();
    let mut path = String::new();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            // Outside the code nothing is dark, so a run ends at its edge.
            let run = (x..).take_while(|x| code.get_module(*x, y)).count() as i32;
            if run > 0 {
                path += &format!("M{x} {y}h{run}v1h-{run}z");
            }
            x += run + 1;
        }
    }
    json!({ "size": size, "path": path })
}

fn end(child: Option<Child>) {
    if let Some(mut child) = child {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Before it starts: no window, and on Linux it ends when Lillignode does,
/// however that comes about.
fn ends_with_lillignode(run: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        run.creation_flags(0x0800_0000);
    }
    #[cfg(target_os = "macos")]
    run.env("TAILSCALE_BE_CLI", "1");
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: one system call that touches no memory, allowed between fork and exec.
        unsafe {
            run.pre_exec(|| match libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            })
        };
    }
    #[cfg(not(any(windows, unix)))]
    let _ = run;
}

/// Windows: the same, through a job that ends what is in it when Lillignode's
/// handle to it goes.
fn hold_to_lillignode(child: &Child) {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects as jobs;
        static JOB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        // SAFETY: the handles are this process's own, and `limits` outlives the call that reads it.
        unsafe {
            let job = *JOB.get_or_init(|| {
                let job = jobs::CreateJobObjectW(std::ptr::null(), std::ptr::null());
                let mut limits: jobs::JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = jobs::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                jobs::SetInformationJobObject(
                    job,
                    jobs::JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    std::mem::size_of_val(&limits) as u32,
                );
                job as usize
            });
            jobs::AssignProcessToJobObject(job as _, child.as_raw_handle() as _);
        }
    }
    #[cfg(not(windows))]
    let _ = child;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::CardState;
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};

    /// Two phones, a and b, that asked for alerts, one card that waits, and a
    /// stand-in for Apple.
    struct Two {
        phone: Phone,
        apple: TcpListener,
        reader: Reader,
        folder: PathBuf,
        _publisher: crate::snapshot::Publisher,
        _alone: MutexGuard<'static, ()>,
    }

    impl Two {
        fn new() -> Two {
            // The stand-in's address is the whole process's: one test at a time.
            static ALONE: Mutex<()> = Mutex::new(());
            let alone = hold(&ALONE);
            let apple = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            std::env::set_var("LILLIGNODE_ALERTS_AT", format!("http://{}", apple.local_addr().unwrap()));
            let folder = std::env::temp_dir().join(format!("lillignode-two-phones-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let phone = Phone::new(|| None, Some(&folder), Vec::new(), |_| {});
            hold(&phone.0.kept).alerts.public_key().unwrap();
            let mut kept = serde_json::to_value(&*hold(&phone.0.kept)).unwrap();
            let one = |name: &str| {
                json!({ "endpoint": format!("https://web.push.apple.com/{name}"), "keys": {
                    "p256dh": "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
                    "auth": "BTBZMqHH6r4Tts7J_aSIgg",
                }})
            };
            kept["on"] = json!(true);
            kept["alerts"]["phones"] = json!([one("a"), one("b")]);
            *hold(&phone.0.kept) = serde_json::from_value(kept).unwrap();
            let (publisher, reader) = crate::snapshot::channel();
            let mut now = crate::snapshot::tests::published(0);
            now.state.handoffs = Some(vec![crate::alerts::tests::card("a", CardState::Waiting, None)]);
            publisher.publish(now);
            Two { phone, apple, reader, folder, _publisher: publisher, _alone: alone }
        }

        /// Tells the phones, `answer` being what Apple says to each: the
        /// phones an alert was sent to, in order.
        fn tell(&self, watches: &mut Watches, at: u64, answer: impl Fn(&str) -> &str + Sync) -> Vec<String> {
            std::thread::scope(|scope| {
                let apple = scope.spawn(|| {
                    let mut told = Vec::new();
                    loop {
                        let mut asked = BufReader::new(self.apple.accept().unwrap().0);
                        let mut line = String::new();
                        asked.read_line(&mut line).unwrap();
                        let Some(name) = line.strip_prefix("POST /").and_then(|l| l.split(' ').next()) else {
                            return told;
                        };
                        let status = answer(name);
                        told.push(name.to_string());
                        let mut to = asked.get_ref();
                        write!(to, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .unwrap();
                        let _ = to.shutdown(std::net::Shutdown::Write);
                        let _ = asked.read_to_end(&mut Vec::new());
                    }
                });
                self.phone.0.tell_phones(&self.reader, watches, at);
                TcpStream::connect(self.apple.local_addr().unwrap()).unwrap().write_all(b"END\n").unwrap();
                apple.join().unwrap()
            })
        }
    }

    impl Drop for Two {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn a_phone_next_in_line_is_told_nothing_once_alerts_are_ended() {
        let two = Two::new();
        let told = two.tell(&mut Watches::default(), clock(), |_| {
            two.phone.0.keep(|kept| kept.alerts.end()).unwrap();
            "201 Created"
        });
        assert_eq!(told, ["a"]);
    }

    #[test]
    fn a_phone_an_alert_did_not_reach_is_told_later_and_the_other_not_twice() {
        let two = Two::new();
        let problem = || hold(&two.phone.0.now).alert_problem.is_some();
        let (mut watches, start) = (Watches::default(), clock());
        let told =
            two.tell(&mut watches, start, |name| if name == "a" { "201 Created" } else { "503 Unavailable" });
        assert_eq!((told, problem()), (vec!["a".to_string(), "b".to_string()], true));
        let told = two.tell(&mut watches, start + 3_600_000, |_| "201 Created");
        assert_eq!((told, problem()), (vec!["b".to_string()], false));
    }
}
