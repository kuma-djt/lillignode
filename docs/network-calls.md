# Every network call Lillignode makes

Lillignode sends nothing about you or your use anywhere: no telemetry, no crash reports, no update checks. It opens no connection to the internet by itself. It gets a mod from GitHub when you ask for one, and copies a repository from there when you say yes to it, and only then. The only other network use in its own code is on this machine's own address, 127.0.0.1, and only where a setting asks for it.

`tests/network_calls.rs` reads the source and fails if a call is found that this table does not list, so a new one cannot come in unnoticed. To add one, add its row here, in the same change.

## Calls in Lillignode's own code

| File | Call | What, and when |
|---|---|---|
| `src/page.rs` | `listen_alone` | The page listens on 127.0.0.1 only, at `page_port` (7501 unless set). Only with `"page": true`. |
| `src/page.rs` | `TcpListener::bind` | The same listener, on systems other than Windows (Windows uses its own call to keep the port to itself). |
| `src/mods.rs` | `Command::new("curl")` | Reads the list of mods, or one mod's files, from `raw.githubusercontent.com/kuma-djt/lillignode-mods` with the system's own `curl`. Only when you press Look for mods or Get under Mods, or run `lillignode mod get`. Nothing about you is sent, and nothing looks for updates. |
| `src/found.rs` | `Command::new("git")` | Copies one fixed version of a public repository from `github.com` into the project's `found` folder, with the system's own `git` and no stored password. Only when you press Bring it in at the question on the page, which names the repository. Nothing about you is sent, and nothing in the copy is run. |

The background host (`"keep_running": true`) and its window talk over a named pipe on Windows and a local socket on macOS and Linux, which are not network connections.

No other file opens, accepts or looks up a network connection, and the program uses no library for web requests.

## Programs Lillignode starts, which may use the network themselves

Lillignode starts these programs; what they do on the network is their own, under their own settings:

- **Your agents** (Claude Code, Codex, Grok Build, Pi, Antigravity, OpenCode, Copilot CLI, Qwen Code, Kimi Code, anything you start), each with the account it already has.
- **A Board adapter and a helper**, only if your settings name them.
- **`claude agents --json --all`**, every 3 seconds, only with `"claude_background"`.
- **`claude --bg`, `claude attach`, `claude stop`**, only with `"claude_supervisor"`.
- **The guided setup's checks** (`claude --version`, `claude auth status`, `codex --version`, `codex login status`, `grok version`, `grok models`, `pi --version`, `pi --offline --list-models`, `agy --version`, `agy login --status`, `agy models`, `opencode --version`, `opencode auth list --standalone`, `copilot --version`, `qwen --version`, `kimi --version`, `kimi provider list`), only when you press `c` there. A sign-in status command may ask its own service.
- **The page's look at who is signed in** (`claude auth status`, `codex login status`, `grok models`, `pi --offline --list-models`, `agy login --status`, `agy models` once it is signed in, `opencode auth list --standalone`, and `kimi provider list`), while the page is open.
- **An agent's own sign-in** (`claude auth login`, `codex login`, `grok login --oauth`, `agy login`), only when you press Sign in on the page. It opens its maker's page in your browser and talks to that service itself. `"page_can_sign_in": false` turns it off.

<!-- The check reads these lines; keep their form: file, then call. -->
<!-- allow: src/page.rs listen_alone -->
<!-- allow: src/page.rs TcpListener::bind -->
<!-- allow: src/mods.rs Command::new("curl") -->
<!-- allow: src/found.rs Command::new("git") -->
