//! Development tool, not part of the product.
//!
//! A stand-in for Tailscale's own command, so that tests never touch a real
//! one. It answers the few commands Lillignode runs in Tailscale's own words
//! (its command line's source, version 1.9x), from what "<this program>.json"
//! beside it says is so:
//!
//!   state    what `status` says: NeedsLogin, Stopped, Running, ...
//!   name     this computer's name; `fixed`: another cannot be set
//!   https    whether the secure address is allowed
//!   phone    the system of another device of this person's, if there is one
//!   person   who is signed in
//!   served   what `serve status` says is shared already
//!   denied   it takes orders from an administrator only
//!   down     Tailscale's own program is not running
//!
//! `up` and `serve` wait, as the real ones do, until the file says the person
//! did their part. Every command is written to "<this program>.calls", and
//! where a phone would be sent while `serve` runs to "<this program>.serving",
//! after a port that `serve` listens on for as long as it runs.

use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// Beside the name it was started by, which may be a link to this program.
fn beside(what: &str) -> PathBuf {
    PathBuf::from(std::env::args_os().next().expect("its own name")).with_extension(what)
}

/// What the file says once it is `wanted`, looked at every 20 milliseconds. A
/// check may just be writing it, so one that cannot be read is read again.
fn until(wanted: impl Fn(&Value) -> bool) -> Value {
    loop {
        let read = std::fs::read_to_string(beside("json")).ok().and_then(|t| serde_json::from_str(&t).ok());
        match read {
            Some(now) if wanted(&now) => return now,
            _ => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn say(words: &str) {
    println!("{words}");
    let _ = std::io::stdout().flush();
}

fn fail(words: &str) -> ! {
    eprintln!("{words}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut calls =
        std::fs::OpenOptions::new().create(true).append(true).open(beside("calls")).expect("calls");
    writeln!(calls, "{}", args.join(" ")).expect("written");
    let now = until(|_| true);
    if now["down"] == true {
        fail("failed to connect to local tailscaled; is Tailscale running?");
    }
    let changes = !matches!(args[..], ["status", ..] | ["serve", "status", ..]);
    if changes && now["denied"] == true {
        fail("Access denied: prefs write access denied\n\nUse 'sudo tailscale up'.\nTo not require root, use 'sudo tailscale set --operator=$USER' once.");
    }
    match args[..] {
        ["status", "--json"] => {
            let mut peers = json!({});
            if let Some(system) = now["phone"].as_str() {
                peers["key1"] = json!({ "OS": system, "UserID": 1, "HostName": "a-phone" });
            }
            // A device someone else shares with this person is not theirs.
            peers["key2"] = json!({ "OS": "iOS", "UserID": 2, "HostName": "not-theirs" });
            let name = now["name"].as_str().unwrap_or("desktop-1a2b3c");
            let signed_in = now["state"] != "NeedsLogin";
            say(&serde_json::to_string_pretty(&json!({
                "BackendState": now["state"],
                "Self": { "UserID": 1, "OS": "linux", "DNSName": if signed_in { format!("{name}.tail1.ts.net.") } else { String::new() } },
                "User": { "1": { "LoginName": now["person"] }, "2": { "LoginName": "other@example.com" } },
                "Peer": peers,
            }))
            .expect("json"));
            eprintln!("# Health check:\n#     - a warning beside the answer");
        }
        ["up", "--json"] => {
            if now["state"] == "NeedsLogin" {
                say(&json!({ "AuthURL": "https://login.tailscale.com/a/standin", "QR": "", "BackendState": "NeedsLogin" }).to_string());
                until(|now| now["state"] != "NeedsLogin");
            } else {
                let mut now = now;
                now["state"] = json!("Running");
                std::fs::write(beside("json"), now.to_string()).expect("written");
            }
            say(&json!({ "BackendState": "Running" }).to_string());
        }
        ["set", name] if name.starts_with("--hostname=") => {
            if now["fixed"] != true {
                let mut now = now;
                now["name"] = json!(name["--hostname=".len()..]);
                std::fs::write(beside("json"), now.to_string()).expect("written");
            }
        }
        ["serve", "status", "--json"] => say(&now["served"].to_string().replace("null", "{}")),
        ["serve", port, to] if port.starts_with("--https=") => {
            if now["https"] != true {
                say("\nServe is not enabled on your tailnet.\nTo enable, visit:\n\n         https://login.tailscale.com/f/serve?node=standin\n");
                until(|now| now["https"] == true);
                say("Success.");
            }
            // Listens for as long as it serves, so that a check can tell when it has ended.
            let alive = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
            let beat = alive.local_addr().expect("bound").port();
            std::fs::write(beside("serving"), format!("{beat} {} {to}", &port["--https=".len()..]))
                .expect("written");
            say(&format!(
                "Available within your tailnet:\n\nhttps://standin/\n|-- proxy {to}\n\nPress Ctrl+C to exit."
            ));
            until(|now| now["state"] != "Running" || now["down"] == true);
            drop(alive);
            fail("unexpected: the connection to Tailscale was lost");
        }
        _ => fail(&format!("the stand-in does not know: {}", args.join(" "))),
    }
}
