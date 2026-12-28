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
| `guide.md` | A guide for the person, if it needs one. They open it from Settings |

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

## Settings and a guide

![Settings, with radio buttons for one mod and a Guide button beside it](img/0.6/settings-your-mods.png)

`settings` in `mod.json` gives the person something to choose, as radio buttons in the page's Settings:

```json
"settings": [
  { "id": "money", "name": "Money", "options": [
    { "id": "practice", "name": "Practice money", "note": "Shows practice accounts alone." },
    { "id": "real", "name": "Real money", "note": "An order can spend real money." }
  ] }
]
```

It starts at the first option, so put the safest one first. Say in `note` what choosing it means. The mod reads the choice as `state.settings.money`, here `"practice"` or `"real"`, and it cannot change it.

A setting changes what the mod shows and asks for, and nothing else. It does not hold back an agent, so never write that it does.

`guide.md` says how the mod works, how to change it and what to be careful of. It takes headings, paragraphs, lists, `code`, **bold** and links to `https` addresses. Anything else is shown as it is written.

## Feeds: numbers from somewhere else

A mod cannot reach a bank, a calendar or any other service. An agent or a script that can does it instead, and saves what it read as a **feed**: one small file that Lillignode reads every two seconds and passes on.

`"feeds": ["desk-*"]` in `mod.json` asks for every feed whose name starts with `desk-`, and `"feeds": ["weather"]` for that one. The person is shown the names before the mod is turned on. The state then has:

- `feeds`: each feed by its name, with `from`, `at` (milliseconds), `made_up`, `problem` and `data`. It is `null` until they were read once, and has nothing in it when there are none.
- `feeds_folder`: where feeds are saved, for words that ask an agent to save one.

A feed is a file in that folder, `feeds` beside `mods`. Its name is small letters, digits and hyphens, with `.json` after it:

```json
{ "from": "Example Bank", "at": "2026-01-31T15:04:05Z", "data": { "balance": 1200.5 } }
```

- `from` and `at` are needed: where the numbers come from, and when they were read there, not when the file was saved.
- `data` is whatever the mod wants. Its guide should say what that is.
- `"made_up": true` marks an example. Show that wherever its numbers are shown.
- `problem` says in words what went wrong the last time, with the `data` and the `at` from before.
- Never put a password or a key in a feed. The mod is shown all of it.
- Save under another name and rename it into place, so that it is never read half written.
- One feed can be 256 KB, and 64 are read.

A feed that cannot be used is given as it last could be, with what is wrong in `problem`. Show `problem`, and show how old the numbers are: a feed that nobody saves any more looks the same as before. Where a number is missing, say so. Never show it as zero.
