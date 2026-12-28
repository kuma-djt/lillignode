# The page in React

Lillignode's page, in React: the agents along the left side or as tabs along the top, and up to four agents' panes side by side, each dragged where it is wanted. The plan is one more pane, along the right side at first. It lists the work handed out as steps from top to bottom, and what a step needs from you stands under it. A step is crossed off when its agent answers whoever gave it, or when it leaves a record of finished work: never because it was sent, or because the agent stopped. Folded, it is a strip with one sign for each step. It is shown when Lillignode's settings say `"page_look": "react"`. The page used today is not changed by it. Four panes is the most because each reads its agent on a stream of its own, and a browser opens six connections to one address.

- `src/source.js` reads Lillignode's state and sends messages. `docs/page-interface.md` lists every field.
- `src/layout.js` keeps how the panes share the window, as a tree of splits. `src/App.jsx` moves them. `src/progress.js` works out the steps. `src/Rail.jsx`, `src/Pane.jsx`, `src/Screen.jsx` and `src/Plan.jsx` draw.
- `src/Message.jsx` is the message box, and `src/Add.jsx` the menu over it: files, and the agent's own skills and tools. A skill is called the way its program calls it (`/name`, or `$name` in Codex). A browser does not say where a file is, so Lillignode keeps a copy for seven days, in `attached` beside its workspace, and the message ends with the path.
- `src/Home.jsx` starts projects and agents, with the rules in `src/home.js`: which folder and names a start would use, and why it cannot be pressed yet. It stands over the panes, and by itself when no agent is open. Lillignode checks each start again.
- `src/Setup.jsx` has a tab for each program: installing it, signing in, its plan, its agents' models, and their skills, tools and hooks. The lists and the plan need `"hub": true`. `src/Skill.jsx` opens one skill. It shows a change before it is made, and each one has an Undo.
- `src/About.jsx` has what holds for the whole of Lillignode, and turning it off. `src/Card.jsx` draws a card and its buttons, wherever it stands. `src/Edit.jsx` changes one agent. `src/Away.jsx` says what happened while the page was not in front, and `src/notify.js` tells the browser.
- `src/Mods.jsx` lists the mods and starts a draft, and `src/Mod.jsx` holds a mod's pane. `src/useMods.js` reads them, again and again while a draft is being written, and the feeds they show. `src/ModSettings.jsx` has what there is to choose about each, in Settings, and `src/Guide.jsx` draws a mod's guide. `src/mods.js` has the rules: the look and the layout a mod may ask for, what it is told and what a press in it does. `Stage` in `src/Mod.jsx` is the box for a page that a mod shows from a project; `src/stage.rs` in the program reads the files, and `src/stage-first.js` is its first script. The frame a mod runs in is made by `src/mods.rs` in the program, with `src/mod-box.js` as its first script. `docs/mods.md` is the guide to writing one.
- The colours, sizes and motion come from `src/tokens.css` in the program, and the status signs from `src/signs.js`, as for the other pages.

Building Lillignode needs no Node: the built files are kept in `web/dist/`. After a change here, with Node 22:

```
npm ci
npm run build
cargo build --release --all-targets
node checks/page/react-check.mjs <folder for pictures>
```

The last two run from the top folder, and the check needs Playwright. `node tryout/build.mjs <file>` puts the page in one file with a made-up crew, to try by hand. No agent runs in it. Its steps still to come (`to_come`) are made up too: Lillignode sends no such field yet, so in the program a step shows once it is handed out.

If the page cannot be drawn, the browser goes to the page before it, which says why.
