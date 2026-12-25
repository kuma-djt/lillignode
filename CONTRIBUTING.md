# Contributing to Lillignode

Thank you for looking. Lillignode is at v0.5 and rough, so bug reports are as welcome as code.

## Before you write code

- **Open an issue first** for anything bigger than a small fix, so nobody builds something that will not be merged.
- **Security problems do not go in issues.** See [SECURITY.md](SECURITY.md).

## Sign off every commit

Lillignode is under the [Apache License 2.0](LICENSE). There is no contributor licence agreement. Instead, **every commit carries a sign-off line**, your name and email at the end of the commit message:

```
Signed-off-by: Your Name <you@example.com>
```

`git commit -s` adds it for you. For commits already made, `git commit --amend -s` signs the last one and `git rebase --signoff main` signs them all.

**What the line means.** By adding it you certify the [Developer Certificate of Origin](DCO), version 1.1, word for word in the file `DCO`. In short: you wrote the change, or otherwise have the right to submit it under the Apache License 2.0; and you understand that the change and your sign-off, name and email included, are public and kept for good. You keep the copyright in what you write. It is contributed under the Apache License 2.0, as section 5 of that licence says, and nothing more is asked of you.

Use your real name; the line is a statement by a person. If you are contributing as part of your job, your employer may own what you write: check that you are allowed to submit it.

A pull request with a commit that is not signed off will not be merged until it is.

The name Lillignode and the gnome art are not licensed with the code ([TRADEMARKS.md](TRADEMARKS.md)). A contribution that changes the icon or the gnome is welcome, and becomes part of Lillignode's own art.

## Rules for tests and experiments

These are hard rules. An early experiment pressed Enter at a Claude Code screen it did not recognise and switched on a setting in someone's real configuration.

- **Tests never run against a real Claude Code setup.** Use the stand-in agent (`examples/standin.rs`), reached through a launcher in a throwaway folder.
- **Point `LILLIGNODE_STATE_DIR` at a throwaway folder** for every experiment, so your own workspace and settings are not touched.
- **Point `CLAUDE_CONFIG_DIR` at a throwaway folder too** whenever a test starts the real `lillignode` program. Lillignode reads Claude Code's conversation records to show cost, and a test must never read real ones. The end-to-end run does both.
- **A tool stops at any screen it does not recognise.** It types only after it has seen the exact text it expects. It never presses Enter or Esc at an unknown prompt.
- **Never send a real message to a real agent from a test.** It spends somebody's money.

## Checks that must pass

```
cargo build --release --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run --release --example e2e
```

If you change `scripts\package-windows.ps1`, also run `scripts\test-package-windows.ps1`.

What these do not prove is listed in [docs/ci-coverage.md](docs/ci-coverage.md). CI runs the build, the unit tests, the lint and the end-to-end check on Windows, Linux and macOS, and the format check on Linux, on every push; the page is also checked in a browser. Run all five yourself before you open a pull request.

In the pull request, name the check behind each thing the change does. [docs/pr-gate.md](docs/pr-gate.md) says how, and what holds a merge.

## What a change should look like

- **Every feature ships with its failure path.** A failure message says what happened, what was and was not changed, and what to do next.
- **Unknown is never shown as zero or as the last known value.** No status is "Unknown", missing cost is "cost pending" or "cost unknown".
- **No guessing at an agent's state.** Status comes from what the agent reports, read exactly or not at all.
- **A paste never reaches an agent as typed Enter presses** unless the user was asked and agreed.
- **Use the user's words on screen:** workspace, agent, folder, status, cost, history, conversation. Not pane, PTY, hook, socket.
- **No telemetry, no keys.** Lillignode sends nothing anywhere and does not ask for, read, or store API keys.
- **Agent process handling stays behind `src/agent.rs`.** Nothing outside `src/local.rs` touches a process.
- **Windows first.** A change that has only been run on another system says so.

## Where things are

- `src/agent.rs` is the one interface to running agents; `src/local.rs` runs them in this program, and `src/remote.rs` reaches those kept running in the background host (`src/host.rs`).
- `src/workspace.rs` holds the open agents and what became of each; `src/state.rs` saves and loads them.
- `src/app.rs` holds key handling and every sentence shown to the user; `src/ui.rs` and `src/view.rs` draw.
- `src/input.rs` reads the keyboard and tells typing from pasting; `src/config.rs` reads the settings file.
- `src/terminal.rs` is the terminal an agent believes it is in. `src/status.rs` reads the status reports any program sends. `src/cost.rs` reads what a conversation has used.
- `examples/standin.rs` is the stand-in agent, `examples/e2e.rs` drives the real program, `examples/probe.rs` measures keystroke delay.
