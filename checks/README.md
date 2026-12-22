# Checks in a browser and in a real window

Stand-ins only: no real agent, no real Board service, no real settings.

- `page/*.mjs` drive the real Lillignode's page in Edge or Chrome with no window (Node 22 or later). Each takes a folder for its pictures: `node checks/page/teams-check.mjs teams-out`. Build first: `cargo build --release --all-targets`. `next-check.mjs` checks the page people use and the hub; a list of check names after the folder runs only those. The others check the 0.3 looks.
- `window/*.ps1` start Lillignode in a real Windows Terminal window, press keys and read the screen. **They take the keyboard, the mouse and the clipboard of the desktop they run on**, so they refuse to start unless `-Seat ci` says the desktop belongs to the run (GitHub's Windows machine). Never run them on your own desktop.

`.github/workflows/browser-checks.yml` runs both.

## The gate: checks on the checks

`gate.mjs` runs on every push, and holds three rules a check must keep.

- `node checks/gate.mjs waits`: no check file has more fixed waits than `waits.json` allows. A fixed wait is a guess at the machine's speed, and a slow machine fails the check with nothing wrong in the program. Wait for the words or the state instead. When a file's count falls, lower its number, so it stays down.
- `node checks/gate.mjs stale`: every part of the page a browser check names by its id is still in the page's own files. A check that looks for a part that is gone checks nothing.
- `node checks/gate.mjs changed <base>`: the checks in `next-check.mjs` that a change touched. GitHub runs those four times more, since a check that passes once may fail the next time.
- `node checks/gate.mjs breaks`: every check in `breaks.json` fails when its fix is taken out. Each entry names the check, the one line the fix lives on, that line broken, and how to build and run. A check that still passes does not check its fix. **Add an entry with every fix**, in the same commit as the fix and its check.
