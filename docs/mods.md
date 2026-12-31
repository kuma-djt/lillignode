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

`reads`, `asks`, `feeds` and `shows` are shown to the person before the mod is turned on. When you add one, the page asks the person again, and until then the mod does not have it. Want no more than it uses.

| `reads` | What the state then has |
|---|---|
| `agents` | `agents`: `key`, `name`, `project`, `kind`, `state`, `words` (what the list says), `lead`, `helps` (the key of the agent it helps, or null), `question` |
| `documents` | `documents`: the Markdown files in the project in front. See "Notes and Obsidian" |
| `cards` | `cards`: what waits for the person. `id`, `agent` (a key, or null), `title` (one line), `words` (all of it), `answers` |
| `plan` | `plan`: one for each project. `project`, `goal`, `done`, `of`, `steps` with `words`, `state`, `agent`: those of every open job, or of the newest one when none is open |

An agent's `state` is `need`, `work`, `done`, `idle`, `stop`, `unknown`, `start` or `exit`. A step's is one of those or `dropped`.

| `asks` | What the mod can then call |
|---|---|
| `open` | `lillignode.open(key)` shows that agent in the pane in front. `lillignode.open(key, { beside: true })` gives it a pane of its own under the others, up to four and as long as each can be read |
| `draft` | `lillignode.draft(key, words)` puts words in its message box. The person sends them |
| `send` | `lillignode.send(key, words)` sends the agent a message at once, and it starts on it. Say so on the button. Where words can cost more than the agent's time, use `draft` |
| `answer` | `lillignode.answer(id, answer)` answers a card with one of its `answers`, for example `"accept"` |
| `keep` | `lillignode.keep(project, value)` keeps an object for one project, in place of the one before: see "What it keeps" |
| `pane` | `lillignode.pane(part)` opens a small pane of this mod for `part`, a name of small letters, digits and hyphens, or shows the one there is. The mod runs in it too, and its state has that `part` |
| `download` | `lillignode.download(name, bytes)` saves a file the mod made among the person's downloads: `.wav`, `.mid`, `.json`, `.png` or `.txt`, from an `ArrayBuffer` |
| `bring` | `lillignode.bring({ repo, commit })` asks the person to let a public GitHub repository be copied into the project: see "Bringing a repository in". It needs `shows` too |
| `obsidian` | `lillignode.obsidian({ note })` opens the project, or one note of it, in the person's own Obsidian: see "Notes and Obsidian" |
| `helper` | `lillignode.helper({ of, name, instructions })` opens the form for a new helper of the agent `of`, filled in. The person adds it |

`send`, `keep`, `helper`, `download`, `bring` and `obsidian` give a promise of how it went: `{ outcome, words }`, where `outcome` is `"sent"`, or `"refused"` with the reason in `words`. Show the reason. Do not say that something was sent before you know.

Each works only just after the person clicked or pressed a key in the mod's pane. A mod never acts by itself. It cannot answer an agent's own permission question: open the agent instead.

A mod's pane is a closed box. It cannot reach the network, the page around it, files, storage, or another mod, and it cannot open windows or dialogs. HTML written as text (`innerHTML` and the like) is refused, so make elements with `el`. Pictures have to be written into the files (`data:`). To show pages that an agent makes, or to read its files, see "Pages from the project".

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

## What it keeps

The state says which project the person is in: `front`, with its `id` and its `name`, or null. Each of the `agents` has the same id as `in`.

With `"asks": ["keep"]`, `kept` in the state has what the mod kept, by the project's id: `{ name, value }`. It is `null` until it was read once. `lillignode.keep(front.id, value)` puts `value` in place of what was there for that project, up to 64 KB, and the next state has it. If another window changed it first, it is refused and nothing is lost: take the newer one from the state, and make the change again.

Lillignode keeps it on this computer, in `mods-kept` beside `mods`. When that file cannot be read, `kept_problem` says why. Show it, and do not start again from nothing. Never keep a password or a key.

## Connecting a service

When a mod shows things from a service, the person has to connect an agent to it first. `connect` in `mod.json` says how, step by step. The page then has a **Connect** button at the top of the mod's pane, under Mods and in Settings, and `lillignode.connect()` opens the same steps from a button in the mod.

![The steps to connect an account, with a button for each thing to do](img/0.6/connect-steps.png)

```json
"connect": [
  { "id": "bank", "name": "Example Bank", "note": "Free to try.", "server": "example-bank", "steps": [
    { "words": "Sign in and make a key that can only read.", "link": "https://example.com/keys" },
    { "words": "Run this line in a terminal.", "line": { "Claude Code": "claude mcp add ..." } },
    { "words": "Ask your agent to show the account.", "ask": "Read {mods}/bank/guide.md, then save the feed it describes in {feeds}." }
  ] }
]
```

- `link` is a button that opens an `https` address.
- `line` is a line to copy and run, by the program the agent runs, or `"*"` for any. `line_windows` has the ones that differ in PowerShell.
- `ask` is a button that puts words in the agent's message box. `{mods}` and `{feeds}` become those folders.
- `server` is what the line calls the tool server, so that the page can check that it was added.

The person signs in at the service, or gives a key to the agent's own program. Never ask for a key in a mod, and never write a line that has one in it: let the line ask for it.

## Pages from the project

`"shows": "previews"` in `mod.json` lets a mod show the pages that agents save in the folder `previews` of the project in front. It takes one folder name: small letters, digits and hyphens. The person is told it before the mod is turned on. The state then has:

- `front`: the project, with its `id` and its `name`, or null.
- `pages`: `{ files, problem }`. Each file has its `path` in that folder, its `size`, and when it was `changed`, in milliseconds. It is `null` until it was read once. The list is read again about once a second.

```js
const box = lillignode.stage(place, { file: "pricing/a.html", width: 1280, on: (what) => {} });
```

`stage` shows a page over the element `place`: it goes where that element goes, has its size, is cut off where the element is, and is gone while the element has no size. Nothing in the mod can be drawn over it. `width` draws it as if on a screen that wide, made to fit; leave it out for the element's own width. Up to four can be there at once. With `pointer: true` a game may hold the pointer after a press in it, until Esc.

| Call | What it does |
|---|---|
| `box.show({ file, width })` | shows another page, or another width |
| `box.reload()` | reads the page again. It never happens by itself: look at `changed`, and choose when |
| `box.pick(true)` | a press picks a part of the page, and does nothing else there, until `box.pick(false)` |
| `box.set(changes)` | tries changes on the page as it is shown, and in no file. Each has the `path` of a part and any of `words`, `colour` (its background with `fill: true`) and `does`, a list of `bigger`, `smaller`, `rounder`, `bolder` |
| `box.focus()` | gives it the keyboard, just after a press in the mod: a Play button does this |
| `box.moment()` | asks a game for the moment it is at |
| `box.remove()` | takes it away |

![A mod beside an agent, with three pages the agent saved, each in a box of its own](img/0.7/project-pages.png)

`on` hears what comes from the page:

| It has | When |
|---|---|
| `ready` | the page is there. After a reload, make your changes and your `pick` again now |
| `broke`, `file`, `line` | something in its code went wrong |
| `missing` | a file it uses is not there |
| `outside` | it asked for something outside its folder, or a link leads there. It did not get it |
| `part` | a part was picked: `path`, `tag`, `text` (the start of its words), `words` (all of them, or null where it has parts of its own), `colour`, `fill`, and the `colours` used most on the page |
| `let_go` | Esc was pressed while picking |
| `moment` | the answer to `box.moment()`: `seconds` since it was read, `words` and `picture`. A page with a function `moment()` of its own says there where the player is. The picture is of its largest canvas, or `""` |

A page is a closed box of its own. It runs with the files beside it, scripts, modules and WebAssembly too, and reaches nothing else: not the network, the mod, the page around it or an agent. So a page that needs something from the internet has to have it in the folder. What it puts in `localStorage` is gone when it is read again. It has no frames, no windows, no forms that send. On a slow computer it may be told its size only after it has loaded, so one that measures itself has to do that again on `resize`. **What a page says is a stranger's word**: show the person the words of a `part` before they go to an agent.

A phone that is let in shows these pages too. The browser has to be able to refuse a frame made of text: Chrome and Edge from 83, Safari from 26, Firefox from 148. In an older one the box says so, and shows nothing of the page.

```js
const { outcome, words, bytes } = await lillignode.read("sounds/kick.wav");
```

`read` gives the bytes of a file that is in the list and is no page, as an `ArrayBuffer`. It needs no press.

Files are read only, up to 32 MB each. Names that start with a dot, and links, are left out. At most 200 files, three folders deep, are listed.

## Bringing a repository in

With `"asks": ["bring"]` and `shows`, `lillignode.bring({ repo: "owner/name", commit })` asks for one fixed version of a public GitHub repository, by its whole commit. The page asks the person each time, in its own words. On a yes, Lillignode copies it into `found/name` in the project, and the promise also has its `name` and its `licence`: the file that says what may be done with it, or null where there is none.

Nothing in the copy is run or installed. A name that starts with a dot gets `dot-` in its place, and a file that agents read as orders, such as `CLAUDE.md`, ends in `.held`, so that no agent loads one by itself. `found/name.from.txt` says where it came from. A copy that is there already is never written over, and one over 200 MB is refused. Whether an agent then uses it is for the person to say.

## Notes and Obsidian

With `"reads": ["documents"]` the state has `documents`: `{ files, problem }` for the project in front, or `null` until they were read once. Each of `files` is a Markdown file in the project's folder, with its `path` there and when it was `changed`, in milliseconds. The one changed last comes first. What is in a file is not told. At most 300 are listed, six folders deep, without links, names that start with a dot, and folders that programs fill, such as `node_modules`. `problem` says when some were left out.

With `"asks": ["obsidian"]` a press can open the person's own Obsidian:

```js
const { outcome, words } = await lillignode.obsidian({ note: "notes/prices.md" });
```

Without `note` it opens the project. Obsidian opens only a folder that the person added to it. Where they have not, the page shows them how, once, in its own words, and the promise waits until they did or closed that. Nothing in Obsidian is changed for them. The state then has:

- `front`: the project, with its `id` and its `name`, or null.
- `obsidian`: `{ knows, plugins }`, or `null` until it was read. `knows` is `"yes"`, `"not-yet"`, `"no-obsidian"` where Obsidian was not found, or `"unsure"` where its list could not be read. `plugins` is true where the folder brings plugins for Obsidian. A plugin is a program that can do what the person can, and an agent can write one there, so say so.

Obsidian opens on the computer Lillignode runs on. From a phone it is refused, with the reason in `words`.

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
