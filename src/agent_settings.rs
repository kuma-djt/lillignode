//! The tool servers (MCP) a person's own agents have, read without starting
//! any of them, for the page's settings panel. Read only.
//!
//! Codex and Grok Build are asked with their own `mcp list --json`, which
//! lists without connecting. Claude Code's `claude mcp list` starts every
//! server to check it, so its own files are read instead.
//!
//! An entry can hold keys: in its environment, its headers, its arguments or
//! a web address. Only the name, the scope, whether it is on and the
//! program's own name are kept; everything else is dropped as it is read.

use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long an agent's list command may take.
pub const LIST_LIMIT: Duration = Duration::from_secs(10);
/// The most read from a list command's output.
const MOST_OUTPUT: usize = 1 << 20;

/// One tool server, as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    /// "user", "project", "this folder", or the agent's own word.
    pub scope: String,
    /// "on", "off", or "waits for your approval".
    pub state: String,
    /// The program's file name, or a web address's host: never its options.
    pub program: String,
}

/// One agent's servers, or why they could not be read.
#[derive(Debug, Clone)]
pub struct Listing {
    pub agent: &'static str,
    pub servers: Result<Vec<Server>, String>,
    /// How it was read, said to the person.
    pub read_from: &'static str,
    /// Where Lillignode puts its own server for a run it starts.
    pub kit: &'static str,
    /// Something read only in part, said beside what was read.
    pub notes: Vec<String>,
}

/// Every agent kind Lillignode knows that is on this machine, for `folder`.
pub fn read_all(folder: &Path) -> Vec<Listing> {
    let mut all = Vec::new();
    if crate::local::resolve_command("claude").is_some() {
        let (servers, notes) = match claude(&claude_file(), folder) {
            Ok((found, notes)) => (Ok(found), notes),
            Err(why) => (Err(why), Vec::new()),
        };
        all.push(Listing {
            agent: "Claude Code",
            servers,
            notes,
            read_from: "its settings file (its own list command would start every server)",
            kit: "a file in Lillignode's state folder, passed with --mcp-config for each run",
        });
    }
    for (agent, command, kit) in [
        ("Codex", "codex", "-c values on its command line for each run"),
        (
            "Grok Build",
            "grok",
            "a file in the agent's working folder (.grok/config.toml, with Lillignode's header)",
        ),
    ] {
        if let Some(path) = crate::local::resolve_command(command) {
            all.push(Listing {
                agent,
                servers: listed(&path, folder).and_then(|text| from_list(agent, &text)),
                read_from: "its own list command",
                kit,
                notes: Vec::new(),
            });
        }
    }
    all
}

/// Every agent's servers as the page shows them, for `folder`.
pub fn shown(folder: &Path) -> Value {
    let agents: Vec<Value> = read_all(folder)
        .into_iter()
        .map(|l| {
            let (servers, problem) = match l.servers {
                Ok(found) => (found, Value::Null),
                Err(why) => {
                    (Vec::new(), Value::String(format!("Could not read {}'s servers: {why}", l.agent)))
                }
            };
            serde_json::json!({
                "agent": l.agent,
                "read_from": l.read_from,
                "kit": l.kit,
                "problem": problem,
                "notes": l.notes,
                "clash": servers.iter().any(|s| s.name == "lillignode"),
                "servers": servers.iter().map(|s| serde_json::json!({
                    "name": s.name, "scope": s.scope, "state": s.state, "program": s.program,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let folder = folder.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    serde_json::json!({ "folder": folder, "agents": agents })
}

/// Where Claude Code keeps its settings file.
fn claude_file() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join(".claude.json"),
        _ => home().join(".claude.json"),
    }
}

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Claude Code's servers: the user's, this folder's own (local scope), and
/// the folder's `.mcp.json` (project scope, which waits for approval).
pub fn claude(file: &Path, folder: &Path) -> Result<(Vec<Server>, Vec<String>), String> {
    let mut found = Vec::new();
    let mut notes = Vec::new();
    let settings: Value = match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("Could not read Claude Code's settings file: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null,
        Err(e) => return Err(format!("Could not read Claude Code's settings file: {e}")),
    };
    for (name, entry) in entries(&settings["mcpServers"]) {
        found.push(server(name, "user", "on", entry));
    }
    let project = settings["projects"]
        .as_object()
        .and_then(|p| p.iter().find(|(key, _)| same_folder(key, folder)).map(|(_, v)| v.clone()))
        .unwrap_or(Value::Null);
    let off = |list: &str, name: &str| {
        project[list].as_array().is_some_and(|l| l.iter().any(|n| n.as_str() == Some(name)))
    };
    for (name, entry) in entries(&project["mcpServers"]) {
        let state = if off("disabledMcpServers", name) { "off" } else { "on" };
        found.push(server(name, "this folder", state, entry));
    }
    if let Ok(text) = std::fs::read_to_string(folder.join(".mcp.json")) {
        // A broken shared file does not hide the rest: it is said beside it.
        let shared: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
            notes
                .push(format!("This folder's .mcp.json could not be read ({e}); its servers are not shown."));
            Value::Null
        });
        let all_on = project["enableAllProjectMcpServers"].as_bool() == Some(true);
        for (name, entry) in entries(&shared["mcpServers"]) {
            let state = if off("disabledMcpjsonServers", name) {
                "off"
            } else if all_on || off("enabledMcpjsonServers", name) {
                "on"
            } else {
                "waits for your approval"
            };
            found.push(server(name, "project", state, entry));
        }
    }
    Ok((found, notes))
}

fn entries(v: &Value) -> Vec<(&str, &Value)> {
    v.as_object().map(|m| m.iter().map(|(k, v)| (k.as_str(), v)).collect()).unwrap_or_default()
}

/// Claude Code names a folder with either slash; Windows ignores case.
fn same_folder(key: &str, folder: &Path) -> bool {
    let norm = |s: &str| {
        let s = s.replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        if cfg!(windows) {
            s.to_lowercase()
        } else {
            s
        }
    };
    norm(key) == norm(&folder.to_string_lossy())
}

fn server(name: &str, scope: &str, state: &str, entry: &Value) -> Server {
    Server { name: plain(name), scope: scope.to_string(), state: state.to_string(), program: program(entry) }
}

/// The program's file name, or the host of a web address. Nothing else:
/// options and addresses can hold keys.
fn program(entry: &Value) -> String {
    let transport = if entry["transport"].is_object() { &entry["transport"] } else { entry };
    if let Some(command) = transport["command"].as_str() {
        let name = command.rsplit(['/', '\\']).next().unwrap_or(command);
        return plain(name);
    }
    if let Some(url) = transport["url"].as_str() {
        let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        // user:password@host keeps only the host.
        let host = host.rsplit('@').next().unwrap_or(host);
        return plain(host);
    }
    "unknown".to_string()
}

/// Text from a file, made safe to show: no control characters, cut short.
fn plain(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Runs `<agent> mcp list --json` in `folder`, with no input and a time
/// limit. Its output, or why there is none.
fn listed(program: &Path, folder: &Path) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(["mcp", "list", "--json"])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not be run: {e}"))?;
    let mut out = child.stdout.take().expect("piped");
    let reading = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut out).take(MOST_OUTPUT as u64).read_to_end(&mut text);
        text
    });
    let mut err = child.stderr.take().expect("piped");
    let erring = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut err).take(4096).read_to_end(&mut text);
        text
    });
    let end = Instant::now() + LIST_LIMIT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "its list took longer than {} s; nothing was read",
                    LIST_LIMIT.as_secs()
                ));
            }
            Err(e) => return Err(format!("could not be waited for: {e}")),
        }
    };
    let text = reading.join().unwrap_or_default();
    if !status.success() {
        let said = String::from_utf8_lossy(&erring.join().unwrap_or_default()).to_string();
        let line = said.lines().find(|l| !l.trim().is_empty()).map(plain).unwrap_or_default();
        return Err(format!("its list ended with {status}: {line}"));
    }
    String::from_utf8(text).map_err(|_| "its list was not text".to_string())
}

/// A list command's JSON: Codex's and Grok Build's shapes.
pub fn from_list(agent: &str, text: &str) -> Result<Vec<Server>, String> {
    let v: Value = serde_json::from_str(text.trim())
        .map_err(|_| format!("{agent}'s list could not be read: it was not the list expected"))?;
    let items = v.as_array().ok_or_else(|| format!("{agent}'s list could not be read: it was not a list"))?;
    Ok(items
        .iter()
        .map(|item| {
            let name = item["name"].as_str().unwrap_or("(no name)");
            let state = match item["enabled"].as_bool() {
                Some(false) => "off",
                _ => "on",
            };
            let scope = item["scope"].as_str().unwrap_or("user");
            server(name, scope, state, item)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lg-agent-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn claude_servers_keep_no_keys_and_say_their_scope() {
        let dir = scratch("claude");
        let folder = dir.join("work");
        std::fs::create_dir_all(&folder).unwrap();
        let key = folder.to_string_lossy().replace('\\', "/");
        let settings = json!({
            "mcpServers": { "search": { "command": "C:\\tools\\search.exe", "args": ["--token", "sk-SECRET1"], "env": { "API_KEY": "sk-SECRET2" } } },
            "projects": { key: {
                "mcpServers": { "web": { "type": "http", "url": "https://user:sk-SECRET3@api.example.com/mcp?key=sk-SECRET4" } },
                "disabledMcpServers": ["web"],
                "enabledMcpjsonServers": ["shared"]
            } }
        });
        std::fs::write(dir.join(".claude.json"), settings.to_string()).unwrap();
        std::fs::write(
            folder.join(".mcp.json"),
            json!({ "mcpServers": { "shared": { "command": "node", "args": ["x.js"] }, "fresh": { "command": "/usr/bin/py" } } }).to_string(),
        )
        .unwrap();
        let (found, notes) = claude(&dir.join(".claude.json"), &folder).unwrap();
        assert!(notes.is_empty());
        let shown = format!("{found:?}");
        assert!(!shown.contains("SECRET"), "{shown}");
        assert_eq!(
            found[0],
            Server {
                name: "search".into(),
                scope: "user".into(),
                state: "on".into(),
                program: "search.exe".into()
            }
        );
        assert_eq!(found[1].program, "api.example.com");
        assert_eq!((found[1].scope.as_str(), found[1].state.as_str()), ("this folder", "off"));
        let shared = found.iter().find(|s| s.name == "shared").unwrap();
        assert_eq!((shared.scope.as_str(), shared.state.as_str()), ("project", "on"));
        let fresh = found.iter().find(|s| s.name == "fresh").unwrap();
        assert_eq!((fresh.state.as_str(), fresh.program.as_str()), ("waits for your approval", "py"));
    }

    #[test]
    fn no_claude_file_is_no_servers_and_a_broken_one_says_so() {
        let dir = scratch("none");
        assert_eq!(claude(&dir.join(".claude.json"), &dir).unwrap(), (vec![], vec![]));
        std::fs::write(
            dir.join(".claude.json"),
            json!({ "mcpServers": { "a": { "command": "a.exe" } } }).to_string(),
        )
        .unwrap();
        std::fs::write(dir.join(".mcp.json"), "{ broken").unwrap();
        let (found, notes) = claude(&dir.join(".claude.json"), &dir).unwrap();
        assert_eq!((found.len(), notes.len()), (1, 1), "the user's servers are still shown");
        std::fs::write(dir.join(".claude.json"), "{ not json").unwrap();
        assert!(claude(&dir.join(".claude.json"), &dir)
            .unwrap_err()
            .starts_with("Could not read Claude Code's settings file"));
    }

    #[test]
    fn codex_and_grok_lists_are_read_and_keep_no_keys() {
        let codex = r#"[{"name":"probe","enabled":false,"transport":{"type":"stdio","command":"C:\\x\\mark.cmd","args":["sk-SECRET"],"env":{"K":"sk-SECRET"},"env_vars":["OPENAI_API_KEY"]}}]"#;
        let found = from_list("Codex", codex).unwrap();
        assert_eq!(
            found,
            vec![Server {
                name: "probe".into(),
                scope: "user".into(),
                state: "off".into(),
                program: "mark.cmd".into()
            }]
        );
        let grok = r#"[{"command":"/bin/tool","args":["--key","sk-SECRET"],"enabled":true,"name":"t\u001b[31m","scope":"project"}]"#;
        let found = from_list("Grok Build", grok).unwrap();
        assert_eq!(found[0].name, "t[31m");
        assert_eq!((found[0].scope.as_str(), found[0].program.as_str()), ("project", "tool"));
        assert!(!format!("{found:?}").contains("SECRET"));
        assert!(from_list("Codex", "No MCP servers configured")
            .unwrap_err()
            .contains("not the list expected"));
    }
}
