# Every network call Lillignode makes

Lillignode sends nothing about you or your use anywhere: no telemetry, no crash reports, no update checks. It opens a connection to the internet for three things only, and none until you ask: it gets a mod from GitHub when you press for one, it copies a repository from there when you say yes to it, and it sends alerts to a phone through Apple once you turn them on from that phone. The only other network use in its own code is on this machine's own address, 127.0.0.1, and only where a setting asks for it.

`tests/network_calls.rs` reads the source and fails if a call is found that this table does not list, so a new one cannot come in unnoticed. To add one, add its row here, in the same change.

## Calls in Lillignode's own code

| File | Call | What, and when |
|---|---|---|
| `src/page.rs` | `listen_alone` | The page listens on 127.0.0.1 only, at `page_port` (7501 unless set). Only with `"page": true`. |
| `src/page.rs` | `TcpListener::bind` | The same listener, on systems other than Windows (Windows uses its own call to keep the port to itself). |
| `src/phone_door.rs` | `listen_alone` | The door a phone comes through listens on 127.0.0.1 only, on a port the system picks. Only while phone access is on, which you turn on from the page. Tailscale, not Lillignode, is what a phone reaches. |
| `src/phone_door.rs` | `TcpStream::connect` | What a phone asked, passed on to Lillignode's own page on 127.0.0.1. |
| `src/mods.rs` | `Command::new("curl")` | Reads the list of mods, or one mod's files, from `raw.githubusercontent.com/kuma-djt/lillignode-mods` with the system's own `curl`. Only when you press Look for mods or Get under Mods, or run `lillignode mod get`. Nothing about you is sent, and nothing looks for updates. |
| `src/drafts.rs` | `Command::new("git")` | Puts two changes to one text file together, with `git merge-file`, on copies in Lillignode's own folder. It reaches no network. Only when an agent hands in a draft of a file that changed in the project meanwhile. |
| `src/found.rs` | `Command::new("git")` | Copies one fixed version of a public repository from `github.com` into the project's `found` folder, with the system's own `git` and no stored password. Only when you press Bring it in at the question on the page, which names the repository. Nothing about you is sent, and nothing in the copy is run. |
| `src/alerts.rs` | `Command::new("curl")` | Sends an alert to a phone, at the address Apple gave that phone (under `push.apple.com`), with the system's own `curl`. Only while phone access is on and a phone has turned alerts on: one when it does, then one when something has waited for you for half a minute, at most one a minute. The words are "Something waits for you" or how many things do, and your computer's Tailscale address for the phone to open, encrypted so that only that phone can read them. Apple can see that an alert was sent, when, from which internet address, to which phone, and that Lillignode sent it. |

The background host (`"keep_running": true`) and its window talk over a named pipe on Windows and a local socket on macOS and Linux, which are not network connections.

No other file opens, accepts or looks up a network connection, and the program uses no library for web requests.

## Programs Lillignode starts, which may use the network themselves

Lillignode starts these programs; what they do on the network is their own, under their own settings:

- **Your agents** (Claude Code, Codex, Grok Build, Pi, Antigravity, OpenCode, Copilot CLI, Qwen Code, Kimi Code, Muse Code, anything you start), each with the account it already has.
- **A Board adapter and a helper**, only if your settings name them.
- **`claude agents --json --all`**, every 3 seconds, only with `"claude_background"`.
- **`claude --bg`, `claude attach`, `claude stop`**, only with `"claude_supervisor"`.
- **The guided setup's checks** (`claude --version`, `claude auth status`, `codex --version`, `codex login status`, `grok version`, `grok models`, `pi --version`, `pi --offline --list-models`, `agy --version`, `agy login --status`, `agy models`, `opencode --version`, `opencode auth list --standalone`, `copilot --version`, `qwen --version`, `kimi --version`, `kimi provider list`), only when you press `c` there. A sign-in status command may ask its own service.
- **The page's look at who is signed in** (`claude auth status`, `codex login status`, `grok models`, `pi --offline --list-models`, `agy login --status`, `agy models` once it is signed in, `opencode auth list --standalone`, and `kimi provider list`), while the page is open.
- **An agent's own sign-in** (`claude auth login`, `codex login`, `grok login --oauth`, `agy login`), only when you press Sign in on the page. It opens its maker's page in your browser and talks to that service itself. `"page_can_sign_in": false` turns it off.
- **Your own Obsidian**, only when you press for it in a mod that you allowed to open it. Lillignode hands your system Obsidian's own address for the folder or the note, and Obsidian does the rest.
- **Tailscale's own command**, only for using Lillignode from a phone. `tailscale status --json` runs while that screen is open and while phone access is on. `tailscale up`, `tailscale set --hostname=` and `tailscale serve` run when you press the button for each; `serve` runs again by itself when Lillignode starts, while phone access stays on. Tailscale is a separate program with its own account and its own network use. `"page_phone": false` turns all of it off.

<!-- The check reads these lines; keep their form: file, then call. -->
<!-- allow: src/page.rs listen_alone -->
<!-- allow: src/page.rs TcpListener::bind -->
<!-- allow: src/phone_door.rs listen_alone -->
<!-- allow: src/phone_door.rs TcpStream::connect -->
<!-- allow: src/mods.rs Command::new("curl") -->
<!-- allow: src/drafts.rs Command::new("git") -->
<!-- allow: src/found.rs Command::new("git") -->
<!-- allow: src/alerts.rs Command::new("curl") -->
