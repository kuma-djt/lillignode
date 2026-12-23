# The page in React

A try-out of Lillignode's page in React: the agents along the left side or as tabs along the top, and up to four agents' panes side by side, each dragged where it is wanted. The plan is one more pane: what waits for you, the work handed out, and what the agents said to each other. It starts along the right side. It is shown when Lillignode's settings say `"page_look": "react"`. The page used today is not changed by it. Four panes is the most because each reads its agent on a stream of its own, and a browser opens six connections to one address.

- `src/source.js` reads Lillignode's state and sends messages. `docs/page-interface.md` lists every field.
- `src/layout.js` keeps how the panes share the window, as a tree of splits. `src/App.jsx` moves them. `src/Rail.jsx`, `src/Pane.jsx`, `src/Screen.jsx` and `src/Plan.jsx` draw.
- The colours, sizes and motion come from `src/tokens.css` in the program, and the status signs from `src/signs.js`, as for the other pages.

Building Lillignode needs no Node: the built files are kept in `web/dist/`. After a change here, with Node 22:

```
npm ci
npm run build
cargo build --release --all-targets
node checks/page/react-check.mjs <folder for pictures>
```

The last two run from the top folder, and the check needs Playwright. `node tryout/build.mjs <file>` puts the page in one file with a made-up crew, to try by hand. No agent runs in it.

If the page cannot be drawn, the browser goes to the page before it, which says why.
