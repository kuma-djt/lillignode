# Checks in a browser and in a real window

Stand-ins only: no real agent, no real Board service, no real settings.

- `page/next-check.mjs` drives the real Lillignode's page and its hub in Edge or Chrome with no window (Node 22 or later). It takes a folder for its pictures, then, if only some are wanted, their names: `node checks/page/next-check.mjs out open,scroll`. Build first: `cargo build --release --all-targets`.
- `page/react-check.mjs` does the same for the page in React, the one Lillignode serves unless its settings say `"page_look": "next"`. `npm ci --ignore-scripts --prefix web` once, then `CHROME=1 node checks/page/react-check.mjs out rail,files`.
- `interface.mjs` compares `docs/page-interface.md`, the list of every name the page, the window's door and the connector read or send, with the source. `node checks/interface.mjs`; no build and no browser.
- `add-ons.mjs` gives commands and answers to `src/pi-add-on.js` and `src/opencode-add-on.js`, which have Pi and OpenCode ask before they delete, push, publish or deploy, and tries the mod a new one starts as. `node checks/add-ons.mjs`; no agent, no build and no browser.
- `window/*.ps1` start Lillignode in a real Windows Terminal window, press keys and read the screen. **They take the keyboard, the mouse and the clipboard of the desktop they run on**, so they refuse to start unless `-Seat ci` says the desktop belongs to the run (GitHub's Windows machine). Never run them on your own desktop.

`.github/workflows/browser-checks.yml` runs the page and window checks, and `ci.yml` runs `add-ons.mjs`.

## The gate: checks on the checks

`gate.mjs` runs on every push. Five of its parts hold the rules a check must keep.

- `node checks/gate.mjs waits`: no check file has more fixed waits than `waits.json` allows. A fixed wait is a guess at the machine's speed, and a slow machine fails the check with nothing wrong in the program. Wait for the words or the state instead. When a file's count falls, lower its number, so it stays down.
- `node checks/gate.mjs stale`: every part of the page a browser check names by its id is still in the page's own files. A check that looks for a part that is gone checks nothing.
- `node checks/gate.mjs rust`: `rust-toolchain.toml` names an exact version of Rust, and no workflow names another. To move to a newer Rust, change that one line and fix what its lint finds.
- `node checks/gate.mjs changed <base>`: the checks in `next-check.mjs` that a change touched. GitHub runs those four times more, since a check that passes once may fail the next time.
- `node checks/gate.mjs breaks`: every check in `breaks.json` fails when its fix is taken out. Each entry names the check, the one line the fix lives on, that line broken, and how to build and run; one whose check exists only on Linux says `"system": "linux"`. A check that still passes does not check its fix. GitHub shares the list between three machines (`breaks 2/3` runs the second part). **Add an entry with every fix**, in the same commit as the fix and its check.

Two more are for a pull request, and run in `.github/workflows/pr-gate.yml` ([docs/pr-gate.md](../docs/pr-gate.md)).

- `node checks/gate.mjs words <base> [file]`: every commit since `<base>` is signed off, and neither they nor the text in the file hold a private link or a path from somebody's machine.
- `node checks/gate.mjs release`: the version in `Cargo.toml` is not out yet, and `docs/releases/<version>.md` holds its notes with no blank left.

`merge.mjs` merges a pull request once GitHub shows it ready, and refuses one that waits for the owner. `node --test checks/gate.test.mjs` shows that it and the two parts above refuse what they must.
