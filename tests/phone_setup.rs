//! Setting up a phone, step by step, against a stand-in for Tailscale's own
//! command (`examples/tailscale_standin.rs`). No test runs the real one.

mod common;

use common::Scratch;
use lillignode::phone_door::Told;
use lillignode::phone_setup::Phone;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PIN: &str = "402917";

struct Stand {
    phone: Phone,
    dir: Scratch,
    told: Arc<Mutex<Vec<Told>>>,
}

fn command(dir: &Scratch) -> PathBuf {
    dir.join(if cfg!(windows) { "tailscale.exe" } else { "tailscale" })
}

fn phone(dir: &Scratch, told: &Arc<Mutex<Vec<Told>>>) -> Phone {
    let (at, told) = (command(dir), told.clone());
    let phone = Phone::new(
        move || at.is_file().then(|| at.clone()),
        Some(dir),
        Vec::new(),
        move |what| told.lock().unwrap().push(what),
    );
    // Nothing answers there: what is behind the door is not looked at here.
    phone.begin(Arc::new(|| (9, "word".to_string())), lillignode::snapshot::channel().1);
    phone
}

/// A computer where Tailscale is as `so` says: over a new, signed-in one.
fn stand(name: &str, so: Value) -> Stand {
    let dir = Scratch::new(name);
    let name = if cfg!(windows) { "tailscale_standin.exe" } else { "tailscale_standin" };
    // Beside the tests' own folder, which is not at the same depth in every cargo.
    let built = std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|dir| dir.join("examples").join(name))
        .find(|at| at.is_file())
        .expect("build the examples first: `cargo build --examples`, or `cargo test` for everything");
    // A link where there are links: a program just copied can still be busy when it is first run.
    #[cfg(unix)]
    std::os::unix::fs::symlink(built, command(&dir)).unwrap();
    #[cfg(windows)]
    std::fs::copy(built, command(&dir)).unwrap();
    let told = Arc::default();
    let s = Stand { phone: phone(&dir, &told), dir, told };
    let mut all =
        json!({ "state": "Running", "name": "desktop-1a2b3c", "https": true, "person": "me@example.com" });
    all.as_object_mut().unwrap().extend(so.as_object().unwrap().clone());
    s.write(&all);
    s
}

impl Stand {
    fn write(&self, so: &Value) {
        std::fs::write(command(&self.dir).with_extension("json"), so.to_string()).unwrap();
    }

    fn now_so(&self, what: &str, is: Value) {
        let text = std::fs::read_to_string(command(&self.dir).with_extension("json")).unwrap();
        let mut so: Value = serde_json::from_str(&text).unwrap();
        so[what] = is;
        self.write(&so);
    }

    fn ask(&self, action: &str, value: &str) -> Value {
        self.phone.handle(action, value).unwrap_or_else(|why| panic!("{action}: {why}"))
    }

    fn until(&self, what: &str, is: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let now = self.ask("status", "");
            if is(&now) {
                return now;
            }
            assert!(Instant::now() < end, "never {what}: {now}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn step(&self, step: &str) -> Value {
        self.until(step, |now| now["step"] == step)
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(command(&self.dir).with_extension("calls")).unwrap_or_default()
    }

    /// What `serve` was told: the port a phone is sent to, and the door behind
    /// it. The first is where `serve` itself listens while it runs.
    fn serving(&self) -> (u16, u16, u16) {
        let said = std::fs::read_to_string(command(&self.dir).with_extension("serving")).unwrap();
        let mut parts = said.split(' ').map(|part| part.rsplit(':').next().unwrap().parse().unwrap());
        (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap())
    }

    /// What the door says to a phone at `address`: its status and the rest.
    fn knock(&self, address: &str, request: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.serving().2)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let head = format!(
            "{request} HTTP/1.1\r\nHost: {address}\r\nTailscale-User-Login: me@example.com\r\n\
             Origin: https://{address}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        let mut said = String::new();
        let _ = stream.read_to_string(&mut said);
        said
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        self.phone.close();
    }
}

#[test]
fn a_new_computer_is_taken_through_every_step() {
    let s = stand("phone-new", json!({ "state": "NeedsLogin", "https": false }));
    let kept = command(&s.dir).with_extension("away");
    std::fs::rename(command(&s.dir), &kept).unwrap();
    assert_eq!(s.ask("status", "")["step"], "get", "no Tailscale yet");
    std::fs::rename(&kept, command(&s.dir)).unwrap();
    assert_eq!(s.ask("status", "")["step"], "sign-in", "noticed by itself once it is there");

    s.ask("sign-in", "");
    let now = s.until("a page to sign in at", |now| now["sign_in_at"].is_string());
    assert_eq!(now["sign_in_at"], "https://login.tailscale.com/a/standin");
    s.ask("sign-in", "");
    assert_eq!(s.calls().matches("up --json").count(), 1, "pressed twice, asked once");
    s.now_so("state", json!("Running"));

    let now = s.step("name");
    assert_eq!(now["name"], "desktop-1a2b3c");
    let now = s.ask("name", "my-computer");
    assert_eq!((&now["step"], &now["name"]), (&json!("pin"), &json!("my-computer")));
    assert!(!s.calls().contains("serve --https"), "nothing is shared before there is a PIN");

    s.ask("turn-on", PIN);
    let now = s.step("secure");
    assert_eq!(now["consent_at"], "https://login.tailscale.com/f/serve?node=standin");
    s.now_so("https", json!(true));

    let now = s.step("phone");
    assert_eq!(now["address"], "https://my-computer.tail1.ts.net/");
    assert_eq!(now["consent_at"], Value::Null, "allowed: not asked for again");
    assert_eq!(now["phone"], false, "someone else's phone does not count");
    assert!(now["app_code"]["size"].as_i64() > Some(20) && now["open_code"]["path"].is_string());
    assert_ne!(now["app_code"], now["open_code"]);
    s.now_so("phone", json!("iOS"));
    s.until("a phone seen", |now| now["phone"] == true);

    let said = s.knock("my-computer.tail1.ts.net", "POST /pin", &format!("pin={PIN}"));
    assert!(said.contains("Set-Cookie: __Host-lillignode="), "{said}");
    assert_eq!(s.ask("status", "")["visits"], 1);
    assert_eq!(*s.told.lock().unwrap(), [Told::LetIn]);
    assert_eq!(s.ask("end-visits", "")["visits"], 0);
}

#[test]
fn turning_off_shuts_the_door_and_stops_the_sharing() {
    let s = stand("phone-off", json!({}));
    s.ask("name", "desktop-1a2b3c");
    assert!(!s.calls().contains("set "), "a name that is kept is not set");
    s.ask("turn-on", PIN);
    s.step("phone");
    let address = "desktop-1a2b3c.tail1.ts.net";
    s.knock(address, "POST /pin", &format!("pin={PIN}"));
    let serve = s.serving().0;
    TcpStream::connect(("127.0.0.1", serve)).expect("Tailscale shares it");
    let now = s.ask("turn-off", "");
    TcpStream::connect(("127.0.0.1", serve)).expect_err("and no longer does");
    assert_eq!((&now["on"], &now["visits"], &now["address"]), (&json!(false), &json!(0), &Value::Null));
    assert_eq!(now["step"], "pin");
    assert!(s.knock(address, "GET /", "").starts_with("HTTP/1.1 403"));
    // Off is kept: another start of Lillignode opens nothing.
    let again =
        Stand { phone: phone(&s.dir, &s.told), dir: Scratch::new("phone-off-2"), told: s.told.clone() };
    assert_eq!(again.ask("status", "")["on"], false);
    assert_eq!(s.calls().matches("serve --https").count(), 1);
}

#[test]
fn on_is_kept_with_the_wrong_pins_and_never_the_pin() {
    let s = stand("phone-kept", json!({}));
    s.ask("name", "desktop-1a2b3c");
    s.ask("turn-on", PIN);
    s.step("phone");
    for _ in 0..5 {
        s.knock("desktop-1a2b3c.tail1.ts.net", "POST /pin", "pin=000001");
    }
    assert_eq!(s.ask("status", "")["shut_for"], 15);
    let file = std::fs::read_to_string(s.dir.join("phone.json")).unwrap();
    assert!(!file.contains(PIN) && !file.contains("example.com"), "no PIN and no account: {file}");
    assert!(lillignode::private::is_private(&s.dir.join("phone.json")));
    s.phone.close();
    let again = phone(&s.dir, &s.told);
    let on_again = || {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let now = again.handle("status", "").unwrap();
            if now["step"] == "phone" {
                return now;
            }
            assert!(Instant::now() < end, "never on again: {now}");
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    assert_eq!(on_again()["shut_for"], 15, "a restart does not give the guesses back");
    // A new PIN, chosen at the computer, starts afresh.
    again.handle("turn-on", "918273").unwrap();
    assert_eq!(on_again()["shut_for"], Value::Null);
    again.close();
}

#[test]
fn a_phone_that_asked_for_alerts_is_forgotten_with_every_way_in() {
    for ends in [("turn-off", ""), ("turn-on", "918273"), ("end-visits", ""), ("end-alerts", "")] {
        let s = stand("phone-alerts", json!({}));
        s.ask("name", "desktop-1a2b3c");
        s.ask("turn-on", PIN);
        let key = s.ask("alerts look", "")["key"].clone();
        s.phone.close();
        let at = s.dir.join("phone.json");
        let mut kept: Value = serde_json::from_str(&std::fs::read_to_string(&at).unwrap()).unwrap();
        let theirs = "https://web.push.apple.com/a";
        kept["alerts"]["phones"] = json!([{ "endpoint": theirs, "keys": { "p256dh": "", "auth": "" } }]);
        std::fs::write(&at, kept.to_string()).unwrap();
        let left = s.dir.join("alert-1.bin");
        std::fs::write(&left, "").unwrap();
        let again = Stand {
            phone: phone(&s.dir, &s.told),
            dir: Scratch::new("phone-alerts-2"),
            told: s.told.clone(),
        };
        assert_eq!(again.ask("status", "")["alerts"], 1);
        assert!(!left.exists(), "an alert stopped on its way is left behind");
        assert_eq!(again.ask("alerts look", theirs), json!({ "key": key, "on": true }), "the key is kept");
        assert_eq!(again.ask(ends.0, ends.1)["alerts"], 0, "{}", ends.0);
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&at).unwrap()).unwrap();
        assert_eq!(kept["alerts"]["phones"], json!([]), "{}", ends.0);
    }
}

/// Every way that ends alerts ends one being turned on too, though Apple takes
/// its first alert afterwards.
#[test]
fn alerts_ended_while_a_phone_turns_them_on_stay_ended() {
    let apple = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let home = Scratch::new("phone-alerts-curl");
    std::fs::write(home.join(".curlrc"), "header = \"X-Mine: 1\"\n").unwrap();
    // Read by this test alone.
    std::env::set_var("LILLIGNODE_ALERTS_AT", format!("http://{}", apple.local_addr().unwrap()));
    std::env::set_var("CURL_HOME", &*home);
    let theirs = json!({
        "endpoint": "https://web.push.apple.com/a",
        "keys": {
            "p256dh": "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
            "auth": "BTBZMqHH6r4Tts7J_aSIgg",
        },
    })
    .to_string();
    for ends in [
        None,
        Some(("turn-off", "")),
        Some(("turn-on", "918273")),
        Some(("end-visits", "")),
        Some(("end-alerts", "")),
    ] {
        let s = stand("phone-alerts-meanwhile", json!({}));
        s.ask("name", "desktop-1a2b3c");
        s.ask("turn-on", PIN);
        s.step("phone");
        s.ask("alerts look", "");
        let answer = std::thread::scope(|scope| {
            let asked = scope.spawn(|| s.phone.handle("alerts on", &theirs));
            let (mut sent, _) = apple.accept().unwrap();
            let (mut head, mut byte) = (Vec::new(), [0]);
            while !head.ends_with(b"\r\n\r\n") {
                sent.read_exact(&mut byte).unwrap();
                head.push(byte[0]);
            }
            assert!(
                !String::from_utf8_lossy(&head).contains("X-Mine"),
                "the person's own curl settings were used"
            );
            if let Some((action, value)) = ends {
                s.ask(action, value);
            }
            sent.write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
            // Its body is read too, so that closing does not cut the answer short.
            let _ = sent.shutdown(std::net::Shutdown::Write);
            let _ = std::io::copy(&mut sent, &mut std::io::sink());
            asked.join().unwrap()
        });
        assert_eq!(s.ask("status", "")["alerts"], u8::from(ends.is_none()), "{ends:?}");
        assert_eq!(answer.is_ok(), ends.is_none(), "{ends:?}: {answer:?}");
    }
}

#[test]
fn what_tailscale_shares_already_is_left_alone() {
    let served = json!({
        "TCP": { "443": { "HTTPS": true } },
        "Foreground": { "x": { "Web": { "desktop-1a2b3c.tail1.ts.net:8443": {} } } },
    });
    let s = stand("phone-shared", json!({ "served": served }));
    s.ask("name", "desktop-1a2b3c");
    s.ask("turn-on", PIN);
    let now = s.step("phone");
    assert_eq!(now["address"], "https://desktop-1a2b3c.tail1.ts.net:10443/");
    assert_eq!(now["other_port"], true);
    assert_eq!(s.serving().1, 10443);
    assert!(s.knock("desktop-1a2b3c.tail1.ts.net:10443", "GET /", "").starts_with("HTTP/1.1 200"));

    s.now_so(
        "served",
        json!({ "TCP": { "443": {}, "8443": {} }, "AllowFunnel": { "a.ts.net:10443": true } }),
    );
    s.ask("turn-on", PIN);
    let now = s.until("a reason", |now| now["problem"].is_string());
    assert!(now["problem"].as_str().unwrap().contains("I left them alone"), "{now}");
    assert_eq!(s.calls().matches("serve --https").count(), 1);
}

#[test]
fn each_thing_that_goes_wrong_is_said() {
    let s = stand("phone-wrong", json!({ "down": true }));
    assert_eq!(s.ask("status", "")["step"], "open");
    s.now_so("down", json!(false));
    for (state, step) in [("Stopped", "connect"), ("NeedsMachineAuth", "approve"), ("NoState", "sign-in")] {
        s.now_so("state", json!(state));
        assert_eq!(s.ask("status", "")["step"], step);
    }
    s.now_so("state", json!("Running"));

    for bad in ["", "My-Computer", "a b", "-a", "a-", "x;y", &"a".repeat(64)] {
        assert!(s.phone.handle("name", bad).is_err(), "{bad}");
    }
    s.now_so("fixed", json!(true));
    let why = s.phone.handle("name", "my-computer").unwrap_err();
    assert!(why.contains("still calls this computer desktop-1a2b3c"), "{why}");
    assert_eq!(s.ask("status", "")["step"], "name", "not taken as agreed");

    s.now_so("denied", json!(true));
    let why = s.phone.handle("name", "my-computer").unwrap_err();
    assert!(why.contains("administrator") && why.contains("Nothing was changed"), "{why}");
    let now = s.ask("status", "");
    assert_eq!(now["denied"], true);
    assert_eq!(now["allow"].is_string(), cfg!(target_os = "linux"));
    s.now_so("denied", json!(false));
    assert_eq!(s.ask("check", "")["denied"], false);

    s.ask("name", "desktop-1a2b3c");
    assert!(s.phone.handle("turn-on", "123456").unwrap_err().contains("too easy"));
    assert_eq!(s.ask("status", "")["on"], false);
    assert!(s.phone.handle("format", "").is_err());

    s.now_so("person", json!("tagged-devices"));
    s.ask("turn-on", PIN);
    let now = s.until("a reason", |now| now["problem"].is_string());
    assert!(now["problem"].as_str().unwrap().contains("as a person"), "{now}");
}

#[test]
fn tailscale_going_off_and_coming_back_needs_nothing_from_the_person() {
    let s = stand("phone-back", json!({}));
    s.ask("name", "desktop-1a2b3c");
    s.ask("turn-on", PIN);
    s.step("phone");
    s.knock("desktop-1a2b3c.tail1.ts.net", "POST /pin", &format!("pin={PIN}"));
    s.now_so("state", json!("Stopped"));
    let now = s.until("off, and said", |now| {
        now["step"] == "connect"
            && now["problem"].as_str().is_some_and(|p| p.contains("until Tailscale is on"))
    });
    assert_eq!(now["on"], true);
    s.ask("sign-in", ""); // Tailscale's own way of going on
    let now = s.step("phone");
    assert_eq!(now["problem"], Value::Null);
    s.now_so("name", json!("renamed"));
    let now = s.ask("status", "");
    assert!(now["problem"].as_str().unwrap().contains("a new name"), "{now}");
}
