//! A stand-in for the parts of Claude Code that Lillignode asks for in the
//! background: `agents --json --all` prints the file named by
//! `BG_STANDIN_FILE`; `--bg --name <name> ...` adds a background session
//! with that name to the file and says so as Claude Code does; `attach
//! <id>` stands in for the attached session, saying `ATTACHED <id>` and
//! repeating what it is sent; `stop <id>` marks it stopped. With no such
//! file `agents` prints nothing and ends with an error. A file whose first
//! line is `!slow` makes `agents` wait 15 seconds first.
//!
//! Used by the page check, the browser check, the window check and the
//! keep check. Never a real Claude Code.

use std::io::{Read, Write};

fn list_path() -> Option<std::path::PathBuf> {
    std::env::var_os("BG_STANDIN_FILE").map(Into::into)
}

fn read_list() -> Vec<serde_json::Value> {
    list_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .unwrap_or_default()
}

fn write_list(list: &[serde_json::Value]) {
    if let Some(p) = list_path() {
        let _ = std::fs::write(p, serde_json::to_string(list).unwrap());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("agents") if args == ["agents", "--json", "--all"] => {
            let Some(path) = list_path() else { std::process::exit(1) };
            let Ok(text) = std::fs::read_to_string(path) else { std::process::exit(1) };
            if let Some(rest) = text.strip_prefix("!slow\n") {
                std::thread::sleep(std::time::Duration::from_secs(15));
                print!("{rest}");
                return;
            }
            print!("{text}");
        }
        Some("--bg") => {
            let name = args.iter().skip_while(|a| *a != "--name").nth(1).cloned().unwrap_or_default();
            let id = format!("{:08x}", std::process::id().wrapping_mul(2_654_435_761));
            let mut list = read_list();
            let cwd = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
            list.push(serde_json::json!({ "kind": "background", "id": id, "name": name, "state": "working",
                "status": "busy", "cwd": cwd, "args": args }));
            write_list(&list);
            println!("backgrounded · {id} · {name}");
        }
        Some("stop") => {
            let id = args.get(1).cloned().unwrap_or_default();
            let mut list = read_list();
            for s in &mut list {
                if s["id"] == id.as_str() {
                    s["state"] = "stopped".into();
                }
            }
            write_list(&list);
            println!("stopped {id}");
        }
        Some("attach") => {
            let id = args.get(1).cloned().unwrap_or_default();
            println!("ATTACHED {id}");
            let _ = std::io::stdout().flush();
            let mut buf = [0u8; 1024];
            let mut stdin = std::io::stdin();
            while let Ok(n) = stdin.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let _ = std::io::stdout().write_all(&buf[..n]);
                let _ = std::io::stdout().flush();
            }
        }
        // As the guided setup asks: a version, and whether it is signed in
        // (signed in once the file GUIDE_SIGNED_IN names is there).
        Some("--version" | "version") => println!("0.0.0 (stand-in)"),
        Some("login" | "auth") => {
            let signed_in =
                std::env::var_os("GUIDE_SIGNED_IN").is_some_and(|f| std::path::Path::new(&f).exists());
            if signed_in {
                println!("Logged in (stand-in)");
            } else {
                println!("Not logged in (stand-in)");
                std::process::exit(1);
            }
        }
        // Started as an agent: says so, then repeats what it is sent.
        None => {
            println!("STAND-IN AGENT READY");
            let _ = std::io::stdout().flush();
            let mut buf = [0u8; 1024];
            let mut stdin = std::io::stdin();
            while let Ok(n) = stdin.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let _ = std::io::stdout().write_all(&buf[..n]);
                let _ = std::io::stdout().flush();
            }
        }
        _ => {
            eprintln!("bg_standin: asked for {args:?}");
            std::process::exit(2);
        }
    }
}
