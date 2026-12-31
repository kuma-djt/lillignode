# What the page, the window's door and the connector read and send

Every command and every field, in one place, for anyone writing a page or an add-on against Lillignode. Nothing here is a promise yet: the names can change between releases.

`node checks/interface.mjs` reads the same names from the source and fails when this list and the source differ. It compares names, not meanings. The meanings were written from the source by hand.

Times are milliseconds since 1970 unless a row says otherwise. `null` means not known or not there, and is never the same as zero.

## The page: reading

The page lives at `http://127.0.0.1:<port>/<word>/`. The word is new at each start. Everything below is beside it. A page may load only its own files (no inline script or style, nothing from another address).

<!-- names: gets src/page.rs fn answer -->

| Address | What it is |
| --- | --- |
| `./` | the page itself |
| `next.css`, `next.js`, `tokens.css`, `signs.js` | the `next` look's files; `signs.js` holds the status signs, words and gnome that both the page and the hub draw with |
| `react.css`, `react.js`, `react-start.js`, `icon.svg` | the `react` look's files; `next` is then the page to go back to |
| `gnome-tile.txt`, `gnome-screen.txt` | the gnome's drawings |
| `hub`, `hub.js`, `hub.css` | the agent hub, when `hub` is on |
| `scene/` | the workshop behind Home: its pictures, and `scene.json` with their numbers |
| `state` | everything below under "The state", once. `agent` names whose screen to send, `after` the last event read, `run` this start of Lillignode |
| `stream` | the same as a stream of `state` events, each `{at, state}`, or `{at}` alone when nothing changed; `ended` when Lillignode closes |
| `teams` | saved teams, tokens for what may be done from here, and which agents are installed |
| `board` | the Board |
| `settings` | each agent's tool servers, when `page_settings` is on |
| `about` | one agent's tools, skills and files; with a file's place and its `check`, that file |
| `skill` | one skill, opened to read |
| `setup` | where setting up one agent stands |
| `tabs` | the order of the hub's tabs |
| `phone` | where setting a phone up stands, when `page_phone` is on; see "A phone" |
| `mods` | the mods on this computer, for the `react` look |
| `mod` | the guide of the mod named after `guide=`, as `text`, or a `problem` |
| `feeds` | the numbers saved for the mods that are on, for the `react` look |

A mod's own frame is not beside the page. It is read at `/<box>/<id>`, where `box` is the word `mods` gives. That word opens nothing else. A page that a mod shows from a project is read at `/<at>/<path>`, where `at` is the word `feeds` gives for that project and folder. Each such word opens the files of that one folder, while a mod that may show them is on. A phone reads both at the same addresses, once it is let in.

## The state

<!-- names: keys src/page.rs fn state_json -->

| Field | What it is |
| --- | --- |
| `run` | which start of Lillignode this is; a page sends it back with each command |
| `as_of`, `taken_at` | which copy of the state this is, and when it was taken |
| `agents` | one entry an agent; the next table |
| `screen` | the asked-for agent's screen, or null |
| `events` | what happened after `after`: `n`, `what`, `agent`, `label` |
| `n`, `what`, `agent`, `label` | an event's number, its word (see "Events"), its agent's key and label |
| `missed` | how many events after `after` are no longer kept |
| `typing` | the token for typing into agents, when the settings allow it; null when they do not |
| `acting` | the token for acting on Board cards, or null |
| `kinds` | what each kind of agent can do; see "Kinds" |
| `hub` | the hub's readings, or null when it is off |
| `cost_on` | in `hub`: whether cost is on |
| `settings_problem` | why every setting is at its default, when the settings file could not be used |
| `helper` | the helper that the settings name, `name` and `stopped`, or null |
| `name`, `stopped` | the helper's name, and why it stopped |
| `notify` | whether the page may offer notifications |
| `phone` | phone access, or null where `page_phone` is off: `on`, and how many `visits` are open now |
| `on`, `visits` | the two of them |
| `handoffs` | the hand-offs, or null where the settings turn them off: `token`, `cards`, `crew` |
| `token`, `cards` | the token hand-off buttons carry, and the cards; see "Hand-offs" |
| `crew`, `lead` | each agent's label and whether it is its crew's lead |
| `plans` | each project's jobs with their steps, as its lead listed them, one entry a job |
| `bots` | the bots of the projects, or null where hand-offs or the connector are off; see "Bots" |
| `background` | Claude Code's background sessions, or null |
| `crew_talk` | messages between agents, or null where it is off: `bounds` and `talks` |
| `bounds`, `messages`, `turns`, `no_progress` | how many messages, turns in a row and turns with no progress are let through |
| `talks`, `folder`, `count`, `limit` | one entry a project: its folder, messages so far, and the most |
| `in_a_row`, `a`, `z` | the two agents answering each other, with `n` times |
| `quiet` | how many messages since a file in the folder changed |
| `held`, `tripped` | why its messages are held, and whether a bound held them, not the user |
| `auto`, `earlier` | whether its messages go without asking, and how many earlier lines are not shown |
| `lines`, `card`, `from`, `to`, `words`, `at`, `dropped` | each message: its card, who from and to, the words, when, and whether it was held or dropped |

### An agent

<!-- names: keys src/page.rs fn agent_json -->

| Field | What it is |
| --- | --- |
| `key` | its number, for commands and for `agent=` |
| `name`, `label` | the user's name for it, and the name with its folder |
| `folder`, `folder_shown`, `folder_path` | its folder's last part, a short form to show, and the whole path |
| `kind`, `kind_name`, `vendor` | the saved word for its kind, the kind's name, and who makes it |
| `state`, `words` | its status as one word (next table) and as a sentence |
| `line` | the last line of its catch-up |
| `needs_you`, `needs`, `needs_you_since` | whether it needs the user, for what, and since when |
| `question` | the question it is asking, with its choices, when it could be read |
| `catch_up` | `needs` and `line`: what happened while the user was away |
| `reported_at` | when its own program last reported a status |
| `guess`, `text_changed_at` | the helper's guess, always shown as a guess, and since when the screen has been still |
| `resets_at` | when it said its usage limit resets, or null |
| `running`, `exited_clean`, `program_note` | whether its program runs, whether it ended without an error, and what to say when it does not run |
| `front` | whether it is the agent in front in the window |
| `model`, `model_name`, `model_from`, `model_why`, `next_model` | its model, the name to show, where that was read, why it is not known, and the one it starts on next time |
| `agent_version`, `plan` | its program's version and its sign-in's plan, as its banner says |
| `permission_mode`, `permission_mode_from` | how it asks before acting, and where that was read |
| `from_home` | whether it runs in the user's home folder |
| `asked`, `at` | what the user last asked it from here: `words` and `at` |
| `held` | lines kept for it, which go with the next message typed to it |
| `task_waiting` | whether a first message waits until it is at its prompt |
| `lead`, `helper_of`, `instructions` | whether it leads its crew, whose helper it is, and its standing instructions |

Its `question`:

<!-- names: fields src/question.rs struct Question + fields src/question.rs struct Choice -->

| Field | What it is |
| --- | --- |
| `certain` | whether its options were read with certainty; when not, `choices` is empty and it is answered in its own screen |
| `text`, `context` | the question, and the lines above it |
| `check` | goes back with the answer, so that only the question shown is answered |
| `about`, `folder` | what kind of question it is, when known, and the folder a trust question names |
| `choices`, `key`, `label`, `detail` | its options: what the page sends back as `answer`, its name, and what it does |
| `marked`, `stops_asking` | its one-time Yes, and whether choosing it stops later asks (`session` or `always`) |
| `by_arrows` | a menu without numbers, answered by moving to the option |

Its `state`. Orange belongs to `needs-you` alone.

<!-- names: says src/page.rs fn agent_json -->

| State | What it is |
| --- | --- |
| `starting`, `working`, `done`, `idle` | as its own program reported |
| `needs-you` | it waits for the user |
| `error`, `usage-limit` | it reported an error, or that it reached its limit |
| `unknown` | no report; never the last status again |
| `exited`, `not-started` | its program ended, or could not be started |

### Events

<!-- names: says src/engine.rs fn plain -->

| Event | What it is |
| --- | --- |
| `agent-started`, `exited` | an agent started or ended |
| `started-new-conversation`, `could-not-continue` | its last conversation was not continued |
| `began-needing-you` | an agent began to need the user |
| `reached-usage-limit`, `left-usage-limit` | its usage limit |
| `status-unavailable`, `status-back` | whether status can be read at all |
| `save-failed`, `saved-again` | the workspace file |
| `lead-started` | a lead started an agent within its project's team size |
| `cost-unreadable`, `passed-cost-warning` | cost |
| `typed-from-page`, `enter-from-page` | something was typed from the page |
| `card-acted`, `card-action-undone` | a Board card |
| `handoff-proposed`, `handoff-sent`, `handoff-not-sent`, `handoff-refused` | a hand-off |
| `trusted-new-folder`, `trust-not-answered`, `choice-not-pressed` | a start-up question Lillignode did or did not answer |
| `first-message-sent`, `first-message-not-sent` | a new project's first message |
| `no-crew-tools` | an agent runs without the crew's tools |
| `bot-news` | something about a bot, in the words with it |

### Bots

<!-- names: keys src/page.rs fn bots_json + keys src/page.rs fn bot_json -->

| `bots` | What it is |
| --- | --- |
| `all`, `kinds` | one entry a bot, and the kinds that can be added |
| `name`, `starts` | in `kinds`: a kind's name, and the command Lillignode starts it with, or empty |
| `id`, `name`, `label`, `kind` | a bot's number as text, its name, how agents name it, and its kind |
| `folder_path`, `folder_shown` | its project's folder, in full and as shown |
| `under` | the bot whose connection it came through, or null |
| `stand`, `words` | how it stands: `listening`, `has-job`, `job-waits` or `away`, and that in words |
| `starts`, `trouble` | whether Lillignode starts it itself, and what went wrong the last time, or null |
| `connected`, `seen` | when its program last opened its connection, and when it last asked for work, or null |
| `jobs` | what waits on it: `id`, `words`, `from` whom (null: the user), `at`, and when it was `given`, or null |
| `reports` | what it handed in: `id`, the `job` it is for, `words`, `at`, whether it `failed`, and whether the user `pasted` it |
| `from`, `at`, `given`, `job`, `failed`, `pasted` | as in the two rows above |

### A screen

History is sent on a stream only when it changed, and at most once a second. Between, `history` is null and `history_n` names the last one sent.

<!-- names: keys src/page.rs fn screen_json + keys src/page.rs fn run_json -->

| Field | What it is |
| --- | --- |
| `key`, `rows`, `cols` | whose screen, and its size |
| `lines` | one list of runs a row |
| `cursor` | `[row, column]`, or null when it is hidden |
| `scrolled_back` | how far back the window is scrolled |
| `history`, `history_n` | the rows that scrolled off, and their number |
| `t` | a run's text |
| `fg`, `bg` | its colours: a number from the 256, `[r, g, b]`, or left out for the terminal's own |
| `b`, `d`, `i`, `u`, `v` | 1 when bold, dim, italic, underlined or inverse; left out when not |

### Kinds

<!-- names: keys src/abilities.rs fn to_json -->

| Field | What it is |
| --- | --- |
| `name`, `command`, `vendor`, `shape` | the kind's name, its command, who makes it, and the sign to draw |
| `login`, `banner`, `questions` | whether it can be signed in from the page, whether its banner is read, and whether its questions can be answered from the page |
| `makes_skills` | whether the hub can make a skill for it |
| `skill_mark` | what goes before a skill's name to call it at the start of a message, or null |
| `model` | what can be done about its model: the next rows |
| `at_start`, `live`, `resumes` | whether a model can be given at the start, changed while it runs, and whether the conversation continues after a change |
| `names`, `shown`, `listed` | the models to offer, names to show for them, and whether the program itself gave the list |
| `read_from` | where the model in use is read |
| `windows`, `tokens` | where plan limits and tokens are read, or null |
| `inventory`, `id` | what the hub lists for it: each list's `id` and the program's own `command` for it |

### The lead's steps

A lead can list its steps before it starts. The page shows them as the plan. The list starts nothing and waits for nothing.

<!-- names: keys src/page.rs fn plan_json -->

| Field | What it is |
| --- | --- |
| `folder_path`, `by`, `at` | the project, the lead that wrote the list, and when it was first written |
| `job`, `title` | the job's number in its project, and what the lead called it, or null |
| `state` | a job: `open`, `finished` when every step is done and each of its `lines` holds, or `closed` when the user closed it. A step: `open`, `done`, or `dropped` when the lead left it out of a later list |
| `steps`, `words` | the steps in order, and what each says |
| `handed`, `card`, `to` | the hand-offs that name the step, and the agent each is for |
| `done`, `record` | whether that agent has finished it, and the card of the record that says so. On a step, `record` is the lead's own |
| `pick`, `agent`, `because`, `work` | who is picked for a step, or null: the agent's label, why, and the kind of work. `yours` when the user chose, and then `because` is empty |
| `prompt`, `may_rule` | what to give a tool of the user's own, when they do the step with one (`agent` is then null), and whether their choice can be kept as a rule |
| `lines`, `yours`, `holds` | how the user will know the job worked, a line each with its `words`: whether only the user can check it, and whether it holds |
| `how`, `seen` | how a line was checked (`used it`, `a test passed`, `read it only`, `could not check` or `failed`) and what was seen, with `by` and `at`; null before it is. `by` is null for the user |
| `drafts`, `draft`, `files` | the drafts whose work is not in the project yet: its number, its files, `by` the agent, and `state`: `open`, `stopped` (it waits for the user), or `joining` (the agent puts both changes together) |
| `clash`, `changed_by` | on a draft that stopped: the files that changed in the project meanwhile, and the agent whose draft did that, or null where something wrote to them itself |
| `look` | the job's second look: the next rows |

<!-- names: keys src/page.rs fn look_json -->

| `look` | What it is |
| --- | --- |
| `far` | `off`, `to-come`, `nobody` (each agent there did some of the work), `with` (an agent is looking), `fixing`, `yours` (two looks in a row found something) or `passed` |
| `by` | the agent that looks or looked last, or null |
| `faults`, `what`, `shown`, `remarks` | what the last look that answered found: each fault with what shows it, and its remarks |

### Background sessions

<!-- names: keys src/page.rs fn background_json -->

| Field | What it is |
| --- | --- |
| `read_at`, `unknown` | when the list was read, and why it is not known |
| `sessions` | one entry a session |
| `id`, `title`, `folder` | which one, and where |
| `state`, `words`, `why` | its status, that as a sentence, and why it is not known |

### The hub

<!-- names: keys src/hub.rs fn to_json + keys src/hub.rs fn plan_json -->

| Field | What it is |
| --- | --- |
| `read_at` | when it was read |
| `plans`, `vendor`, `kind_name`, `known`, `why` | one entry a plan; when `known` is false, `why` says why |
| `windows`, `name`, `used_percent`, `left_percent`, `resets_at` | each limit's name, how much is used and left, and when it resets |
| `as_of`, `read_from`, `tier` | when and where that was read, and the plan's name |
| `projects`, `folder`, `agents`, `agent` | each project's agents, by key |
| `tokens`, `dollars` | what an agent used; null with a `why` when it is not known |
| `inventories`, `sections` | what each agent has, a list at a time |
| `id`, `title`, `problem`, `state`, `count`, `items` | a list: its name, why it could not be read, and its entries |
| `none_of_its_own`, `kept_unread` | that it has only shared entries, or that a file was left unread on purpose |
| `whose`, `what`, `tag`, `waits_for_trust`, `off` | an entry: whose it is, what it is, a tag, and whether it waits for trust or is off |

## Hand-offs and the Board

A hand-off is words one agent proposes for another. Nothing is typed until the user says so.

<!-- names: keys src/page.rs fn handoff_json -->

| Field | What it is |
| --- | --- |
| `id`, `check` | the card, and what an approval must send back so that only what was shown is approved |
| `from`, `to`, `to_label` | who proposed it, and for whom |
| `words` | exactly what would be typed |
| `state`, `why` | where it stands (next table), and why it was not sent |
| `made_at`, `sent_at`, `sent_to` | when it was made and sent, and to whom |
| `waiting_for` | why an approved one has not gone yet |
| `asks` | what in its words waits for the person, such as "it asks to spend money", or null |
| `checklist` | its words as parts, when it was given as parts |
| `extra`, `answer` | what a card for the user carries besides words (`options`, `finished` or `start`), and what the user answered |
| `openable` | whether the finished work's file can be opened |
| `tied` | whether Lillignode knows which agent sent it, and so can give words back to it |
| `rule`, `before` | on a card with options whose answer can be kept as a rule: the answer the user gave the same question last time, or null. `rule` is null where it cannot be kept |

<!-- names: says src/handoff.rs fn slug -->

| Hand-off state | What it is |
| --- | --- |
| `waiting` | it waits for the user |
| `held` | approved, not typed yet, and can still be undone |
| `sending`, `sent`, `not-sent` | on its way, typed, or not typed with a `why` |
| `dismissed` | the user put it away |

The Board (`GET board`) answers `{board, adapter, acting_off}`; the two tables are `board` and `adapter`.

<!-- names: keys src/board.rs fn to_json -->

| Field | What it is |
| --- | --- |
| `decide`, `yours`, `know` | the three lists of cards |
| `id`, `kind`, `tier`, `status`, `title`, `recommendation`, `raised_by` | a card; `tier` is `now` or `next` |
| `created_at`, `due_at`, `due_whole_day` | its times |
| `sent`, `action`, `at` | what was done to it, and when |
| `actions`, `hub_only` | what may be done to it, and whether it can be acted on only where it came from |
| `empty`, `no_file`, `not_read`, `problem` | nothing on it, no Board file, cards that could not be read, and why the file could not be |

<!-- names: keys src/adapter.rs fn to_json -->

| Field | What it is |
| --- | --- |
| `name`, `running`, `stopped`, `problem` | the program that fills the Board, whether it runs, and what went wrong |
| `board_quiet_secs`, `now` | seconds since it last sent the Board, and the time now |
| `actions`, `card`, `title`, `action`, `state`, `words` | what became of each action sent to it; `state` is `held`, `sent`, `taken`, `refused`, `unsure`, `late` or `not-sent` |
| `reporting`, `agent`, `line`, `at` | agents that report through it |
| `unknown_lines` | how many of its lines could not be read |

## Teams, tokens and set-up

<!-- names: keys src/page.rs fn answer -->

| Field | What it is |
| --- | --- |
| `teams`, `name`, `shown`, `lead`, `first_message` | a saved team; `shown` goes back with a start, so that only the team shown is started |
| `agents`, `label`, `runs`, `folder`, `folder_path` | in a team, each agent; outside it, each program Lillignode knows, with the next row |
| `model`, `helper_of`, `instructions` | in a team, the model its options name, the agent it helps, by name, and what it is told first, or null |
| `found`, `sign_in`, `plan`, `signing_in`, `own_screen`, `what`, `install`, `docs` | whether the program is installed, how it is signed in and on what plan, where a sign-in from here stands, whether it signs in on its own screen only, and how to get it |
| `problem` | why the teams could not be read |
| `starting`, `turning_off`, `signing_in`, `phone` | a token when that may be done from here, or null |
| `connector`, `connector_tools`, `tell_sender`, `untied` | whether agents have the crew's tools, which, whether a sender hears back, and why messages are not tied to agents |
| `projects`, `projects_folder`, `trust_new_folders`, `browse` | the projects known, each with its `folder` as shown, its `folder_path` in full and the `name` the user gave it, or null, where new ones go, whether their folders are trusted, and whether a folder can be picked in the system's own dialog |
| `about` | whether About is offered |
| `board`, `adapter`, `acting_off` | on `GET board`: the Board, its program, and why no card can be acted on |
| `order` | on `GET tabs`: the hub's tabs in order |
| `do`, `id` | how opening a skill is passed on; not in an answer |

<!-- names: says src/sign_in.rs fn word -->

| Sign-in | What it is |
| --- | --- |
| `idle`, `starting`, `waiting` | not begun, starting, or waiting for the user in the browser |
| `signed-in`, `not-finished`, `unsaid`, `cancelled`, `timed-out` | how it ended; `unsaid` is that the program did not say |

<!-- names: says src/setup.rs fn picture -->

| Set-up step | What it is |
| --- | --- |
| `running`, `finished`, `failed`, `stopped` | where one command stands |

<!-- names: keys src/agent_settings.rs fn shown -->

| Settings field | What it is |
| --- | --- |
| `folder`, `folder_path`, `home_start` | the project, and whether it is the user's home folder |
| `agents`, `agent`, `read_from`, `kit`, `problem`, `notes`, `files` | each agent, where its servers were read, and what went wrong |
| `servers`, `name`, `scope`, `state`, `program`, `clash` | each tool server; `clash` is that one is already named lillignode |

<!-- names: keys src/mods.rs fn list -->

| Mods field | What it is |
| --- | --- |
| `box`, `folder`, `mods` | the word mods' frames are read under, where the mods are kept, and each one |
| `windows` | whether Lillignode runs on Windows, for which of a step's lines to show |
| `id`, `draft`, `name`, `about`, `version`, `by` | a mod: its folder's name, after `drafts/` for a draft, and what it says of itself |
| `pane`, `look`, `layout` | whether it has a pane, and the look and the layout it asks for |
| `wants`, `new` | what it wants to do, and what of that was not allowed yet, as `read agents`, `ask open` or `feed desk-*` |
| `settings`, `options`, `chosen` | what there is to choose about it, each with the options from its `mod.json`, and the one chosen |
| `guide` | whether it has a guide |
| `connect` | the services to connect for it, each with the steps from its `mod.json` |
| `on`, `waits` | whether it runs, and whether it is off until what is new in it was allowed |
| `check`, `problem` | its files as they are now, to send back when turning it on, and why it cannot be used |

<!-- names: keys src/feeds.rs fn read + fields src/feeds.rs struct Feed -->

| Feeds field | What it is |
| --- | --- |
| `folder`, `feeds` | where feeds are saved, and each one that a mod that is on was allowed, by name |
| `from`, `at`, `made_up`, `data` | where its numbers come from, when they were read there in milliseconds, whether they are made up, and the numbers |
| `problem` | why a feed is from before or has no numbers, in its writer's words or Lillignode's; beside `feeds`, that some were left out |

<!-- names: keys src/stage.rs fn open + keys src/stage.rs fn listed -->

| Shown field | What it is |
| --- | --- |
| `at` | the word the files of that folder are read under |
| `files`, `path`, `size`, `changed` | each file there: its path in the folder, its size, and when it was changed, in milliseconds |
| `problem` | that some files were left out |

These are in `shown`: the pages that the mods that are on may show, as `{folder: {name: {…}}}`, with each open agent's folder and the name from `shows` in the mod's `mod.json`.

With them comes `kept`: for each mod that is on and was allowed to keep something, by its `id`, `{"of": {folder: {"n", "value"}}}`, or `{"problem"}` when it could not be read.

<!-- names: keys src/vault.rs fn documents + keys src/vault.rs fn about -->

| Notes field | What it is |
| --- | --- |
| `files`, `path`, `changed` | each Markdown file of a project, the one changed last first: its path in the project, and when it was changed, in milliseconds |
| `problem` | that some files were left out |
| `knows` | whether Obsidian opens the folder: `yes`, `not-yet`, `no-obsidian` where it was not found, or `unsure` where its list could not be read |
| `plugins` | whether the folder brings plugins for Obsidian |

The first two rows are in `documents` and the last two in `obsidian`, each by the folder of an open agent, while a mod that is on was allowed them.

<!-- names: words src/mods.rs fn act -->

| `mod` action | What it is |
| --- | --- |
| `on`, `off` | turn the mod `id` on, as `check` says it was read, or off |
| `store` | keep `value` for the mod `id` and one `project`, a folder; `n` is the count that came with what it takes the place of, and an older one is refused |
| `choose` | keep `option` as what was chosen for the `setting` of the mod `id` |
| `make`, `keep` | start a draft named `id`, and keep a draft as a mod |
| `remove` | move a mod aside |
| `problem` | write `words` beside a draft, for the agent that writes it |
| `shelf`, `get` | read the list of mods to get, and get the mod `id` |
| `bring` | copy one fixed version of a public repository (`repo`, `commit`) into the `project`, once the person has said yes |
| `obsidian` | open the `project`, or the note at `file` in it, in the person's Obsidian, or with `vaults` show Obsidian's list of them. Where there is something to do first, nothing is opened, and `needs` says `add` or `get`, with the `folder` |

<!-- names: keys src/agent_settings.rs fn about -->

| About field | What it is |
| --- | --- |
| `servers`, `servers_from`, `servers_problem`, `name`, `scope`, `state`, `program` | its tool servers, where they were read, and why they could not be |
| `plugins`, `skills`, `hooks`, `tasks` | what else it has, by name; a skill also has `call`, what follows its program's mark to call it |
| `files`, `group`, `whose`, `path`, `check` | the files it reads; `check` goes back to open one |

<!-- names: keys src/skill_files.rs fn plan_json -->

| Copying a skill | What it is |
| --- | --- |
| `to_kind`, `path`, `tag`, `files` | for which agent, where it goes, and what is copied |
| `asks`, `taken`, `reads_it`, `takes_effect` | what the user must agree to first, whether the name is taken, whether that agent already reads it, and when it takes effect |

## A phone

With `page_phone` on, a phone reaches this page through Tailscale and a door of Lillignode's own that asks for a PIN. The phone gets the same page and the same data. It may send `send`, `act`, `start`, `project`, `project-page`, `project-file`, `handoff`, `seat`, `skill`, `attach`, `tabs`, `mod`, `setup`, `folders` and `alerts`; everything else, and `GET phone`, is refused there and is done at the computer.

<!-- names: keys src/phone_setup.rs fn picture -->

| Phone field | What it is |
| --- | --- |
| `step` | the step it stands at (next table) |
| `on`, `visits`, `shut_for` | whether phones are let in, how many visits are open, and for how many minutes no new one is let in after five wrong PINs |
| `system`, `install` | this computer's system, and Tailscale's own install line where there is one |
| `denied`, `allow` | whether Tailscale takes orders only from an administrator, and the line that changes it |
| `name`, `address`, `other_port` | this computer's name in Tailscale, the address for the phone, and whether it is not the usual one because that was in use |
| `signing_in`, `sign_in_at`, `approve_at`, `consent_at` | whether a sign-in is going on, and Tailscale's own pages: for it, for approving this computer, and for allowing the secure address |
| `alerts`, `alert_problem` | how many phones get alerts, and why the last alert did not go |
| `phone` | whether a phone is on the same Tailscale account; null when Tailscale does not say |
| `app_code`, `open_code` | codes for a phone's camera, each `{size, path}`: Tailscale in the App Store, and the address |
| `problem` | what went wrong, in words, or null |

<!-- names: says src/phone_setup.rs fn picture -->

| Step | What it is |
| --- | --- |
| `get`, `open` | Tailscale is not installed, or does not answer |
| `sign-in`, `connect`, `approve` | not signed in, signed in but off, or waiting for its admin |
| `name`, `pin` | the name to agree to, then the PIN to pick |
| `opening`, `secure`, `phone` | asking for the secure address, waiting for the user to allow it, or ready for the phone |

## The page: sending

Each is a POST of JSON with the page's own Origin and the token named above. An unknown field is refused. Most answer `{outcome, words}`: `sent`, `ask` (say `words`, then send again with `agreed`), or `refused`.

<!-- names: posts src/page.rs fn answer -->

| Address | What it is |
| --- | --- |
| `send` | type into an agent, answer its question, start it again, or change its model |
| `attach` | keep a file added to a message; the answer has its `path` too, for the message |
| `handoff` | act on a hand-off or a crew |
| `act` | act on a Board card |
| `start`, `project`, `folder` | start a team, agents or a project; check a new project's name; open the folder dialog |
| `folders` | the folders in one, for a phone, which cannot see that dialog |
| `project-page`, `project-file` | read or change one project's name and instructions, and read which files it has; copy one file into its folder |
| `seat` | change one agent: its name, its instructions, its crew's lead, or taking it out; the same body as `handoff` |
| `setup`, `signin` | install or sign in an agent, with the program's own commands |
| `skill`, `tabs` | work on a skill; keep the order of the tabs |
| `phone` | one step of setting a phone up, or ending its visits; answers what `GET phone` does, or a refusal in words |
| `alerts` | what a phone asks about alerts to itself; answers `key`, which its browser asks Apple for an address with, and `on`, or a refusal in words |
| `off` | turn Lillignode off |
| `mod` | turn a mod on or off, start a draft, or get one |

<!-- names: fields src/page.rs struct SendBody -->

| `send` | What it is |
| --- | --- |
| `token`, `run`, `agent` | the `typing` token, the state's `run`, and the agent's key |
| `text`, `agreed` | what to type, and whether the user agreed to what was asked |
| `by_mod` | whether a mod sends it: the words then do not count as the person's own, for the project's goal or for how long agents may talk |
| `enter`, `keys` | press Enter alone, or one named key |
| `answer`, `check` | the choice pressed on its question, and the question's own check |
| `again`, `next_model`, `switch_model` | start it again, keep a model for next time, or start it again now on a model |

<!-- names: fields src/page.rs struct AttachBody -->

| `attach` | What it is |
| --- | --- |
| `token`, `name`, `bytes` | the `typing` token, the file's name, and what is in it as base64, 10 MB at most |

<!-- names: words src/app.rs fn handed_from_page + words src/engine.rs fn handoff_act -->

| `handoff` and `seat` action | What it is |
| --- | --- |
| `propose` | make a hand-off |
| `approve`, `dismiss`, `revise`, `hold`, `undo` | what to do with one |
| `choose`, `accept`, `send-back`, `tell` | answer a card for the user: an option, finished work, or words back |
| `approve-all`, `start-one`, `not-now` | answer an ask to start agents |
| `choose-rule` | answer as `choose` does, and keep the answer as a rule of the project |
| `job-close` | close a job on the plan: `to` is its project's folder as shown, `id` its number. Its open steps are dropped |
| `pick`, `pick-rule` | who does a step nobody has yet: `to` and `id` as for `job-close`, `choice` its place in the job, from 0, `words` the agent's label, or empty for a tool of the user's own; and that choice kept as a rule. `check` is the step's words: the press is refused where the plan has changed since |
| `pick-answer` | what the user's own tool answered, in `words`, and `check` as for `pick`: the step is done and the lead is given it |
| `look-on`, `look-off`, `look-more` | a job is to have a second look, is taken without one, or is put right once more after two that found something: `to` and `id` as for `job-close` |
| `draft-in`, `draft-use`, `draft-both`, `draft-drop` | a draft is moved in, one that had stopped is moved in as it is, its agent puts both changes together, or it is dropped: `to` and `id` as for `job-close`, `choice` the draft's number |
| `line-holds`, `line-open` | the user's word on a job's line: `to` and `id` as for `job-close`, `choice` the line, from 0 |
| `rename`, `instructions`, `lead`, `open` | an agent's name, its standing instructions, its crew's lead, and opening finished work |
| `remove-ask`, `remove`, `stop` | ask what taking an agent out would do, do it, or stop it |
| `crew-pause`, `crew-resume`, `keep-going` | pause and resume a project's messages, or let them go on past a bound |
| `bot-add` | a bot joins a project: `to` is the project's folder, `from` the bot's kind, `words` its name |
| `bot-connect` | the `command` and `arguments` that connect the bot `id`, as JSON in the answer's words |
| `bot-job` | a job for the bot `id`, in `words` |
| `bot-copied`, `bot-drop` | the user carried the bot's job `check` over by hand, or takes it back |
| `bot-answer` | what the bot `id` answered, in `words`, for its first job |
| `bot-remove` | take the bot `id` out of its project, with its jobs |
| `crew-ask`, `crew-pass` | have each of a project's hand-offs wait for the user, or go at once within the bounds |

<!-- names: fields src/page.rs struct HandoffBody -->

| `handoff`, `seat` | What it is |
| --- | --- |
| `token`, `action` | the hand-offs' token, and a word from the table above |
| `id`, `check` | the card, and its `check` |
| `to`, `from`, `words`, `choice` | for whom, from whom, the words, and which option, from 0 |

<!-- names: words src/board.rs impl Action -->

| `act` action | What it is |
| --- | --- |
| `approve`, `revise`, `hold`, `done`, `got-it` | only one the card's `actions` lists |

<!-- names: fields src/page.rs struct ActBody -->

| `act` | What it is |
| --- | --- |
| `token`, `card`, `action` | the `acting` token, the card's id and a word from the table above |
| `note`, `undo` | the user's note, and taking the last action back within ten seconds |
| `title`, `recommendation` | as shown, so that a card changed since is not acted on |

<!-- names: fields src/page.rs struct StartBody + fields src/page.rs struct MemberBody -->

| `start` | What it is |
| --- | --- |
| `token`, `run` | the `starting` token and the state's `run` |
| `name`, `shown` | a saved team, as shown |
| `folder`, `members`, `kind`, `model` | a folder and the agents to start there |
| `saved` | in a member, which agent of the saved team `name` it is, counted from 0: it starts with the options, instructions and helper link saved there |
| `beside`, `helper`, `instructions`, `join` | the agent to start beside, whether as its helper, what that one agent is told first, and whether to join the crew there |
| `duet` | in a member: start this Claude Code agent under its name with its Remote Control on, so that Duet finds it |
| `create`, `project`, `first_message` | make a new project, and what to say to its lead |
| `setup`, `projects_folder`, `trust_new_folders` | save as a team; where new projects go; whether to trust their folders |

<!-- names: fields src/page.rs struct SetupAsk -->

| `setup` in a `start` | What it is |
| --- | --- |
| `action` | `save`, `remove` or `update` |
| `name`, `new_name`, `keep` | the team, its new name, and the agents to keep |
| `lead`, `first_message` | its lead, and whether to keep the first message |

<!-- names: fields src/page.rs struct SetupBody -->

| `setup`, `signin` | What it is |
| --- | --- |
| `token`, `agent`, `action` | the token, the program's name, and a word from the next table or the sign-in's |

<!-- names: words src/setup.rs fn handle -->

| `setup` action | What it is |
| --- | --- |
| `status`, `run`, `stop`, `check` | where it stands, run the next step, stop it, or look for the program again |

<!-- names: fields src/page.rs struct PhoneBody -->

| `phone`, `alerts` | What it is |
| --- | --- |
| `token`, `action`, `value` | the token, a word from the next table, and the name or PIN it needs |

<!-- names: words src/phone_setup.rs fn handle -->

| `phone` action | What it is |
| --- | --- |
| `status`, `check` | where it stands; look for Tailscale again |
| `sign-in`, `name` | sign this computer in to Tailscale, or turn it on; agree to its name, or give another |
| `turn-on`, `turn-off`, `end-visits` | let phones in with this PIN (a new one ends every visit), close the way in, or only end the visits; each ends alerts too |
| `end-alerts` | send no phone an alert until it asks again |

The actions of `alerts` are `look` and `off`, with the phone's own address at Apple as `value`, and `on`, with all that its browser was given.

<!-- names: fields src/page.rs struct ProjectBody + fields src/page.rs struct FolderBody + fields src/page.rs struct OffBody + fields src/page.rs struct Tabs -->

| `project`, `folder`, `off`, `tabs` | What it is |
| --- | --- |
| `token` | the token for that command |
| `name` | `project`: the name typed |
| `from` | `folder`: where the dialog opens. `folders`: the folder to look in; the home folder when empty, and the nearest one above it when it is not there |
| `run` | `off`: the state's `run` |
| `order` | `tabs`: the tabs in their new order |

<!-- names: keys src/page.rs fn take_folders_asked -->

| `folders` answers | What it is |
| --- | --- |
| `folder`, `up` | the folder looked in, and the one it is in, or null |
| `folders`, `name`, `path`, `more` | the folders in it, each with its name and full path; `more` counts those left out of a long list. Hidden ones are not listed |
| `problem` | why it could not be read, in words |

<!-- names: fields src/page.rs struct ProjectPageBody + fields src/page.rs struct ProjectFileBody -->

| `project-page`, `project-file` | What it is |
| --- | --- |
| `token` | the state's `typing` |
| `folder` | the project's folder in full; one Lillignode does not know is refused |
| `action` | `project-page`: `open` to read it, `save` to keep `name`, `goal` and `instructions`, `team` to keep the team size, `care` to keep how thorough its jobs are done, `note` to change or remove a note, `rule-remove` to take a rule away |
| `name`, `instructions` | `project-page`: what to call it, and what each of its agents is told when it starts a new conversation; left empty, there is none. `project-file`: the file's `name` |
| `goal` | `project-page`: what the project is for, told to its agents. Left out, it stays as it is; left empty, the user's next message becomes it |
| `care` | `care`: `light`, `normal` or `thorough` |
| `team` | `team`: how many agents may be running, the lead and helpers counted, for the lead to start another without a card, 2 to 12. Left out, each start is a card |
| `was`, `words` | `note`: the note as it stands, and what it is to say. Left empty, it is removed |
| `rule` | `rule-remove`: the rule's number |
| `bytes` | `project-file`: what is in the file, as base64. A file of that name already there is left as it is and the answer is `refused` |

<!-- names: keys src/page.rs fn take_project -->

| Answer | What it is |
| --- | --- |
| `name`, `goal`, `instructions` | on `open`: what the user gave, or null. A goal not written on the page is the user's first message to the project |
| `files`, `is_folder`, `more` | what is in the folder's top level, each with its `name`; `more` counts those left out of a long list |
| `problem` | why the folder could not be read, or null |
| `care` | how thorough its jobs are done: `light`, `normal` or `thorough` |
| `team_size`, `team_sizes` | the team size, or null, and those that can be picked, or null while the page may not start agents |
| `notes`, `words`, `from`, `at`, `job` | the project's notes, each with who wrote it (`you` for the user), when, and which job it came from; null where that is not known |
| `rules`, `rule`, `question`, `about`, `answer` | the answers the user kept, each with its number, and what the card said under its question, or an empty text |
| `used`, `uses`, `by`, `on`, `idle` | how often a rule answered in the user's place, the last times with who asked and for which job, and whether it has gone a month without use |
| `notes_problem` | why the notes could not be read, or null |
| `outcome`, `words` | on every other action: whether it was kept |

<!-- names: words src/skill_files.rs fn answer -->

| `skill`, in `do` | What it is |
| --- | --- |
| `open`, `save`, `undo` | read a skill, write it, or take a write back |
| `targets`, `copy` | where it can be copied, and copy it |
| `make_plan`, `make` | show what a new skill would be, and make it |
| `switch_plan`, `switch` | show what turning it on or off would change, and do it |

<!-- names: asks src/skill_files.rs fn answer -->

| `skill` | What it is |
| --- | --- |
| `do`, `id` | what to do, to which |
| `was`, `text`, `receipt` | the text as it was shown, the new text, and what an undo names |
| `to`, `everywhere`, `name_as`, `agreed` | for which agent, in every project, under what name, and the user's yes |
| `name`, `says`, `on` | a new skill's name and words, and on or off |

## The window's door

Lillignode's window attaches to its background host over a named pipe or a socket, one JSON object a line. `host.json`, in the workspace folder, says where. It holds a key, so it is private to the user, and an add-on must not read it.

<!-- names: keys src/host.rs fn write -->

| `host.json` | What it is |
| --- | --- |
| `version`, `door`, `key`, `pid` | the door's version, its address, the key to attach with, and the host's process |

<!-- names: keys src/remote.rs fn connect + keys src/remote.rs fn start + keys src/remote.rs fn send + keys src/remote.rs fn resize + keys src/remote.rs fn close + keys src/remote.rs fn ticket + keys src/remote.rs fn prove -->

| The window sends | What it is |
| --- | --- |
| `hello`, `key` | first: its version and the key |
| `ticket`, `seat`, `command`, `folder` | ask for the pass that ties an agent's tools to it |
| `start`, `seat`, `command`, `args`, `folder`, `env`, `rows`, `cols` | start an agent, or take back one that still runs; `env` is the variables set for it alone |
| `prove`, `seat`, `id`, `text`, `proof` | ask whether a proposal came from that agent |
| `send`, `b` | bytes to an agent, base64 |
| `resize`, `rows`, `cols` | an agent's new size |
| `close` | end an agent |
| `host_gone` | the window's own note that the host went; not sent |

<!-- names: asks src/host.rs fn handle + asks src/host.rs fn let_in + asks src/host.rs fn serve -->

| The host reads | What it is |
| --- | --- |
| `hello`, `key` | the first line, or the window is let go |
| `start`, `seat`, `command`, `args`, `folder`, `env`, `rows`, `cols` | as above |
| `ticket`, `prove`, `id`, `text`, `proof` | as above |
| `send`, `b`, `resize`, `close` | as above |
| `renamed`, `to` | an agent's old name and its new one, so that its tools keep their seat |
| `stop` | end every agent and the host |

<!-- names: keys src/host.rs fn serve + keys src/host.rs fn handle + keys src/host.rs fn let_in -->

| The host sends | What it is |
| --- | --- |
| `welcome`, `running`, `env`, `ties`, `ties_why` | the answer to `hello`: its version, how many agents run, whether it takes `env` at a start, whether agents can be tied, and why not |
| `busy` | another window is attached |
| `ticket`, `pipe`, `is`, `mark`, `asks`, `no` | the pass: its pipe and value, the agent's mark, whether it still must be claimed, and why there is none |
| `started`, `id`, `back`, `args` | an agent runs: its number, whether it ran already, and with what |
| `refused`, `kind`, `why` | it did not start, and why |
| `proven` | the answer to `prove`: a `mark`, or none with a `why` |
| `out`, `b` | bytes from an agent, base64 |
| `exited`, `code` | an agent ended |
| `refused_key` | an agent's tools gave a wrong pass; `asked_key` is sent the same way when one asks |

<!-- names: asks src/remote.rs fn connect + asks src/remote.rs fn start + asks src/remote.rs fn ticket + asks src/remote.rs fn prove -->

| The window reads | What it is |
| --- | --- |
| `welcome`, `busy`, `running`, `env`, `ties`, `ties_why` | the answer to `hello` |
| `started`, `id`, `back`, `args`, `mark` | the answer to `start` |
| `refused`, `why`, `kind` | why it did not start |
| `pipe`, `is`, `asks`, `no` | the answer to `ticket` |
| `out`, `b`, `exited`, `code` | as above |
| `refused_key`, `asked_key`, `seat` | which agent's tools gave a wrong pass, or asked for one |
| `host_gone` | as above |

## The connector

The connector gives an agent ten tools over MCP (JSON-RPC, a line at a time, on standard input and output). It types into no agent and starts none itself: `list_crew` and `read_plan` read, `lay_out_steps` shows the lead's steps as a job on the plan, `add_note` keeps a note, `second_look` answers a look Lillignode asked for, `open_draft` and `hand_in_draft` copy files of the project and move them back, and each other tool asks Lillignode, which puts a card in front of the user unless the project's settings let it go at once.

<!-- names: args src/connector.rs fn tools -->

| Tool or argument | What it is |
| --- | --- |
| `list_crew` | the crew, with each agent's status as its own program reported it |
| `propose_hand_off`, `to`, `do`, `dont`, `done_when`, `report`, `words` | words for another agent, as four parts or whole |
| `raise_card`, `kind`, `title`, `words`, `recommendation` | a card for the user |
| `options`, `recommended`, `wait` | its choices, which one is recommended (from 0), and whether to wait for the answer |
| `finished`, `asked`, `why`, `changed`, `before`, `after`, `checked`, `path`, `waits` | finished work, and whether the user must accept it |
| `propose_agents`, `agents`, `model`, `why` | ask for more agents. From the lead, and within the team size the user set, they start at once |
| `read_plan` | the project's goal, the user's rules, its open jobs with their steps and lines, and its notes |
| `add_note`, `note` | one line of at most 300 characters for whoever works in the project next |
| `lay_out_steps`, `steps`, `title` | the lead's steps for one job, 2 to 12, each one line of at most 120 characters, and what the job is called |
| `job` | in `lay_out_steps`: the job the list is a newer one for; left out, it is a new job. Beside `step`: which job the step is in |
| `picks`, `agent`, `work`, `of` | who does each step, the kind of work, why, and the earlier step the reason is about |
| `goes_out` | the result will be sent, published or spent on, so even a small job gets a second look |
| `second_look`, `faults`, `what`, `shown`, `remarks` | what an agent that was asked to look at a job found: each fault with what shows it, and what is sent back to nobody |
| `open_draft`, `files`, `job` | copies of files to work on, 1 to 50 paths inside the project, for a job in the plan |
| `hand_in_draft`, `draft` | that draft moved into the project, by its number: all of it, or nothing where a file changed there and the two changes cannot be put together |
| `known_by`, `line`, `check` | how the user will know the job worked, 1 to 5 lines, each for an `agent` or a `person` to check |
| `lines`, `how`, `seen` | on finished work: the lines that were checked, by their numbers, how, and what was seen |
| `rules` | on finished work: the numbers of the user's rules it went by |
| `step` | on a hand-off or finished work: the number of the lead's step it is for |

<!-- names: asks src/connector.rs fn answer + asks src/connector.rs fn protocol -->

| The connector reads | What it is |
| --- | --- |
| `id`, `method`, `params` | a request |
| `protocolVersion` | in `initialize` |
| `name`, `arguments` | in `tools/call` |

<!-- names: keys src/connector.rs fn crew_text_with -->

| `crew.json` | What it is |
| --- | --- |
| `version`, `handoffs`, `cards_waiting` | its version, whether hand-offs are on, and how many cards wait |
| `agents`, `label`, `kind`, `words`, `lead`, `reported_at_s` | each agent, its status, and when it reported, in seconds |
| `project`, `helper_of`, `does`, `crew_talk`, `goals` | with crew talk on: each agent's project and parent, how a helper's instructions begin, and each project's goal |
| `bot` | true on a bot's row; `words` then says how it stands |
| `was`, `folder` | what an agent was called before in this run, and the folder it works in |

<!-- names: keys src/handoff.rs fn propose_with -->

| A proposal's file | What it is |
| --- | --- |
| `version`, `to`, `from`, `words`, `extra` | what the tool was given; `extra` is `options`, `finished`, `start`, `step`, `steps` or `note`, a step or steps with their `job` and `title` |
| `seat_proof` | proof of which agent made it; never the agent's key |

Lillignode answers a list of steps, a note, or an ask to start agents in a file beside the proposals, `{said}` or `{refused}`, which the connector reads and takes away.

## The Board's program

The program that `board_adapter` names writes JSON lines, and Lillignode writes each action back.

<!-- names: asks src/adapter.rs fn heard + asks src/adapter.rs fn answer_of -->

| Lillignode reads | What it is |
| --- | --- |
| `hello`, `name` | its first line, and its name |
| `cards`, `problem` | the whole Board, or why it has none |
| `reporting`, `agent`, `line`, `at` | an agent that reports through it |
| `took`, `refused`, `unsure`, `why` | what became of an action, by the action's id |
