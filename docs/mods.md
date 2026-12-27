# Writing a mod for Lillignode

A mod changes the Lillignode page: it can add a pane, change the look, set out the panes, or all three. It is a folder of plain files. There is nothing to install or build.

You are most likely an agent asked to write one, in a folder Lillignode made. The person is watching the page beside you. **Each time you save a file, the page shows it at once**, so save often and in small steps that work.

After each save, read `problem.txt` in this folder. It says what went wrong, or `None.` While a save does not work, the page keeps showing the one before.

## The files

| File | What it is |
|---|---|
| `mod.json` | Its name, what it wants, its look and its layout |
| `mod.js` | The code of its pane. Leave it out for a mod with only a look or a layout |
| `mod.css` | The pane's own style, if it needs any |

```json
{
  "name": "Agent count",
  "about": "How many agents are doing what.",
  "version": "0.1.0",
  "by": "",
  "reads": ["agents"],
  "asks": ["open"],
  "look": { "--copper": "#7AA2F7" },
  "layout": { "row": ["agent", { "col": ["plan", "pane"] }], "shares": [0.7, 0.3], "agents": "side" }
}
```

Only `name` is needed, and one of `mod.js`, `look` and `layout`. A name not listed here is refused.

## What it may do

`reads` and `asks` are shown to the person before the mod is turned on. When you add one, the page asks the person again, and until then the mod does not have it. Want no more than it uses.

| `reads` | What the state then has |
|---|---|
| `agents` | `agents`: `key`, `name`, `project`, `kind`, `state`, `words` (what the list says), `lead`, `helps` (the key of the agent it helps, or null), `question` |
| `cards` | `cards`: what waits for the person. `id`, `agent` (a key, or null), `title` (one line), `words` (all of it), `answers` |
| `plan` | `plan`: one for each project. `project`, `goal`, `done`, `of`, `steps` with `words`, `state`, `agent` |

An agent's `state` is `need`, `work`, `done`, `idle`, `stop`, `unknown`, `start` or `exit`. A step's is one of those or `dropped`.

| `asks` | What the mod can then call |
|---|---|
| `open` | `lillignode.open(key)` shows that agent in the pane in front. `lillignode.open(key, { beside: true })` gives it a pane of its own under the others, up to four and as long as each can be read |
| `draft` | `lillignode.draft(key, words)` puts words in its message box. The person sends them |
| `answer` | `lillignode.answer(id, answer)` answers a card with one of its `answers`, for example `"accept"` |

Each works only just after the person clicked or pressed a key in the mod's pane. A mod never acts by itself. It cannot answer an agent's own permission question: open the agent instead.

A mod's pane is a closed box. It cannot reach the network, the page around it, files, storage, or another mod, and it cannot open windows or dialogs. HTML written as text (`innerHTML` and the like) is refused, so make elements with `el`. Pictures have to be written into the files (`data:`).

## The pane

```js
const { on, el, open } = lillignode;

on((state) => {
  document.getElementById("mod").replaceChildren(
    ...state.agents.map((a) => el("button", { onclick: () => open(a.key) }, a.name)),
  );
});
```

- `on(draw)` calls `draw` with the state now and at every change. Draw everything from the state each time.
- `el(tag, props, ...inside)` makes an element. Words given to it are shown as words, never read as HTML.
- For drawings use a `canvas`, or make SVG with `document.createElementNS`: `el` makes HTML only.
- The state can change several times a second while agents work. Where something moves, or is held open or typed in, keep its element and change only what is new: one made again starts over.
- The page's colours, sizes and type are there as variables: `--ground`, `--text`, `--muted`, `--copper`, `--s1` to `--s6`, `--t-sm`, `--t-md`, `--r-md`. Plain `button`, `h2` and `ul` are styled already. `.quiet` is quiet text, and `button.main` the one main button.
- Orange (`.need`) means "needs you" and teal (`.work`) means "working". Use them for nothing else.
- The pane can be as narrow as 240 pixels, and as wide as the window.

## The look

`look` gives the page's variables new values, for the whole page.

- Colours, as `#RRGGBB`: `--ground` (behind everything), `--deep` (behind lists and screens), `--text`, `--copper` (the mark and the one main button).
- Sizes: `--t-sm`, `--t-md`, `--t-lg` from `10px` to `20px`, and `--r-sm`, `--r-md`, `--r-lg` from `0px` to `24px`.
- Type: `--ui` for words and `--mono` for screens, each a list of font names on this computer.

Text has to stay easy to read on both backgrounds, and nothing may be close to the orange of "needs you". A value that breaks this is refused, and `problem.txt` says why.

## The layout

`layout` says where the panes stand. `"row"` puts them side by side and `"col"` one over the other. Each is a list of two or more of these:

- `"agent"`: an agent's pane. The agents shown now take these places in order, and the rest stay free for the next ones. At most four.
- `"plan"`: the plan. At most one.
- `"pane"`: this mod's own pane. At most one.
- another `row` or `col`.

`"shares"` gives each its part, adding up to 1. Without it they are equal. `"agents"` puts the list of agents at the `"side"` or the `"top"`.

There is always at least one `"agent"`. A changed layout moves the panes at once, unless the person has locked them.
