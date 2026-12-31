//! Alerts on a phone when something waits for the person and the page is not
//! open there.
//!
//! A phone that asks for them is given an address by Apple, and hands it over
//! with two keys of its own. An alert is a few fixed words and a count,
//! encrypted here so that only that phone can read them, and sent from this
//! computer straight to that address with the system's own `curl`. Apple
//! learns that an alert was sent, when, from where and to which phone, and
//! not what it says. No account, no server and nobody else is in between.
//!
//! What is sent, and how: RFC 8291 (its encryption), RFC 8188 (its form), RFC
//! 8292 (the signature that ties an address to this computer) and Apple's
//! declarative web push, which shows it with no program of ours on the phone.

use crate::handoff::CardState;
use crate::snapshot::StateCopy;
use aes_gcm::aead::{Aead, KeyInit};
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::sec1::ToSec1Point;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::SystemTime;

/// What waits for the person by its name, and since when (milliseconds since 1970).
pub type Waits = BTreeMap<String, u64>;

const SECOND: u64 = 1000;
/// How long something waits before a phone is told: one answered at the
/// computer meanwhile is never told.
const WAITS: u64 = 30 * SECOND;
/// The least time between two alerts. It doubles with each that fails, up to 32 times.
const BETWEEN: u64 = 60 * SECOND;
/// How long Apple keeps an alert for a phone that is off, in seconds.
const KEEP: u32 = 4 * 60 * 60;
const MOST_PHONES: usize = 5;
/// The end of every address Apple gives out.
const APPLES: &str = ".push.apple.com";
/// Who sends, which Apple asks for: the project, and nobody in particular.
const SENDER: &str = "https://github.com/kuma-djt/lillignode";

/// What is kept: this computer's key, and the phones that asked.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    key: String,
    phones: Vec<Phone>,
    /// Counts each `end`: a phone that asked before it is not added after it.
    #[serde(skip)]
    ended: u64,
}

/// Where one phone's alerts go, and its keys, as its browser gave them.
#[derive(Clone, Serialize, Deserialize)]
struct Phone {
    endpoint: String,
    keys: Keys,
    /// The page a press on an alert opens.
    #[serde(default)]
    opens: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Keys {
    p256dh: String,
    auth: String,
}

/// Why an alert did not go.
#[derive(Debug, PartialEq, Eq)]
pub enum NotSent {
    /// Apple knows no such phone any more: alerts were turned off on it.
    Gone,
    Problem(String),
}

/// One alert, ready to go to one phone.
pub struct Ready {
    to: Phone,
    key: SigningKey,
    ended: u64,
}

fn encoded(bytes: &[u8]) -> String {
    crate::host::b64_encode(bytes).trim_end_matches('=').replace('+', "-").replace('/', "_")
}

fn decoded(text: &str) -> Option<Vec<u8>> {
    crate::host::b64_decode(&text.replace('-', "+").replace('_', "/"))
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| format!("This computer gave no random numbers ({e})."))?;
    Ok(bytes)
}

fn new_key() -> Result<p256::SecretKey, String> {
    loop {
        // All but a few of the 2^256 numbers are keys.
        if let Ok(key) = p256::SecretKey::from_slice(&random::<32>()?) {
            return Ok(key);
        }
    }
}

/// Apple's own host in `endpoint`, if that is what it names.
fn host(endpoint: &str) -> Option<&str> {
    let plain = endpoint.len() <= 1000
        && endpoint.bytes().all(|b| b.is_ascii_graphic() && !b"\"'\\<>`{}[]".contains(&b));
    let (host, _) = endpoint.strip_prefix("https://")?.split_once('/')?;
    let named = host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    (plain && named && host.ends_with(APPLES)).then_some(host)
}

impl Alerts {
    pub fn phones(&self) -> usize {
        self.phones.len()
    }

    pub fn has(&self, endpoint: &str) -> bool {
        self.phones.iter().any(|phone| phone.endpoint == endpoint)
    }

    /// The public half of this computer's key, which a phone asks Apple for an
    /// address with. The key is made the first time; true if it was now.
    pub fn public_key(&mut self) -> Result<(String, bool), String> {
        let made = self.signing_key().is_none();
        if made {
            self.key = encoded(&new_key()?.to_bytes());
            self.phones.clear();
        }
        let key = self.signing_key().ok_or("This computer's key for alerts could not be made.")?;
        Ok((public_half(&key), made))
    }

    fn signing_key(&self) -> Option<SigningKey> {
        SigningKey::from_slice(&decoded(&self.key)?).ok()
    }

    /// An alert for the phone that `asked`, as its browser words it, to be
    /// sent before it is added: one that Apple does not take is not kept.
    pub fn first(&self, asked: &str, opens: &str) -> Result<Ready, String> {
        const UNREADABLE: &str = "What the phone sent could not be read. Alerts are not on.";
        let mut to: Phone = serde_json::from_str(asked).map_err(|_| UNREADABLE)?;
        if host(&to.endpoint).is_none() {
            return Err("Alerts go through Apple to an iPhone or iPad only, and this is neither. \
                        Alerts are not on."
                .into());
        }
        locked(b"", &to.keys, &new_key()?, &random()?).ok_or(UNREADABLE)?;
        self.room_for(&to)?;
        to.opens = opens.to_string();
        Ok(Ready { to, key: self.signing_key().ok_or(UNREADABLE)?, ended: self.ended })
    }

    fn room_for(&self, phone: &Phone) -> Result<(), String> {
        if self.phones.len() < MOST_PHONES || self.has(&phone.endpoint) {
            return Ok(());
        }
        Err(format!("{MOST_PHONES} phones get alerts already. End them all at the computer to begin again."))
    }

    /// Adds the phone that took `sent`, unless alerts were ended while it was on its way.
    pub fn add(&mut self, sent: &Ready) -> Result<(), String> {
        if self.ended != sent.ended {
            return Err("Alerts were ended at the computer meanwhile. Alerts are not on.".into());
        }
        self.room_for(&sent.to)?;
        self.remove(&sent.to.endpoint);
        self.phones.push(sent.to.clone());
        Ok(())
    }

    pub fn remove(&mut self, endpoint: &str) {
        self.phones.retain(|phone| phone.endpoint != endpoint);
    }

    /// Every phone is forgotten. The key stays: a phone that asks again gets
    /// its address by the same one.
    pub fn end(&mut self) {
        self.phones.clear();
        self.ended += 1;
    }

    pub fn ready(&self) -> Vec<Ready> {
        let Some(key) = self.signing_key() else { return Vec::new() };
        self.phones.iter().map(|to| Ready { to: to.clone(), key: key.clone(), ended: self.ended }).collect()
    }
}

fn public_half(key: &SigningKey) -> String {
    encoded(key.verifying_key().to_sec1_point(false).as_bytes())
}

/// What an alert says. No name of an agent, a project or a file is in it.
pub fn words(waiting: usize) -> String {
    match waiting {
        1 => "Something waits for you.".to_string(),
        n => format!("{n} things wait for you."),
    }
}

/// `text` as only the holder of `to` can read it (RFC 8291). `own` is a key
/// for this one alert, and `salt` its salt. None: `to` is not a phone's keys.
fn locked(text: &[u8], to: &Keys, own: &p256::SecretKey, salt: &[u8; 16]) -> Option<Vec<u8>> {
    let theirs = decoded(&to.p256dh)?;
    let secret = decoded(&to.auth).filter(|secret| secret.len() == 16)?;
    let their_key = p256::PublicKey::from_sec1_bytes(&theirs).ok().filter(|_| theirs.len() == 65)?;
    let ours = own.public_key().to_sec1_point(false);
    let shared = p256::ecdh::diffie_hellman(own.to_nonzero_scalar(), their_key.as_affine());
    let mut both = b"WebPush: info\0".to_vec();
    both.extend_from_slice(&theirs);
    both.extend_from_slice(ours.as_bytes());
    let from = |salt: &[u8], of: &[u8], what: &[u8], out: &mut [u8]| {
        hkdf::Hkdf::<sha2::Sha256>::new(Some(salt), of).expand(what, out).ok()
    };
    let (mut agreed, mut key, mut nonce) = ([0; 32], [0; 16], [0; 12]);
    from(&secret, shared.raw_secret_bytes(), &both, &mut agreed)?;
    from(salt, &agreed, b"Content-Encoding: aes128gcm\0", &mut key)?;
    from(salt, &agreed, b"Content-Encoding: nonce\0", &mut nonce)?;
    // One record, and the mark that it is the last.
    let record = [text, &[2]].concat();
    let sealed = aes_gcm::Aes128Gcm::new_from_slice(&key).ok()?.encrypt(&nonce.into(), &record[..]).ok()?;
    let mut body = salt.to_vec();
    body.extend_from_slice(&4096u32.to_be_bytes());
    body.push(ours.as_bytes().len() as u8);
    body.extend_from_slice(ours.as_bytes());
    body.extend_from_slice(&sealed);
    Some(body)
}

/// The signature Apple asks for (RFC 8292): this computer's key, the host it
/// is good for, and until when. The same for six hours, as Apple wants no new
/// one more than once an hour, and good for at most twelve.
fn signed(host: &str, key: &SigningKey, now: u64) -> String {
    const SIX_HOURS: u64 = 6 * 60 * 60;
    let until = (now / SECOND / SIX_HOURS + 2) * SIX_HOURS;
    let head = encoded(json!({ "typ": "JWT", "alg": "ES256" }).to_string().as_bytes());
    let says = json!({ "aud": format!("https://{host}"), "exp": until, "sub": SENDER });
    let text = format!("{head}.{}", encoded(says.to_string().as_bytes()));
    let mark: Signature = key.sign(text.as_bytes());
    format!("vapid t={text}.{}, k={}", encoded(&mark.to_bytes()), public_half(key))
}

impl Ready {
    pub fn endpoint(&self) -> &str {
        &self.to.endpoint
    }

    /// Sends `words` to the phone, waiting up to 15 seconds for Apple's answer.
    /// `folder` is Lillignode's own.
    pub fn send(&self, words: &str, folder: &Path, now: u64) -> Result<(), NotSent> {
        let problem = |why: String| NotSent::Problem(why);
        let endpoint = &self.to.endpoint;
        let host = host(endpoint).ok_or_else(|| problem("This phone's address is not Apple's.".into()))?;
        let says = json!({
            "web_push": 8030,
            "notification": { "title": "Lillignode", "body": words, "navigate": self.to.opens },
        });
        let own = new_key().map_err(problem)?;
        let body = locked(says.to_string().as_bytes(), &self.to.keys, &own, &random().map_err(problem)?)
            .ok_or_else(|| problem("This phone's keys could not be used.".into()))?;
        // For `curl` to read, and its own: two may go at once. Nobody else can make sense of it.
        let file = folder.join(format!("alert-{}.bin", uuid::Uuid::new_v4().simple()));
        std::fs::write(&file, body).map_err(|e| {
            let _ = std::fs::remove_file(&file);
            problem(format!("The alert could not be written ({e})."))
        })?;
        // Only a stand-in on this machine may take Apple's place: the checks have one.
        let stand_in =
            std::env::var("LILLIGNODE_ALERTS_AT").ok().filter(|at| at.starts_with("http://127.0.0.1:"));
        let (at, by) = match &stand_in {
            Some(at) => (endpoint.replacen(&format!("https://{host}"), at, 1), "=http"),
            None => (endpoint.clone(), "=https"),
        };
        let answered = post(&at, by, &signed(host, &self.key, now), &file);
        let _ = std::fs::remove_file(&file);
        match answered.map_err(problem)?.as_str() {
            "200" | "201" | "202" => Ok(()),
            "404" | "410" => Err(NotSent::Gone),
            "000" => Err(problem("Apple could not be reached. Is this computer online?".into())),
            code => Err(problem(format!("Apple did not take it (it answered {code})."))),
        }
    }
}

/// Takes out what a Lillignode stopped in the middle of an alert left behind.
pub fn tidy(folder: &Path) {
    for left in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = left.file_name();
        if name.to_str().is_some_and(|name| name.starts_with("alert-") && name.ends_with(".bin")) {
            let _ = std::fs::remove_file(left.path());
        }
    }
}

/// Sends what is in `file` to `at` with the system's own `curl`, and gives the
/// number it was answered with: 000 for none. The address and the signature
/// are handed over where no other program's list of commands shows them.
fn post(at: &str, by: &str, signature: &str, file: &Path) -> Result<String, String> {
    let mut run = Command::new("curl");
    crate::private::not_from_here(&mut run)
        // First, as curl wants it: the person's own settings for curl are not read.
        .arg("-q")
        .args(["-sS", "--proto", by, "--max-time", "15", "--write-out", "\n%{http_code}", "--config", "-"])
        .arg("--data-binary")
        .arg(format!("@{}", file.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut run, 0x0800_0000);
    let failed = |e: std::io::Error| format!("curl, which sends alerts, could not be run ({e}).");
    let mut child = run.spawn().map_err(failed)?;
    let asks = format!(
        "url = \"{at}\"\nheader = \"Authorization: {signature}\"\nheader = \"Content-Encoding: aes128gcm\"\n\
         header = \"Content-Type: application/octet-stream\"\nheader = \"TTL: {KEEP}\"\n\
         header = \"Urgency: high\"\nheader = \"Topic: waiting\"\n"
    );
    // Closed when it is dropped, which is what curl waits for.
    let told = child.stdin.take().map(|mut to| to.write_all(asks.as_bytes()));
    let said = child.wait_with_output().map_err(failed)?;
    told.transpose().map_err(failed)?;
    let said = String::from_utf8_lossy(&said.stdout);
    Ok(said.rsplit('\n').next().unwrap_or("").to_string())
}

/// What waits for the person, and since when: each wait has a name of its own,
/// so that a new one is told from one that goes on.
pub fn waiting(state: &StateCopy) -> Waits {
    let since =
        |at: SystemTime| at.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |at| at.as_millis() as u64);
    let agents = state.agents.iter().filter(|agent| agent.needs_you.is_some());
    let mut all: Waits = agents
        .map(|agent| {
            let began = agent.needs_you_since.map_or(0, since);
            (format!("{:?} {began}", agent.key), began)
        })
        .collect();
    // Messages held together wait behind one card, or behind the person's own Pause.
    let talks = state.crew_talk.iter().flatten().flat_map(|talk| &talk.lines);
    let held: BTreeSet<&str> = talks.filter(|line| line.held).map(|line| line.card.as_str()).collect();
    for card in state.handoffs.iter().flatten().map(|copy| &copy.card) {
        let open = matches!(card.state, CardState::Waiting | CardState::NotSent(_));
        let record = card.extra.as_ref().map_or(&Value::Null, |extra| &extra["finished"]);
        // A record of finished work that asks for nothing.
        let only_says = record.is_object() && record["waits"] != true;
        if open && !only_says && !held.contains(card.id.as_str()) {
            all.insert(card.id.clone(), since(card.made_at));
        }
    }
    all
}

/// Tells when one phone is to be told: once for each wait, and not at once.
#[derive(Default)]
pub struct Watch {
    told: BTreeSet<String>,
    tried: Option<u64>,
    failed: u32,
    /// Why the last alert did not reach this phone.
    pub problem: Option<String>,
}

impl Watch {
    /// Whether an alert is due, `waits` being what waits at `now`.
    pub fn due(&mut self, waits: &Waits, now: u64) -> bool {
        self.told.retain(|wait| waits.contains_key(wait));
        let between = BETWEEN << self.failed.min(5);
        let free = self.tried.is_none_or(|tried| now >= tried + between);
        free && waits.iter().any(|(wait, since)| now >= since + WAITS && !self.told.contains(wait))
    }

    /// An alert about `waits` was sent at `now`, or could not be, for `problem`.
    pub fn tried(&mut self, waits: &Waits, problem: Option<String>, now: u64) {
        self.tried = Some(now);
        if problem.is_none() {
            (self.told, self.failed) = (waits.keys().cloned().collect(), 0);
        } else {
            self.failed += 1;
        }
        self.problem = problem;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::handoff::Card;
    use crate::snapshot::{HandoffCopy, TalkCopy};

    /// The example of RFC 8291, section 5, whose every number is given.
    #[test]
    fn an_alert_is_encrypted_as_the_standard_says() {
        let to = Keys {
            p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"
                .into(),
            auth: "BTBZMqHH6r4Tts7J_aSIgg".into(),
        };
        let own = decoded("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw").unwrap();
        let own = p256::SecretKey::from_slice(&own).unwrap();
        let salt: [u8; 16] = decoded("DGv6ra1nlYgDCS1FRnbzlw").unwrap().try_into().unwrap();
        let body = locked(b"When I grow up, I want to be a watermelon", &to, &own, &salt).unwrap();
        assert_eq!(
            encoded(&body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6Tlz\
             AC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
        let wrong = |p256dh: &str, auth: &str| {
            let to = Keys { p256dh: p256dh.into(), auth: auth.into() };
            locked(b"", &to, &own, &salt).is_none()
        };
        assert!(wrong("", &to.auth) && wrong(&to.p256dh, "") && wrong("BCVx", &to.auth));
    }

    #[test]
    fn the_signature_names_apples_host_no_person_and_a_time_within_a_day() {
        use p256::ecdsa::signature::Verifier;
        let mut alerts = Alerts::default();
        let (public, made) = alerts.public_key().unwrap();
        assert!(made && alerts.public_key().unwrap() == (public.clone(), false), "it is made once");
        let key = alerts.signing_key().unwrap();
        let now = 1_800_000_000_000;
        let whole = signed("web.push.apple.com", &key, now);
        let (token, k) = whole.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
        assert_eq!(k, public);
        let (text, mark) = token.rsplit_once('.').unwrap();
        let mark = Signature::from_slice(&decoded(mark).unwrap()).unwrap();
        key.verifying_key().verify(text.as_bytes(), &mark).unwrap();
        let says: Value = serde_json::from_slice(&decoded(text.split_once('.').unwrap().1).unwrap()).unwrap();
        assert_eq!(says["aud"], "https://web.push.apple.com");
        assert_eq!(says["sub"], SENDER);
        let left = says["exp"].as_u64().unwrap() - now / SECOND;
        assert!((6 * 3600..=12 * 3600).contains(&left), "{left}");
        assert_eq!(signed("web.push.apple.com", &key, now + 60 * SECOND), whole, "it changes too often");
    }

    #[test]
    fn an_alert_goes_to_apple_and_nowhere_else() {
        assert_eq!(host("https://web.push.apple.com/QGuQyavXutnMH"), Some("web.push.apple.com"));
        for no in [
            "http://web.push.apple.com/a",
            "https://web.push.apple.com",
            "https://web.push.apple.com.example.com/a",
            "https://example.com/.push.apple.com/",
            "https://me@web.push.apple.com/a",
            "https://web.push.apple.com:8080/a",
            "https://web.push.apple.com/a\"\nurl = \"https://example.com/",
            "https://web.push.apple.com/{a,b}",
            "https://fcm.googleapis.com/fcm/send/a",
            "file:///etc/passwd",
        ] {
            assert_eq!(host(no), None, "{no}");
        }
    }

    #[test]
    fn no_more_phones_are_added_than_may_be() {
        let phone = |name: usize| Phone {
            endpoint: name.to_string(),
            keys: Keys { p256dh: String::new(), auth: String::new() },
            opens: String::new(),
        };
        let mut alerts = Alerts::default();
        alerts.public_key().unwrap();
        // All asked while there was room.
        let key = alerts.signing_key().unwrap();
        let mut add = |name| alerts.add(&Ready { to: phone(name), key: key.clone(), ended: 0 }).is_ok();
        assert!((0..MOST_PHONES).all(&mut add) && !add(MOST_PHONES) && add(0));
        assert_eq!(alerts.phones(), MOST_PHONES);
    }

    fn waits(all: &[(&str, u64)]) -> Waits {
        all.iter().map(|(name, since)| (name.to_string(), *since)).collect()
    }

    #[test]
    fn a_wait_is_told_once_and_not_before_it_has_waited_half_a_minute() {
        let mut watch = Watch::default();
        let (one, two) = (waits(&[("a", 5)]), waits(&[("a", 5), ("b", 100 * WAITS)]));
        assert!(!watch.due(&one, 5 + WAITS - 1));
        assert!(watch.due(&one, 5 + WAITS));
        watch.tried(&one, None, 5 + WAITS);
        assert!(!watch.due(&one, 90 * WAITS), "told twice");
        assert!(!watch.due(&two, 101 * WAITS - 1));
        assert!(watch.due(&two, 101 * WAITS), "a new one beside it is told");
    }

    #[test]
    fn alerts_keep_a_minute_apart_and_further_when_they_fail() {
        let mut watch = Watch::default();
        let (one, both) = (waits(&[("a", 0)]), waits(&[("a", 0), ("b", 0)]));
        watch.tried(&one, None, WAITS);
        assert!(!watch.due(&both, WAITS + BETWEEN - 1));
        assert!(watch.due(&both, WAITS + BETWEEN));
        let mut now = WAITS + BETWEEN;
        for times in [2, 4, 8, 16, 32, 32] {
            watch.tried(&both, Some(String::new()), now);
            assert!(!watch.due(&both, now + times * BETWEEN - 1), "{times}");
            now += times * BETWEEN;
            assert!(watch.due(&both, now), "{times}");
        }
    }

    pub(crate) fn card(id: &str, state: CardState, extra: Option<Value>) -> HandoffCopy {
        HandoffCopy {
            tied: true,
            card: Card {
                id: id.into(),
                from: None,
                to: "you".into(),
                words: "x".into(),
                made_at: SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(7),
                state,
                seat_key: None,
                seat_proof: None,
                extra,
                proposal: None,
                answer: None,
            },
            check: String::new(),
            to_label: None,
            waiting_for: None,
            asks: None,
            checklist: None,
            openable: None,
            rule: None,
        }
    }

    #[test]
    fn what_waits_is_what_the_page_says_waits() {
        let mut state = crate::snapshot::tests::published(0).state;
        assert_eq!(waiting(&state), waits(&[]));
        state.handoffs = Some(vec![
            card("waits", CardState::Waiting, None),
            card("not sent", CardState::NotSent("x".into()), None),
            card("approved", CardState::Held { agent: 1 }, None),
            card("thrown away", CardState::Dismissed, None),
            card("done", CardState::Waiting, Some(json!({ "finished": { "waits": false } }))),
            card("to check", CardState::Waiting, Some(json!({ "finished": { "waits": true } }))),
            card("held", CardState::Waiting, None),
        ]);
        let line = |held| crate::crew_talk::Line {
            card: if held { "held" } else { "waits" }.into(),
            from: String::new(),
            to: String::new(),
            words: String::new(),
            at: SystemTime::UNIX_EPOCH,
            held,
            dropped: false,
        };
        state.crew_talk = Some(vec![TalkCopy {
            folder_shown: String::new(),
            count: 0,
            limit: 0,
            in_a_row: None,
            quiet: 0,
            held: None,
            tripped: false,
            auto: false,
            lines: vec![line(true), line(false)],
            earlier: 0,
        }]);
        assert_eq!(waiting(&state), waits(&[("waits", 7000), ("not sent", 7000), ("to check", 7000)]));
    }

    #[test]
    fn an_alert_says_how_many_and_names_nothing() {
        assert_eq!(words(1), "Something waits for you.");
        assert_eq!(words(3), "3 things wait for you.");
    }
}
