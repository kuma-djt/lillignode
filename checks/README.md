# Checks in a browser and in a real window

Stand-ins only: no real agent, no real Board service, no real settings.

- `page/*.mjs` drive the real Lillignode's page in Edge or Chrome with no window (Node 22 or later). Each takes a folder for its pictures: `node checks/page/teams-check.mjs teams-out`. Build first: `cargo build --release --all-targets`. `next-check.mjs` checks the page people use and the hub; a list of check names after the folder runs only those. The others check the 0.3 looks.
- `interface.mjs` compares `docs/page-interface.md`, the list of every name the page, the window's door and the connector read or send, with the source. `node checks/interface.mjs`; no build and no browser.
- `add-ons.mjs` gives commands and answers to `src/pi-add-on.js` and `src/opencode-add-on.js`, which have Pi and OpenCode ask before they delete or push. `node checks/add-ons.mjs`; no agent, no build and no browser.
- `window/*.ps1` start Lillignode in a real Windows Terminal window, press keys and read the screen. **They take the keyboard, the mouse and the clipboard of the desktop they run on**, so they refuse to start unless `-Seat ci` says the desktop belongs to the run (GitHub's Windows machine). Never run them on your own desktop.

`.github/workflows/browser-checks.yml` runs those in a browser or a window, and `ci.yml` runs `add-ons.mjs`.
