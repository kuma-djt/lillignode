//! The tool servers (MCP) a person's own agents have, read without starting
//! any of them, for the page's settings panel. Read only.
//!
//! Grok Build is asked with its own `mcp list --json`, which lists without
//! connecting. Claude Code's `claude mcp list` starts every server to check
//! it, and Codex's `codex mcp list` sends a request to each server that has
//! a web address, so their own files are read instead.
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
    /// The settings files read, as the page shows them (`~` for a home folder).
    pub files: Vec<String>,
}

/// Whether `folder` is a person's home folder: the one this program was
/// given as home, or any folder directly under `Users` (Windows, macOS) or
/// `home` (Linux). A home folder's own settings are the person's settings,
/// never a project's.
pub fn is_home_folder(folder: &Path) -> bool {
    let same = |a: &Path, b: &Path| {
        let n = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
        n(a) == n(b)
    };
    if same(folder, &home()) {
        return true;
    }
    folder
        .parent()
        .and_then(|p| p.file_name())
        .is_some_and(|n| n.eq_ignore_ascii_case("Users") || n == "home")
        && folder
            .parent()
            .and_then(|p| p.parent())
            .is_some_and(|g| g.parent().is_none() || g.as_os_str().len() <= 3)
}

/// A path as the page shows it: a home folder at its start is written `~`,
/// so no user name is shown.
pub fn shown_path(path: &Path) -> String {
    let parts: Vec<std::path::Component> = path.components().collect();
    for i in (1..=parts.len()).rev() {
        let head: PathBuf = parts[..i].iter().collect();
        if is_home_folder(&head) {
            let rest: PathBuf = parts[i..].iter().collect();
            let rest = rest.to_string_lossy().to_string();
            let sep = if cfg!(windows) { "\\" } else { "/" };
            return if rest.is_empty() { "~".to_string() } else { format!("~{sep}{rest}") };
        }
    }
    path.to_string_lossy().to_string()
}

/// What an agent's own sign-in status command says, in Lillignode's words
/// and with no account name: "signed in with claude.ai (max plan)",
/// "signed in using ChatGPT", or "not signed in". None where the agent has
/// no such command, or it said something not read here: the page then keeps
/// its own wording. Only these fields are read; an email, an organisation or
/// an account name in the answer is never kept. The command is run without
/// the variables named in `withheld`, as the agent itself is.
pub fn sign_in(kind_name: &str, withheld: &[String]) -> Option<String> {
    let (command, args): (&str, &[&str]) = match kind_name {
        "Claude Code" => ("claude", &["auth", "status", "--json"]),
        "Codex" => ("codex", &["login", "status"]),
        "Grok Build" => ("grok", &["models"]),
        "Pi" => ("pi", &["--offline", "--list-models"]),
        "Antigravity" => ("agy", &["login", "--status"]),
        // Without --standalone it would leave a service of its own running.
        "OpenCode" => ("opencode", &["auth", "list", "--standalone"]),
        "Kimi Code" => ("kimi", &["provider", "list"]),
        _ => return None,
    };
    let stamp = (kind_name == "Pi").then(pi_stamp);
    let (program, _) = crate::local::resolve_program(command)?;
    // At most fifteen seconds; then it is left unsaid.
    let within = std::time::Duration::from_secs(15);
    let (_, text) = crate::guide::ask(&program, args, withheld, within).ok()?;
    if let (Some(stamp), Ok(mut kept)) = (stamp, PI_MODELS.lock()) {
        *kept = Some(PiModels { stamp, withheld: withheld.to_vec(), list: pi_models(&text) });
    }
    let said = read_sign_in(kind_name, &text);
    if kind_name == "Antigravity" && said.as_deref().is_some_and(|s| s != crate::guide::NOT_SIGNED_IN) {
        if let Ok((true, text)) = crate::guide::ask(&program, &["models"], withheld, within) {
            *ANTIGRAVITY_MODELS.lock().ok()? = antigravity_models(&text);
        }
    }
    said
}

/// The words for what a sign-in status command printed (see `sign_in`).
pub(crate) fn read_sign_in(kind_name: &str, text: &str) -> Option<String> {
    let word = |v: &Value| {
        v.as_str()
            .map(|s| {
                s.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
                    .take(24)
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty())
    };
    match kind_name {
        "Claude Code" => {
            // Its answer comes first; a warning may follow it.
            let v: Value = serde_json::Deserializer::from_str(text).into_iter().next()?.ok()?;
            match v["loggedIn"].as_bool()? {
                false => Some(crate::guide::NOT_SIGNED_IN.into()),
                true => {
                    let how = word(&v["authMethod"]).map_or_else(String::new, |m| format!(" with {m}"));
                    let plan = word(&v["subscriptionType"])
                        .map_or_else(String::new, |p| format!(" ({} plan)", p.replace('_', " ")));
                    Some(format!("signed in{how}{plan}"))
                }
            }
        }
        // The other two may put a warning before their answer, on a line of its own.
        "Codex" => text.lines().map(str::trim).find_map(|line| {
            if line.eq_ignore_ascii_case("not logged in") {
                return Some(crate::guide::NOT_SIGNED_IN.into());
            }
            let how = line.strip_prefix("Logged in using ")?;
            let how: String =
                how.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').take(24).collect();
            (!how.trim().is_empty()).then(|| format!("signed in using {}", how.trim()))
        }),
        "Grok Build" => text.lines().map(str::trim).find_map(|line| {
            if line == crate::guide::GROK_SIGNED_OUT {
                return Some(crate::guide::NOT_SIGNED_IN.into());
            }
            // The site it signed in at, never who.
            if let Some(site) = line.strip_prefix("You are logged in with ") {
                if site.contains('@') {
                    return Some("signed in".into());
                }
                let site = word(&Value::from(site.trim_end_matches('.')))?;
                return Some(format!("signed in with {site}"));
            }
            let key = line == "You are using XAI_API_KEY." || line.ends_with(" is using its own API key.");
            key.then(|| "signed in using an API key".into())
        }),
        // The services whose models it lists: those it has a sign-in or a key for.
        "Pi" => {
            if text.lines().any(|l| l.trim().starts_with(crate::guide::PI_SIGNED_OUT)) {
                return Some(crate::guide::NOT_SIGNED_IN.into());
            }
            let models = pi_models(text);
            signed_in_to(models.iter().filter_map(|m| m.split_once('/')).map(|(s, _)| s))
        }
        // Each service on a line, then what an account there is called, which is not kept.
        "OpenCode" => {
            let lines = text.lines().map(str::trim);
            match lines.clone().find(|l| !l.is_empty())? {
                // Not "not signed in", which holds Start back: it needs no account to run.
                "No authenticated integrations" => {
                    Some("with no account: it runs its free models, or one its settings name".into())
                }
                // What OpenCode 1 answers: how the command is used.
                "opencode auth list" => {
                    Some("an older OpenCode, which will not start here: Lillignode needs OpenCode 2".into())
                }
                _ => signed_in_to(lines.filter_map(|l| l.split_once("  ")).map(|(s, _)| s)),
            }
        }
        // Each service it has a sign-in or a key for, on a line with its type.
        "Kimi Code" => {
            if text.lines().any(|l| l.trim() == crate::guide::KIMI_SIGNED_OUT) {
                return Some(crate::guide::NOT_SIGNED_IN.into());
            }
            signed_in_to(text.lines().filter_map(|l| l.split_once("  type=")).map(|(s, _)| match s {
                "managed:kimi-code" => "Kimi Code",
                "__kimi_env__" => "the service its environment names",
                s => s,
            }))
        }
        // "Signed in as " goes on with an email, which is not kept.
        "Antigravity" => text.lines().map(str::trim).find_map(|line| match line {
            _ if line.starts_with("Error: not signed in") => Some(crate::guide::NOT_SIGNED_IN.into()),
            _ if line.starts_with("Signed in via Gemini API key") => {
                Some("signed in using an API key".into())
            }
            _ => line.starts_with("Signed in as ").then(|| "signed in".into()),
        }),
        _ => None,
    }
}

/// "signed in to a, b, c and 2 more"; None for no service.
fn signed_in_to<'a>(services: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut services: Vec<String> = services.map(shown_name).collect();
    services.dedup();
    let more = services.len().saturating_sub(3);
    services.truncate(3);
    let named = services.join(", ");
    match (named.is_empty(), more) {
        (true, _) => None,
        (_, 0) => Some(format!("signed in to {named}")),
        _ => Some(format!("signed in to {named} and {more} more")),
    }
}

/// The models Antigravity listed when its sign-in was last asked for.
static ANTIGRAVITY_MODELS: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// The models in what `agy models` prints, each a line of the id its
/// `--model` takes, a tab, and the name it shows.
fn antigravity_models(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(id, n)| (id.trim().into(), n.trim().into()))
        .collect()
}

/// The models Pi last listed, and what it was asked with.
struct PiModels {
    stamp: PiStamp,
    withheld: Vec<String>,
    list: Vec<String>,
}

/// When the files that decide which models Pi can use last changed.
type PiStamp = [Option<std::time::SystemTime>; 2];

static PI_MODELS: std::sync::Mutex<Option<PiModels>> = std::sync::Mutex::new(None);

/// Only when each was written is looked at: `auth.json` holds keys and is never opened.
fn pi_stamp() -> PiStamp {
    let own = crate::abilities::PI.home().unwrap_or_default();
    ["auth.json", "models.json"].map(|f| std::fs::metadata(own.join(f)).and_then(|m| m.modified()).ok())
}

/// The models in what `pi --list-models` prints, a table under a heading,
/// each as Pi's `--model` takes it: `deepseek/deepseek-v4-pro`.
fn pi_models(text: &str) -> Vec<String> {
    let mut rows = text.lines().map(|l| l.split_whitespace().take(2).collect::<Vec<_>>());
    if !rows.any(|r| r == ["provider", "model"]) {
        return Vec::new();
    }
    rows.filter(|r| r.len() == 2).map(|r| r.join("/")).collect()
}

/// The models Pi listed when its sign-in was last asked for. Asked again, in
/// the background, once a sign-in or a model was added since.
fn pi_listed() -> Option<Vec<(String, String)>> {
    let mut kept = PI_MODELS.lock().ok()?;
    let kept = kept.as_mut()?;
    let now = pi_stamp();
    if kept.stamp != now {
        kept.stamp = now;
        let withheld = kept.withheld.clone();
        std::thread::spawn(move || sign_in("Pi", &withheld));
    }
    (!kept.list.is_empty()).then(|| kept.list.iter().map(|m| (m.clone(), m.clone())).collect())
}

/// The model names Claude Code's own `--model` takes as short names (its
/// help lists them): the families its full ids are named by, too.
pub const CLAUDE_MODELS: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];

/// A model's name as people read it ("Fable 5.2", not "fable[1m]"). A
/// Claude Code alias is named by Claude Code's own start banner, where the
/// banner is for the same family; a full id ("claude-fable-5-2", with or
/// without a date) is read as its family and version; an alias alone is its
/// family. "[1m]" is said as "(1M context)". Anything else is as given.
pub fn readable_model(raw: &str, banner: Option<&str>) -> String {
    let (id, wide) = match raw.trim().strip_suffix("[1m]") {
        Some(id) => (id, " (1M context)"),
        None => (raw.trim(), ""),
    };
    let title = |f: &str| f[..1].to_uppercase() + &f[1..];
    let family = CLAUDE_MODELS.iter().find(|f| id == **f || id.starts_with(&format!("claude-{f}-")));
    let Some(family) = family else { return raw.to_string() };
    if let Some(b) = banner.filter(|b| b.to_lowercase().starts_with(*family)) {
        return b.to_string();
    }
    let version: Vec<&str> = id
        .strip_prefix(&format!("claude-{family}-"))
        .map(|v| v.split('-').filter(|p| p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit())).collect())
        .unwrap_or_default();
    match version.as_slice() {
        [] => format!("{}{wide}", title(family)),
        parts => format!("{} {}{wide}", title(family), parts.join(".")),
    }
}

/// The model an agent's own options give it (`--model x`, `-m x`,
/// `--model=x`, Codex's `-c model=x`), the first that does.
pub fn model_in_args(args: &[String]) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(v) = a.strip_prefix("--model=") {
            return clean_model(v);
        }
        if a == "--model" || a == "-m" {
            return it.next().and_then(|v| clean_model(v));
        }
        if a == "-c" || a == "--config" {
            if let Some(v) = it.clone().next().and_then(|v| v.strip_prefix("model=")) {
                return clean_model(v);
            }
        }
    }
    None
}

/// Whether the model an agent runs is the one it was asked to start on: the
/// same name, or for Claude Code a full id of that family ("claude-opus-5-5"
/// for "opus"), with or without "[1m]".
pub fn same_model(runs: &str, asked: &str) -> bool {
    let runs = runs.trim_end_matches("[1m]");
    let asked = asked.trim_end_matches("[1m]");
    runs == asked || runs.starts_with(&format!("claude-{asked}-")) || runs.ends_with(&format!("/{asked}"))
}

/// The options an agent is started with, set to start it on `model`: any
/// model it was given before (`--model x`, `-m x`, `--model=x`, Codex's
/// `-c model=x`) taken out, then `--model <model>`, which Claude Code,
/// Codex, Grok Build, Pi, Antigravity, Copilot CLI, Qwen Code and Kimi Code each take.
/// Refused for another kind, and for a name its program would not take as one:
/// Claude Code's are its own short names or a full id; any other is letters,
/// digits, `.`, `-` and `_`, and for Pi, Qwen Code and Kimi Code `/`, `:` and `@` too.
/// Where the program lists the models its sign-in can use (`listed_models`),
/// only one of those, by the id it takes: its shown name ("GPT-6.3-Astra") is
/// taken as that id ("gpt-6.3-astra").
pub fn with_model(
    kind_name: &str,
    args: &[String],
    model: &str,
    listed: Option<&[(String, String)]>,
) -> Result<Vec<String>, String> {
    let row = crate::abilities::named(kind_name);
    let Some(flag) = row.model_at_start else {
        return Err(format!(
            "Lillignode does not know how {kind_name} takes a model at its start. Nothing was changed."
        ));
    };
    let model = match listed {
        Some(list) => list
            .iter()
            .find(|(id, name)| id.eq_ignore_ascii_case(model) || name.eq_ignore_ascii_case(model))
            .map(|(id, _)| id.as_str())
            .ok_or_else(|| {
                format!(
                    "{kind_name}'s own list of the models its sign-in can use has no \"{model}\". Pick one it \
                     lists. Nothing was changed."
                )
            })?,
        None => model,
    };
    let plain = !model.is_empty()
        && model.len() <= MODEL_MOST
        && !model.starts_with('-')
        && model.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '.' | '-' | '_')
                // Pi's name the service first: "openrouter/qwen/qwen3-coder:free".
                || (matches!(kind_name, "Pi" | "Qwen Code" | "Kimi Code") && matches!(c, '/' | ':' | '@'))
        });
    // A kind with short names of its own takes those, or a full id that
    // begins with its program's name ("claude-opus-5-5").
    let named_ok = row.model_names.is_empty()
        || row.model_names.contains(&model)
        || model.starts_with(&format!("{}-", row.command));
    if !plain || !named_ok {
        return Err(format!("\"{model}\" is not a model name {kind_name} takes. Nothing was changed."));
    }
    let mut out = without_model(args);
    out.extend([flag.to_string(), model.to_string()]);
    Ok(out)
}

/// The options an agent is started with, without the model they name.
pub fn without_model(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        if a.starts_with("--model=") {
            continue;
        }
        if a == "--model" || a == "-m" {
            it.next();
            continue;
        }
        if (a == "-c" || a == "--config") && it.peek().is_some_and(|v| v.starts_with("model=")) {
            it.next();
            continue;
        }
        out.push(a.clone());
    }
    out
}

/// The models a program lists for its own sign-in, as (the id it takes, the
/// name it shows), from the file it keeps them in: Codex's
/// `models_cache.json` (those it lists, not those it hides) and Grok Build's
/// `agent-host/models_cache.json` (but "default"), and Kimi Code's settings
/// file. Pi and Antigravity are asked. None where no list is read:
/// another program, no file, or a file of another shape. Read again only
/// when the file changes. Tests read no program's own folder.
pub fn listed_models(kind_name: &str) -> Option<Vec<(String, String)>> {
    type Seen = std::collections::HashMap<PathBuf, (std::time::SystemTime, Option<Vec<(String, String)>>)>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    if kind_name == "Pi" {
        return pi_listed();
    }
    if kind_name == "Antigravity" {
        return ANTIGRAVITY_MODELS.lock().ok().map(|m| m.clone()).filter(|m| !m.is_empty());
    }
    let file = match kind_name {
        _ if cfg!(test) => return None,
        "Codex" => "models_cache.json",
        "Grok Build" => "agent-host/models_cache.json",
        "Kimi Code" => "config.toml",
        _ => return None,
    };
    let file = crate::abilities::named(kind_name).home()?.join(file);
    let changed = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
    let mut seen = SEEN.lock().ok()?;
    let seen = seen.get_or_insert_with(Default::default);
    if let Some((_, list)) = seen.get(&file).filter(|(at, _)| *at == changed) {
        return list.clone();
    }
    let list = std::fs::read_to_string(&file).ok().and_then(|t| models_in(kind_name, &t));
    seen.insert(file, (changed, list.clone()));
    list
}

/// The name a program takes a model by, from the name it shows people
/// ("grok-4.7" for "Grok 4.7"), as its own list pairs them; the shown name
/// itself when the list does not have it.
pub fn listed_id(kind_name: &str, shown: String) -> String {
    let listed = listed_models(kind_name).unwrap_or_default();
    listed.into_iter().find(|(_, name)| *name == shown).map_or(shown, |(id, _)| id)
}

/// The models a program's own model file lists (see `listed_models`).
fn models_in(kind_name: &str, text: &str) -> Option<Vec<(String, String)>> {
    if kind_name == "Kimi Code" {
        // Each under the name it takes the model by.
        let models = toml::from_str::<toml::Table>(text).ok()?.remove("models")?;
        let named = |(id, m): (&String, &toml::Value)| {
            let id = clean_model(id)?;
            let name = m.get("display_name").and_then(|n| n.as_str()).and_then(clean_model);
            Some((id.clone(), name.unwrap_or(id)))
        };
        let list: Vec<_> = models.as_table()?.iter().filter_map(named).collect();
        return (!list.is_empty()).then_some(list);
    }
    let v: Value = serde_json::from_str(text).ok()?;
    let rows: Vec<&Value> = match &v["models"] {
        Value::Array(rows) => rows.iter().collect(),
        Value::Object(rows) => rows.values().collect(),
        _ => return None,
    };
    let (id, name) =
        if kind_name == "Codex" { ("slug", "display_name") } else { ("name", "clientDisplayName") };
    let list: Vec<(String, String)> = rows
        .into_iter()
        .filter(|m| m["visibility"].as_str().is_none_or(|v| v == "list") && m[id] != "default")
        .filter_map(|m| {
            let id = clean_model(m[id].as_str()?)?;
            let name = m[name].as_str().and_then(clean_model).unwrap_or_else(|| id.clone());
            Some((id, name))
        })
        .collect();
    (!list.is_empty()).then_some(list)
}

/// The company that makes an agent of this kind, where it is known.
pub fn vendor_of(kind_name: &str) -> Option<&'static str> {
    crate::abilities::named(kind_name).vendor
}

/// The kind whose model is read: a program run as one with a kind of its
/// own (`claude`, `codex`) is that agent, whatever kind it was saved as, so
/// every agent of a kind is read the same way.
pub fn model_kind<'a>(shown: &'a str, command: &str) -> &'a str {
    let stem = crate::abilities::stem(command);
    crate::abilities::KINDS
        .iter()
        .find(|k| k.saved_as.is_some() && k.command == stem)
        .map_or(shown, |k| k.name)
}

/// The longest model name kept.
const MODEL_MOST: usize = 100;

fn clean_model(v: &str) -> Option<String> {
    let v = v.trim().trim_matches(['"', '\'']);
    let v: String = v.chars().filter(|c| !c.is_control()).take(MODEL_MOST).collect();
    (!v.is_empty()).then_some(v)
}

/// Claude Code's model where it reads it, in its own order: the
/// `ANTHROPIC_MODEL` variable, then the folder's `.claude/settings.local.json`
/// and `.claude/settings.json`, then the person's own settings file. Read only.
pub fn claude_model(folder: &Path, user: &Path, env: Option<String>) -> Option<(String, &'static str)> {
    if let Some(m) = env.as_deref().and_then(clean_model) {
        return Some((m, "its environment"));
    }
    let read = |file: &Path| {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["model"].as_str().and_then(clean_model))
    };
    for name in ["settings.local.json", "settings.json"] {
        if let Some(m) = read(&folder.join(".claude").join(name)) {
            return Some((m, "its folder's settings"));
        }
    }
    read(user).map(|m| (m, "its settings file"))
}

/// The model an agent runs, and where that was read: its own options
/// (`--model x`, `-m x`, `--model=x`, Codex's `-c model=x`), or else where
/// the agent itself reads it, read only (Claude Code: see `claude_model`;
/// Codex's and Grok Build's `config.toml`). Never a credential file, never a
/// guess: None when none says.
pub fn model_of(kind_name: &str, args: &[String], folder: &Path) -> Option<(String, &'static str)> {
    if let Some(m) = model_in_args(args) {
        return Some((m, "its options"));
    }
    let env_dir = |name: &str| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
    let (file, json) = match kind_name {
        "Claude Code" => {
            let user =
                env_dir("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home().join(".claude")).join("settings.json");
            return claude_model(folder, &user, std::env::var("ANTHROPIC_MODEL").ok());
        }
        "Codex" => {
            (env_dir("CODEX_HOME").unwrap_or_else(|| home().join(".codex")).join("config.toml"), false)
        }
        "Grok Build" => {
            (env_dir("GROK_HOME").unwrap_or_else(|| home().join(".grok")).join("config.toml"), false)
        }
        "Antigravity" => {
            let settings = json_file(&own_folder(kind_name)?.join(ANTIGRAVITY_SETTINGS)).ok()??;
            return clean_model(settings["model"].as_str()?).map(|m| (m, "its settings file"));
        }
        "Copilot CLI" => {
            let settings = copilot_settings(&own_folder(kind_name)?).ok()?;
            return clean_model(settings["model"].as_str()?).map(|m| (m, "its settings file"));
        }
        "Qwen Code" => {
            // The project's setting wins.
            let own = own_folder(kind_name)?;
            let set = |dir: &Path| clean_model(qwen_settings(dir).ok()?["model"]["name"].as_str()?);
            return set(&folder.join(".qwen")).or_else(|| set(&own)).map(|m| (m, "its settings file"));
        }
        "Kimi Code" => {
            let settings = codex_table(&own_folder(kind_name)?.join("config.toml"))?;
            return clean_model(settings.get("default_model")?.as_str()?).map(|m| (m, "its settings file"));
        }
        "OpenCode" => {
            // The setting nearest the folder wins.
            let set = opencode_settings(&own_folder(kind_name)?, folder).ok()?;
            let model = set.iter().rev().find_map(|(_, file)| file["model"].as_str())?;
            return clean_model(model).map(|m| (m, "its settings file"));
        }
        "Pi" => {
            let settings = json_file(&own_folder(kind_name)?.join("settings.json")).ok()??;
            let (from, model) = (settings["defaultProvider"].as_str()?, settings["defaultModel"].as_str()?);
            return clean_model(&format!("{from}/{model}")).map(|m| (m, "its settings file"));
        }
        _ => return None,
    };
    let text = std::fs::read_to_string(&file).ok()?;
    let found = if json {
        serde_json::from_str::<Value>(&text).ok().and_then(|v| v["model"].as_str().map(str::to_string))
    } else {
        #[derive(serde::Deserialize)]
        struct Model {
            model: Option<String>,
        }
        toml::from_str::<Model>(&text).ok().and_then(|m| m.model)
    };
    found.and_then(|m| clean_model(&m)).map(|m| (m, "its settings file"))
}

/// A file an agent reads besides the person's words: its instructions, its
/// memory, a skill, a helper agent or a command. Found only by the names the
/// agent itself reads, so nothing else (a credential file, say) is ever listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentFile {
    /// "Instructions", "Memory", "Skills", "Helper agents" or "Commands".
    pub group: &'static str,
    /// "this project" or "its own folder".
    pub whose: &'static str,
    pub path: PathBuf,
}

/// At most this many files are listed for one agent.
const MOST_FILES: usize = 200;
/// At most this much of one file is shown.
const MOST_SHOWN: u64 = 256 * 1024;

/// Claude Code's name for a project's own folder under its `projects`: the
/// path with every letter that is not a plain letter or digit made a dash.
pub fn claude_project_name(folder: &Path) -> String {
    folder.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// The rule files Pi reads, here and above and in its own folder.
const PI_RULES: &[&str] = &["AGENTS.override.md", "AGENTS.md", "CLAUDE.md"];

/// Antigravity's settings, in its own folder.
const ANTIGRAVITY_SETTINGS: &str = "antigravity-cli/settings.json";

/// The files an agent of this kind reads, in `folder` (and the folders above
/// it, for instructions) and in its own settings folder. Only files there now.
pub fn agent_files(kind_name: &str, folder: &Path) -> Vec<AgentFile> {
    let env_dir = |name: &str| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
    match kind_name {
        "Claude Code" => {
            let own = env_dir("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home().join(".claude"));
            claude_files(folder, &own)
        }
        "Codex" => {
            let own = env_dir("CODEX_HOME").unwrap_or_else(|| home().join(".codex"));
            codex_files(folder, &own)
        }
        "Grok Build" => match own_folder(kind_name) {
            Some(own) => grok_files(folder, &own),
            None => Vec::new(),
        },
        "Pi" => {
            let mut found = Vec::new();
            up_from(folder, PI_RULES, &mut found);
            let own = own_folder(kind_name).unwrap_or_default();
            for name in PI_RULES {
                add(&mut found, "Instructions", "its own folder", own.join(name));
            }
            for (whose, base) in [("this project", folder.join(".pi")), ("its own folder", own)] {
                for skill in folders_in(&base.join("skills")) {
                    add(&mut found, "Skills", whose, skill.join("SKILL.md"));
                }
            }
            found
        }
        "Antigravity" => antigravity_files(folder, &own_folder(kind_name).unwrap_or_default()),
        "OpenCode" => opencode_files(folder, &own_folder(kind_name).unwrap_or_default()),
        "Copilot CLI" => copilot_files(folder, &own_folder(kind_name).unwrap_or_default()),
        "Qwen Code" => qwen_files(folder, &own_folder(kind_name).unwrap_or_default()),
        "Kimi Code" => kimi_files(folder, &own_folder(kind_name).unwrap_or_default()),
        _ => {
            let mut found = Vec::new();
            up_from(folder, &["AGENTS.md"], &mut found);
            found
        }
    }
}

/// Antigravity's: AGENTS.md and GEMINI.md here, above, and in its own folder
/// and that one's `config`, this project's .agents/AGENTS.md, and its skills.
pub fn antigravity_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    let mut found = Vec::new();
    up_from(folder, &["AGENTS.md", "GEMINI.md"], &mut found);
    add(&mut found, "Instructions", "this project", folder.join(".agents").join("AGENTS.md"));
    for dir in [own.to_path_buf(), own.join("config")] {
        add(&mut found, "Instructions", "its own folder", dir.join("AGENTS.md"));
        add(&mut found, "Instructions", "its own folder", dir.join("GEMINI.md"));
    }
    for (whose, base) in [("this project", folder.join(".agents")), ("its own folder", own.to_path_buf())] {
        for skill in folders_in(&base.join("skills")) {
            add(&mut found, "Skills", whose, skill.join("SKILL.md"));
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// OpenCode's: in this folder and each above it AGENTS.md, or CLAUDE.md where
/// there is none; its own AGENTS.md; and its skills.
pub fn opencode_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    let mut found = Vec::new();
    for (n, dir) in folder.ancestors().enumerate() {
        let whose = if n == 0 { "this project" } else { "a folder above it" };
        let name = if dir.join("AGENTS.md").is_file() { "AGENTS.md" } else { "CLAUDE.md" };
        add(&mut found, "Instructions", whose, dir.join(name));
    }
    add(&mut found, "Instructions", "its own folder", own.join("AGENTS.md"));
    for (whose, base) in [("this project", folder.join(".opencode")), ("its own folder", own.to_path_buf())] {
        for skill in folders_in(&base.join("skills")) {
            add(&mut found, "Skills", whose, skill.join("SKILL.md"));
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// Copilot CLI's: the instruction files it lists in its /instructions, for
/// this folder and the top of its Git repository, and its own; and its skills.
pub fn copilot_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    const NAMES: [&str; 5] =
        [".github/copilot-instructions.md", "AGENTS.md", "CLAUDE.md", ".claude/CLAUDE.md", "GEMINI.md"];
    let mut found = Vec::new();
    let top = crate::skill_files::top_of(folder);
    for (whose, dir) in [("this project", folder), ("a folder above it", top)] {
        NAMES.iter().for_each(|name| add(&mut found, "Instructions", whose, dir.join(name)));
        for file in files_in(&dir.join(".github").join("instructions"), "md") {
            add(&mut found, "Instructions", whose, file);
        }
    }
    add(&mut found, "Instructions", "its own folder", own.join("copilot-instructions.md"));
    for file in files_in(&own.join("instructions"), "md") {
        add(&mut found, "Instructions", "its own folder", file);
    }
    for (skills, whose) in crate::skill_files::roots("Copilot CLI", folder, Some(own)) {
        let whose = if whose == crate::skill_files::THIS_PROJECT { "this project" } else { "its own folder" };
        folders_in(&skills).iter().for_each(|s| add(&mut found, "Skills", whose, s.join("SKILL.md")));
    }
    found.truncate(MOST_FILES);
    found
}

/// Qwen Code's: its QWEN.md and AGENTS.md here, above up to the top of the
/// Git repository, and in its own folder; its private QWEN.local.md for this
/// project; and its skills.
pub fn qwen_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    let here = ["QWEN.md", "AGENTS.md", ".qwen/QWEN.local.md"];
    repository_files("Qwen Code", &here, &["QWEN.md", "AGENTS.md"], folder, own)
}

/// Kimi Code's: its AGENTS.md here, above up to the top of the Git repository
/// (in `.kimi-code` too), and in its own folder; and its skills.
pub fn kimi_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    repository_files("Kimi Code", &[".kimi-code/AGENTS.md", "AGENTS.md"], &["AGENTS.md"], folder, own)
}

/// The instructions of a kind that reads files named `here` in `folder` and
/// above it, up to the top of the Git repository, and those named `owned` in
/// its own folder; and its skills.
fn repository_files(
    kind_name: &str,
    here: &[&str],
    owned: &[&str],
    folder: &Path,
    own: &Path,
) -> Vec<AgentFile> {
    let mut found = Vec::new();
    let top = crate::skill_files::top_of(folder);
    for dir in folder.ancestors().take_while(|d| d.starts_with(top)) {
        let whose = if dir == folder { "this project" } else { "a folder above it" };
        here.iter().for_each(|name| add(&mut found, "Instructions", whose, dir.join(name)));
    }
    owned.iter().for_each(|name| add(&mut found, "Instructions", "its own folder", own.join(name)));
    for (skills, whose) in crate::skill_files::roots(kind_name, folder, Some(own)) {
        let whose = if whose == crate::skill_files::THIS_PROJECT { "this project" } else { "its own folder" };
        folders_in(&skills).iter().for_each(|s| add(&mut found, "Skills", whose, s.join("SKILL.md")));
    }
    found.truncate(MOST_FILES);
    found
}

/// Grok Build's: its rule files here and above (AGENTS.md, AGENT.md and
/// Claude Code's CLAUDE.md), this project's .claude/CLAUDE.md, the rules in
/// this project's .grok/rules, and its skills in both places.
pub fn grok_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    let mut found = Vec::new();
    up_from(folder, &["AGENTS.md", "AGENT.md", "CLAUDE.md", "CLAUDE.local.md"], &mut found);
    add(&mut found, "Instructions", "this project", folder.join(".claude").join("CLAUDE.md"));
    add(&mut found, "Instructions", "this project", folder.join(".claude").join("CLAUDE.local.md"));
    for f in files_in(&folder.join(".grok").join("rules"), "md") {
        add(&mut found, "Instructions", "this project", f);
    }
    for (whose, base) in [("this project", folder.join(".grok")), ("its own folder", own.to_path_buf())] {
        for skill in folders_in(&base.join("skills")) {
            add(&mut found, "Skills", whose, skill.join("SKILL.md"));
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// Claude Code's: CLAUDE.md here and above, its own CLAUDE.md, this project's
/// memory, and skills, helper agents and commands in both places.
pub fn claude_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    let mut found = Vec::new();
    up_from(folder, &["CLAUDE.md", "CLAUDE.local.md"], &mut found);
    add(&mut found, "Instructions", "this project", folder.join(".claude").join("CLAUDE.md"));
    add(&mut found, "Instructions", "its own folder", own.join("CLAUDE.md"));
    let memory = own.join("projects").join(claude_project_name(folder)).join("memory");
    for f in files_in(&memory, "md") {
        add(&mut found, "Memory", "its own folder", f);
    }
    for (whose, base) in [("this project", folder.join(".claude")), ("its own folder", own.to_path_buf())] {
        for skill in folders_in(&base.join("skills")) {
            add(&mut found, "Skills", whose, skill.join("SKILL.md"));
        }
        for f in files_in(&base.join("agents"), "md") {
            add(&mut found, "Helper agents", whose, f);
        }
        for f in files_in(&base.join("commands"), "md") {
            add(&mut found, "Commands", whose, f);
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// Codex's: AGENTS.md here and above, its own AGENTS.md, its skills and prompts.
pub fn codex_files(folder: &Path, own: &Path) -> Vec<AgentFile> {
    let mut found = Vec::new();
    up_from(folder, &["AGENTS.override.md", "AGENTS.md"], &mut found);
    add(&mut found, "Instructions", "its own folder", own.join("AGENTS.override.md"));
    add(&mut found, "Instructions", "its own folder", own.join("AGENTS.md"));
    for (whose, base) in [("this project", folder.join(".codex")), ("its own folder", own.to_path_buf())] {
        for skill in folders_in(&base.join("skills")) {
            add(&mut found, "Skills", whose, skill.join("SKILL.md"));
        }
    }
    for f in files_in(&own.join("prompts"), "md") {
        add(&mut found, "Commands", "its own folder", f);
    }
    found.truncate(MOST_FILES);
    found
}

fn add(found: &mut Vec<AgentFile>, group: &'static str, whose: &'static str, path: PathBuf) {
    if path.is_file() && !found.iter().any(|f| f.path == path) {
        found.push(AgentFile { group, whose, path });
    }
}

/// Instruction files of these names in `folder` and each folder above it.
fn up_from(folder: &Path, names: &[&str], found: &mut Vec<AgentFile>) {
    for (n, dir) in folder.ancestors().enumerate() {
        for name in names {
            add(
                found,
                "Instructions",
                if n == 0 { "this project" } else { "a folder above it" },
                dir.join(name),
            );
        }
    }
}

fn files_in(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))
                .collect()
        })
        .unwrap_or_default();
    all.sort();
    all
}

pub(crate) fn folders_in(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    all.sort();
    all
}

/// What Claude Code's banner says at its start: "Claude Code v2.1.332", and
/// under it "Haiku 5.5 · Claude Max". Read from its screen only, never run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClaudeBanner {
    pub version: Option<String>,
    pub model: Option<String>,
    /// The plan's name ("Claude Max", "Claude Pro", "API Usage Billing"):
    /// never an organisation, an email or a user name.
    pub plan: Option<String>,
}

/// Claude Code's start banner on `screen`, if it shows one.
pub fn claude_banner(screen: &str) -> Option<ClaudeBanner> {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines.iter().position(|l| l.contains("Claude Code v"))?;
    let version = lines[at]
        .split("Claude Code v")
        .nth(1)
        .map(|v| {
            v.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect::<String>()
        })
        .filter(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit()));
    let next = lines.get(at + 1).copied().unwrap_or("");
    // Past the drawn mark, to its first letter.
    let words: String = next.chars().skip_while(|c| !c.is_ascii_alphabetic()).collect();
    let mut parts = words.split(" \u{b7} ").map(str::trim);
    let safe = |s: &str| {
        !s.is_empty() && s.len() <= 40 && !s.contains('@') && !s.contains("'s") && !s.contains('\u{2019}')
    };
    let model = parts.next().filter(|m| {
        safe(m) && ["Opus", "Sonnet", "Haiku", "Fable", "Claude"].iter().any(|w| m.starts_with(w))
    });
    let plan = parts.next().filter(|p| safe(p) && (p.starts_with("Claude ") || p.starts_with("API")));
    Some(ClaudeBanner { version, model: model.map(str::to_string), plan: plan.map(str::to_string) })
}

/// The permission mode an agent runs in: its options first, else what
/// Claude Code's own footer says ("⏵⏵ auto mode on"). With where it was read.
pub fn permission_mode(args: &[String], screen: &str) -> Option<(String, &'static str)> {
    if args.iter().any(|a| a == "--dangerously-skip-permissions") {
        return Some(("bypass permissions".into(), "its options"));
    }
    if let Some(i) = args.iter().position(|a| a == "--permission-mode") {
        return args.get(i + 1).map(|m| (m.clone(), "its options"));
    }
    let footer = screen
        .lines()
        .rev()
        .take(4)
        .map(|l| l.trim().to_lowercase())
        .find(|l| l.contains(" on (shift+tab"))?;
    let mode = footer
        .trim_start_matches(|c: char| !c.is_ascii_alphabetic())
        .split(" on (")
        .next()?
        .trim()
        .to_string();
    (!mode.is_empty() && mode.len() < 40).then_some((mode, "its screen"))
}
/// Claude Code's plugins, by name, as its own files list them: those its
/// settings switch on, and those installed. Names only; nothing is run.
pub fn claude_plugins(own: &Path) -> Vec<(String, &'static str)> {
    let read = |p: PathBuf| -> Option<Value> {
        let text = std::fs::read_to_string(p).ok()?;
        serde_json::from_str(&text).ok()
    };
    let mut found: Vec<(String, &'static str)> = Vec::new();
    if let Some(Value::Object(on)) =
        read(own.join("settings.json")).and_then(|s| s.get("enabledPlugins").cloned())
    {
        for (name, v) in on {
            found.push((
                shown_name(&name),
                if v.as_bool() == Some(false) { "installed, switched off" } else { "switched on" },
            ));
        }
    }
    if let Some(Value::Object(all)) =
        read(own.join("plugins").join("installed_plugins.json")).and_then(|s| s.get("plugins").cloned())
    {
        for name in all.keys() {
            if !found.iter().any(|(n, _)| n == name) {
                found.push((shown_name(name), "installed"));
            }
        }
    }
    found.sort();
    found.truncate(MOST_FILES);
    found
}
/// Codex's plugins, by name: those its settings switch on or off
/// (`[plugins."<name>@<marketplace>"] enabled`), and those installed in its
/// plugin cache. Names only; nothing is run.
pub fn codex_plugins(own: &Path) -> Vec<(String, &'static str)> {
    let mut found: Vec<(String, &'static str)> = Vec::new();
    if let Some(toml::Value::Table(set)) =
        codex_table(&own.join("config.toml")).and_then(|mut t| t.remove("plugins"))
    {
        for (name, v) in set {
            let on = v.get("enabled").and_then(|e| e.as_bool()) != Some(false);
            found.push((shown_name(&name), if on { "switched on" } else { "installed, switched off" }));
        }
    }
    for market in folders_in(&own.join("plugins").join("cache")) {
        for plugin in folders_in(&market) {
            let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let full = shown_name(&format!("{}@{}", name(&plugin), name(&market)));
            if !found.iter().any(|(n, _)| *n == full) {
                found.push((full, "installed"));
            }
        }
    }
    found.sort();
    found.truncate(MOST_FILES);
    found
}

/// Grok Build's plugins, by name: those its settings turn on or off
/// (`[plugins] enabled` and `disabled`), the folders in its own `plugins`
/// and `installed-plugins` folders, and this project's `.grok/plugins`,
/// which it loads only once it trusts the folder. Names only; nothing is run.
pub fn grok_plugins(folder: &Path, own: &Path) -> Vec<Named> {
    let settings = codex_table(&own.join("config.toml"));
    let list = |key: &str| -> Vec<String> {
        settings
            .as_ref()
            .and_then(|t| t.get("plugins"))
            .and_then(|p| p.get(key))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).map(shown_name).collect())
            .unwrap_or_default()
    };
    let (on, off) = (list("enabled"), list("disabled"));
    // An entry is a plain name or a full id ending in it.
    let named =
        |list: &[String], name: &str| list.iter().any(|e| e == name || e.ends_with(&format!("/{name}")));
    let state = |name: &str| {
        if named(&off, name) {
            "turned off"
        } else if named(&on, name) {
            "turned on"
        } else {
            "on disk, not turned on"
        }
    };
    let mut found: Vec<Named> = Vec::new();
    let waits = !grok_trusts(own, folder);
    let mut places = vec![
        ("its own folder", own.join("plugins"), false),
        ("its own folder", own.join("installed-plugins"), false),
    ];
    if !is_home_folder(folder) {
        places.push(("this project", folder.join(".grok").join("plugins"), waits));
    }
    for (whose, dir, waits_for_trust) in places {
        for plugin in folders_in(&dir) {
            let name = plugin.file_name().map(|n| shown_name(&n.to_string_lossy())).unwrap_or_default();
            found.push(Named {
                what: state(&name).to_string(),
                name,
                whose,
                waits_for_trust,
                ..Named::default()
            });
        }
    }
    // Turned on or off by name, with no folder Lillignode reads: installed elsewhere.
    for (list, what) in [(&on, "turned on"), (&off, "turned off")] {
        for entry in list {
            let name = entry.rsplit('/').next().unwrap_or(entry).to_string();
            if !found.iter().any(|n| n.name == name) {
                found.push(Named {
                    name,
                    whose: "its own folder",
                    what: what.to_string(),
                    ..Named::default()
                });
            }
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// Whether Grok Build trusts `folder` or a folder above it, as its
/// `trusted_folders.toml` says (`[folders.'<folder>'] trusted = true`).
fn grok_trusts(own: &Path, folder: &Path) -> bool {
    trusts(codex_table(&own.join("trusted_folders.toml")).as_ref(), "folders", "trusted", true.into(), folder)
}

/// What Pi calls extensions: the files and folders in its own `extensions` and
/// this project's, and the packages its settings name. Pi loads a project's
/// only once it trusts the folder.
pub fn pi_plugins(folder: &Path, own: &Path) -> Vec<Named> {
    let mut found = Vec::new();
    for (whose, dir) in [("its own folder", own.to_path_buf()), ("this project", folder.join(".pi"))] {
        let waits_for_trust = whose == "this project" && !pi_trusts(own, folder);
        let mut add = |name: &str, what: &str| {
            found.push(Named {
                name: shown_name(name),
                whose,
                what: what.into(),
                waits_for_trust,
                ..Named::default()
            })
        };
        let mut files: Vec<_> = std::fs::read_dir(dir.join("extensions"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        files.sort();
        files.iter().for_each(|f| add(&f.to_string_lossy(), "an extension"));
        let settings = json_file(&dir.join("settings.json")).ok().flatten().unwrap_or_default();
        for package in settings["packages"].as_array().into_iter().flatten() {
            if let Some(name) = package.as_str().or(package["source"].as_str()) {
                add(name, "a package");
            }
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// `text` without the comments and trailing commas OpenCode's settings may
/// hold: plain JSON.
pub fn plain_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = rest.next() {
        match c {
            '\\' if in_string => {
                out.push(c);
                out.extend(rest.next());
                continue;
            }
            '"' => in_string = !in_string,
            '/' if !in_string && rest.peek() == Some(&'/') => {
                while rest.next_if(|c| *c != '\n').is_some() {}
                continue;
            }
            '/' if !in_string && rest.peek() == Some(&'*') => {
                rest.next();
                while rest.next().is_some_and(|c| c != '*' || rest.peek() != Some(&'/')) {}
                rest.next();
                continue;
            }
            '}' | ']' if !in_string => {
                let kept = out.trim_end().len();
                if out[..kept].ends_with(',') {
                    out.truncate(kept - 1);
                }
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// OpenCode's settings files, the last winning: its own, then this project's
/// and those of the folders above it, those in a `.opencode` folder last.
/// Each with whose it is. Err: one of its own that
/// cannot be read; a project's is passed over, as OpenCode does.
fn opencode_settings(own: &Path, folder: &Path) -> Result<Vec<(&'static str, Value)>, String> {
    let above: Vec<&Path> = folder.ancestors().collect();
    let mut places = vec![("its own folder", own.to_path_buf())];
    places.extend(above.iter().rev().map(|d| ("this project", d.to_path_buf())));
    places.extend(above.iter().rev().map(|d| ("this project", d.join(".opencode"))));
    let mut found = Vec::new();
    for (whose, dir) in places {
        for name in ["opencode.json", "opencode.jsonc"] {
            let Ok(text) = std::fs::read_to_string(dir.join(name)) else { continue };
            match serde_json::from_str(&plain_json(&text)) {
                Ok(file) => found.push((whose, file)),
                Err(_) if whose == "its own folder" => {
                    return Err(format!(
                        "Could not read OpenCode's {name}: it is not JSON Lillignode can read"
                    ))
                }
                Err(_) => {}
            }
        }
    }
    Ok(found)
}

/// OpenCode's plugins: those its settings name, and what is in the `plugins`
/// folder of its own folder and of each `.opencode`.
pub fn opencode_plugins(folder: &Path, own: &Path) -> Vec<Named> {
    let mut found = Vec::new();
    let mut add = |name: &str, whose, what: &str| {
        found.push(Named { name: shown_name(name), whose, what: what.into(), ..Named::default() })
    };
    for (whose, file) in opencode_settings(own, folder).unwrap_or_default() {
        for plugin in file["plugins"].as_array().into_iter().flatten() {
            if let Some(name) = plugin.as_str().or(plugin["package"].as_str()) {
                add(name, whose, "named in its settings");
            }
        }
    }
    let projects = folder.ancestors().map(|d| ("this project", d.join(".opencode")));
    for (whose, dir) in std::iter::once(("its own folder", own.to_path_buf())).chain(projects) {
        let mut files: Vec<_> = std::fs::read_dir(dir.join("plugins"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        files.sort();
        files.iter().for_each(|f| add(&f.to_string_lossy(), whose, "in its plugins folder"));
    }
    found.truncate(MOST_FILES);
    found
}

/// OpenCode's tool servers. One named again nearer the folder takes the
/// place of the one before it.
pub fn opencode_servers(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let mut found: Vec<Server> = Vec::new();
    for (whose, file) in opencode_settings(own, folder)? {
        for (name, entry) in entries(&file["mcp"]["servers"]) {
            let scope = if whose == "its own folder" { "user" } else { "project" };
            let one = server(name, scope, if entry["disabled"] == true { "off" } else { "on" }, entry);
            found.retain(|s| s.name != one.name);
            found.push(one);
        }
    }
    Ok(found)
}

/// Copilot CLI's settings, which may hold comments; null where it has none.
/// Its `config.json` is never read: it can hold a sign-in.
fn copilot_settings(own: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(own.join("settings.json")) {
        Ok(text) => serde_json::from_str(&plain_json(&text)).map_err(|_| {
            "Could not read Copilot CLI's settings.json: it is not JSON Lillignode can read".into()
        }),
        Err(_) => Ok(Value::Null),
    }
}

/// Copilot CLI's plugins: those its settings switch on or off, and those
/// installed from a folder or a link. Whether one of the latter is off is
/// only in its `config.json`, so it is not said.
pub fn copilot_plugins(own: &Path) -> Vec<Named> {
    let settings = copilot_settings(own).unwrap_or_default();
    let mut found: Vec<Named> = entries(&settings["enabledPlugins"])
        .into_iter()
        .map(|(name, on)| {
            (name.to_string(), if *on == false { "installed, switched off" } else { "switched on" })
        })
        .chain(folders_in(&own.join("installed-plugins").join("_direct")).iter().filter_map(|dir| {
            let manifests = ["plugin.json", ".github/plugin/plugin.json", ".claude-plugin/plugin.json"];
            let manifest = manifests.iter().find_map(|m| json_file(&dir.join(m)).ok()?)?;
            Some((manifest["name"].as_str()?.to_string(), "installed"))
        }))
        .map(|(name, what)| Named {
            name: shown_name(&name),
            whose: "its own folder",
            what: what.into(),
            ..Named::default()
        })
        .collect();
    found.truncate(MOST_FILES);
    found
}

/// Copilot CLI's tool servers, from its own `mcp-config.json` and this
/// project's `.mcp.json` and `.github/mcp.json`.
pub fn copilot_servers(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let settings = copilot_settings(own)?;
    let off =
        |name: &str| settings["disabledMcpServers"].as_array().is_some_and(|a| a.iter().any(|o| o == name));
    let user = json_file(&own.join("mcp-config.json"))
        .map_err(|why| format!("Could not read Copilot CLI's mcp-config.json: {why}"))?;
    let project = |file: &str| json_file(&folder.join(file)).unwrap_or(None);
    let mut found = Vec::new();
    for (scope, file) in
        [("user", user), ("project", project(".mcp.json")), ("project", project(".github/mcp.json"))]
    {
        for (name, entry) in entries(&file.unwrap_or_default()["mcpServers"]) {
            found.push(server(name, scope, if off(name) { "off" } else { "on" }, entry));
        }
    }
    Ok(found)
}

/// The settings Qwen Code keeps in `dir`, which may hold comments; null where it has none.
fn qwen_settings(dir: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(dir.join("settings.json")) {
        Ok(text) => serde_json::from_str(&plain_json(&text)).map_err(|_| {
            "Could not read Qwen Code's settings.json: it is not JSON Lillignode can read".into()
        }),
        Err(_) => Ok(Value::Null),
    }
}

/// Qwen Code's extensions: each folder in `extensions` it installed, a linked
/// one read where its link points. Whether one is on here is in
/// `extension-enablement.json`: folders, `!` before one it is off in, `*`
/// after one that counts for all inside it, the last that fits deciding.
pub fn qwen_extensions(folder: &Path, own: &Path) -> Vec<Named> {
    let dir = own.join("extensions");
    let rules = json_file(&dir.join("extension-enablement.json")).ok().flatten().unwrap_or_default();
    let here = format!("{}/", folder.display().to_string().replace('\\', "/"));
    let on = |name: &str| {
        let fits = |rule: &&str| {
            let of = rule.trim_start_matches('!').replace('\\', "/");
            of.strip_suffix('*').map_or(of == here, |inside| here.starts_with(inside))
        };
        let mut rules = rules[name]["overrides"].as_array().into_iter().flatten().filter_map(Value::as_str);
        rules.rfind(fits).is_none_or(|rule| !rule.starts_with('!'))
    };
    let mut found: Vec<Named> = folders_in(&dir)
        .iter()
        .filter_map(|at| {
            let link = json_file(&at.join(".qwen-extension-install.json")).ok().flatten().unwrap_or_default();
            let at = match link["source"].as_str() {
                Some(source) if link["type"] == "link" => PathBuf::from(source),
                _ => at.clone(),
            };
            let manifest =
                ["qwen-extension.json", "plugin.json"].iter().find_map(|m| json_file(&at.join(m)).ok()?)?;
            let name = manifest["name"].as_str()?;
            Some(Named {
                name: shown_name(name),
                whose: "its own folder",
                what: if on(name) { "on" } else { "off" }.into(),
                ..Named::default()
            })
        })
        .collect();
    found.truncate(MOST_FILES);
    found
}

/// Qwen Code's tool servers, from its own settings and this project's
/// `.qwen/settings.json` and `.mcp.json`.
pub fn qwen_servers(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let user = qwen_settings(own)?;
    let project = qwen_settings(&folder.join(".qwen")).unwrap_or_default();
    let shared = json_file(&folder.join(".mcp.json")).ok().flatten().unwrap_or_default();
    let off = |name: &str| {
        let lists = [&user, &project].map(|s| s["mcp"]["excluded"].as_array());
        lists.into_iter().flatten().flatten().any(|o| o == name)
    };
    let mut found = Vec::new();
    for (scope, file) in [("user", &user), ("project", &project), ("project", &shared)] {
        for (name, entry) in entries(&file["mcpServers"]) {
            found.push(server(name, scope, if off(name) { "off" } else { "on" }, entry));
        }
    }
    Ok(found)
}

/// Kimi Code's plugins, from its list of those it installed.
pub fn kimi_plugins(own: &Path) -> Vec<Named> {
    let list = json_file(&own.join("plugins").join("installed.json")).ok().flatten().unwrap_or_default();
    let plugin = |p: &Value| {
        Some(Named {
            name: shown_name(p["id"].as_str()?),
            whose: "its own folder",
            what: if p["enabled"] == false { "off" } else { "on" }.into(),
            ..Named::default()
        })
    };
    list["plugins"].as_array().into_iter().flatten().filter_map(plugin).take(MOST_FILES).collect()
}

/// Kimi Code's tool servers, from its own `mcp.json`, the `.mcp.json` at the
/// top of the project and the project's `.kimi-code/mcp.json`. A later file
/// may hold only what it changes of a server an earlier one names.
pub fn kimi_servers(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let user = json_file(&own.join("mcp.json"))
        .map_err(|why| format!("Could not read Kimi Code's mcp.json: {why}"))?
        .unwrap_or_default();
    let top = crate::skill_files::top_of(folder);
    let mut found: Vec<Server> = Vec::new();
    for (scope, file) in [
        ("user", user),
        ("project", json_file(&top.join(".mcp.json")).ok().flatten().unwrap_or_default()),
        ("project", json_file(&folder.join(".kimi-code/mcp.json")).ok().flatten().unwrap_or_default()),
    ] {
        for (name, entry) in entries(&file["mcpServers"]) {
            let there = found.iter().position(|s| s.name == plain(name));
            let whole = entry["command"].is_string() || entry["url"].is_string();
            let state = if entry["enabled"] == false { "off" } else { "on" };
            match there {
                Some(n) if !whole => {
                    if entry["enabled"].is_boolean() {
                        found[n].state = state.into();
                    }
                }
                there => {
                    there.map(|n| found.remove(n));
                    found.push(server(name, scope, state, entry));
                }
            }
        }
    }
    Ok(found)
}

/// A JSON file, None where there is none or nothing is in it (Antigravity
/// makes an empty `mcp_config.json` at its first start); Err says why it was
/// not read.
fn json_file(path: &Path) -> Result<Option<Value>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(None),
        Ok(text) => {
            serde_json::from_str(&text).map(Some).map_err(|_| "it is not JSON Lillignode can read".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("it could not be opened ({})", e.kind())),
    }
}

/// Whether Pi's `trust.json` trusts `folder`: the nearest folder it names,
/// from this one up, decides, and its `defaultProjectTrust` where none does.
fn pi_trusts(own: &Path, folder: &Path) -> bool {
    let read = |name| json_file(&own.join(name)).ok().flatten().unwrap_or_default();
    let said = read("trust.json");
    let nearest = folder.ancestors().find_map(|dir| {
        entries(&said).into_iter().find(|(at, _)| same_folder(at, dir)).and_then(|(_, v)| v.as_bool())
    });
    nearest.unwrap_or_else(|| read("settings.json")["defaultProjectTrust"] == "always")
}

/// Pi's tool servers: its own `mcp.json`, and this project's `.pi/mcp.json`,
/// which Pi reads only once it trusts the folder.
pub fn pi_servers(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let user =
        json_file(&own.join("mcp.json")).map_err(|why| format!("Could not read Pi's mcp.json: {why}"))?;
    let project = json_file(&folder.join(".pi").join("mcp.json")).unwrap_or(None);
    let mut found = Vec::new();
    for (scope, file) in [("user", user), ("project", project)] {
        for (name, entry) in entries(&file.unwrap_or_default()["mcpServers"]) {
            let state = match () {
                _ if entry["enabled"].as_bool() == Some(false) => "off",
                _ if scope == "project" && !pi_trusts(own, folder) => "waits for your approval",
                _ => "on",
            };
            found.push(server(name, scope, state, entry));
        }
    }
    Ok(found)
}

/// Whether Antigravity's settings trust `folder`. It asks again in a folder
/// under one it trusts.
fn antigravity_trusts(own: &Path, folder: &Path) -> bool {
    let settings = json_file(&own.join(ANTIGRAVITY_SETTINGS)).ok().flatten().unwrap_or_default();
    let trusted = settings["trustedWorkspaces"].as_array().into_iter().flatten();
    trusted.filter_map(Value::as_str).any(|at| same_folder(at, folder))
}

/// Where Antigravity keeps what it is given: its own `config` folder, and
/// this project's `.agents`, which it reads only once it trusts the folder.
/// With each, whether that trust is still waited for.
fn antigravity_places(own: &Path, folder: &Path) -> [(&'static str, PathBuf, bool); 2] {
    let waits = !antigravity_trusts(own, folder);
    [("its own folder", own.join("config"), false), ("this project", folder.join(".agents"), waits)]
}

/// Antigravity's plugins: each folder in `plugins` that holds a
/// `plugin.json`. Its `config.json` says which are on, and the plugin's own
/// file where that does not.
pub fn antigravity_plugins(folder: &Path, own: &Path) -> Vec<Named> {
    let config = json_file(&own.join("config").join("config.json")).ok().flatten().unwrap_or_default();
    let mut found = Vec::new();
    for (whose, dir, waits_for_trust) in antigravity_places(own, folder) {
        for plugin in folders_in(&dir.join("plugins")) {
            let Ok(Some(about)) = json_file(&plugin.join("plugin.json")) else { continue };
            let name = plugin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let name = about["name"].as_str().unwrap_or(&name);
            let on = config["plugins"][name]["enabled"].as_bool();
            let what = if on.unwrap_or(about["disabled"] != true) { "on" } else { "off" };
            let (name, what) = (shown_name(name), what.into());
            found.push(Named { name, whose, what, waits_for_trust, ..Named::default() });
        }
    }
    found.truncate(MOST_FILES);
    found
}

/// Antigravity's tool servers, from its own `mcp_config.json` and this project's.
pub fn antigravity_servers(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let mut found = Vec::new();
    for (whose, dir, waits) in antigravity_places(own, folder) {
        let user = whose == "its own folder";
        let file = match json_file(&dir.join("mcp_config.json")) {
            Err(why) if user => return Err(format!("Could not read Antigravity's mcp_config.json: {why}")),
            read => read.unwrap_or(None).unwrap_or_default(),
        };
        for (name, entry) in entries(&file["mcpServers"]) {
            let state = match () {
                _ if entry["disabled"] == true => "off",
                _ if waits => "waits for your approval",
                _ => "on",
            };
            found.push(server(name, if user { "user" } else { "project" }, state, entry));
        }
    }
    Ok(found)
}

/// An agent's tool servers as its own files list them; Err says why not.
pub fn own_servers(kind_name: &str, folder: &Path) -> Result<Vec<Server>, String> {
    match kind_name {
        "Claude Code" => claude(&claude_file(), folder).map(|(s, _)| s),
        "Codex" => codex(&codex_file(), folder).map(|(s, _)| s),
        "Grok Build" => match crate::abilities::GROK_BUILD.home() {
            Some(own) => grok(&own, folder),
            None => Err("Lillignode does not know where Grok Build keeps its settings".to_string()),
        },
        "Pi" => pi_servers(&crate::abilities::PI.home().unwrap_or_default(), folder),
        "Antigravity" => {
            antigravity_servers(&crate::abilities::ANTIGRAVITY.home().unwrap_or_default(), folder)
        }
        "OpenCode" => opencode_servers(&crate::abilities::OPENCODE.home().unwrap_or_default(), folder),
        "Copilot CLI" => copilot_servers(&crate::abilities::COPILOT_CLI.home().unwrap_or_default(), folder),
        "Qwen Code" => qwen_servers(&crate::abilities::QWEN_CODE.home().unwrap_or_default(), folder),
        "Kimi Code" => kimi_servers(&crate::abilities::KIMI_CODE.home().unwrap_or_default(), folder),
        _ => Err("Lillignode does not know where this program keeps its servers".to_string()),
    }
}

/// What the About page shows of an agent besides what the page already has:
/// the tool servers it can call, as its own settings list them, and its files.
/// Read only; nothing is run and nothing is changed.
pub fn about(kind_name: &str, folder: &Path) -> Value {
    let read_from = match kind_name {
        "Claude Code" => "its settings file and this project's .mcp.json",
        "Codex" => "its settings file",
        "Grok Build" => "its settings file and this project's .grok/config.toml",
        "Pi" => "its mcp.json and this project's .pi/mcp.json",
        "Antigravity" => "its mcp_config.json and this project's .agents/mcp_config.json",
        "OpenCode" => "its opencode.json and this project's",
        "Copilot CLI" => "its mcp-config.json, and this project's .mcp.json and .github/mcp.json",
        "Qwen Code" => "its settings.json, and this project's .qwen/settings.json and .mcp.json",
        "Kimi Code" => "its mcp.json, and this project's .mcp.json and .kimi-code/mcp.json",
        _ => "",
    };
    let servers = own_servers(kind_name, folder);
    let (servers, problem) = match servers {
        Ok(found) => (found, Value::Null),
        Err(why) => (Vec::new(), Value::String(why)),
    };
    let own = own_folder(kind_name);
    serde_json::json!({
        "servers": servers.iter().map(|s| serde_json::json!({
            "name": s.name, "scope": s.scope, "state": s.state, "program": s.program,
        })).collect::<Vec<_>>(),
        "servers_from": read_from,
        "servers_problem": problem,
        "plugins": match (kind_name, &own) {
            ("Claude Code", Some(own)) => claude_plugins(own).iter().map(|(n, s)| serde_json::json!({ "name": n, "state": s })).collect::<Vec<_>>(),
            ("Codex", Some(own)) => codex_plugins(own).iter().map(|(n, s)| serde_json::json!({ "name": n, "state": s })).collect::<Vec<_>>(),
            ("Pi", Some(own)) => pi_plugins(folder, own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            ("Antigravity", Some(own)) => antigravity_plugins(folder, own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            ("OpenCode", Some(own)) => opencode_plugins(folder, own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            ("Copilot CLI", Some(own)) => copilot_plugins(own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            ("Kimi Code", Some(own)) => kimi_plugins(own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            ("Qwen Code", Some(own)) => qwen_extensions(folder, own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            ("Grok Build", Some(own)) => grok_plugins(folder, own).iter().map(|n| serde_json::json!({ "name": n.name, "state": n.what })).collect::<Vec<_>>(),
            _ => Vec::new(),
        },
        "skills": own.as_deref().map(|o| named_json(&skills(kind_name, folder, o))),
        "hooks": own.as_deref().map(|o| named_json(&hooks(kind_name, folder, o))),
        "tasks": named_json(&tasks(kind_name, folder, own.as_deref().unwrap_or(Path::new("")))),
        "files": agent_files(kind_name, folder).iter().map(|f| serde_json::json!({
            "group": f.group, "whose": f.whose, "path": shown_path(&f.path), "check": path_check(&f.path),
        })).collect::<Vec<_>>(),
    })
}

/// One thing an agent has that the About page lists by name: a skill, a
/// hook or a scheduled task, with where it was found.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Named {
    pub name: String,
    pub whose: &'static str,
    pub what: String,
    /// On disk in a project its program does not trust yet, so it is not run.
    pub waits_for_trust: bool,
    /// What calls it in a message, after its program's mark: a skill only.
    pub call: String,
}

fn shown_name(n: &str) -> String {
    n.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Its skills, by folder name: the project's and its own.
pub fn skills(kind_name: &str, folder: &Path, own: &Path) -> Vec<Named> {
    crate::skill_files::list(crate::skill_files::Seat {
        kind: kind_name,
        folder,
        own: Some(own),
        keeps: None,
    })
    .into_iter()
    .map(|s| Named {
        call: crate::skill_switch::called(kind_name, &s),
        name: s.name,
        whose: s.whose,
        what: if s.off { "turned off".into() } else { String::new() },
        ..Named::default()
    })
    .collect()
}

/// Its hooks, by the event each answers and how many commands it runs. The
/// commands themselves are not shown.
pub fn hooks(kind_name: &str, folder: &Path, own: &Path) -> Vec<Named> {
    let mut found = Vec::new();
    let json = |file: &Path| -> Option<Value> {
        serde_json::from_str::<Value>(&std::fs::read_to_string(file).ok()?).ok()?.get("hooks").cloned()
    };
    match kind_name {
        "Claude Code" => {
            let claude = folder.join(".claude");
            hook_events(&mut found, "its own folder", false, json(&own.join("settings.json")));
            if !same_dir(&claude, own) {
                for (whose, file) in [
                    ("this project", claude.join("settings.json")),
                    ("this project, this machine only", claude.join("settings.local.json")),
                ] {
                    hook_events(&mut found, whose, false, json(&file));
                }
            }
        }
        // Every .json file in its own hooks folder and in the project's
        // .grok\hooks folder; a project's run only once Grok Build trusts it.
        "Grok Build" => {
            let waits = !grok_trusts(own, folder);
            let mut layers = vec![("its own folder", own.join("hooks"), false)];
            if !same_dir(&folder.join(".grok"), own) {
                layers.push(("this project", folder.join(".grok").join("hooks"), waits));
            }
            for (whose, dir, waits) in layers {
                let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                    .map(|d| {
                        d.flatten()
                            .map(|e| e.path())
                            .filter(|p| p.extension().is_some_and(|x| x == "json"))
                            .collect()
                    })
                    .unwrap_or_default();
                files.sort();
                for file in files.iter().take(MOST_FILES) {
                    hook_events(&mut found, whose, waits, json(file));
                }
            }
        }
        // Every .json file in its hooks folders, and the hooks in its settings.
        "Copilot CLI" => {
            for (whose, dir) in
                [("its own folder", own.to_path_buf()), ("this project", folder.join(".github"))]
            {
                for file in files_in(&dir.join("hooks"), "json") {
                    hook_events(&mut found, whose, false, json(&file));
                }
            }
            let own_settings = copilot_settings(own).ok().map(|s| s["hooks"].clone());
            hook_events(&mut found, "its own folder", false, own_settings);
            for file in [
                ".github/copilot/settings.json",
                ".github/copilot/settings.local.json",
                ".claude/settings.json",
            ] {
                hook_events(&mut found, "this project", false, json(&folder.join(file)));
            }
        }
        // The hooks in its settings; "disabled" there is a list of names, not an event.
        "Qwen Code" => {
            for (whose, dir) in
                [("its own folder", own.to_path_buf()), ("this project", folder.join(".qwen"))]
            {
                let mut settings = qwen_settings(&dir).unwrap_or_default();
                if let Some(events) = settings["hooks"].as_object_mut() {
                    events.remove("disabled");
                }
                hook_events(&mut found, whose, false, Some(settings["hooks"].take()));
            }
        }
        // A list in its settings, each entry naming the event it runs at.
        "Kimi Code" => {
            let hooks = codex_table(&own.join("config.toml")).and_then(|mut t| t.remove("hooks"));
            let list = hooks.as_ref().and_then(|h| h.as_array()).into_iter().flatten();
            let mut events: Vec<_> = list.filter_map(|h| h.get("event")?.as_str()).collect();
            events.sort();
            for same in events.chunk_by(|a, b| a == b) {
                let what = match same.len() {
                    1 => "runs 1 command".to_string(),
                    n => format!("runs {n} commands"),
                };
                let name = shown_name(same[0]);
                found.push(Named { name, whose: "its own folder", what, ..Named::default() });
            }
        }
        // Its hooks.json and the [hooks] tables of its config.toml, in its own
        // folder and in the project's .codex folder; a project's run only
        // once Codex trusts that project.
        "Codex" => {
            let settings = codex_table(&own.join("config.toml"));
            if settings.as_ref().is_some_and(|t| t.contains_key("notify")) {
                found.push(Named {
                    name: "notify".to_string(),
                    whose: "its own folder",
                    what: "runs a program when a turn ends".to_string(),
                    ..Named::default()
                });
            }
            let waits = !codex_trusts(settings.as_ref(), folder);
            let mut layers = vec![("its own folder", own.to_path_buf(), false)];
            if !is_home_folder(folder) {
                layers.push(("this project", folder.join(".codex"), waits));
            }
            for (whose, dir, waits) in layers {
                hook_events(&mut found, whose, waits, json(&dir.join("hooks.json")));
                let inline = codex_table(&dir.join("config.toml")).and_then(|mut t| t.remove("hooks"));
                hook_events(&mut found, whose, waits, inline.and_then(|h| serde_json::to_value(h).ok()));
            }
        }
        // Each hook has a name of its own over the events it runs at.
        "Antigravity" => {
            for (whose, dir, waits_for_trust) in antigravity_places(own, folder) {
                let file = json_file(&dir.join("hooks.json")).ok().flatten().unwrap_or_default();
                for (name, hook) in entries(&file) {
                    let events: Vec<_> = entries(hook).into_iter().filter(|(_, v)| v.is_array()).collect();
                    let at = events.iter().map(|(event, _)| *event).collect::<Vec<_>>().join(", ");
                    let what = if hook["enabled"] == false {
                        "off".into()
                    } else {
                        format!("runs at {}", shown_name(&at))
                    };
                    found.push(Named {
                        name: shown_name(name),
                        whose,
                        what,
                        waits_for_trust,
                        ..Named::default()
                    });
                }
            }
        }
        _ => {}
    }
    found.truncate(MOST_FILES);
    found
}

/// Each event in a set of hooks, as Claude Code, Codex and Grok Build all
/// shape them: an event, its matcher groups, and the commands in each. Copilot
/// CLI may name a command with no group around it.
fn hook_events(found: &mut Vec<Named>, whose: &'static str, waits_for_trust: bool, hooks: Option<Value>) {
    let Some(Value::Object(events)) = hooks else { return };
    for (event, groups) in events {
        let n: usize = groups
            .as_array()
            .map(|g| {
                g.iter()
                    .map(|m| m["hooks"].as_array().map_or(usize::from(m["type"].is_string()), Vec::len))
                    .sum()
            })
            .unwrap_or(0);
        let what = match n {
            1 => "runs 1 command".to_string(),
            n => format!("runs {n} commands"),
        };
        found.push(Named { name: shown_name(&event), whose, what, waits_for_trust, ..Named::default() });
    }
}

/// A Codex settings file as a table, where it is one.
fn codex_table(file: &Path) -> Option<toml::Table> {
    toml::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// Whether Codex's settings trust `folder` or a folder above it, as its
/// `[projects.'<folder>'] trust_level = "trusted"` says.
fn codex_trusts(settings: Option<&toml::Table>, folder: &Path) -> bool {
    trusts(settings, "projects", "trust_level", "trusted".into(), folder)
}

/// Whether a settings table's `[<section>.'<folder>'] <key> = <want>` names
/// `folder` or a folder above it.
fn trusts(
    settings: Option<&toml::Table>,
    section: &str,
    key: &str,
    want: toml::Value,
    folder: &Path,
) -> bool {
    let Some(toml::Value::Table(listed)) = settings.and_then(|t| t.get(section)) else { return false };
    listed.iter().any(|(path, entry)| {
        entry.get(key) == Some(&want) && folder.ancestors().any(|dir| same_folder(path, dir))
    })
}

/// Its scheduled or automated tasks: Claude Code's own scheduled tasks, and
/// this project's GitHub workflows, by name.
pub fn tasks(kind_name: &str, folder: &Path, own: &Path) -> Vec<Named> {
    let mut found = Vec::new();
    if kind_name == "Claude Code" {
        for task in folders_in(&own.join("scheduled-tasks")) {
            let name = task.file_name().map(|n| shown_name(&n.to_string_lossy())).unwrap_or_default();
            found.push(Named {
                name,
                whose: "its own folder",
                what: "a scheduled task".to_string(),
                ..Named::default()
            });
        }
    }
    let flows = folder.join(".github").join("workflows");
    for f in files_in(&flows, "yml").into_iter().chain(files_in(&flows, "yaml")) {
        let name = f.file_name().map(|n| shown_name(&n.to_string_lossy())).unwrap_or_default();
        found.push(Named {
            name,
            whose: "this project",
            what: "a GitHub workflow".to_string(),
            ..Named::default()
        });
    }
    found.truncate(MOST_FILES);
    found
}

/// Its own folder, as its row in the table of kinds names it.
fn own_folder(kind_name: &str) -> Option<PathBuf> {
    crate::abilities::KINDS.iter().find(|k| k.name == kind_name)?.home()
}

fn named_json(list: &[Named]) -> Value {
    Value::Array(
        list.iter()
            .map(|n| serde_json::json!({ "name": n.name, "whose": n.whose, "what": n.what, "call": n.call }))
            .collect(),
    )
}

/// A short check of a listed file's path, so a file is read only as the
/// page was shown it.
fn path_check(path: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// One of the files `about` listed, by its place in that list, for reading
/// only. `check` is the check the list gave it: if the list has changed
/// since, nothing is read.
pub fn about_file(kind_name: &str, folder: &Path, at: usize, check: &str) -> Value {
    let files = agent_files(kind_name, folder);
    let Some(file) = files.get(at).filter(|f| path_check(&f.path) == check) else {
        return serde_json::json!({ "problem": "That list has changed since it was shown. Look again." });
    };
    use std::io::Read;
    let mut bytes = Vec::new();
    let read = std::fs::File::open(&file.path).and_then(|f| f.take(MOST_SHOWN + 1).read_to_end(&mut bytes));
    if let Err(e) = read {
        return serde_json::json!({ "problem": format!("{} could not be read ({e}).", shown_path(&file.path)) });
    }
    let cut = bytes.len() as u64 > MOST_SHOWN;
    bytes.truncate(MOST_SHOWN as usize);
    if bytes.contains(&0) {
        return serde_json::json!({ "problem": format!("{} is not text.", shown_path(&file.path)) });
    }
    serde_json::json!({
        "path": shown_path(&file.path),
        "text": String::from_utf8_lossy(&bytes),
        "cut": cut,
    })
}

/// Every agent kind Lillignode knows that is on this machine, for `folder`.
/// A list command is run without the variables named in `withheld`.
pub fn read_all(folder: &Path, withheld: &[String]) -> Vec<Listing> {
    let mut all = Vec::new();
    if crate::local::resolve_command("claude").is_some() {
        let (servers, notes) = match claude(&claude_file(), folder) {
            Ok((found, notes)) => (Ok(found), notes),
            Err(why) => (Err(why), Vec::new()),
        };
        let mut files = vec![shown_path(&claude_file())];
        if !is_home_folder(folder) {
            files.push(shown_path(&folder.join(".mcp.json")));
        }
        all.push(Listing {
            agent: "Claude Code",
            servers,
            notes,
            files,
            read_from: "its settings file (its own list command would start every server)",
            kit: "a file in Lillignode's state folder, passed with --mcp-config for each run",
        });
    }
    if crate::local::resolve_command("codex").is_some() {
        let (servers, notes) = match codex(&codex_file(), folder) {
            Ok((found, notes)) => (Ok(found), notes),
            Err(why) => (Err(why), Vec::new()),
        };
        let mut files = vec![shown_path(&codex_file())];
        if !is_home_folder(folder) {
            files.push(shown_path(&folder.join(".codex").join("config.toml")));
        }
        all.push(Listing {
            agent: "Codex",
            servers,
            notes,
            files,
            read_from:
                "its settings file (its own list command would contact servers that have a web address)",
            kit: "-c values on its command line for each run",
        });
    }
    if let Some(path) = crate::local::resolve_command("grok") {
        let agent = "Grok Build";
        // Run away from the folder Lillignode started in: a program started
        // there could load what that folder holds. So its project servers are
        // not read; said beside the list.
        let neutral = std::env::temp_dir();
        let mut servers = listed(&path, &neutral, withheld).and_then(|text| from_list(agent, &text));
        // The project file Lillignode wrote for its own runs of Grok Build
        // is Lillignode's, not the person's.
        if lillignode_wrote_grok_file(folder) {
            if let Ok(found) = servers.as_mut() {
                found.retain(|s| !(s.name == "lillignode" && s.scope == "project"));
            }
        }
        all.push(Listing {
            agent,
            servers,
            read_from: "its own list command, run outside this folder (so its project servers are not shown)",
            kit: "a file in the agent's working folder (.grok/config.toml, with Lillignode's header)",
            notes: Vec::new(),
            files: vec!["what grok mcp list --json says".to_string()],
        });
    }
    all
}

fn lillignode_wrote_grok_file(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(".grok").join("config.toml"))
        .is_ok_and(|text| text.starts_with("# Written by Lillignode"))
}

/// Every agent's servers as the page shows them, for `folder`.
pub fn shown(folder: &Path, withheld: &[String]) -> Value {
    let agents: Vec<Value> = read_all(folder, withheld)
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
                "files": l.files,
                "clash": servers.iter().any(|s| s.name == "lillignode"),
                "servers": servers.iter().map(|s| serde_json::json!({
                    "name": s.name, "scope": s.scope, "state": s.state, "program": s.program,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let name = folder.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    serde_json::json!({
        "folder": name,
        "folder_path": shown_path(folder),
        "home_start": is_home_folder(folder),
        "agents": agents,
    })
}

/// Where Codex keeps its settings file.
fn codex_file() -> PathBuf {
    match std::env::var_os("CODEX_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join("config.toml"),
        _ => home().join(".codex").join("config.toml"),
    }
}

/// Only the servers' table is taken from a Codex settings file; every
/// other setting is skipped as it is read.
#[derive(serde::Deserialize)]
struct CodexServers {
    #[serde(default)]
    mcp_servers: std::collections::BTreeMap<String, toml::Value>,
}

/// Codex's servers: the user's settings file, and this folder's own
/// `.codex/config.toml` (which Codex uses only in a folder it trusts).
pub fn codex(file: &Path, folder: &Path) -> Result<(Vec<Server>, Vec<String>), String> {
    let read = |path: &Path| -> Result<Option<CodexServers>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                toml::from_str(&text).map(Some).map_err(|_| "it is not TOML Lillignode can read".to_string())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("it could not be opened ({})", e.kind())),
        }
    };
    let mut found = Vec::new();
    let mut notes = Vec::new();
    let user = read(file).map_err(|why| format!("Could not read Codex's settings file: {why}"))?;
    if is_home_folder(folder) {
        notes.push("Lillignode was started from a home folder: its .codex/config.toml is the person's own settings, not a project's, and is not read as one.".to_string());
    }
    let project_file = folder.join(".codex").join("config.toml");
    let project = if is_home_folder(folder) { Ok(None) } else { read(&project_file) };
    let project = project.unwrap_or_else(|why| {
        notes.push(format!(
            "This folder's .codex/config.toml could not be read ({why}); its servers are not shown."
        ));
        None
    });
    let trusted = codex_trusts(codex_table(file).as_ref(), folder);
    for (scope, servers) in [("user", user), ("project", project)] {
        for (name, entry) in servers.map(|s| s.mcp_servers).unwrap_or_default() {
            let entry = serde_json::to_value(&entry).unwrap_or(Value::Null);
            let state = if entry["enabled"].as_bool() == Some(false) {
                "off"
            } else if scope == "project" && !trusted {
                "waits for your approval"
            } else {
                "on"
            };
            found.push(server(&name, scope, state, &entry));
        }
    }
    Ok((found, notes))
}

/// Grok Build's servers: `[mcp_servers.<name>]` in its own config.toml and
/// in this folder's `.grok/config.toml`, which it uses only once it trusts
/// the folder. A server it lists in `disabled_mcp_servers`, or with
/// `enabled = false`, is off. The servers it also loads from Claude Code's
/// and Cursor's files are not listed here: their own tabs show them.
pub fn grok(own: &Path, folder: &Path) -> Result<Vec<Server>, String> {
    let read = |path: &Path| -> Result<Option<toml::Table>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                toml::from_str(&text).map(Some).map_err(|_| "it is not TOML Lillignode can read".to_string())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("it could not be opened ({})", e.kind())),
        }
    };
    let user = read(&own.join("config.toml"))
        .map_err(|why| format!("Could not read Grok Build's settings file: {why}"))?;
    let off: Vec<String> = user
        .as_ref()
        .and_then(|t| t.get("disabled_mcp_servers"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).map(str::to_string).collect())
        .unwrap_or_default();
    // The file Lillignode writes for its own runs of Grok Build is Lillignode's, not the person's.
    let project = if is_home_folder(folder) || lillignode_wrote_grok_file(folder) {
        None
    } else {
        read(&folder.join(".grok").join("config.toml")).unwrap_or(None)
    };
    let trusted = grok_trusts(own, folder);
    let mut found = Vec::new();
    for (scope, table) in [("user", user), ("project", project)] {
        let Some(toml::Value::Table(servers)) = table.and_then(|mut t| t.remove("mcp_servers")) else {
            continue;
        };
        for (name, entry) in servers {
            let entry = serde_json::to_value(&entry).unwrap_or(Value::Null);
            let state = if off.contains(&name) || entry["enabled"].as_bool() == Some(false) {
                "off"
            } else if scope == "project" && !trusted {
                "waits for your approval"
            } else {
                "on"
            };
            found.push(server(&name, scope, state, &entry));
        }
    }
    Ok(found)
}

/// Where Claude Code keeps its settings file.
fn claude_file() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join(".claude.json"),
        _ => home().join(".claude.json"),
    }
}

pub fn home() -> PathBuf {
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
    if is_home_folder(folder) {
        notes.push(
            "Lillignode was started from a home folder: no project servers are read there.".to_string(),
        );
    }
    if let Ok(text) = std::fs::read_to_string(folder.join(".mcp.json")).map_err(|_| ()).and_then(|t| {
        if is_home_folder(folder) {
            Err(())
        } else {
            Ok(t)
        }
    }) {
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
/// Whether two paths name one folder, as `same_folder` compares them. A
/// project started from a home folder has its own agent folder as its
/// project folder, and is read once, as its own.
fn same_dir(a: &Path, b: &Path) -> bool {
    same_folder(&a.to_string_lossy(), b)
}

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
        return program_name(command);
    }
    // OpenCode's is a list, the program first.
    if let Some(program) = transport["command"][0].as_str() {
        return program_name(&format!("\"{program}\""));
    }
    // Antigravity's own `mcp add` writes "serverUrl", and Qwen Code's "httpUrl".
    if let Some(url) = ["url", "serverUrl", "httpUrl"].iter().find_map(|k| transport[*k].as_str()) {
        return web_host(url);
    }
    "unknown".to_string()
}

/// The file name of a command's first word (a quoted path counts as one
/// word): what follows it can be a key, and is never shown.
fn program_name(command: &str) -> String {
    let command = command.trim();
    let first = match command.strip_prefix('"') {
        // A quote never closed: nothing is sure to be the program alone.
        Some(rest) if !rest.contains('"') => return "unknown".to_string(),
        Some(rest) => rest.split('"').next().unwrap_or(""),
        None => command.split_whitespace().next().unwrap_or(""),
    };
    // "KEY=value program": a setting, not a program, and never shown.
    if first.contains('=') {
        return "unknown".to_string();
    }
    let name = first.rsplit(['/', '\\']).next().unwrap_or(first);
    if name.is_empty() {
        "unknown".to_string()
    } else {
        plain(name)
    }
}

/// A web address's host, and nothing else. An address with a sign-in part
/// (`user:password@`), or one that cannot be read as an address, is shown
/// only as "web address".
fn web_host(url: &str) -> String {
    let Some((scheme, rest)) = url.trim().split_once("://") else { return "web address".to_string() };
    if url.contains('@') || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return "web address".to_string();
    }
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || "-.:[]".contains(c)) {
        return "web address".to_string();
    }
    plain(host)
}

/// Text from a file, made safe to show: no control or direction-changing
/// characters, cut short.
fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
        .take(80)
        .collect()
}

/// Runs `<agent> mcp list --json` in `folder`, with no input and a time
/// limit. Its output, or why there is none. What it says on its error
/// stream is never shown: a bad setting's message can quote the setting.
fn listed(program: &Path, folder: &Path, withheld: &[String]) -> Result<String, String> {
    let mut command = Command::new(program);
    crate::private::as_an_agent(&mut command, withheld)
        .args(["mcp", "list", "--json"])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashes up when Lillignode has none.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| format!("could not be run ({})", e.kind()))?;
    let mut out = child.stdout.take().expect("piped");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Everything is read, so a long answer never blocks the program;
        // only the first part is kept.
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        while let Ok(n) = out.read(&mut buf) {
            if n == 0 {
                break;
            }
            if kept.len() < MOST_OUTPUT {
                kept.extend_from_slice(&buf[..n.min(MOST_OUTPUT - kept.len())]);
            }
        }
        let _ = tx.send(kept);
    });
    let end = Instant::now() + LIST_LIMIT;
    let too_long = |child: &mut std::process::Child| {
        stop_tree(child);
        Err(format!("its list took longer than {} s; nothing was read", LIST_LIMIT.as_secs()))
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => return too_long(&mut child),
            Err(e) => return Err(format!("could not be waited for ({})", e.kind())),
        }
    };
    // A program it started may still hold the output open: waited for
    // only until the limit.
    let left = end.saturating_duration_since(Instant::now()).max(Duration::from_millis(500));
    let Ok(text) = rx.recv_timeout(left) else { return too_long(&mut child) };
    if !status.success() {
        return Err(format!(
            "its list ended with {status}; what it said is not shown, as it can quote a setting"
        ));
    }
    String::from_utf8(text).map_err(|_| "its list was not text".to_string())
}

/// Ends a command and every program it started. On macOS and Linux that
/// reaches its own process group, so a command started in a group of its
/// own (as an install is) takes everything it started with it.
pub(crate) fn stop_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let system =
            std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mut run = Command::new(system.join("System32").join("taskkill.exe"));
        let _ = crate::private::not_from_here(&mut run)
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .status();
    }
    #[cfg(unix)]
    if let Ok(group) = i32::try_from(child.id()) {
        // SAFETY: sends a signal to a process group; no memory is touched.
        // A child that leads no group of its own makes this a no-op.
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
    let _ = child.kill();
    let _ = child.wait();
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

    /// Claude Code 2.1.332's banner, as captured from the real program, and
    /// its footer in auto mode.
    #[test]
    fn the_start_banner_gives_version_model_and_plan_and_never_an_account() {
        let screen = " \u{2590}\u{259b}\u{2588}\u{2588}\u{2588}\u{259c}\u{258c}   Claude Code v2.1.332\n\u{259d}\u{259c}\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{259b}\u{2598}  Haiku 5.5 \u{b7} Claude Max\n  \u{2598}\u{2598} \u{259d}\u{259d}    C:\\work\\new-app\n\n> Try \"how does <filepath> work?\"\n  \u{23f5}\u{23f5} auto mode on (shift+tab to cycle)\n";
        let b = claude_banner(screen).expect("a banner");
        assert_eq!(b.version.as_deref(), Some("2.1.332"));
        assert_eq!(b.model.as_deref(), Some("Haiku 5.5"));
        assert_eq!(b.plan.as_deref(), Some("Claude Max"));
        assert_eq!(permission_mode(&[], screen), Some(("auto mode".to_string(), "its screen")));
        let args = vec!["--permission-mode".to_string(), "plan".to_string()];
        assert_eq!(permission_mode(&args, screen), Some(("plan".to_string(), "its options")));
        // An account or organisation in that place is never kept.
        let org = "Claude Code v2.1.332\nOpus 5.5 \u{b7} someone@example.com's Organization\n";
        assert_eq!(claude_banner(org).unwrap().plan, None);
        assert_eq!(claude_banner("no banner here\n"), None);
        assert_eq!(permission_mode(&[], "> \n"), None, "nothing shown: not guessed");
    }

    #[test]
    fn skills_hooks_and_tasks_are_listed_by_name_and_none_is_an_empty_list() {
        let root = std::env::temp_dir().join(format!("lillignode-about-{}", uuid::Uuid::new_v4().simple()));
        let own = root.join("own");
        let project = root.join("project");
        for d in [
            own.join("skills").join("tidy"),
            own.join("skills").join("no-file"),
            own.join("scheduled-tasks").join("morning"),
            project.join(".claude").join("skills").join("ship"),
            project.join(".github").join("workflows"),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(own.join("skills").join("tidy").join("SKILL.md"), "x").unwrap();
        std::fs::write(project.join(".claude").join("skills").join("ship").join("SKILL.md"), "x").unwrap();
        std::fs::write(project.join(".github").join("workflows").join("ci.yml"), "x").unwrap();
        std::fs::write(
            own.join("settings.json"),
            r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"secret-path"},{"type":"command","command":"b"}]}]}}"#,
        )
        .unwrap();
        let names = |l: Vec<Named>| {
            l.into_iter().map(|n| format!("{}|{}|{}", n.name, n.whose, n.what)).collect::<Vec<_>>()
        };
        assert_eq!(
            names(skills("Claude Code", &project, &own)),
            ["ship|this project|", "tidy|its own folder|"]
        );
        assert_eq!(names(hooks("Claude Code", &project, &own)), ["Stop|its own folder|runs 2 commands"]);
        assert_eq!(
            names(tasks("Claude Code", &project, &own)),
            ["morning|its own folder|a scheduled task", "ci.yml|this project|a GitHub workflow"]
        );
        // The command a hook runs is never shown.
        let shown = format!("{:?}", hooks("Claude Code", &project, &own));
        assert!(!shown.contains("secret-path"), "{shown}");
        // Codex: its notify program is a hook; an empty own folder has none of anything.
        let codex_own = root.join("codex");
        std::fs::create_dir_all(&codex_own).unwrap();
        assert!(skills("Codex", &project, &codex_own).is_empty());
        assert!(hooks("Codex", &project, &codex_own).is_empty());
        std::fs::write(codex_own.join("config.toml"), "notify = [\"x\"]\n").unwrap();
        assert_eq!(
            names(hooks("Codex", &project, &codex_own)),
            ["notify|its own folder|runs a program when a turn ends"]
        );
        // Codex's hooks.json and [hooks] tables, its own and the project's.
        std::fs::write(
            codex_own.join("hooks.json"),
            r#"{"hooks":{"PermissionRequest":[{"hooks":[{"type":"command","command":"secret-path"}]}]}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(project.join(".codex")).unwrap();
        std::fs::write(
            project.join(".codex").join("config.toml"),
            "[[hooks.Stop]]\n[[hooks.Stop.hooks]]\ntype = \"command\"\ncommand = \"a\"\n[[hooks.Stop.hooks]]\ntype = \"command\"\ncommand = \"b\"\n",
        )
        .unwrap();
        let codex_hooks = hooks("Codex", &project, &codex_own);
        assert_eq!(
            names(codex_hooks.clone()),
            [
                "notify|its own folder|runs a program when a turn ends",
                "PermissionRequest|its own folder|runs 1 command",
                "Stop|this project|runs 2 commands"
            ]
        );
        assert!(!format!("{codex_hooks:?}").contains("secret-path"));
        // A project Codex does not trust has its hooks on disk, not run; once trusted (here or above), they run.
        assert_eq!(codex_hooks.iter().map(|h| h.waits_for_trust).collect::<Vec<_>>(), [false, false, true]);
        let trusted = format!(
            "notify = [\"x\"]\n[projects.'{}']\ntrust_level = \"trusted\"\n",
            root.display().to_string().replace('\\', "/")
        );
        std::fs::write(codex_own.join("config.toml"), trusted).unwrap();
        assert!(hooks("Codex", &project, &codex_own).iter().all(|h| !h.waits_for_trust));
        // Grok Build: every .json file in its own hooks folder and the project's .grok\hooks folder.
        assert!(hooks("Grok Build", &project, &own).is_empty(), "none there: an empty list");
        std::fs::create_dir_all(own.join("hooks")).unwrap();
        std::fs::create_dir_all(project.join(".grok").join("hooks")).unwrap();
        std::fs::write(
            own.join("hooks").join("log.json"),
            r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"secret-path"}]}]}}"#,
        )
        .unwrap();
        std::fs::write(
            project.join(".grok").join("hooks").join("ask.json"),
            r#"{"hooks":{"Notification":[{"matcher":"permission_prompt","hooks":[{"type":"command","command":"a"},{"type":"command","command":"b"}]}]}}"#,
        )
        .unwrap();
        std::fs::write(project.join(".grok").join("hooks").join("notes.txt"), "not a hook file").unwrap();
        assert_eq!(
            names(hooks("Grok Build", &project, &own)),
            ["PreToolUse|its own folder|runs 1 command", "Notification|this project|runs 2 commands"]
        );
        assert!(!format!("{:?}", hooks("Grok Build", &project, &own)).contains("secret-path"));
        // A project Grok Build does not trust has its hooks on disk, not run.
        let waiting = |l: Vec<Named>| l.iter().map(|h| h.waits_for_trust).collect::<Vec<_>>();
        assert_eq!(waiting(hooks("Grok Build", &project, &own)), [false, true]);
        std::fs::write(
            own.join("trusted_folders.toml"),
            format!("[folders.'{}']\ntrusted = true\n", project.display().to_string().replace('\\', "/")),
        )
        .unwrap();
        assert_eq!(waiting(hooks("Grok Build", &project, &own)), [false, false]);
        // Grok Build's own folder is read like the others; a program Lillignode does not know: nothing guessed.
        assert_eq!(names(skills("Grok Build", &project, &own)), ["tidy|its own folder|"]);
        assert!(skills("program", &project, &own).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugins_are_read_by_name_from_its_own_files() {
        let own = std::env::temp_dir().join(format!("lillignode-plugins-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(own.join("plugins")).unwrap();
        std::fs::write(own.join("settings.json"), r#"{"enabledPlugins":{"a@m":true,"b@m":false}}"#).unwrap();
        std::fs::write(
            own.join("plugins").join("installed_plugins.json"),
            r#"{"plugins":{"c@m":[{}],"a@m":[{}]}}"#,
        )
        .unwrap();
        assert_eq!(
            claude_plugins(&own),
            [
                ("a@m".to_string(), "switched on"),
                ("b@m".to_string(), "installed, switched off"),
                ("c@m".to_string(), "installed")
            ]
        );
        let _ = std::fs::remove_dir_all(own);
    }

    #[test]
    fn grok_plugins_are_its_own_and_a_projects_wait_for_its_trust() {
        let root =
            std::env::temp_dir().join(format!("lillignode-gk-plugins-{}", uuid::Uuid::new_v4().simple()));
        let (own, project) = (root.join("own"), root.join("project"));
        assert!(grok_plugins(&project, &own).is_empty(), "no folders: none, not an error");
        std::fs::create_dir_all(own.join("plugins").join("deploy-tools")).unwrap();
        std::fs::create_dir_all(own.join("plugins").join("copied-in")).unwrap();
        std::fs::create_dir_all(project.join(".grok").join("plugins").join("team-tools")).unwrap();
        std::fs::write(
            own.join("config.toml"),
            "[plugins]\nenabled = [\"deploy-tools\", \"project/9f8e/team-tools\", \"elsewhere\"]\ndisabled = [\"user/a1b2/noisy\"]\n",
        )
        .unwrap();
        let shown = |l: Vec<Named>| {
            l.into_iter()
                .map(|n| format!("{}|{}|{}|{}", n.name, n.whose, n.what, n.waits_for_trust))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(grok_plugins(&project, &own)),
            [
                "copied-in|its own folder|on disk, not turned on|false",
                "deploy-tools|its own folder|turned on|false",
                "team-tools|this project|turned on|true",
                "elsewhere|its own folder|turned on|false",
                "noisy|its own folder|turned off|false"
            ]
        );
        // Once Grok Build trusts the project (or a folder above it), its plugins no longer wait.
        std::fs::write(
            own.join("trusted_folders.toml"),
            format!("[folders.'{}']\ntrusted = true\n", root.display().to_string().replace('\\', "/")),
        )
        .unwrap();
        assert!(grok_plugins(&project, &own).iter().all(|n| !n.waits_for_trust));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn codex_plugins_are_read_from_its_settings_and_its_plugin_cache() {
        let own =
            std::env::temp_dir().join(format!("lillignode-cx-plugins-{}", uuid::Uuid::new_v4().simple()));
        assert!(codex_plugins(&own).is_empty(), "no folder: none, not an error");
        let cache = own.join("plugins").join("cache").join("curated");
        std::fs::create_dir_all(cache.join("github").join("0.1.13")).unwrap();
        std::fs::create_dir_all(cache.join("pages")).unwrap();
        std::fs::write(
            own.join("config.toml"),
            "[plugins.\"pages@curated\"]\nenabled = false\n[plugins.\"local@mine\"]\nenabled = true\n",
        )
        .unwrap();
        assert_eq!(
            codex_plugins(&own),
            [
                ("github@curated".to_string(), "installed"),
                ("local@mine".to_string(), "switched on"),
                ("pages@curated".to_string(), "installed, switched off")
            ]
        );
        let _ = std::fs::remove_dir_all(own);
    }
    /// The About page lists an agent's own files by the names it reads, here and in its own folder,
    /// and nothing else there; a file is read only as listed, and only as text.
    #[test]
    fn an_agents_files_are_found_by_the_names_it_reads_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("lillignode-about-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("work").join("shop");
        let own = root.join("own");
        let write = |p: PathBuf, t: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        write(folder.join("CLAUDE.md"), "be brief");
        write(root.join("work").join("CLAUDE.md"), "above");
        write(folder.join(".claude").join("skills").join("tidy").join("SKILL.md"), "tidy");
        write(folder.join(".claude").join("settings.json"), "{}");
        write(own.join("CLAUDE.md"), "mine");
        write(own.join(".credentials.json"), "secret");
        write(own.join("agents").join("reviewer.md"), "review");
        write(
            own.join("projects").join(claude_project_name(&folder)).join("memory").join("MEMORY.md"),
            "remember",
        );
        write(own.join("projects").join("other-project").join("memory").join("MEMORY.md"), "not this one");
        let found = claude_files(&folder, &own);
        let names: Vec<(&str, &str, String)> = found
            .iter()
            .map(|f| {
                (
                    f.group,
                    f.whose,
                    f.path.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/"),
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                ("Instructions", "this project", "work/shop/CLAUDE.md".to_string()),
                ("Instructions", "a folder above it", "work/CLAUDE.md".to_string()),
                ("Instructions", "its own folder", "own/CLAUDE.md".to_string()),
                (
                    "Memory",
                    "its own folder",
                    format!("own/projects/{}/memory/MEMORY.md", claude_project_name(&folder))
                ),
                ("Skills", "this project", "work/shop/.claude/skills/tidy/SKILL.md".to_string()),
                ("Helper agents", "its own folder", "own/agents/reviewer.md".to_string()),
            ]
        );
        assert!(
            !found.iter().any(|f| f.path.to_string_lossy().contains("credentials")),
            "never a credential file"
        );
        // Read only as listed: by its place and its check.
        let check = path_check(&found[0].path);
        let read = |at: usize, check: &str| {
            let files = claude_files(&folder, &own);
            files
                .get(at)
                .filter(|f| path_check(&f.path) == check)
                .map(|f| std::fs::read_to_string(&f.path).unwrap())
        };
        assert_eq!(read(0, &check).as_deref(), Some("be brief"));
        assert_eq!(read(1, &check), None, "another place with the first one's check reads nothing");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn grok_builds_files_are_its_rule_files_and_skills() {
        let root =
            std::env::temp_dir().join(format!("lillignode-gk-files-{}", uuid::Uuid::new_v4().simple()));
        let (folder, own) = (root.join("work").join("shop"), root.join("own"));
        let write = |p: PathBuf, t: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        write(folder.join("AGENTS.md"), "a");
        write(root.join("work").join("CLAUDE.md"), "b");
        write(folder.join(".grok").join("rules").join("style.md"), "c");
        write(folder.join(".grok").join("rules").join("notes.txt"), "not a rule");
        write(own.join("skills").join("tidy").join("SKILL.md"), "d");
        write(own.join("auth.json"), "never listed");
        let found: Vec<(&str, &str, String)> = grok_files(&folder, &own)
            .iter()
            .map(|f| {
                (
                    f.group,
                    f.whose,
                    f.path.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/"),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("Instructions", "this project", "work/shop/AGENTS.md".to_string()),
                ("Instructions", "a folder above it", "work/CLAUDE.md".to_string()),
                ("Instructions", "this project", "work/shop/.grok/rules/style.md".to_string()),
                ("Skills", "its own folder", "own/skills/tidy/SKILL.md".to_string()),
            ]
        );
        // Its own folder is known, as Claude Code's and Codex's are.
        assert!(own_folder("Grok Build").is_some() && own_folder("program").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn claude_codes_name_for_a_projects_folder_makes_every_other_letter_a_dash() {
        assert_eq!(claude_project_name(Path::new(r"C:\work\shop")), "C--work-shop");
        assert_eq!(claude_project_name(Path::new("/home/x/my app")), "-home-x-my-app");
    }
    use serde_json::json;

    fn scratch(name: &str) -> crate::Scratch {
        crate::Scratch::new(&format!("lg-agent-settings-{name}"))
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
        assert_eq!(found[1].program, "web address", "an address with a sign-in part");
        assert_eq!((found[1].scope.as_str(), found[1].state.as_str()), ("this folder", "off"));
        let shared = found.iter().find(|s| s.name == "shared").unwrap();
        assert_eq!((shared.scope.as_str(), shared.state.as_str()), ("project", "on"));
        let fresh = found.iter().find(|s| s.name == "fresh").unwrap();
        assert_eq!((fresh.state.as_str(), fresh.program.as_str()), ("waits for your approval", "py"));
    }

    #[test]
    fn a_program_or_address_never_shows_what_follows_it() {
        let shown = |v: Value| program(&v);
        assert_eq!(shown(json!({ "command": "npx -y @x/server --token sk-SECRET" })), "npx");
        assert_eq!(shown(json!({ "command": "C:\\bin\\tool.exe --key=sk-SECRET" })), "tool.exe");
        assert_eq!(shown(json!({ "command": "\"C:\\Program Files\\t\\tool.exe\" sk-SECRET" })), "tool.exe");
        assert_eq!(shown(json!({ "url": "https://u:ab/cd@api.x.com/mcp" })), "web address");
        assert_eq!(shown(json!({ "url": "sk-SECRET" })), "web address");
        assert_eq!(shown(json!({ "url": "https://api.x.com:8443/mcp?key=sk-SECRET" })), "api.x.com:8443");
        assert_eq!(plain("a\u{202E}b\u{1b}[31m"), "ab[31m");
        assert_eq!(shown(json!({ "command": "\"C:\\x\\tool.exe sk-SECRET" })), "unknown");
        assert_eq!(shown(json!({ "command": "API_KEY=sk-SECRET node x.js" })), "unknown");
    }

    #[test]
    fn codex_servers_are_read_from_its_file_and_keep_no_keys() {
        let dir = scratch("codex");
        std::fs::write(
            dir.join("config.toml"),
            "model = \"x\"\napi_key = \"sk-SECRET0\"\n[mcp_servers.probe]\ncommand = 'C:\\x\\mark.cmd'\nargs = [\"sk-SECRET1\"]\nenv = { K = \"sk-SECRET2\" }\n[mcp_servers.web]\nurl = \"http://127.0.0.1:7599/mcp?key=sk-SECRET3\"\nenabled = false\n",
        )
        .unwrap();
        let (found, notes) = codex(&dir.join("config.toml"), &dir).unwrap();
        assert!(notes.is_empty());
        assert!(!format!("{found:?}").contains("SECRET"));
        assert_eq!(
            found[0],
            Server {
                name: "probe".into(),
                scope: "user".into(),
                state: "on".into(),
                program: "mark.cmd".into()
            }
        );
        assert_eq!((found[1].state.as_str(), found[1].program.as_str()), ("off", "127.0.0.1:7599"));
        std::fs::write(dir.join("config.toml"), "not = [toml").unwrap();
        assert!(codex(&dir.join("config.toml"), &dir)
            .unwrap_err()
            .starts_with("Could not read Codex's settings file"));
        assert_eq!(codex(&dir.join("none.toml"), &dir).unwrap(), (vec![], vec![]));
    }

    #[test]
    fn a_projects_codex_servers_wait_until_codex_trusts_that_folder() {
        let dir = scratch("codex-trust");
        let (own, project, sibling) =
            (dir.join("own"), dir.join("work").join("shop"), dir.join("work").join("shopping"));
        for d in [&own, &project.join(".codex"), &sibling] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(project.join(".codex").join("config.toml"), "[mcp_servers.local]\ncommand = \"x\"\n")
            .unwrap();
        let state = |own_settings: &str| {
            std::fs::write(own.join("config.toml"), own_settings).unwrap();
            let (found, _) = codex(&own.join("config.toml"), &project).unwrap();
            found.iter().map(|s| format!("{}|{}", s.scope, s.state)).collect::<Vec<_>>()
        };
        let trust = |folder: &Path| {
            format!(
                "[projects.'{}']\ntrust_level = \"trusted\"\n",
                folder.display().to_string().replace('\\', "/")
            )
        };
        assert_eq!(state(""), ["project|waits for your approval"], "not trusted: on disk, not run");
        assert_eq!(
            state(&trust(&sibling)),
            ["project|waits for your approval"],
            "a sibling's trust is not this folder's"
        );
        assert_eq!(state(&trust(&project)), ["project|on"], "trusted by its own path");
        assert_eq!(state(&trust(&dir.join("work"))), ["project|on"], "trusted from a folder above");
    }

    #[test]
    fn a_project_started_from_the_home_folder_lists_its_hooks_once() {
        // Started from a home folder, a project's .claude and .grok are the agents' own folders.
        let home = scratch("home-hooks");
        let (claude, grok_own) = (home.join(".claude"), home.join(".grok"));
        std::fs::create_dir_all(grok_own.join("hooks")).unwrap();
        std::fs::create_dir_all(&claude).unwrap();
        let one = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"a"}]}]}}"#;
        std::fs::write(claude.join("settings.json"), one).unwrap();
        std::fs::write(grok_own.join("hooks").join("log.json"), one).unwrap();
        for (kind, own) in [("Claude Code", &claude), ("Grok Build", &grok_own)] {
            let found = hooks(kind, &home, own);
            assert_eq!(found.len(), 1, "{kind}: {found:?}");
            assert_eq!((found[0].whose, found[0].waits_for_trust), ("its own folder", false), "{kind}");
        }
    }

    #[test]
    fn grok_servers_are_read_from_its_files_and_a_projects_wait_for_its_trust() {
        let dir = scratch("grok");
        let (own, project) = (dir.join("own"), dir.join("project"));
        std::fs::create_dir_all(project.join(".grok")).unwrap();
        std::fs::create_dir_all(&own).unwrap();
        assert_eq!(grok(&own, &project).unwrap(), vec![], "no files: none, not an error");
        std::fs::write(
            own.join("config.toml"),
            "disabled_mcp_servers = [\"quiet\"]\n[mcp_servers.linear]\nurl = \"https://mcp.linear.app/mcp?t=sk-SECRET1\"\n[mcp_servers.quiet]\ncommand = \"npx\"\nargs = [\"sk-SECRET2\"]\n",
        )
        .unwrap();
        std::fs::write(project.join(".grok").join("config.toml"), "[mcp_servers.db]\ncommand = \"pg-mcp\"\n")
            .unwrap();
        let found = grok(&own, &project).unwrap();
        assert!(!format!("{found:?}").contains("SECRET"));
        let rows: Vec<String> =
            found.iter().map(|s| format!("{}|{}|{}|{}", s.name, s.scope, s.state, s.program)).collect();
        assert_eq!(
            rows,
            [
                "linear|user|on|mcp.linear.app",
                "quiet|user|off|npx",
                "db|project|waits for your approval|pg-mcp"
            ]
        );
        std::fs::write(
            own.join("trusted_folders.toml"),
            format!("[folders.'{}']\ntrusted = true\n", project.display().to_string().replace('\\', "/")),
        )
        .unwrap();
        assert_eq!(grok(&own, &project).unwrap()[2].state, "on", "trusted: its project's servers run");
        // The file Lillignode writes for its own runs is not the person's.
        std::fs::write(
            project.join(".grok").join("config.toml"),
            "# Written by Lillignode\n[mcp_servers.lillignode]\ncommand = \"x\"\n",
        )
        .unwrap();
        assert_eq!(grok(&own, &project).unwrap().len(), 2);
        std::fs::write(own.join("config.toml"), "not = [toml").unwrap();
        assert!(grok(&own, &project).unwrap_err().starts_with("Could not read Grok Build's settings file"));
    }

    #[test]
    #[cfg(windows)]
    fn a_home_folder_is_never_read_as_a_project() {
        let home = Path::new(r"C:\Users\someone");
        assert!(is_home_folder(home));
        assert!(!is_home_folder(Path::new(r"C:\Users\someone\work")));
        assert!(!is_home_folder(Path::new(r"C:\work\project")));
        assert_eq!(shown_path(Path::new(r"C:\Users\someone\.codex\config.toml")), r"~\.codex\config.toml");
        assert_eq!(shown_path(home), "~");
        assert_eq!(shown_path(Path::new(r"C:\temp\x")), r"C:\temp\x");
    }

    #[test]
    fn a_model_is_named_as_people_read_it() {
        // Claude Code's own banner names the model its alias stands for.
        assert_eq!(readable_model("fable[1m]", Some("Fable 5.2")), "Fable 5.2");
        assert_eq!(readable_model("fable", Some("Fable 5.2 (1M context)")), "Fable 5.2 (1M context)");
        // A banner for another family does not rename an alias set since.
        assert_eq!(readable_model("opus", Some("Fable 5.2")), "Opus");
        // A full id, read as its name; a dated one too.
        assert_eq!(readable_model("claude-fable-5-2", None), "Fable 5.2");
        assert_eq!(readable_model("claude-haiku-4-5-20251001", None), "Haiku 4.5");
        assert_eq!(readable_model("claude-sonnet-5-5[1m]", None), "Sonnet 5.5 (1M context)");
        // An alias alone.
        assert_eq!(readable_model("fable[1m]", None), "Fable (1M context)");
        assert_eq!(readable_model("sonnet", None), "Sonnet");
        // Anything else, as given.
        assert_eq!(readable_model("gpt-5.4", None), "gpt-5.4");
        assert_eq!(readable_model("Opus 5.5", None), "Opus 5.5");
        assert_eq!(readable_model("sonnet-check", None), "sonnet-check");
    }

    #[test]
    fn a_sign_in_status_says_how_and_never_who() {
        let claude = r#"{"loggedIn": true, "authMethod": "claude.ai", "email": "someone@example.com", "orgName": "Someone's Org", "subscriptionType": "max"}"#;
        let said = read_sign_in("Claude Code", claude).unwrap();
        assert_eq!(said, "signed in with claude.ai (max plan)");
        assert_eq!(crate::guide::plan_named(&said), Some("max"));
        assert_eq!(crate::guide::plan_named("signed in using ChatGPT"), None);
        assert!(!said.contains("someone") && !said.contains("Org"));
        assert_eq!(read_sign_in("Claude Code", r#"{"loggedIn": false}"#).as_deref(), Some("not signed in"));
        assert_eq!(read_sign_in("Claude Code", "not json"), None);
        assert_eq!(
            read_sign_in("Codex", "Logged in using ChatGPT\n").as_deref(),
            Some("signed in using ChatGPT")
        );
        assert_eq!(read_sign_in("Codex", "Not logged in\n").as_deref(), Some("not signed in"));
        assert_eq!(read_sign_in("Codex", "Logged in as someone@example.com"), None);
        assert_eq!(read_sign_in("Grok Build", "anything"), None);
        let warned = "{\"loggedIn\": false}\nstty: 'standard input': Inappropriate ioctl for device\n";
        assert_eq!(read_sign_in("Claude Code", warned).as_deref(), Some("not signed in"));
        let warned = "WARNING: proceeding, even though we could not create PATH aliases\nNot logged in\n";
        assert_eq!(read_sign_in("Codex", warned).as_deref(), Some("not signed in"));
        // Grok Build says it on the first line of its list of models.
        let grok = |first: &str| read_sign_in("Grok Build", &format!("{first}\n\nDefault model: default\n"));
        assert_eq!(grok("You are not authenticated.").as_deref(), Some("not signed in"));
        assert_eq!(grok("You are logged in with grok.com.").as_deref(), Some("signed in with grok.com"));
        assert_eq!(grok("You are logged in with someone@example.com.").as_deref(), Some("signed in"));
        assert_eq!(grok("Could not reach the service."), None);
        assert_eq!(grok("You are using XAI_API_KEY.").as_deref(), Some("signed in using an API key"));
    }

    #[test]
    fn pis_sign_ins_and_models_are_its_own_list() {
        // As Pi 1.11.0 prints them.
        let out = "No models available. Use /login to log into a provider via OAuth or API key. See:\n  docs/providers.md\n";
        assert_eq!(read_sign_in("Pi", out).as_deref(), Some("not signed in"));
        let list = "provider    model            context  max-out  thinking  images\n\
                    deepseek    v4               128K     16.4K    yes       no\n\
                    openrouter  qwen/coder:free  256K     32K      no        no\n";
        assert_eq!(read_sign_in("Pi", list).as_deref(), Some("signed in to deepseek, openrouter"));
        assert_eq!(pi_models(list), ["deepseek/v4", "openrouter/qwen/coder:free"]);
        assert_eq!(
            read_sign_in("Pi", "Could not reach the service.\n"),
            None,
            "words not known are no answer"
        );
        // Its names hold what no other program's do, and go to it whole.
        let model = "openrouter/qwen/coder:free";
        assert_eq!(with_model("Pi", &[], model, None).unwrap(), ["--model", model]);
        assert!(with_model("Codex", &[], model, None).is_err());
        assert!(with_model("Pi", &[], "x y", None).is_err());
        assert!(same_model(model, "qwen/coder:free") && !same_model(model, "coder"));
    }

    #[test]
    fn antigravitys_sign_in_keeps_no_email_and_its_models_are_by_the_id_it_takes() {
        let said = |text: &str| read_sign_in("Antigravity", text);
        assert_eq!(
            said("Error: not signed in; run 'antigravity login' to sign in\n").as_deref(),
            Some("not signed in")
        );
        assert_eq!(said("Signed in as me@example.com (Google AI Pro)\n").as_deref(), Some("signed in"));
        assert_eq!(
            said("Signed in via Gemini API key (GEMINI_API_KEY).\n").as_deref(),
            Some("signed in using an API key")
        );
        assert_eq!(said("Something new.\n"), None, "words not known are left unsaid");
        let list = antigravity_models(
            "Fetching available models...\ngemini-4-neon-high\tGemini 4 Neon (High)\ngemini-4-carbon-low\tGemini 4 Carbon (Low)\n",
        );
        let args = with_model("Antigravity", &[], "Gemini 4 Carbon (Low)", Some(&list)).unwrap();
        assert_eq!(args, ["--model", "gemini-4-carbon-low"]);
    }

    #[test]
    fn opencodes_sign_in_names_its_services_and_no_account() {
        let said = |text: &str| read_sign_in("OpenCode", text);
        // As OpenCode 2.6.7 prints them.
        let list = "Anthropic  ANTHROPIC_API_KEY   environment\nGitHub Copilot  me@example.com   oauth\n";
        assert_eq!(said(list).as_deref(), Some("signed in to Anthropic, GitHub Copilot"));
        assert!(said("No authenticated integrations\n").unwrap().starts_with("with no account"));
        // As OpenCode 1.19.6 answers.
        let older = "opencode auth list\n\nlist providers and credentials\n\nOptions:\n  -h, --help        show help\n";
        assert!(said(older).unwrap().contains("needs OpenCode 2"));
        assert_eq!(said("Could not reach the service.\n"), None);
    }

    #[test]
    fn copilots_setup_is_its_own_files_and_never_the_one_that_can_hold_a_sign_in() {
        let dir = scratch("copilot");
        let (own, top) = (dir.join("own"), dir.join("repo"));
        let work = top.join("work");
        let write = |file: PathBuf, text: &str| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        // As Copilot CLI 1.0.129's own commands write them.
        write(
            own.join("settings.json"),
            r#"{ // mine
                "model": "gpt-6.3", "disabledMcpServers": ["local"], "enabledPlugins": {"acme@shop": false, "b@shop": true},
                "hooks": {"sessionStart": [{"type": "command", "bash": "secret"}]}, }"#,
        );
        write(
            own.join("mcp-config.json"),
            r#"{"mcpServers":{"docs":{"tools":["*"],"type":"http","url":"https://docs.example/mcp?key=secret"},"local":{"type":"local","command":"npx","args":["secret"]}}}"#,
        );
        let direct = own.join("installed-plugins/_direct/x-79aa3638");
        write(direct.join("plugin.json"), r#"{"name":"linked"}"#);
        write(work.join(".github/mcp.json"), r#"{"mcpServers":{"here":{"command":"tool"}}}"#);
        write(
            work.join(".github/hooks/a.json"),
            r#"{"version":1,"hooks":{"preToolUse":[{"type":"command","bash":"x"},{"matcher":"y","hooks":[{},{}]}]}}"#,
        );
        assert_eq!(copilot_settings(&own).unwrap()["model"], "gpt-6.3");
        let servers = || {
            let all = copilot_servers(&own, &work)?;
            Ok::<_, String>(
                all.iter()
                    .map(|s| format!("{} {} {} {}", s.name, s.scope, s.state, s.program))
                    .collect::<Vec<_>>(),
            )
        };
        let want = ["docs user on docs.example", "local user off npx", "here project on tool"];
        assert_eq!(servers().unwrap(), want);
        let shown =
            |all: Vec<Named>| all.iter().map(|n| format!("{}: {}", n.name, n.what)).collect::<Vec<_>>();
        let want = ["acme@shop: installed, switched off", "b@shop: switched on", "linked: installed"];
        assert_eq!(shown(copilot_plugins(&own)), want);
        let want = ["preToolUse: runs 3 commands", "sessionStart: runs 1 command"];
        assert_eq!(shown(hooks("Copilot CLI", &work, &own)), want);

        std::fs::create_dir_all(top.join(".git")).unwrap();
        for file in [
            "repo/AGENTS.md",
            "repo/work/GEMINI.md",
            "repo/work/.github/instructions/a.instructions.md",
            "AGENTS.md",
            "own/copilot-instructions.md",
            "repo/work/.agents/skills/tidy/SKILL.md",
        ] {
            write(dir.join(file), "x");
        }
        let files = copilot_files(&work, &own);
        let files: Vec<_> =
            files.iter().map(|f| (f.whose, f.path.strip_prefix(&dir).unwrap().to_owned())).collect();
        let want = [
            ("this project", "repo/work/GEMINI.md"),
            ("this project", "repo/work/.github/instructions/a.instructions.md"),
            ("a folder above it", "repo/AGENTS.md"),
            ("its own folder", "own/copilot-instructions.md"),
            ("this project", "repo/work/.agents/skills/tidy/SKILL.md"),
        ];
        assert_eq!(files, want.map(|(whose, path)| (whose, PathBuf::from(path))));

        write(own.join("mcp-config.json"), "{ no");
        assert!(servers().is_err(), "not read is said, never shown as none");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn qwens_setup_is_read_from_its_own_files_and_the_projects() {
        let dir = scratch("qwen");
        let (own, top) = (dir.join("own"), dir.join("repo"));
        let work = top.join("work");
        let write = |file: PathBuf, text: &str| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        // As Qwen Code 0.31.0's own commands write them.
        write(
            own.join("settings.json"),
            r#"{ // mine
                "model": {"name": "qwen4-coder"}, "mcp": {"excluded": ["local"]},
                "mcpServers": {"docs": {"httpUrl": "https://docs.example/mcp?key=secret"}, "local": {"command": "npx", "args": ["secret"]}},
                "hooks": {"disabled": ["x"], "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "secret"}]}]}, }"#,
        );
        write(
            work.join(".qwen/settings.json"),
            r#"{"mcpServers":{"here":{"command":"tool","args":["arg"]}}}"#,
        );
        write(work.join(".mcp.json"), r#"{"mcpServers":{"shared":{"command":"other"}}}"#);
        let servers = || {
            let all = qwen_servers(&own, &work)?;
            let line = |s: &Server| format!("{} {} {} {}", s.name, s.scope, s.state, s.program);
            Ok::<_, String>(all.iter().map(line).collect::<Vec<_>>())
        };
        let want = [
            "docs user on docs.example",
            "local user off npx",
            "here project on tool",
            "shared project on other",
        ];
        assert_eq!(servers().unwrap(), want);
        let shown =
            |all: Vec<Named>| all.iter().map(|n| format!("{}: {}", n.name, n.what)).collect::<Vec<_>>();
        assert_eq!(shown(hooks("Qwen Code", &work, &own)), ["PreToolUse: runs 1 command"]);

        let slashed = |p: &Path| p.display().to_string().replace('\\', "/");
        let extensions = own.join("extensions");
        for name in ["everywhere", "here", "elsewhere", "again"] {
            let manifest = serde_json::json!({ "name": name, "version": "1.0.0" }).to_string();
            write(extensions.join(name).join("qwen-extension.json"), &manifest);
        }
        write(dir.join("source/qwen-extension.json"), r#"{"name":"linked"}"#);
        let link = serde_json::json!({ "source": dir.join("source"), "type": "link" }).to_string();
        write(extensions.join("linked/.qwen-extension-install.json"), &link);
        let rules = serde_json::json!({
            "everywhere": { "overrides": [format!("!{}/*", slashed(&dir))] },
            "here": { "overrides": [format!("!{}/", slashed(&work))] },
            "elsewhere": { "overrides": [format!("!{}/", slashed(&top))] },
            "again": { "overrides": [format!("!{}/*", slashed(&dir)), format!("{}/", slashed(&work))] },
        });
        write(extensions.join("extension-enablement.json"), &rules.to_string());
        let want = ["again: on", "elsewhere: on", "everywhere: off", "here: off", "linked: on"];
        assert_eq!(shown(qwen_extensions(&work, &own)), want);

        std::fs::create_dir_all(top.join(".git")).unwrap();
        for file in [
            "AGENTS.md",
            "repo/QWEN.md",
            "repo/work/AGENTS.md",
            "repo/work/.qwen/QWEN.local.md",
            "own/QWEN.md",
            "repo/work/.agents/skills/tidy/SKILL.md",
        ] {
            write(dir.join(file), "x");
        }
        let files = qwen_files(&work, &own);
        let files: Vec<_> =
            files.iter().map(|f| (f.whose, f.path.strip_prefix(&dir).unwrap().to_owned())).collect();
        let want = [
            ("this project", "repo/work/AGENTS.md"),
            ("this project", "repo/work/.qwen/QWEN.local.md"),
            ("a folder above it", "repo/QWEN.md"),
            ("its own folder", "own/QWEN.md"),
            ("this project", "repo/work/.agents/skills/tidy/SKILL.md"),
        ];
        assert_eq!(files, want.map(|(whose, path)| (whose, PathBuf::from(path))));

        write(own.join("settings.json"), "{ no");
        assert!(servers().is_err(), "not read is said, never shown as none");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kimis_setup_is_read_from_its_own_files_and_the_projects() {
        let dir = scratch("kimi");
        let (own, top) = (dir.join("own"), dir.join("repo"));
        let work = top.join("work");
        let write = |file: &str, text: &str| {
            let file = dir.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        std::fs::create_dir_all(top.join(".git")).unwrap();
        // As Kimi Code 2.11.0 reads them.
        write(
            "own/mcp.json",
            r#"{"mcpServers":{"docs":{"url":"https://docs.example/mcp?key=secret"},"local":{"command":"npx","args":["secret"]},"old":{"command":"a"},"idle":{"command":"b","enabled":false}}}"#,
        );
        write("repo/.mcp.json", r#"{"mcpServers":{"shared":{"command":"tool"},"old":{"command":"new"}}}"#);
        write(
            "repo/work/.kimi-code/mcp.json",
            r#"{"//":"x","mcpServers":{"local":{"enabled":false},"docs":{"deferred":true}}}"#,
        );
        let servers = || {
            let all = kimi_servers(&own, &work)?;
            let line = |s: &Server| format!("{} {} {} {}", s.name, s.scope, s.state, s.program);
            Ok::<_, String>(all.iter().map(line).collect::<Vec<_>>())
        };
        let want = [
            "docs user on docs.example",
            "idle user off b",
            "local user off npx",
            "old project on new",
            "shared project on tool",
        ];
        assert_eq!(servers().unwrap(), want);

        let settings = r#"
            default_model = "kimi-code/k3"
            [providers.x]
            api_key = "secret"
            [models."kimi-code/k3"]
            display_name = "K3"
            [models."x/other"]
            model = "other"
            [[hooks]]
            event = "PreToolUse"
            command = "secret"
            [[hooks]]
            event = "Stop"
            command = "secret"
            [[hooks]]
            event = "PreToolUse"
            command = "secret"
        "#;
        write("own/config.toml", settings);
        let shown =
            |all: Vec<Named>| all.iter().map(|n| format!("{}: {}", n.name, n.what)).collect::<Vec<_>>();
        assert_eq!(
            shown(hooks("Kimi Code", &work, &own)),
            ["PreToolUse: runs 2 commands", "Stop: runs 1 command"]
        );
        let models = models_in("Kimi Code", settings).unwrap();
        assert_eq!(
            models,
            [("kimi-code/k3", "K3"), ("x/other", "x/other")].map(|(a, b)| (a.into(), b.into()))
        );
        assert_eq!(with_model("Kimi Code", &[], "k3", Some(&models)).unwrap(), ["--model", "kimi-code/k3"]);
        write(
            "own/plugins/installed.json",
            r#"{"version":1,"plugins":[{"id":"a","enabled":true},{"id":"b","enabled":false}]}"#,
        );
        assert_eq!(shown(kimi_plugins(&own)), ["a: on", "b: off"]);

        for file in [
            "AGENTS.md",
            "repo/AGENTS.md",
            "repo/work/.kimi-code/AGENTS.md",
            "own/AGENTS.md",
            "repo/.agents/skills/tidy/SKILL.md",
            "repo/work/.agents/skills/unread/SKILL.md",
        ] {
            write(file, "x");
        }
        let files = kimi_files(&work, &own);
        let files: Vec<_> =
            files.iter().map(|f| (f.whose, f.path.strip_prefix(&dir).unwrap().to_owned())).collect();
        let want = [
            ("this project", "repo/work/.kimi-code/AGENTS.md"),
            ("a folder above it", "repo/AGENTS.md"),
            ("its own folder", "own/AGENTS.md"),
            ("this project", "repo/.agents/skills/tidy/SKILL.md"),
        ];
        assert_eq!(files, want.map(|(whose, path)| (whose, PathBuf::from(path))));

        write("own/mcp.json", "{ no");
        assert!(servers().is_err(), "not read is said, never shown as none");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kimis_sign_in_is_the_services_it_lists() {
        // As Kimi Code 2.11.0 prints them.
        let said = |text: &str| read_sign_in("Kimi Code", text);
        let listed = "(node:1) ExperimentalWarning: SQLite  is new\nmanaged:kimi-code  type=kimi  models=1  source=inline\nopenai  type=openai  models=0  source=inline\n\nDefault model: kimi-code/k3\n";
        assert_eq!(said(listed).unwrap(), "signed in to Kimi Code, openai");
        assert_eq!(said("No providers configured.\n").unwrap(), crate::guide::NOT_SIGNED_IN);
        assert_eq!(said("error: unknown command 'provider'\n"), None);
    }

    #[test]
    fn opencodes_setup_is_read_from_every_place_it_reads_the_nearest_last() {
        let dir = scratch("opencode");
        let (own, work) = (dir.join("own"), dir.join("up").join("work"));
        for d in [own.join("plugins"), work.join(".opencode"), work.join(".opencode/skills/tidy")] {
            std::fs::create_dir_all(d).unwrap();
        }
        // With the comments and trailing commas it takes.
        let user = r#"{
            // "model": "no/one",
            "model": "some/big", /* and " one */
            "plugins": ["acme//x,}", {"package": "two", "options": {}},],
            "mcp": {"servers": {
                "docs": {"type": "remote", "url": "https://docs.example/mcp?key=secret"},
                "local": {"type": "local", "command": ["C:\\\\Program Files\\\\n\\\\npx.cmd", "-y", "secret"]},
            },},
        }"#;
        std::fs::write(own.join("opencode.jsonc"), user.replace("\\\\", "\\")).unwrap();
        std::fs::write(own.join("plugins/mine.ts"), "").unwrap();
        std::fs::write(
            dir.join("up/opencode.json"),
            r#"{"mcp":{"servers":{"docs":{"disabled":true,"url":"https://up.example"}}}}"#,
        )
        .unwrap();
        std::fs::write(work.join(".opencode/opencode.json"), r#"{"model":"near/small"}"#).unwrap();

        let models: Vec<_> = opencode_settings(&own, &work)
            .unwrap()
            .iter()
            .map(|(_, f)| f["model"].as_str().map(String::from))
            .collect();
        assert_eq!(models, [Some("some/big".to_string()), None, Some("near/small".into())]);
        let servers: Vec<_> = opencode_servers(&own, &work)
            .unwrap()
            .into_iter()
            .map(|s| format!("{} {} {} {}", s.name, s.scope, s.state, s.program))
            .collect();
        assert_eq!(servers, ["local user on npx.cmd", "docs project off up.example"]);
        let plugins: Vec<_> = opencode_plugins(&work, &own).into_iter().map(|p| p.name).collect();
        assert_eq!(plugins, ["acme//x,}", "two", "mine.ts"]);

        // CLAUDE.md only where there is no AGENTS.md beside it.
        for file in [
            work.join("AGENTS.md"),
            work.join("CLAUDE.md"),
            dir.join("up/CLAUDE.md"),
            work.join(".opencode/skills/tidy/SKILL.md"),
        ] {
            std::fs::write(file, "x").unwrap();
        }
        let files = opencode_files(&work, &own);
        let files: Vec<_> = files.iter().map(|f| f.path.strip_prefix(&dir).unwrap().to_owned()).collect();
        let want = ["up/work/AGENTS.md", "up/CLAUDE.md", "up/work/.opencode/skills/tidy/SKILL.md"];
        assert_eq!(files, want.map(PathBuf::from));

        std::fs::write(own.join("opencode.jsonc"), "{ no").unwrap();
        assert!(opencode_servers(&own, &work).is_err(), "not read is said, never shown as none");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn antigravitys_setup_is_its_own_files_and_a_projects_waits_for_its_trust() {
        let dir = scratch("antigravity");
        let (own, work) = (dir.join("home"), dir.join("work"));
        let put = |file: PathBuf, text: &str| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        // As Antigravity's own `mcp add` and `mcp disable` write them.
        put(
            own.join("config/mcp_config.json"),
            r#"{"mcpServers":{"one":{"command":"/bin/echo","args":["SECRET"],"disabled":true},"two":{"disabled":false,"serverUrl":"https://x.example/mcp?key=SECRET"}}}"#,
        );
        put(work.join(".agents/mcp_config.json"), r#"{"mcpServers":{"three":{"command":"three"}}}"#);
        put(own.join("config/config.json"), r#"{"plugins":{"mine":{"enabled":false}}}"#);
        put(own.join("config/plugins/mine/plugin.json"), r#"{"name":"mine"}"#);
        put(own.join("config/plugins/quiet/plugin.json"), r#"{"disabled":true}"#);
        put(own.join("config/plugins/no-manifest/readme.md"), "");
        put(work.join(".agents/plugins/theirs/plugin.json"), "{}");
        put(
            work.join(".agents/hooks.json"),
            r#"{"gate":{"PreToolUse":[{"matcher":"run_command","hooks":[{"command":"SECRET"}]}],"Stop":[{"command":"x"}]},"old":{"enabled":false,"Stop":[]}}"#,
        );
        let servers = || -> Vec<String> {
            let all = antigravity_servers(&own, &work).unwrap();
            all.iter().map(|s| [&*s.name, &*s.scope, &*s.state, &*s.program].join(" ")).collect()
        };
        assert_eq!(
            servers(),
            ["one user off echo", "two user on x.example", "three project waits for your approval three"]
        );
        let shown = |list: Vec<Named>| -> Vec<String> {
            list.iter().map(|n| format!("{} {} {} {}", n.name, n.whose, n.what, n.waits_for_trust)).collect()
        };
        assert_eq!(
            shown(antigravity_plugins(&work, &own)),
            [
                "mine its own folder off false",
                "quiet its own folder off false",
                "theirs this project on true"
            ]
        );
        assert_eq!(
            shown(hooks("Antigravity", &work, &own)),
            ["gate this project runs at PreToolUse, Stop true", "old this project off true"]
        );
        // It asks again in a folder under one it trusts.
        let trust = |folder: &Path| {
            put(
                own.join(ANTIGRAVITY_SETTINGS),
                &serde_json::json!({ "trustedWorkspaces": [folder] }).to_string(),
            )
        };
        trust(&dir);
        assert!(servers()[2].contains("waits"), "{:?}", servers());
        trust(&work);
        assert_eq!(servers()[2], "three project on three");
        put(own.join("config/mcp_config.json"), "");
        assert_eq!(servers().len(), 1, "empty, as Antigravity makes it at its first start: none");
        put(own.join("config/mcp_config.json"), "{");
        assert!(antigravity_servers(&own, &work).is_err(), "not read is said, never shown as none");
    }

    #[test]
    fn pis_servers_and_plugins_are_its_files_and_a_projects_wait_for_its_trust() {
        let dir = scratch("pi");
        let (own, project) = (dir.join("own"), dir.join("work"));
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        assert_eq!(pi_servers(&own, &project).unwrap().len(), 0);
        write(
            own.join("mcp.json"),
            r#"{"mcpServers":{"mine":{"command":"a"},"off":{"command":"b","enabled":false}}}"#,
        );
        write(project.join(".pi").join("mcp.json"), r#"{"mcpServers":{"theirs":{"url":"https://x"}}}"#);
        write(own.join("extensions").join("hello.ts"), "");
        write(own.join("settings.json"), r#"{"packages":["npm:one",{"source":"npm:two"}]}"#);
        write(project.join(".pi").join("extensions").join("there.ts"), "");
        let servers = || {
            let read = pi_servers(&own, &project).unwrap();
            read.iter().map(|s| format!("{} {}", s.name, s.state)).collect::<Vec<_>>()
        };
        let plugins = || {
            let read = pi_plugins(&project, &own);
            read.iter().map(|n| format!("{} {}", n.name, n.waits_for_trust)).collect::<Vec<_>>()
        };
        assert_eq!(servers(), ["mine on", "off off", "theirs waits for your approval"]);
        assert_eq!(plugins(), ["hello.ts false", "npm:one false", "npm:two false", "there.ts true"]);
        // The nearest folder it was told of decides.
        let said = |folders: &[(&Path, bool)]| {
            let map: serde_json::Map<_, _> =
                folders.iter().map(|(f, yes)| (f.display().to_string(), Value::Bool(*yes))).collect();
            write(own.join("trust.json"), &Value::Object(map).to_string());
        };
        said(&[(&dir, true), (&project, false)]);
        assert_eq!(servers()[2], "theirs waits for your approval");
        said(&[(&dir, true)]);
        assert_eq!((servers()[2].as_str(), plugins()[3].as_str()), ("theirs on", "there.ts false"));
        write(own.join("mcp.json"), "{");
        assert!(pi_servers(&own, &project).is_err(), "a file it cannot read is said, never none");
    }

    #[test]
    fn every_claude_code_reads_its_model_the_same_way() {
        // Run as claude or codex, an agent is that kind for its model, whatever kind it was saved as.
        assert_eq!(model_kind("program", r"C:\tools\claude.exe"), "Claude Code");
        assert_eq!(model_kind("program", "codex"), "Codex");
        assert_eq!(model_kind("program", "aider"), "program");
        assert_eq!(model_kind("Grok Build", "grok"), "Grok Build");
        // Claude Code's own order: the environment, then the folder's local settings, its settings, then the person's.
        let base = std::env::temp_dir().join(format!("lillignode-model-{}", uuid::Uuid::new_v4().simple()));
        let folder = base.join("work");
        std::fs::create_dir_all(folder.join(".claude")).unwrap();
        let user = base.join("user-settings.json");
        std::fs::write(&user, r#"{"model": "haiku"}"#).unwrap();
        assert_eq!(claude_model(&folder, &user, None), Some(("haiku".into(), "its settings file")));
        std::fs::write(folder.join(".claude").join("settings.json"), r#"{"model": "sonnet"}"#).unwrap();
        assert_eq!(claude_model(&folder, &user, None), Some(("sonnet".into(), "its folder's settings")));
        std::fs::write(folder.join(".claude").join("settings.local.json"), r#"{"model": "opus"}"#).unwrap();
        assert_eq!(claude_model(&folder, &user, None), Some(("opus".into(), "its folder's settings")));
        assert_eq!(
            claude_model(&folder, &user, Some("opus-4".into())),
            Some(("opus-4".into(), "its environment"))
        );
        assert_eq!(claude_model(&base.join("none"), &base.join("none.json"), None), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_model_is_read_from_options_and_never_guessed() {
        let o = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let here = Path::new(".");
        assert_eq!(
            model_of("Claude Code", &o(&["--model", "haiku"]), here),
            Some(("haiku".into(), "its options"))
        );
        assert_eq!(model_of("Codex", &o(&["-c", "model=\"o9\""]), here), Some(("o9".into(), "its options")));
        assert_eq!(model_of("Codex", &o(&["--model=gpt-x"]), here), Some(("gpt-x".into(), "its options")));
        assert_eq!(model_of("program", &o(&[]), here), None);
        assert_eq!(vendor_of("Grok Build"), Some("xAI"));
        assert_eq!(vendor_of("program"), None);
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

    /// Codex's and Grok Build's own model files, in the shapes Codex 0.179.0
    /// and Grok Build 2.0.25 write them: the models each lists for its
    /// sign-in, by id and shown name; Codex's hidden ones and Grok's "default"
    /// left out. A model is taken by its id, or by the name the program shows
    /// for it, and passed as the id: "GPT-6.3-Astra" as `--model` is what
    /// Codex refused on a ChatGPT sign-in, and `gpt-6.3-astra` is its id.
    /// One the list does not have is refused with nothing changed.
    #[test]
    fn a_model_is_one_its_program_lists_for_its_sign_in_and_passed_by_its_id() {
        let codex = r#"{"fetched_at":"x","models":[
            {"slug":"gpt-6.3-astra","display_name":"GPT-6.3-Astra","visibility":"list"},
            {"slug":"gpt-reserve","display_name":"GPT-Reserve","visibility":"hide"},
            {"slug":"gpt-6-luna","display_name":"GPT-6-Luna","visibility":"list"}]}"#;
        let listed = models_in("Codex", codex).unwrap();
        let pairs = |l: &[(String, String)]| l.iter().map(|(a, b)| format!("{a}|{b}")).collect::<Vec<_>>();
        assert_eq!(pairs(&listed), ["gpt-6.3-astra|GPT-6.3-Astra", "gpt-6-luna|GPT-6-Luna"]);
        let grok = r#"{"grok_version":"2.0.25","models":{
            "0000":{"name":"default","clientDisplayName":"Auto"},
            "0001":{"name":"grok-4.7","clientDisplayName":"Grok 4.7"},
            "0002":{"name":"grok-4.5"}}}"#;
        assert_eq!(
            pairs(&models_in("Grok Build", grok).unwrap()),
            ["grok-4.7|Grok 4.7", "grok-4.5|grok-4.5"]
        );
        // A shown name with a space is taken as its id, the list read first.
        let grok_listed = models_in("Grok Build", grok).unwrap();
        assert_eq!(
            with_model("Grok Build", &[], "Grok 4.7", Some(&grok_listed)).unwrap(),
            ["--model", "grok-4.7"]
        );
        assert_eq!(models_in("Codex", "{ not json"), None);
        assert_eq!(models_in("Codex", r#"{"models":[]}"#), None, "an empty list is no list");
        let o = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            with_model("Codex", &o(&[]), "GPT-6.3-Astra", Some(&listed)).unwrap(),
            o(&["--model", "gpt-6.3-astra"])
        );
        assert_eq!(
            with_model("Codex", &o(&[]), "gpt-6-luna", Some(&listed)).unwrap(),
            o(&["--model", "gpt-6-luna"])
        );
        let why =
            with_model("Codex", &o(&["--model", "gpt-6-luna"]), "gpt-reserve", Some(&listed)).unwrap_err();
        assert!(why.contains("has no \"gpt-reserve\"") && why.ends_with("Nothing was changed."), "{why}");
    }

    /// At its next start: Lillignode's own record of the agent names the
    /// model, in the one option every program here takes; any model named
    /// before is taken out, the rest of its options kept as they were.
    #[test]
    fn the_next_start_model_replaces_any_model_in_its_options() {
        let o = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(with_model("Claude Code", &o(&[]), "opus", None).unwrap(), o(&["--model", "opus"]));
        assert_eq!(
            with_model("Claude Code", &o(&["--model", "haiku", "--verbose"]), "opus", None).unwrap(),
            o(&["--verbose", "--model", "opus"])
        );
        assert_eq!(
            with_model(
                "Codex",
                &o(&["-m", "a", "-c", "model=b", "--model=c", "-c", "x=1"]),
                "gpt-6.2-sol",
                None
            )
            .unwrap(),
            o(&["-c", "x=1", "--model", "gpt-6.2-sol"])
        );
        assert_eq!(
            with_model("Grok Build", &o(&["-c"]), "grok-4.7", None).unwrap(),
            o(&["-c", "--model", "grok-4.7"])
        );
        for (kind, bad) in [
            ("Claude Code", "gpt-5"),
            ("Codex", "--yolo"),
            ("Codex", "a b"),
            ("Grok Build", ""),
            ("Codex", "a;b"),
        ] {
            let why = with_model(kind, &o(&["-m", "x"]), bad, None).unwrap_err();
            assert!(why.ends_with("Nothing was changed."), "{kind} {bad}: {why}");
        }
        assert!(with_model("Gemini CLI", &o(&[]), "pro", None).unwrap_err().contains("does not know how"));
        assert_eq!(model_in_args(&o(&["--x", "--model", "opus"])), Some("opus".to_string()));
        assert!(
            same_model("claude-opus-5-5", "opus")
                && same_model("opus[1m]", "opus")
                && same_model("grok-4.7", "grok-4.7")
        );
        assert!(!same_model("claude-sonnet-5-5", "opus") && !same_model("gpt-6.2", "gpt-6.2-sol"));
    }
}
