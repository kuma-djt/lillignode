# Lillignode

Lillignode runs several AI coding agents at once, in one terminal window and on a page in your browser. Each agent works in its own folder and has its own screen; a sidebar lists them all and says what each one is doing. Agents in the same project form a crew: they pass work to each other, within limits you set, and you see each step on the project's plan.

The name is said "Lilli-node": the g is silent, as in gnome.

![Lillignode's page with made-up agents: two projects and their agents on the left, two agents side by side, one with a hand-off waiting for a yes, and the plan on the right with what is done and what needs you](assets/page.jpg)

**Status: v0.6, rough.** Built and tested on Windows 11. A download is offered for macOS (Apple silicon and Intel): it passes its automated checks there, and one tester has run it by hand on a Mac. There is no Linux download. Expect sharp edges.

## What v0.6 does

- **The page and the crew are on.** With no settings file, Lillignode serves a page on this machine for your browser: your projects, each with its own agents and its plan, up to four agents side by side, and a box to type to each. Agents in a project hand work to each other and talk within limits. Each of these is a setting you can turn off. See [The page and the crew](#the-page-and-the-crew-on-by-default).
- **Sign in from the page.** Where an agent is not signed in, a button runs its own sign-in. Lillignode sees no password, key or code. See [New to coding agents](#new-to-coding-agents-the-guided-setup).
- **Make the page your own.** Move its panes by dragging, choose a look, or have an agent make a mod while you watch. See [Mods and looks](#mods-and-looks).
- **Use it from your phone or tablet.** Through Tailscale and a PIN, once you set it up. See [From your phone](#from-your-phone-you-set-it-up-page_phone-false-takes-the-button-away).
- **Your setup, on one page.** What is left on each plan, each agent's model, and its skills, hooks and tool servers. See [Your setup](#your-setup-the-hub).
- **Several agents in one window.** Claude Code, Codex, Grok Build, Pi, Antigravity, OpenCode, Copilot CLI, Qwen Code, Kimi Code, Muse Code or any other command-line agent. Each has its own folder and its own screen. One agent is in front and takes your typing; the sidebar lists the rest.
- **Hop between them.** Press the menu key (Ctrl+Q or F12), then Tab.
- **See what each one is doing.** The sidebar shows Starting, Working, Needs you, Done, Idle or Error, as the agent itself reports it. Claude Code and Codex CLI report; so can any other program (see [Status](#status)). When Lillignode cannot tell, it says Unknown. It never guesses at a status itself; a helper you name may offer a guess, shown as one (see [A helper's guess](#a-helpers-guess-off-unless-you-name-one)).
- **Two side by side, when you want.** Menu key, then `v`: the agent in front on the left, the next one beside it, each half the width. `v` again goes back to one. See [Two side by side](#two-side-by-side).
- **Come back to where you were.** Quit and start again: the same agents reopen in the same folders, and each of those but Muse Code continues its conversation where Lillignode can tell which it was. Any other agent is started again and begins a new one; Lillignode says which.
- **Read back what scrolled away.** The last 5,000 lines per agent, with Shift+PgUp.
- **Paste safely.** A multi-line paste reaches the agent as one paste, never as a string of Enter presses. Control characters are left out, and you are told when they were (in Windows Terminal the terminal removes them first, so you are not told: see Known limits). Where a paste has to be sent as typed keys, its tabs are sent as spaces.
- **Saved teams.** Save the agents open now under a name and start them again by it (menu key, then `t`), or from the page, which calls them setups.
- **How many tokens each Claude Code conversation has used.** Experimental. See [Cost](#cost-experimental).

## The look

Each agent in the sidebar has two lines: a gnome mark and its name, then its folder and its status. The mark is a copper hat `/\` over one sign, so the sidebar can be read at a glance and without colour:

| Sign | Status |
|---|---|
| `+` and `*`, turning about once a second | Working |
| `+` held still | Working, but the agent has drawn nothing at all for a minute or more ("Working, quiet 2 min"). Claude Code 2.1.325 redraws about once a second while it works, even during a long command, so with it this appears only if it stops drawing altogether |
| `!` | Needs you |
| `=` | Done |
| `z` | Idle |
| `x` | Error, or stopped with an error |
| `?` | Unknown |
| `.` | Starting |
| `-` | Exited |

The sidebar says the status in a word or two: "NEEDS YOU", "Unknown", "Error". Why (permission or a question, why status is unknown, the error's own words) is in the notice under the agent and in the status report (menu key, then `s`). When there are more agents than the sidebar has room for, it keeps the one in front in view and says how many are above and below; if one of those needs you, it names it on a yellow row.

**Yellow means Needs you and nothing else.** An agent waiting for you gets a yellow block in the sidebar, a count beside the name at the top, a notice naming it, and one bell. Copper marks the hats, the name at the top and the agent in front, which also has a `>` before its hat.

Lillignode works out how many colours your terminal shows and uses fewer where it has to. With 16 colours or none, the hats and the agent in front are bold instead of copper; the characters are the same at every depth. Lillignode never colours an agent's own screen.

The bottom line always starts with the menu keys. After them it says where your typing goes.

## Get it

### One line (Windows or Mac)

Windows, in PowerShell:

```powershell
irm https://lillignode.com/install.ps1 | iex
```

Mac, in Terminal:

```sh
curl -fsSL https://lillignode.com/install.sh | sh
```

Each script is short; read it first if you like ([install.ps1](scripts/install.ps1), [install.sh](scripts/install.sh); the addresses above serve these same files). It:

1. Downloads the latest release's archive for your system and its `.sha256` file from this repository's GitHub release.
2. Stops, and installs nothing, unless the archive's SHA-256 matches.
3. Puts Lillignode in a folder of your own, with no password and no admin prompt:
   - **Windows:** `%LOCALAPPDATA%\Lillignode`, and adds that folder to your own user PATH. Open a new terminal, then run `lillignode`.
   - **Mac:** `~/.lillignode`, with the `lillignode` command linked from `~/.local/bin`. Your PATH and shell settings are left alone; if `~/.local/bin` is not on your PATH, the script says how to run it.
4. Ends by saying what it put where, and the one line that removes it.

It does not touch any agent's settings, asks for no key and sends nothing about you. Removing it leaves your workspace and settings where they are (`lillignode --where` shows them). The Mac script stops on Linux and installs nothing. `LILLIGNODE_VERSION=0.5.0` installs that version instead of the latest.

Fetched this way, from a terminal, the program carries no downloaded-from-the-internet mark, so neither Windows SmartScreen nor macOS Gatekeeper is asked about it.

### The archive, by hand

1. From the [latest release](https://github.com/kuma-djt/lillignode/releases/latest), download the file for your system and its `.sha256`:
   - `lillignode-0.6.0-windows-x64.zip`
   - `lillignode-0.6.0-macos-arm64.tar.gz` (Apple silicon) or `lillignode-0.6.0-macos-x64.tar.gz` (Intel)
2. Check it: `Get-FileHash lillignode-0.6.0-windows-x64.zip` in PowerShell, or `shasum -a 256 -c lillignode-0.6.0-macos-arm64.tar.gz.sha256` on a Mac. The hash must be the one in the `.sha256` file.
3. Unpack it anywhere. It unpacks into one folder.
4. Run `.\lillignode.exe` (Windows Terminal) or `./lillignode` (Terminal) in that folder.

The program is not signed. A file your browser downloaded carries the downloaded mark, and the system may stop it the first time:

- **Windows:** started from File Explorer, SmartScreen may say "Windows protected your PC". Choose More info, then Run anyway, only if the hash matched.
- **Mac:** Gatekeeper says Apple could not verify "lillignode". Open System Settings, Privacy & Security, and choose Open Anyway for it, only if the hash matched. The one-line installer avoids this.

### Then

Run `lillignode`. The first screen shows the page's address and asks once where new projects go (Enter for `Documents\Lillignode`). Open the page (`o`), type what you are building in its box, and press Enter: Lillignode makes the project's folder and starts Claude Code there with your words. Or, in the terminal, press `n` to start an agent: Enter for Claude Code, Enter again for no options, then type the folder it should work in and press Enter. You need [Claude Code](https://claude.com/claude-code), or another agent, installed and signed in.

To use Lillignode as a terminal program only, as in 0.3, put `{ "page": false }` in the settings file (`lillignode --where` says where): everything on the page, and the crew, is then off.

## New to coding agents: the guided setup

On the first screen (or the menu key, then `g`), **g** opens a guided setup for Claude Code, Codex, Grok Build, Pi, Antigravity, OpenCode, Copilot CLI, Qwen Code, Kimi Code or Muse Code (`1` to `9`, then `0`): what to type to install it, where to sign in, and a check Lillignode runs itself (`c`), which looks for the program and asks its own version and, where it can say, whether it is signed in (`claude auth status`, `codex login status`). `n` then starts it. You sign in inside the agent's own program, on your own plan or key; Lillignode never asks for, keeps or sees a key or password. After installing, open a new terminal: one opened before the install does not see the new program.

On the page, **Set up** in the bar on the left lists the agents that are not on this computer. Each shows what the agent is, its maker's install line and a link to its instructions, and **Check again**, which looks for it again the way a new terminal would, so Lillignode need not be restarted.

**Signing in from the page.** Where an agent says it is not signed in, the page shows a **Sign in** button: on Home, where you add an agent, under Set up, and in the pane of an agent already running. Pressing it runs the agent's own sign-in (`claude auth login`, `codex login`, `grok login --oauth`, `agy login`), which opens its maker's page in your browser. The page then says it is waiting for you there, with **Cancel**; that you are signed in, and Start turns on by itself; or that it did not finish, with **Try again**. Pi signs in on its own screen only, so the page sends you there, to type `/login`. Kimi Code does too, with `/login`. So does OpenCode, with `/connect`; it can also run with no account, so nothing waits for its sign-in. Copilot CLI and Qwen Code have no command that says whether they are signed in: the page says so, and you sign in on their own screens, with `/login` and `/auth`. A sign-in nobody finishes is ended after ten minutes, and one still waiting is ended when Lillignode closes or its window is closed.

- **Lillignode sees no part of it.** No password, key, code or link reaches it: whatever the command prints is thrown away. Afterwards it asks the agent's own status command, and takes from the answer only whether you are signed in, how, and the plan, never who you are.
- **A sign-in that works is never replaced.** The agent is asked again at the press, and nothing is started unless it says it is not signed in.
- **If the browser shows a code to paste back,** press **Use its own screen**: the agent opens, or comes forward, and you finish there. Lillignode has no box for a code.
- **The browser opens on the computer Lillignode runs on.** Reading the page from another one, sign in at that computer.
- **Only your press starts it.** It has the same checks as starting an agent from the page, and `"page_can_sign_in": false` turns it off. An agent already open may need starting again to use the new sign-in.

## Using it

**On Windows, use Windows Terminal.** In the classic console window, pasting into Claude Code does not work (with or without Lillignode). In VS Code's terminal Ctrl+Q belongs to VS Code, so use F12.

Inside Lillignode, press `n` to start an agent: Enter for Claude Code, then its options (Enter alone for none), then the folder it should work in. Your typing goes to the agent in front. Ctrl+Q or F12 opens Lillignode's menu:

**Options and kind.** Options are split on spaces; double quotes keep a space inside one (`--name "two words"`). Lillignode takes a program named `claude` for Claude Code, `codex` for Codex, and anything else for a plain program. To start a wrapper script as Claude Code, or `claude` as a plain program, press Tab at the options to change the kind. When options were typed or the kind was changed, one more line shows the kind, the options as split, the program and the folder before anything starts: `y` starts it, `n` goes back to change it, `k` changes the kind. As Claude Code, an agent is given its conversation by Lillignode, so options that name one (`--resume`, `--session-id`, `--continue`) are refused there.

| Key | What it does |
|---|---|
| Esc | back to the agent |
| q | quit |
| Tab, Shift+Tab | next agent, previous agent |
| n | new agent |
| e | edit the agent in front: its name, its standing instructions (sent as its first message each time it starts a new conversation), or removing it (asks first; the other agents go on). Tab moves between the three |
| x | close the agent in front (asks first) |
| r | start it again after it has stopped |
| s | its status report (and its cost, if switched on). When it is longer than the window, PgUp, PgDn, Up, Down and Home move through it. While a part of the agent is waiting, `d` there stops showing it |
| PgUp | read back its history |
| v | two agents side by side, or back to one |
| t | a saved team: a new name saves the agents open now, a saved name starts it (each asks first) |
| w | while the page is on: give it a new address (asks first) |

```
lillignode --where     where your workspace and settings are kept
lillignode --help
lillignode --version
```

## Build from source

You need the [Rust toolchain](https://rustup.rs) and, to do anything useful, [Claude Code](https://claude.com/claude-code) installed and signed in.

```
git clone https://github.com/kuma-djt/lillignode
cd lillignode
cargo build --release
target\release\lillignode.exe
```

On macOS or Linux the last line is `target/release/lillignode`, and you are in untested territory.

### On Windows, one extra step for status

Claude Code reports its status only after its terminal answers a question, and on Windows that answer only reaches it through Microsoft's newer pseudo-terminal, two files (`conpty.dll` and `OpenConsole.exe`) that must sit beside `lillignode.exe`. The release zip has them; a build from source does not. Without them agents run normally, and an agent that waits for the answer, as Claude Code does, shows Unknown. An agent that reports without asking, as Codex does, is not affected. This script downloads them from Microsoft's Windows Terminal release, checks their hashes and Microsoft's signature, and puts them in place:

```
powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1 -BesideBuild
```

Without `-BesideBuild` it builds a release folder and a zip in `dist\`. See [docs/packaging-windows.md](docs/packaging-windows.md).

## Two side by side

Menu key, then `v`. The agent in front goes on the left with the next agent beside it, and each gets a heading. The one typing goes to says TYPING GOES HERE on a copper block; the other says "not typing here". `v` again goes back to one. The view is not remembered when you quit.

- **Typing goes to one agent only,** the one whose heading says TYPING GOES HERE. The bottom line says which side. While the menu or a question is open, or the agent in front has stopped, the heading says so instead: keys are Lillignode's then.
- **Tab (after the menu key) goes to the next agent in the sidebar's order,** as it does with one on screen. If that agent is already on screen, the keyboard moves to it. If not, it takes the side you are on and the other side stays put. With more than two agents open, Tab is not always "the other side".
- **An agent that needs you while you are typing into the other one** gets a yellow heading: "NEEDS YOU - you are NOT typing here". Read it before you answer: what you type goes to the other agent until you switch.
- **It needs a window at least 109 columns wide.** In a narrower one `v` is refused and says so. If you narrow the window while two are showing, Lillignode shows one, says why, and puts both back when there is room.
- **Changing the view resizes every agent,** shown or not, and each redraws at its new size. While Lillignode knows an agent is waiting for you, it asks first. It cannot know that for an agent whose status is Unknown (any agent that is not reporting): those are resized without a question.
- **What a narrower size costs.** Anything on an agent's screen beyond the new width is gone until the agent draws it again. Lines already in its history are kept whole.

Checked by hand with Claude Code 2.1.325: both agents redraw cleanly at half width, and on November 16, 2026, in Windows Terminal, a resize while Claude Code was showing a permission prompt left the prompt whole and answerable. If an agent looks wrong after a change, `v` goes back to one; most agents also redraw on Ctrl+L.

## Cost (experimental)

While the hub is on, or with `"cost": true` in the settings file, Lillignode shows, under each Claude Code agent, how many tokens its conversation has used, with a total for all agents at the foot of the sidebar and a breakdown one key away (menu key, then `s`). Everywhere it is shown, it says it is experimental.

**What it reads.** Claude Code keeps a record of each conversation in its own folder on this machine. Lillignode opens the record of each conversation it started, read-only, takes the token counts and the model name from each reply, and keeps nothing else. It changes nothing, saves nothing, and sends nothing anywhere. `"cost": false` turns this off: it then reads none of these records.

**Why it is experimental.** The record's format is internal to Claude Code and not documented; an update to Claude Code can change it. Lillignode reads it exactly or not at all: before anything is read it says "cost pending", and when it cannot read or understand a record it says "cost unknown". It never shows a zero it has not read. It has been seen reading real records and showing counts, but its figures have not yet been compared with Claude Code's own `/usage`. Trust `/usage`.

**Why a new conversation starts high.** A conversation's first request counts tens of thousands of tokens (about 59,000 in one check), most of them Claude Code writing its own instructions to its cache. That is real use, so it is counted, not hidden. It also means a cost warning set below that is passed by every agent at once: set it well above it.

- **The count in the sidebar leaves out tokens read from cache.** They are most of a long conversation's count and the cheapest part of it. The breakdown shows them apart.
- **The breakdown also says what was used since Lillignode was started,** for the agent in front and for all agents open now.
- **A warning, if you want one.** Add `"cost_warning_tokens": 500000` (any count above zero) and a conversation that reaches it gets PAST WARNING in bold beside its figure, and one notice. That is all it does: nothing is stopped, held, or asked. The warning is for each conversation by itself, not for all of them added up, and it is given again each time Lillignode is started while the conversation is past it.
- **Dollars** are an estimate from a price list built into the program, shown in the sidebar only if you put `"billing": "key"` in the settings file. Unlike the token count, the estimate includes cache reads, because they are billed. Plan limits are not shown.

## The page and the crew (on by default)

With no settings file, Lillignode also serves a page for a browser on this machine. Its address is `http://127.0.0.1:7501/` (`"page_port"` sets another port) followed by a random word, such as `http://127.0.0.1:7501/b9iq5c8f72cy7ev3/`. Lillignode shows the whole address when it starts, and again at the foot of the status report (menu key, then `s`); `o` on the first screen opens it.

**What is on, and the setting that turns each off** (the first turns off everything below it; hand-offs need typing, the connector needs hand-offs, and crew talk needs the connector):

| On by default | Turn it off with |
|---|---|
| The page itself | `"page": false` |
| Typing to an agent from the page | `"page_can_type": false` |
| Turning Lillignode off from the page | `"page_can_turn_off": false` |
| Starting projects, agents and saved setups from the page, and the agents a card asks for | `"page_can_start": false` |
| Signing in to an agent from the page | `"page_can_sign_in": false` |
| The button that sets your phone up (no phone is let in until you do) | `"page_phone": false` |
| Each agent's tool servers, shown read only | `"page_settings": false` |
| Hand-offs between agents | `"handoffs": false` |
| The connector: tools each agent gets to list its crew, read the plan, leave notes and propose hand-offs | `"connector": false` |
| Crew talk, held at 20 messages, 4 turns in a row and 6 without progress | `"crew_talk": false` |
| Answering Claude Code's "do you trust this folder" question, only for a new, empty project folder Lillignode itself just made | `"trust_new_folders": false` |
| Your setup, the hub, and changing skills there | `"hub": false`, `"hub_edits": false` |
| Token counts for Claude Code conversations | `"cost": false` |

Acting on a Board's cards, telling an agent what became of its hand-off (`"tell_sender": true`), and agents that keep running after the window closes stay off until you ask for them.

**Projects.** Home asks "What are you building?", with your projects and saved setups under it. Enter in the box makes a new project: a folder under where new projects go, the agents you chose started in it, your words as the first message. The first agent of a crew is its lead.

- **Its page.** Press a project's name to change its name, its goal, the instructions each of its agents gets, and to add files. A file let go there is copied into the project's folder, and none there is written over.
- **Its agents.** The plus beside a project adds an agent; the plus on an agent's row adds a helper. When the lead asks for more agents, you get a card. Set a team size on the project's page, and the lead starts agents itself until that many are running, the lead and helpers counted; one more is a card again. An agent works for you. A helper works for the agent it was given to and has none of its own. It can have its own instructions and model.

**The crew.** Agents in one project are its crew; one of them may be the lead (menu key, then `l`). With crew talk on, each agent Lillignode starts is told its project's goal (what you write on the project's page; until then, that you have not said one), its instructions and its crew, with what each helper is for, and a helper takes work only from its parent. When an agent stops to ask you something, its question and its options come to you as a card. Finished work comes as a record of what was asked, changed and checked, with **Accept it** and **Send it back**.

**Lines for an agent's information** (a member joined or left the crew, a hand-off it sent was finished) are never typed to it on their own: each would cost the agent a turn. They wait, and go first in the next message you type to that agent, marked as from Lillignode, for its information. Until then the page shows them over the message box. Opening the agent types nothing.

**Crew talk is held at its bounds.** With crew talk on, a hand-off between two agents of one project is typed at once, with no card to approve: you direct the crew, and it shows on the plan as it goes. Under the project's plan, "Between agents" lists what they said and has **Pause**. "Ask me first" there brings the card back, and "Send at once" takes it away again. A hand-off to an agent in another project always asks. Lillignode counts what passes: after 20 such messages, 4 turns in a row between the same agents, or 6 with no progress, it holds the talk and asks you, on a card, whether to keep going. A message of yours to one of them starts those counts again. A hand-off that asks to spend money, push, publish, delete ("delete", "erase", "rmdir" and the like, and "remove" said of files, branches or data) or change production waits for you, and its card says why. One that only names such things does not, and nor does an edit ("remove the shadow"), a word such as "release", or a helper's report to the agent it helps. It looks for common words, so it does not catch every case. `"crew_messages"`, `"crew_turns_in_a_row"` and `"crew_no_progress"` set the three bounds.

- **The address, while the page cannot type.** With `"page_can_type": false`, the word is made once and kept in a file only you can read (on Windows: you, and the system and its administrators, who can read any file) (`page-word`, beside your workspace; `lillignode --where` says where), so you can bookmark the page, and a page left open comes back by itself after Lillignode is started again. The menu key, then `w`, asks, then makes a new word: the old address stops working at once, a page open on it says so, and Lillignode shows the new one.

- **The bar on the left** lists your projects and their agents, each with its status. Drag a project to move it, and choose which ones are listed. Under it are the plan, Set up, Mods and Settings. The bar folds to its signs, or goes along the top (Settings).
- **An agent's pane** has its terminal, live, its questions with their answers as buttons, and a box to type to it. Drag an agent from the bar to put it beside another, up to four at a time; drag a pane to move it, and the line between two to size them. "Lock the layout" in Settings holds everything where it is.
- **The plan** has a list for each project: what is finished, what is being worked on, what needs you, and where it leads. A lead can list its steps before it starts, and each new thing you ask for is a job of its own, so the open steps of the one before stay. You can close a job; finished and closed ones fold away. Hand-offs between agents join the list as they are made. It folds to a strip of signs.
- **Notes.** Any agent can leave a one-line note for whoever works in the project next, whichever program they are. Each shows who wrote it, and you can change or remove it on the project's page. An agent that starts a new conversation, or becomes the lead, is given the goal, the open jobs and the newest notes with your first message to it, so nothing has to be explained again. When an agent stops with a step unfinished, Lillignode leaves a note that says so.
- **Who does each step, and why.** With its steps, a lead picks an agent for each, from those you have, and the plan says why: it checks what another program's agent did, it already worked on this, it has the most plan left, it was free, or a lighter model is enough (the lead's own judgment, and said to be). Lillignode checks the others before it shows them. The work starts without waiting for you. Until a step has begun you can give it to another agent, and keep that as a rule for that kind of work, or do it with a tool of your own: copy the prompt, and paste back what it answered.
- **A second look at big jobs.** A job of four steps or more, or one whose result will be sent, published or spent on, is not over when its lead says so. Lillignode asks an agent that did none of it to look, one of another program where you have one, and tells you when nobody here can. It is told what was asked for and where the result is, not how it was reached. It can only send back what it can show is wrong, with the command and what it printed, or the source; the plan shows you that too. After a fix it checks the fix. If the second look still finds something, the work stops and you say what happens: fix it once more, or take it as it is. You can ask for a look at any job, or skip one.
- **Drafts, so that no work is lost.** Agents in a project share one folder. Where two may change the same files, each can work on a copy, in `.lillignode/drafts` inside the project, and Lillignode moves it in when it is done, one draft at a time. In a git repository, two changes to a text file are put together with git. Where both changed the same lines, nothing is moved and you say what happens: keep both changes, use the draft's, or keep the project's; a version that is replaced is kept in `.lillignode/kept`. Outside a git repository only one draft at a time holds a file. After changes come together, what agents had checked is checked again. Lillignode cannot stop an agent from writing to the project's files directly, but it stops the draft and tells you when something did. Drafts never delete a file, follow no link, and do not carry an agent's own settings (`.claude`, `.codex` and the like): those are changed in the project itself.
- **Light, Normal or Thorough.** One setting on each project's page. On Light, the lead is told to pick the lightest model that can do each step, and there is a second look only when you ask for one. On Normal, where every project starts, the lead judges and big jobs get a second look. On Thorough, hard steps go to the strongest model you have and every job gets a second look. An agent you chose for a step stays, and what needs your yes needs it on Light too. Which model is lighter is the lead's own judgment.
- **How you'll know it worked.** With its steps, a lead lists what will show that a job worked, and who can check each line: an agent, or only you. A job is not finished while a line is open. Each line says who checked it and how ("used it", "a test passed", "read it only"); one that could not be checked stays open. You can tick or untick any of them, and an agent does not undo that: one you ticked stays, and one you unticked holds again once it was used or a test passed.
- **Rules.** When you answer a question that has buttons, you can keep the answer: the next agent here to ask the same, whichever program it is, gets it at once and you are not asked. It has to be the same question in the same words, with the same answers to choose from. A question that speaks of spending, sending, publishing or deleting always comes to you, and so does one with letters outside English, which Lillignode cannot judge. The project's page lists your rules, where each was used, and takes one away.
- **When Lillignode does not answer,** the page says it has lost contact and that what it shows is old, and it keeps trying. After two minutes or more away from the page, it says what each agent came to meanwhile.
- **Read only, if you say so.** With `"page_can_type": false` the page types nothing. Settings says what the page may do.
- **On a phone, or in a narrow window,** the page opens on **Waiting on you**: every question and card that needs an answer, newest first, answered right there. Two more tabs hold your agents by project, one at a time with the message box above the keyboard, and the plan. A project's name there opens its page. A press in the first moment after that list changes is not taken, so a button that has just moved is not pressed by mistake. A tablet keeps the whole page, with buttons big enough for a thumb.
- **From your phone, away from the computer**: Home has a **Use Lillignode from your phone** button. It takes you through it one step at a time: Tailscale on this computer, a name for the computer, a PIN, and two codes for the phone's camera. See [From your phone](#from-your-phone-you-set-it-up-page_phone-false-takes-the-button-away).
- **Who can read it.** It listens on this machine only, never on the network, and on Windows no other program may listen on its port beside it, and answers only at its address with the word: anything else gets nothing of the page. Anyone with the address can read every agent's name, folder, status and screen; a page on another web site cannot. It is the one way an agent's screen leaves Lillignode's own window; `"page": false` turns it off. The word is in your browser's history and in a file of yours, so a program running as you can find it. A page left open while Lillignode is closed keeps asking for its address: a program on this machine that took the port meanwhile would be told the word. If you think it has got out, the menu key, then `w`.

### Your setup, the hub

On with the page; `"hub": false` turns it off. **Set up** in the page's bar has a tab for each agent program. It shows:

![Set up, with made-up agents: a tab each for Claude Code and Codex, what is left on the Claude Code plan, its agents' models, and its skills with a switch each](assets/set-up.jpg)

- **What is left on each plan,** where the program itself has written it on this machine: Claude Code's status line, Codex's session files, Grok Build's log. A figure that cannot be read says why, never zero.
- **Each agent's model,** with a way to change it. Where the program cannot switch while it runs, the change is made at its next start.
- **What each agent has:** plugins, skills, hooks, scheduled tasks and tool servers. Of a tool server only its name and whether it is on are shown, never a key in its settings.

**Your own Claude Code status line is not shown while the hub is on.** Each Claude Code agent Lillignode starts gets a status line of Lillignode's own, for that run only. Your settings file is not changed, and `"hub": false` brings yours back.

**Skills can be edited there** while the page can type; `"hub_edits": false` turns this off. You can open a skill, change it, copy it to another agent, make a new one, or turn one off and on.

- **Only skills in the folders your agents read,** and only the ones the list shows. The page never names a path to write.
- **What was there is kept first,** in Lillignode's own folder, and each change has an Undo. Undo works only while the file is still as Lillignode left it.
- **Off, for Codex and Grok Build,** is one value in that program's own `config.toml`; nothing else in the file is changed. Claude Code reads every skill in its folders, so there the skill's folder is held in Lillignode's own folder while it is off, and moved back when you turn it on.

### From your phone (you set it up; `"page_phone": false` takes the button away)

Your phone reaches this computer through [Tailscale](https://tailscale.com), a private network between your own devices, made by a separate company. Its free plan is for non-commercial use. Home has **Use Lillignode from your phone**, which takes you through it: get Tailscale and sign in, agree to a name for this computer, pick a PIN, allow a secure address, then scan two codes with the phone, one for Tailscale's app and one for Lillignode. A step that is done already is passed over.

- **Who can come in.** Only a device signed in to your own Tailscale account, and only with the PIN (6 to 12 digits). Five wrong PINs stop new visits for 15 minutes, then for longer each time, up to a day. **Whoever has both can tell your agents to do anything on this computer.**
- **You see it.** Lillignode's window says when a phone is let in, and the page on the computer says so while it is. **End every phone visit** ends them at once, open pages too. A visit also ends after 30 minutes without a press, and after 12 hours.
- **Alerts, if you want them.** On an iPhone or iPad with iOS or iPadOS 18.4 or later, open Lillignode from the Home Screen and turn on **Tell me when something waits** in its Settings. When something has waited for you for half a minute, your phone says how many things wait, never what. Your computer sends it through Apple, encrypted so that only your phone can read it; Apple sees that one was sent, and when. Ending every phone visit, a new PIN or turning phone access off ends alerts too.
- **What a phone cannot do.** Sign an agent in, turn Lillignode off, or change phone access. Those are done at the computer.
- **It works while Lillignode runs and the computer is awake.** Closing Lillignode closes the way in, and the next start opens it again until you press **Turn off phone access**. If Lillignode is killed on macOS, Tailscale can go on answering at that address, with nothing behind it, until its own command is stopped.
- **The computer's name goes on a public list.** A secure address needs a certificate, and every certificate's name is public. Pick a name that says nothing about you.
- **Tailscale stays Tailscale's.** Lillignode runs its command for each step you press, never sees your password, keeps no account name, and leaves alone anything it already shares. Turning phone access off does not remove Tailscale.

### Typing to an agent from the page (on with the page; `"page_can_type": false` turns it off)

Each agent's pane has a message box. Enter, or Send, passes the text to that agent as if you had typed it in Lillignode, then Enter. Shift+Enter makes a new line. To press Enter and nothing else, for a prompt the agent is waiting at, click the agent's terminal and press it there.

- **Files, skills and tools.** The plus in the box adds a file, a skill or a tool. A file can also be dropped on the pane or pasted into the box: up to 10 MB each. Lillignode keeps a copy, and the message names where it is.
- **Anyone with the address can then type to your agents,** which for a coding agent can mean running commands as you. So with typing on, the address is not kept: the word is new each time Lillignode starts and is saved nowhere, the page cannot be bookmarked, and a page left open cannot follow a new start. The page answers only at `127.0.0.1`, not at `localhost`.
- **It says so.** The page's Settings say it may type; Lillignode's start notice and status report say so; and each time the page sends, Lillignode's own window says "The page typed to" and the agent's name.
- **Only to the agent named in the box.** Each agent has its own box, and what you have written waits there while you look at another.
- **The same rules as a paste.** Control characters are taken out and said. Text of more than one line for an agent that does not take a paste as one block asks first, on the page, in the words Lillignode's own window uses. A stopped or closed agent refuses, in those words too. An empty box sends nothing.
- **Who can send.** Only the page itself: a request must come from the page's own address, carry a token the page is given with its data, and be made the way only the page's script makes it. A link, a form, or a page on another web site cannot. A program running as you that has learned the address can.
- **Typing in the agent's pane.** A click in the agent's terminal on the page gives it the keyboard: keys go to that agent one by one, Esc included, and an outline round the terminal shows it has them. A click anywhere outside the terminal gives the keyboard back to the page. A paste there is refused; use the box.
- **The agent's terminal on the page** is its text and colours as the agent sent them; it is not an exact copy of the terminal window.


### Mods and looks

**Mods** in the page's bar changes how the page looks and works.

- **A look** is one press: Lillignode, Terminal, Chat or Project. It changes what is around an agent's terminal, never the terminal.
- **Have an agent make a mod.** Say how the page should look and work for you, and choose an agent. The page changes each time the agent saves. "Keep it" makes the draft one of your mods.
- **Get one** from [Lillignode's list](https://github.com/kuma-djt/lillignode-mods), there or with `lillignode mod get <name>`. The list is read from GitHub only when you ask, each mod arrives turned off, and nothing looks for updates.
- **Before a mod is turned on, the page says what it will be able to do.** If a changed mod wants more, it asks again. A mod's pane is a closed box: it cannot reach the network, your files or your sign-ins, and it does nothing by itself. A mod that shows pages your agents make says which one folder of a project they come from, and they run in a closed box too.
- **One switch turns a mod off.** `lillignode --no-mods` starts Lillignode without any, and `lillignode mod list` names those you have.

[Writing a mod](docs/mods.md) has the whole of it.

### The Board

**Shown on the page as it was in 0.5,** which `"page_look": "next"` in the settings file brings back. The page's third column there shows cards from a file you keep beside your workspace, `board.json` (`lillignode --where` says where). Nothing is fetched from anywhere else; without the file the Board says "Nothing on the Board." A `board.json` that others on this machine could change is not shown: the Board says why and what to do. On Windows that is a file or folder that everyone, every signed-in account, every account on the machine, guests or every app may change (a folder under `C:\` made by hand often is; the one under AppData is not); on macOS and Linux, a file or folder its group or everyone may write (a shared folder like `/tmp`, where each keeps their own files, is allowed), or a file that is another account's. A right given to one named account is not looked for.

```json
{ "cards": [ { "id": "c1", "owner": "Codex (web)", "kind": "decide", "tier": "now",
               "title": "Move the settings page?", "recommendation": "Not yet.",
               "status": "queued", "created_at": "2026-11-20T09:30:00Z", "due_at": "2026-12-03" } ] }
```

- A card needs `id`, `owner` (who raised it), `kind` (`decide`, `fire`, `do`, `question` or `know`), `tier` (`now` or `next`), `title` and `status`. It may have `recommendation`, `created_at`, `due_at`, and `risk`, `cost`, `blocks`, `why`, `options` and `silo`, which are not shown.
- **Open** means its status is `queued`, `revise`, `hold` or `more`. A card with any other status, `draft` among them, is not shown.
- **Decide:** `decide`, `fire` and `question` cards, compact: the title, one line of the recommendation, what it is and who raised it. Now before next, then the longest waiting first. A tap (or Enter) on a card opens it whole; another closes it.
- **Only you can do:** every open `do` card, with who raised it, as a plain list. Now before next, then the longest waiting first.
- **Good to know:** `know` cards, as a quiet list, newest first.
- `created_at` is what "longest waiting" and "newest" go by; a card without one comes after those with. `due_at` is shown when set. Both are a day (`2026-12-03`) or a day and time with `Z` or an offset.
- An `id` is at most 128 characters: letters, digits, spaces inside it, and `- _ . / : # @ ( ) + ,`. Two cards cannot share one.
- The file is read again every two seconds. A file that cannot be read is said in one line; a card that cannot be read is left out and named.
- Only what the Board shows leaves Lillignode: a card's risk, cost, options and the rest stay in the file.

### Acting on a card from the page (off unless you ask, apart from the other two)

Add `"page_can_act": true` beside `"page": true` and cards get buttons: **Approve**, **Revise** (which asks for a short note) and **Hold** on a card to decide, with one line under them saying what each does; a **Done** tick on something only you can do; **Got it** on something good to know. A card already on hold is offered Approve and Revise, not Hold.

- **Some cards are not approved here.** A `fire`, a card with an `amount_cents` above 0, and a card whose `risk` is marked high (`"high"`, or a risk that starts with the word) say "Approve this one on the Hub" where the buttons would be, and Lillignode refuses an action on one whatever the page sends.

- **Nothing is written to `board.json`.** Each thing you do is one line added to `board-outbox.jsonl` beside it: the card's id, the action, the note, the time, and the title you were shown. The card then shows "Sent, waiting" until `board.json` no longer lists it as open.
- **Undo for ten seconds.** Undo takes the line back out, if it has not been picked up. The button counts down ("Undo (8 s)") and the card is dimmed until the time is up.
- **It is said.** Each action and each undo is said in Lillignode's own window, and that page's header says it can act instead of "Read only".
- **You act on what you saw.** If the card with that id says something else by the time your press arrives, it is refused and you are told to read it again. A press in the moment the Board changes under the pointer is not taken.
- **Who can act.** Only the page itself, on the same terms as typing: under the word, from `127.0.0.1`, with a token the page is given with its data; a link, a form, or another web site cannot. As with typing, the address is new each time Lillignode starts while this is on.
- **Picking lines up.** Whatever reads the outbox takes the whole file, by renaming it, and reads that; it never edits the outbox in place. Undo does the same, so a line is never in two places.
- **Lillignode keeps its own record.** It remembers every line it wrote to the outbox while it runs. Nothing outside Lillignode can ask it yet which lines are yours, so the file alone must never be taken as your word: any program running as you, an agent among them, can write a line to it. (A program that keeps the Board, below, is sent only actions Lillignode itself wrote.)
- **An agent running as you can do what you can do on this machine.** That includes reading the page's address, writing to the outbox, and anything else your account can do. The page keeps out other web sites and other people; it cannot keep out your own agents. Give an agent only the work you would do yourself.
- **The outbox and the record of what waits are yours alone.** Lillignode makes both so that no other account on the machine can read or write them, on Windows as elsewhere, and refuses to act through either if someone else could. An outbox over 1 MB is neither added to nor undone from: whatever picks it up has stopped taking it, and the card says so.
- **Not yet checked by a person.** Checked by script and in a browser with no window. Nothing picks the outbox up yet.

### A program that keeps the Board

Instead of the two files, Lillignode can start one program of your choosing and talk to it over its own pipe:

```json
{ "page": true, "page_can_act": true,
  "board_adapter": { "command": "C:/Python/python.exe", "args": ["C:/tools/my_adapter.py"],
                     "env": ["MY_SERVICE_URL", "MY_SERVICE_KEY"] } }
```

- **Off unless named.** Without `board_adapter`, the files are used as above. Lillignode's status report (the menu key, then `s`) names the program while one is set.
- **Only what you name reaches it.** It is given its path, its temporary folder and your user folders, the environment variables listed in `env`, and nothing else of Lillignode's environment. It runs as you, in the folder Lillignode saves in. Give `command` as a full path.
- **What you name for it is its alone.** The variables listed in `env` (a service's address and key, say) are taken out of every agent's environment, even though Lillignode was started with them, and even if the settings file has a mistake in it: an agent is never handed them. The same holds for the helper's `env`. Only if the settings file cannot be read at all is nothing withheld, and the notice says so. An agent runs as you, so this keeps the key from being handed to it, not from a program that goes looking in Lillignode's own environment.
- **What it sends** (one JSON object a line on its output): `{"hello": 1, "name": "…"}`, then `{"cards": [ … ]}` (the whole Board, each card as in `board.json`) as often as it likes, and, if it has them, `{"reporting": [ {"agent": "…", "line": "…", "at": "…"} ]}`: agents that run elsewhere and report through it, each with its newest line. The Board shows each as a line, with the name it gave. `{"problem": "…"}` is shown on the Board until the next Board arrives.
- **What it is sent** (on its input): `{"hello": 1}`, then each action as `{"id": "a1", "action": { …the line that would have gone to the outbox… }}`. It answers `{"took": "a1"}`, `{"refused": "a1", "why": "…"}`, or `{"unsure": "a1", "why": "…"}` when it cannot tell whether the service has it. Each is shown on its card. A refusal says so on the card, in the program's own words; one it took, or is unsure of, waits.
- **Sent only after ten seconds.** An action is held for the ten seconds Undo lasts and sent only if it was not undone. Only actions Lillignode wrote on your press are ever held, so only those are ever sent. Only once it is really sent is the card kept as waiting; if Lillignode quits or the program stops inside the ten seconds, it is not sent and nothing says it was.
- **An old Board is not acted on.** If no Board has come from the program for a minute, the page says so, and nothing on it can be acted on until one comes.
- **Nothing goes to the outbox file instead.** If the program cannot be started, says nothing for ten seconds, speaks another version of the pipe, or stops, the Board says so and nothing can be acted on until Lillignode is started again. It is not started again by itself.

### A notification when an agent needs you (off unless you ask)

Turn on "Notify me when I'm needed" in the page's Settings (your browser asks too). While you are looking elsewhere, the page then shows one notification when an agent comes to need you or raises a card, naming it: "reporter needs you". Clicking it brings the page forward with that agent open.

- **One for each wait.** No second one while the agent still waits; a new wait is a new one. A wait that began before the page was opened is not notified.
- **Only while the page is open,** in a tab of its own. Nothing is sent anywhere: the notification is your browser's, made by the page on this machine. The same switch stops them. The choice is kept in your browser. (`"page_notify": true` offers the same on the page as it was in 0.5.)

### Saved teams

A team is a named set of agents: each one's program, kind, options and folder. The menu key, then `t`, asks for a name:

- **A new name** saves the agents open now as that team, after asking: "Save the 3 agents open now as the team "web"? y / n".
- **A saved name** starts it, after asking: "Start the team "web": 2 agents, in new conversations? y / n / s", followed by what each agent runs and in which folder. `s` saves over it with the agents running now. If the file changes between the question and `y`, nothing is started.
- **No conversation is kept with a team.** Its agents start new conversations; continuing a conversation is the workspace's job.
- **Nothing is started twice.** An agent of the team that is already running, with the same program, options and folder, is left as it is, and said. One whose folder is not there is not started, and named.
- **Kept in `teams.json`** beside your workspace (`lillignode --where` says where), written whole and private. A file that cannot be read, or holds what Lillignode would not write (a folder that is not a full path, a hidden character, more than 50 teams or 20 agents a team), is said, never started from and never written over. So is one that others on this machine could change, by the same rule as `board.json`: a team is a list of commands to run.
- **On the page** the saved teams are listed as setups on Home. Each has a Start button (on with the page; `"page_can_start": false` turns it off), on the same terms as typing and acting: under the word, from this machine, with the page's token, for this run of Lillignode. The page shows what each agent runs before you press Start; the agent in front stays in front; a start is refused while Lillignode's window is asking you something. While the page can start teams, its address is new each time Lillignode starts. "Save as a setup" on a project's page saves that project's agents. "Use its agents" on a setup brings the same crew to a new project: each agent with its options, model, instructions and the agent it helps.

### Bots in a project

A bot is a program that runs somewhere else and is a member of a project here: a Grok Bot, Hermes, OpenClaw, DeepSeek, or anything that takes a connector. In a project on the page, press **Add a bot**, pick it and name it. In the window, the menu key, then **b**, lists the bots, gives one a job and removes one.

- **The lead can give it steps**, as it gives them to an agent, and so can you. What it hands in goes to its step in the plan and is kept on the bot's page.
- **It has one tool, `work`,** which hands in what it did and gets its next job. It is shown the words of its own jobs. Through that tool it cannot read your files, your screens or your other projects.
- **You allow it once.** Adding it is the yes. A job whose words ask to spend, send, publish or delete still waits for you on a card.
- **Grok Bot** is told of Lillignode in the Grok app on this computer. The page gives you the three things to copy, goes on by itself when the bot connects, and then gives you the words to say to it.
- **Without that app,** or with a bot that takes no connector, you copy the job over and paste the answer back.
- **Hermes, OpenClaw and DeepSeek** are started by Lillignode, when they are installed on this computer.
- **Duet,** in the same list, talks to a Claude Code agent. Lillignode starts that agent under the name you give, with its Remote Control on.
- **"Away" means it is not asking for work now.** Lillignode does not see what a bot does between two calls and does not guess. Its jobs wait until it is back, and one it did not hand in is given to it again.

**Checked by a scripted run** with stand-ins for Grok Bot. Not checked: a real bot in its place in a project, and the plans each bot's maker asks for.

## Settings

One JSON file; `lillignode --where` says where it is.

```json
{ "menu_keys": ["ctrl+q", "f12"], "bell": true }
```

Those two are the defaults. With no file at all, the page and the crew are on: see [The page and the crew](#the-page-and-the-crew-on-by-default) for what is on and the setting that turns each off. To use Lillignode in the terminal only:

```json
{ "page": false }
```

A warning at a count of tokens, and dollars if you pay by API key:

```json
{ "cost_warning_tokens": 500000, "billing": "key" }
```

The page on another port, read only, with the crew off:

```json
{ "page_port": 7600, "page_can_type": false }
```

To let the page act on the cards of its Board, which is off unless you ask:

```json
{ "page_can_act": true }
```

If the colours come out wrong, add `"colors"` with `"full"`, `"256"`, `"16"` or `"none"`. Setting the `NO_COLOR` environment variable also switches colour off.

The first screen, before any agent is open, has the gnome at the top, then lower down the keys as blocks (`n` starts an agent; `o` opens the page while it is served), a thin line, and the rest of the text under them, full width. A window too short for all of it drops the gnome first, never the keys.

`"page_look": "next"` brings back the page as it was in 0.5. Any other value does nothing.

All are optional, and a change takes effect the next time Lillignode is started. `billing` does nothing without `cost`, and `cost_warning_tokens` without it is reported as a mistake; so is turning on `hub`, `page_can_type`, `page_can_act`, `page_can_start`, `page_can_sign_in`, `page_phone`, `page_can_turn_off`, `page_notify` or `board_adapter`, or setting `page_port`, with `"page": false`; `hub_edits` on without the hub; and `handoffs` on with typing off, `connector` on with hand-offs off, or `crew_talk` on with the connector off. `helper`, `claude_background` and `keep_running` do not need the page. A Lillignode older than the page does not know `"page"` and treats it as a mistake in the file.

**The file is strict.** One mistake in it and none of it is used: every setting is at its default until it is fixed. Lillignode changes the file only to keep where new projects go, when you choose it, and leaves the rest of the file as you wrote it. It tells you when it starts, beginning with how to fix it ("To fix your settings file: ...") and naming the line and column where it can.

## Status

An agent's status is what the agent says it is. Lillignode reads the status reports a program sends to its terminal in an open format, the [Program Status proposal (OSC 7501)](https://mitchellh.com/writing/program-status-osc7501) by Mitchell Hashimoto ([specification](https://www.superlogical.com/rex/docs/build/program-status), read here as revision 0.4). Any program may send them, and the report's own name for its sender says who it is. The status report (menu key, then `s`) shows the last report as it arrived, how it was read, and who sent it.

- **Any program that reports gets a status,** with the yellow block and the bell when it needs you. Lillignode's terminal answers "yes" to a program that asks whether reports are taken.
- **A program that reports nothing shows Unknown,** and the status report says no report has come. Claude Code and Codex are expected to report, so for them a notice says so once, with the likeliest cause.
- **Done means the agent's turn ended.** It does not mean the work succeeded, and the turn may have ended on a question written as ordinary text, which no report marks as waiting for you. Seen with Grok Build.

### A usage limit (Lillignode's own keys, not in the proposal)

The proposal has no way to say "I have reached a usage limit" or when it resets, and no agent says it today. Lillignode reads two keys of its own beside a `blocked` or `error` report, as the proposal allows ("unknown keys must be ignored", so a terminal that does not know them shows the agent as blocked):

```
ESC ] 7501 ; state=blocked:limit=usage:resets=1795788000 BEL
```

- `limit=usage` marks a usage limit. `resets=` is when the agent says it resets, in whole seconds since 1970 (UTC).
- **Shown as its own state:** `~ Usage limit` in the sidebar, not yellow and not red, with no bell; a notice says when it resets ("resets in 2 h 5 min"); the page gives the time in the reader's own time zone.
- **Never a guess.** No `resets`, or one before 2020 or more than 31 days ahead: "reset time not given". Past the time, Lillignode still shows what the agent said ("the time it gave passed 4 min ago") until the agent reports something else, or, for a program not known by name, until its shell's prompt comes back.
- Lillignode does not read an agent's screen for words like "usage limit reached": that would be guessing at its state.

### A helper's guess (off unless you name one)

An agent that sends no status reports shows Unknown. You may name one program of your own, a **helper**, that Lillignode asks what such an agent seems to be doing:

```json
{ "helper": { "command": "my-guesser", "args": [], "env": [] } }
```

- **It is asked only about an agent whose status is Unknown and whose text has been still for 2 seconds,** once for each still screen. It is sent the agent's name and the text on its screen, and nothing else: no keys, no files, no other agent. **What it does with that text is up to the program you name;** if it sends it to an AI service, your agents' screens go there. Lillignode itself sends nothing anywhere.
- **Its answer is shown as a guess, marked as one:** `Guess: waiting?` in the sidebar (the sign stays `?`), and the status report says it is a guess, not the agent's report. A guess never makes an agent need you and rings no bell.
- **No guess** if it answers later than 3 seconds, says it is unsure, or says anything that cannot be read. The guess goes the moment the agent's screen changes or the agent reports.
- It runs in the folder Lillignode saves in, with only what a program needs from your environment plus the variables named in `env`. If it ends, that is said, and nothing more is asked.
- **The lines:** to it, `{"hello":1}` then `{"ask":7,"agent":"Claude Code (web)","screen":["…"]}`; from it, `{"answer":7,"guess":"waiting"}`, with `waiting`, `working`, `done` or `unsure`. `examples/helper_standin.rs` is a stand-in that guesses from the last line of the screen.

#### A small model on your own machine as the helper

Any program that speaks those lines can be the helper, including a small language model you run yourself, on this machine, with no service behind it. Point `"helper"` at the program that runs it, with full paths:

```json
{ "helper": { "command": "C:/Python311/python.exe", "args": ["C:/models/waiting/waiting_gnome.py"], "env": [] } }
```

- **It must answer within 3 seconds,** or its answer is not shown. A model on the CPU that is asked only about the last part of a screen can; check yours: Lillignode's status report says when the helper is late or has stopped.
- **It is sent the screen of any agent that reports nothing.** A model that runs on this machine keeps it here; one that calls a service sends it there.
- **Its guesses are guesses,** marked as such, never a reason to ring or to show an agent as needing you. In a trial of one such small model against recorded screens, it was right about a question waiting on screen and about an agent busy working, and too often said "waiting?" about an idle prompt. Not part of the download: you bring the program and the model.

### The lead, and hand-offs between agents (on with typing from the page)

**The lead:** the menu key, then `l`, makes the agent in front the lead (or stops it being one). Its row says "lead", and on the page its sign wears a hat. It is saved with the workspace.

**Hand-offs** pass work from one agent to another: on your yes, or at once between the agents of one project while crew talk is on (see "Crew talk is held at its bounds"). They are on while the page can type; `"handoffs": false` turns them off.

- **An agent proposes one by running a command**, the same for Claude Code, Codex, Grok Build, Pi, Antigravity, OpenCode, Copilot CLI, Qwen Code, Kimi Code, Muse Code or anything else that can run one:
  `lillignode handoff --to "Codex (api)" --from "Claude Code (web)" --text "Write the tests for parse.rs"`
  (`--text -` reads the words from standard input; `--to lead` names the lead; `lillignode crew` lists the names.) The command writes one file into `handoffs` beside the workspace and ends. It types into no agent. While hand-offs are on, every agent is started with `LILLIGNODE_EXE`, `LILLIGNODE_STATE_DIR` and Lillignode's folder first on its `PATH`, so the command is found.
- **Inside one project it goes at once,** while crew talk is on, and the plan shows it. It waits for you as a card when its words are ones that ask, when a bound is reached, when Lillignode cannot tell which agent sent it, when it is for an agent in another project, or when you chose "Ask me first".
- **A card says** who it is to, who it *says* it is from, and the exact words that will be typed, shown whole. "Change the words" lets you write others in their place.
- **Nothing on a card is typed until you press "Send it to".** Then Lillignode types the words into the receiving agent at once, the way the page's message box does (a paste, then Enter). If you have an unfinished line in that agent, it waits until you send that line or leave it for a minute. The plan shows what became of it, and the window says it too.
- **What Lillignode vouches for:** the words shown are the words typed, exactly, into the agent named; an approval carries a check of the words the page showed, so a card changed since is refused. **What it cannot vouch for:** who wrote a proposal that carries no proof of its sender. Any program running as you can write one, so it waits on a card that says "says it is from".
- **Refused:** words with control characters (an escape sequence could move the receiving agent's cursor or answer its questions), more than 4000 characters, more than 20 waiting, a file over 8 KB.
- Read what agents send each other: one agent can write words meant to steer another. "Ask me first" under a project's plan puts every hand-off there on a card.

### Agents that keep running after Lillignode closes (off unless you ask)

```json
{ "keep_running": true }
```

With this, Lillignode starts a second, background Lillignode of its own the first time it needs one, and every agent runs there:

- **Quit, and you choose.** The menu key, then `q`, asks: `q` again leaves the agents running, `o` turns everything off, and any other key goes back. The line Lillignode leaves names how many keep running, and the next start says how many kept running while it was closed. Closing the terminal window leaves them running too.
- **Turning Lillignode off** stops every agent, in every project, and the background Lillignode with them, so nothing holds your folders. Your projects and files stay, and your agents reopen at the next start. There are four ways: `o` when you quit; the menu key, then Shift+Q; **Turn off** in the page's Settings, which asks first (`"page_can_turn_off": false` takes it away); and `lillignode --off` in any terminal, for when no window is open. `lillignode --off` does not stop Claude Code sessions that run under Claude Code's own service (below); the other three do.
- **Start Lillignode again: they are back,** each with its screen as it is now, and the restore notice says "(still running)". What scrolled off their screens while no window was open is not kept.
- **Closing an agent (x) still stops it.** When no agent is running and no window has been open for 10 seconds, the background Lillignode ends itself.
- **After the computer restarts, nothing is still running.** The background Lillignode is gone with everything else; your agents start again as they always have (Claude Code, Codex and Grok Build continuing their conversations, any other starting fresh).
- **It opens no network port.** A window reaches it through a door of your account alone: a named pipe on Windows, a socket in a private folder on macOS and Linux. It answers only a window that runs the same Lillignode file and gives the key in `host.json` beside the workspace, a file readable by you alone; and a window gives that key only to a host that runs the same file. So a program that reads `host.json` and asks gets nothing.
- **What that does not stop:** a program running as you can still start Lillignode itself and type to it, change the Lillignode file if it may write to it, or reach into an open Lillignode window. The background Lillignode's own memory is closed to your other programs on Windows and Linux, not on macOS, and not to a program run as administrator or root.
- **After an update, or with two copies of Lillignode,** a window does not join a background Lillignode that runs from another file; nor, on Windows, one started as administrator when it was not, or the other way round. It says so, starts nothing, and says how to go on: quit the other one with Shift+Q, which stops its agents.
- What the agents print is kept in that background Lillignode's memory, never on disk.
- **Agents started there get the environment of the window that started the background Lillignode** (its `PATH`, its variables). A change to your environment or to the settings reaches new agents only once it has ended itself and been started again.
- Only one window at a time: a second Lillignode on the same workspace is refused, as it always was. On Windows, a terminal that keeps its programs in a group of its own (some do) may end the background Lillignode when it closes; Lillignode says so when it starts. Quitting with the menu key, then q twice, always leaves the agents running.

### Claude Code under its own background service (off unless you ask)

```json
{ "claude_supervisor": true }
```

Each Claude Code agent is then started the way Claude Code runs a session in the background, `claude --bg`, under a name of Lillignode's, and shown in its row with `claude attach`. Lillignode reads the session's id back from Claude Code's own list (`claude agents --json`) by that name and keeps it with the agent.

- **Quitting Lillignode leaves it running:** only the attach ends. The closing line and the next start say so; starting again attaches to the same session.
- **After the computer restarts,** Claude Code's own service says its sessions stopped; Lillignode starts the agent again under it, continuing its conversation. (Claude Code's docs say a session can be started again from its saved conversation within 48 hours.)
- **Closing the agent (x) asks Claude Code to stop the session.** The menu key, then Shift+Q, quits and stops them all.
- Claude Code calls background sessions a research preview; this follows what it does. Lillignode does not read Claude Code's files.

### Claude Code's own background sessions (off unless you ask)

Claude Code can run a session in the background (`claude --bg`), kept alive by a service of its own, and lists them with `claude agents --json`. With

```json
{ "claude_background": true }
```

Lillignode shows them under the agents in its own window's sidebar, headed "Claude Code sessions". They run on their own and are answered in Claude Code (`claude attach <id>`). The page does not show them:

- **Each one's name and what Claude Code's own list says:** Working, Needs you (with the reason it gives: permission, input, sandbox, worker or dialog), Done, Failed or Stopped. Nothing is worked out from a screen.
- **Unknown when the list cannot be read** (no `claude`, an error, no answer within 10 seconds, or a shape this version does not know), and when it has not been read for 15 seconds: every session already shown stays, marked Unknown, with why. A state word it does not know is Unknown for that session alone. After a list that did not answer, the next is asked for 30 seconds later.
- **It reads, every 3 seconds, and changes nothing:** each read starts `claude agents --json --all`. It never reads Claude Code's files.
- **Only the sessions Lillignode started are listed** (with `claude_supervisor`, below). `"claude_background_all": true` lists every background session of that Claude Code. Interactive sessions are left out.
- Claude Code calls this list a research preview; what it prints may change. Put a program's full path in place of `true` to ask another `claude`.

### Which programs, and how we know

Three levels of evidence, strongest first. Everything checked by hand was on Windows 11 in Windows Terminal, in November and December 2026.

| Program | Status in Lillignode | How we know |
|---|---|---|
| Claude Code 2.1.358, Codex CLI 0.179.0 and Grok Build 2.0.25, together | One project with one of each, on the page: the lead's job handed to the other two and back, a hand-off that waited for a yes, a Codex question answered from its card, and quitting and picking up again. This was Lillignode 0.5.0, before release | **Checked by hand** |
| Claude Code 2.1.325 | Starting, Idle, Working, Needs you with one bell, Done | **Checked by hand** |
| Claude Code 2.1.329 | At its "do you trust this folder" question: Needs you with one bell, then Idle once answered. Nothing else was checked with this version | **Checked by hand** |
| Codex CLI 0.169.0 | The same. It asks permission, and so shows Needs you, only when started with `-a on-request` (see [Codex](#codex)) | **Checked by hand** |
| Grok Build 1.0.77 | The same, but only with `program_status = "on"` in Grok Build's own settings file. Without it Grok Build sent nothing here and showed Unknown | **Checked by hand** |
| Grok Build 2.0.15, with no report sent | Working, Done, and Idle after a turn stopped with Ctrl+C, read from its own log | **Checked by a scripted run** of the real program, December 2026 |
| Pi 1.11.0 | Idle, Working, Needs you at its trust question and at the question described under [Pi](#pi), Done | **Checked by a scripted run** of the real program with a made-up model, December 2026 |
| Antigravity CLI 1.6.3 | Idle, Working, Needs you at its trust question and before a command, Done | **Checked by a scripted run** of the real program with a made-up model, December 2026 |
| OpenCode 2.6.7 | Idle, Working, Needs you before a command and at a question of its own | **Checked by a scripted run** of the real program with a made-up model, December 2026 |
| Copilot CLI 1.0.129 | Idle, Working, Needs you before a command and at a question of its own, Done. Idle at its trust question, which the page shows all the same | **Checked by a scripted run** of the real program with a made-up model, December 2026 |
| Qwen Code 0.31.0 | Idle, Working, Needs you before a command and at a question of its own, Done | **Checked by a scripted run** of the real program with a made-up model, December 2026 |
| Kimi Code 2.11.0 | Idle, Working, Needs you at its trust question, before a command and at a question of its own, Done | **Checked by a scripted run** of the real program with a made-up model, December 2026 |
| A program that prints a report itself | Needs you with one bell, Done | **Checked by hand,** with reports printed from PowerShell |
| omp 18.8.7 and later | Not run in Lillignode | **Checked by source:** the code that sends the reports was read in its public repository |
| Gemini CLI 0.68.0, Cursor's CLI (build of 2026-11-13) | Unknown: each was started once, by script, and sent nothing | **Checked by a scripted run** |
| Devin CLI, Amp | Not run, source not read | **Claimed** by the vendor's changelog (Devin CLI) or by a third-party list (Amp) |

Reading status changes no other program's settings. Reports from a program not in the first eight rows are read the same way and have not been seen by anyone here.

What Lillignode does with a report that is not as expected:

- **A state it does not know** shows "Unknown", never the status before it.
- **A part it does not know is passed over,** as the format asks. A reason for waiting that it does not know still shows Needs you.
- **A message is shown as plain words.** Characters that would draw, move, hide or reorder text become spaces, and a long message is cut.
- **A program that changes status very fast** rings at most three bells in a row, then one every 20 seconds. Its row still shows its latest status.
- **A part of a program that is waiting makes the agent Needs you.** The format lets a program report for each of its parts (a session, a helper agent, a tab), each with its own id. Lillignode keeps the latest report of each part, up to 64 for one agent. If the program itself or any part of it says it is waiting, the row says Needs you, with the bell, and the notice and the status report say that it is a part, give the part's own name in quotes ("a part with no name" if it gave none) and say how long it has waited. A waiting part is shown until it says something else, is withdrawn, or the program ends; it is never ended by a clock, so an old one says "waiting since 52 minutes ago". In the status report, `d` stops showing the parts waiting now, after asking. A part that repeats exactly the same report stays hidden; once it reports something different and waits again, it is shown again. Parts that are working or done do not change the row. A part's id the format does not allow is still read as a part, never as the program. Here Lillignode is stricter than the proposal, which says such a report is ignored: a part that is waiting for you is the one thing not to miss, so a malformed id does not make Lillignode drop it. Built against a stand-in program and not yet seen with a real one.
- **Inside a shell,** Working or Needs you ends when the shell marks its next prompt (shells with prompt marking switched on). Without that, a program that died while Working stays "Working, quiet N min".

What to watch for:

- **Anything that prints a status report into an agent's terminal is read as that agent's status,** for example a file holding those bytes shown raw in a shell. A false Idle could hide a real Needs you.
- **The format is a draft** and can change. A report this Lillignode cannot read shows Unknown.

## Codex

Start Codex CLI like any agent: press `n`, type `codex`, then its options if any (`-a on-request` asks before running commands), then the folder. A program whose file is named `codex` is taken for Codex. With the crew's tools on, Lillignode adds `--no-daemon` when it starts Codex and writes the project's `.codex/config.toml` if you have none there (see [What it touches](#what-it-touches-on-your-machine)).

**Codex asks permission only when it is started with `-a on-request`.** Started plainly it may never ask: a command it is not allowed to run ends its turn, and the row says Done. Lillignode does not add it for you: type it at the options step when you start Codex.

**Checked by hand** with Codex 0.169.0 on Windows 11 in Windows Terminal, started with `-a on-request`: Starting, Idle, Working, Needs you with one bell at an approval, Done, two side by side with Claude Code, and the quit rules. Unknown when signed out was seen by script only. Not seen from real Codex: an error, a question.

What Codex gets, and what it does not:

- **Status, the yellow block and the bell:** yes, as for any program that reports.
- **With hand-offs on, Lillignode starts Codex with `--no-daemon`,** where your Codex has that option. Codex otherwise starts its tools from a background program it shares between its sessions, and Lillignode cannot then tell which Codex a hand-off came from, so each one waits for you. An older Codex without the option is started as before, and its hand-offs ask.
- **On Windows, the two Microsoft files are not needed for Codex's status.** Codex reports without waiting for an answer.
- **Its conversation continues** when Lillignode reopens it or you start it again, with Codex's own `codex resume` and the conversation's id. Where Lillignode has no id for it, it begins a new one.
- **No cost.** It shows "cost unknown", never zero.

What to watch for:

- **Codex says Idle on at least one of its own set-up screens that is waiting for you.** Seen with Codex 0.169.0 at its first-run sandbox question; there may be others. Lillignode shows Idle there, with no yellow block and no bell, because that is what Codex reported. A request for permission while it was working was seen to be reported as it should be.
- **Signed out, Codex reports nothing** (seen with 0.169.0). Its row shows Unknown after 15 seconds, and a notice says so. The same notice appears if Codex is silent for any other reason.
- **History.** Codex draws on a full-screen display, which leaves Lillignode no history to keep. Scroll with Codex's own keys.

## Pi

Start Pi like any agent: press `n`, type `pi`, then the folder. A program whose file is named `pi` is taken for [Pi](https://pi.dev). It runs models from many services: sign in to one with `/login` on Pi's own screen.

**Pi runs every command its model asks for, without asking you.** So Lillignode starts it with a small add-on of its own (`--extension`, for that run only), and Pi then stops to ask before a command that:

- pushes (`git push`, `docker push`)
- deletes (`rm`, `Remove-Item`, `find … -delete`, `gh repo delete`)
- throws changes away (`git reset --hard`, `git clean`, `git checkout -- …`, `git stash drop`)
- publishes (`npm publish`, `cargo publish`, `twine upload`, `gh release create`)
- deploys (`vercel`, `fly deploy`, `npm run deploy`, `kubectl apply`, `terraform apply`)

The question shows the command. It is a Needs you like any other, and you answer it with No or Yes on the page or in Pi's pane. No comes first, so a stray Enter refuses.

What it does not catch:

- **What a script does once it runs.** It goes by the words of the command, so `npm run clean` is not asked about. For the same reason it sometimes asks about a harmless command that holds one of those words.
- **A publishing or deploying tool it does not know by name.**
- **Pi's own file tools,** which can overwrite a file.
- **A command you type yourself** with `!`.
- **A Pi started without the add-on.** Where Lillignode cannot write it, a notice says so.

What else Pi gets: its status by its own reports, its conversation continued when it is started again, its model and tokens read from its own session file, and the crew's tools, through the same add-on. Nothing is written into Pi's settings.

**Checked by a scripted run** of the real Pi 1.11.0 on Linux with a made-up model. Not checked: a real model, Windows, macOS.

## Antigravity

Start Google's [Antigravity CLI](https://antigravity.google/docs/cli/overview) like any agent: press `n`, type `agy`, then the folder. A program whose file is named `agy` is taken for Antigravity. Sign in with `agy login`, or with **Sign in** on the page.

What Antigravity gets:

- **Status and questions.** It reports its own status. Its question before a command can be answered on the page, and an answer that also allows later commands is marked as one.
- **Its conversation, continued.** Antigravity cannot be told which conversation to begin, so Lillignode finds it in Antigravity's own history. With two Antigravity agents in one folder, or more than one conversation since it started, Lillignode cannot tell which is whose. It then starts a new one and says so.
- **Its model and tokens,** read from its own transcript.
- **The crew's tools,** through a file Lillignode writes in the agent's folder, `.agents/mcp_config.json`. A file of yours by that name is left alone, and a notice says the agent has no crew tools.

What to watch for:

- **Its `/mcp` panel opens and closes once after each start.** Antigravity starts its tool servers only with its first message, too late for that message to have the crew's tools. So once it is at its prompt with nothing on its line, Lillignode opens that panel, which starts them, and closes it. If you type at that moment, what you type goes into the panel.
- **Its first-run screens are yours to answer** in Lillignode's window: the colours, and Google's terms with a box about sharing what you write. Lillignode shows Needs you there and types nothing.

**Checked by a scripted run** of the real Antigravity CLI 1.6.3 on Linux with a made-up model. Not checked: a real sign-in, a real model, Windows, macOS.

## OpenCode

Start [OpenCode](https://opencode.ai/docs) like any agent: press `n`, type `opencode`, then the folder. A program whose file is named `opencode` is taken for OpenCode. **It must be OpenCode 2.** OpenCode 1, the npm package `opencode-ai`, shows its help and ends; Lillignode then says which version it needs. OpenCode runs models from many services: connect one with `/connect` on its own screen.

**OpenCode runs commands without asking you, unless its settings say otherwise.** So Lillignode gives it a small add-on for that run, and OpenCode then asks before a command that deletes, throws changes away, pushes, publishes or deploys. These are the same commands as [Pi's](#pi), with the same gaps. What your own settings refuse or ask about stays that way.

What else OpenCode gets:

- **Questions answered on the page.** Allow once, Always allow and Reject before a command, and a question of its own with its answers.
- **Its conversation, continued** when it is started again.
- **Its model and tokens,** kept by the same add-on in Lillignode's own folder.
- **The crew's tools,** given for that run. Nothing is written into OpenCode's settings.

What to watch for:

- **"Always allow" does not cover a delete or a push.** The add-on asks again each time.
- **A long command is answered in OpenCode's pane.** Its question box cuts such a command off with no sign that it did, so the page offers no buttons for it. So is a form with several questions.
- **You choose its model on its own screen,** with `/models`. It takes none when it is started.
- **`--server` leaves the add-on out.** An OpenCode that runs on a server of yours does not ask before it deletes, and a notice says so.
- **If you quit Lillignode but kept agents running, then updated it,** OpenCode may be refused until you stop those agents (`Shift+Q`). The older one could not give it the add-on.

**Checked by a scripted run** of the real OpenCode 2.6.7 on Linux with a made-up model. Not checked: a real account, a real model, Windows, macOS.

## Copilot CLI

Start GitHub's [Copilot CLI](https://docs.github.com/copilot/how-tos/copilot-cli) like any agent: press `n`, type `copilot`, then the folder. A program whose file is named `copilot` is taken for Copilot CLI. Sign in on its own screen, with `/login`.

What Copilot CLI gets:

- **Status and questions.** It reports its own status, and asks by itself before it runs a command that is not read-only. That question, the one about trusting a folder, and its own questions with a list of answers can be answered on the page.
- **Its conversation, continued** when it is started again.
- **Its model and tokens,** read from its own record of the conversation.
- **The crew's tools,** given for that run. Nothing is written into Copilot CLI's settings.

What to watch for:

- **A command too tall for its screen is answered in Copilot CLI's pane.** It shows only part of such a command, so the page offers no buttons for it. Page Down there shows the rest.
- **Lillignode cannot say whether it is signed in.** Copilot CLI has no command that does. When it is not, its own screen says so.
- **A plugin installed from a folder or a link** is listed as installed, even when it is off. Copilot CLI writes that down in a file that can also hold your sign-in, and Lillignode does not read that file.

**Checked by a scripted run** of the real Copilot CLI 1.0.129 on Linux with a made-up model. Not checked: a real account, a real model, Windows, macOS.

## Qwen Code

Start Alibaba's [Qwen Code](https://github.com/QwenLM/qwen-code) like any agent: press `n`, type `qwen`, then the folder. A program whose file is named `qwen` is taken for Qwen Code. It asks on its own screen which account or key to use, and `/auth` there asks again.

What Qwen Code gets:

- **Status and questions.** It reports its own status. Its question before a command, and its own questions with a list of answers, can be answered on the page.
- **Its conversation, continued** when it is started again.
- **Its model and tokens,** read from its own record of the conversation.
- **The crew's tools,** given for that run. Nothing is written into Qwen Code's settings.

What to watch for:

- **It starts in its Auto mode,** in which a model decides which commands run without asking you. Shift+Tab in its pane changes that, or start it with `--approval-mode default` to be asked each time.
- **Lillignode cannot say whether it is signed in.** Qwen Code has no command that does. When it is not, its own screen says so.
- **A very long command is answered in its pane.** Qwen Code shows only the start of a command that does not fit its window, so the page does not offer Yes for one.

**Checked by a scripted run** of the real Qwen Code 0.31.0 on Linux with a made-up model. Not checked: a real account, a real model, Windows, macOS.

## Kimi Code

Start Moonshot AI's [Kimi Code](https://github.com/MoonshotAI/kimi-code) like any agent: press `n`, type `kimi`, then the folder. A program whose file is named `kimi` is taken for Kimi Code. Sign in on its own screen, with `/login`.

What Kimi Code gets:

- **Status and questions.** It reports its own status. Whether it trusts the folder, its question before a command, and its own questions with a list of answers can be answered on the page.
- **Its conversation, continued.** Kimi Code cannot be told which conversation to begin, so Lillignode finds it in Kimi Code's own list. With two Kimi Code agents in one folder, or more than one conversation since it started, Lillignode cannot tell which is whose. It then starts a new one and says so.
- **Its model and tokens,** read from its own record of the conversation.
- **The crew's tools,** through a file Lillignode writes in the agent's folder, `.kimi-code/mcp.json`. A file of yours by that name is left alone, and a notice says the agent has no crew tools.

What to watch for:

- **It asks before it uses a crew tool,** as it does before a command. Its answer "Approve for this session" stops it asking for the rest of the session.
- **Its trust question names a tool server.** That is the crew's: Kimi Code uses the file only in a folder you trust.
- **A long command is answered in its pane.** Kimi Code shows only part of a command that does not fit, so the page does not offer Yes for one.

**Checked by a scripted run** of the real Kimi Code 2.11.0 on Linux with a made-up model. Not checked: a real account, a real model, Windows, macOS.

## Muse Code

Start Meta's Muse Code like any agent: press `n`, type `muse`, then the folder. A program whose file is named `muse` is taken for Muse Code. Sign in on its own screen, with `/login`.

Lillignode knows how to install it and how it is given a model. It starts a new conversation each time, and has no crew tools yet. **Not checked** with the real program: this follows Meta's documentation.

## Known limits in 0.6

These are known and not yet fixed. Please do not report them as security problems.

- **The saved workspace is trusted at launch, within limits.** When Lillignode starts, it runs the agents listed in its workspace file as they are written there: the command, its arguments and its folder. It checks the file first and starts nothing it would never have written itself: a control character in a name, command, argument or folder, a conversation id that is not one it writes, an argument a `.cmd` or `.bat` launcher would act on (`& | < > ^ % "` or a line break), a launcher whose own path holds one of those characters (npm's launchers read their own folder back without quotes, so a folder such as `C:\Users\R&D` would split there), more than 64 agents, or a file over 1 MB. Each such agent stays in the sidebar, not started, with the reason. But a well-formed entry naming another program is started: anyone who can change that file can make Lillignode start a program the next time you open it. The file is in your own user folder (`lillignode --where` says where); keep it there and do not point `LILLIGNODE_STATE_DIR` at a shared folder.
- **A paste can still say anything in plain words.** Where Lillignode sees control characters (Ctrl+C, Ctrl+D, Escape and the like) in a paste, it takes them out and says how many it left out, so a paste cannot interrupt an agent or speak to its terminal. Words that tell an agent to do something are passed on as they are. Paste only what you meant to type.
- **Done means the agent's turn ended.** It may have ended on a question written as ordinary text. Lillignode shows what the agent reports.
- **Codex** asks permission only when started with `-a on-request`. On at least one of its own set-up screens it reports Idle while it waits for an answer. It reports Done for a turn that failed.
- **Pi's question before a command** goes by the command's words. It does not see what a script does once it runs, and a file tool that overwrites a file is not asked about. See [Pi](#pi).
- **OpenCode 1** does not start here, and OpenCode 2 cuts long commands off in its question. See [OpenCode](#opencode).
- **Pi, Antigravity, OpenCode, Copilot CLI, Qwen Code and Kimi Code have not been tried with a real account.** Each was checked by a scripted run of the real program on Linux, with a made-up model.
- **Alerts have not been seen on a real iPhone or iPad.** Everything up to Apple's own service is checked against a stand-in for it.
- **An Android phone has not been tried.** An iPhone and an iPad have been used by hand. Alerts are for those two only.
- **Copilot CLI and Qwen Code** do not say whether they are signed in. See [Copilot CLI](#copilot-cli) and [Qwen Code](#qwen-code).
- **Grok Build** sends no report unless its own status setting is on. For Grok Build 2, Lillignode reads Working, Done and Idle from the log it writes, at most a second late. That log does not say when it waits for you: its questions are read from its screen. Grok Build 1 shows Unknown without the setting.
- **Claude Code 2.1.325** sends no report at its "do you trust this folder" question, so the row does not say it is waiting. 2.1.329 does report there.
- **Gemini CLI and Cursor's CLI** sent no status reports in the versions tried (Gemini CLI 0.68.0, Cursor's CLI build of 2026-11-13, each started once by script). They show Unknown.
- **Cost** has not been compared with Claude Code's own `/usage`. Trust `/usage`.
- **Pasting on Windows.** Windows Terminal hands a paste to Lillignode as ordinary key presses, so Lillignode cannot always tell a paste from typing. In our checks Windows Terminal itself removed Ctrl+D and Esc from pasted text, so Lillignode never saw them and says nothing about them. Text with a tab or a line break in it that arrives in one go is taken as a paste, and its tabs are sent as spaces. A paste that is only a tab is still taken as the Tab key, and typing that arrives all at once with a Tab or Enter in it (over a slow remote link, say) is taken as a paste.
- **A launcher file in a folder whose path holds `&`** (for example `C:\Users\R&D`), or another character the command interpreter acts on, is refused. Start the program itself, not its launcher.
- **Windows is the system checked by hand for each release.** Linux and macOS build and pass the unit tests, the lint and the end-to-end check against a stand-in agent in CI on every change. One tester has run Lillignode by hand on a Mac and it worked. If you try it on yours, please let me know how it went.
- **No Linux download.** Build it from source.
- **The program is not signed,** on Windows or on macOS. See [Get it](#get-it) for what the system may say.
- **The key that lets an agent propose hand-offs is not written down, but your own account can still reach it.** With `"connector": true`, each agent Lillignode starts gets a key of its own. Its hand-off connector is given a ticket, not the key: a file readable by your account alone names Lillignode's private pipe and that launch's ticket, and the connector asks for the key with it. Lillignode answers only the agent's own process or one started inside it, and the key then stays in the connector's memory. A program running under your account can still drive the agent itself, or read the connector's memory, and propose hand-offs as that agent. Inside one project such a hand-off goes at once, within crew talk's limits; "Ask me first" makes it wait for you.
- **An agent started in your home folder gets no crew tools** if it is Codex or Grok Build. Their file there holds the settings for every project, so Lillignode writes nothing to it, and says so.
- **The page as it was in 0.5 has things the new one does not:** the Board, tokens for each agent, and a search over agents. `"page_look": "next"` brings it back.
- **The page can type to your agents as soon as Lillignode starts.** Anyone who has the page's whole address can type to every agent, which for a coding agent can mean running commands as you. The address is new each start and answered on this machine only. `"page_can_type": false` makes the page read only.
- **An agent that sends no status shows as Unknown.** Lillignode does not guess.

## Other limits

- **Windows 11 is the system checked by hand.** Use Windows Terminal (see above).
- **Claude Code is the one agent with cost.** Status is for any program that reports it; see [Status](#status).
- **Codex:** see [Codex](#codex) for what is left out and what to watch for.
- **If `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` is set where you start Lillignode,** Claude Code does not report status and every Claude Code agent shows Unknown. Lillignode leaves your setting alone.
- **Agents stop when you quit.** They reopen next time. Lillignode asks before quitting only while an agent may be in the middle of something.
- **The mouse is not passed to agents,** and history cannot be searched.

## Keys worth knowing

- The menu key, then **j**: the next agent that needs you, coming round after the last.
- The menu key, then **g**: the guided setup. **l**: make the agent in front the lead. **b**: the projects' bots, to give one a job, read what it handed in, or remove it. **q**: quit; if agents would keep running, it asks whether to leave them or turn everything off. **Shift+Q**: turn everything off.

## What it touches on your machine

- It does not ask for, read, or store API keys. Each agent uses the account it already has.
- It sends nothing about you anywhere: no telemetry, no crash reports, no update checks. It uses the internet for three things, each only once you ask: to get a mod, to copy a public repository into a project, and to send alerts to a phone you turned them on from. Every network call it makes is listed in `docs/network-calls.md`, and a test fails on any new one.
- It saves which agents are open, their folders, and their conversation ids. It never saves what an agent printed.
- While the hub or cost is on, it reads Claude Code's own record of each conversation it started, read-only, and keeps only the token counts and the model name.
- It does not change Claude Code's settings file. The crew's tools are given to Claude Code for that start only.
- **For four agents, the crew's tools go in a file in the project:** `.codex/config.toml` (Codex), `.grok/config.toml` (Grok Build), `.agents/mcp_config.json` (Antigravity) or `.kimi-code/mcp.json` (Kimi Code). It holds no key and says that Lillignode wrote it. If that file is already there and is yours, it is left as it is, the agent starts without the crew's tools, and Lillignode says so. `"connector": false` stops this; a file already written stays until you delete it.
- While the hub is on, it reads your agents' own setup files, and changes a skill, or the setting that turns one off, only when you press the button for it.
- While the page is on, it listens on this machine (127.0.0.1) and shows agents' status and screens to a browser here that has its address. It opens no port otherwise, except for a phone you set up (next line). While the page only shows, it keeps one small file of its own, the word in that address; while it can type, act or start teams, the word is new each start and kept nowhere. Text can be sent to an agent from the page only while typing is on, and the page can start agents only while starting is on.
- Only if you turn phone access on, a second port of this machine alone asks for your PIN and passes a phone on to the page, and Tailscale's own program makes that port reachable from devices signed in to your Tailscale account. `phone.json` beside the workspace keeps that it is on and a salted hash of the PIN, never the PIN, and for a phone that gets alerts the address Apple gave it and its keys, readable by you alone.
- It keeps `teams.json` beside the workspace once you save a team; with acting on, the Board's outbox (`board-outbox.jsonl`) and what waits (`board-sent.json`), both readable by you alone.
- A project's name, goal, instructions, team size, Light, Normal or Thorough, and rules, given on its page in the React look, are kept in `projects.json` beside the workspace. The instructions are typed to each agent Lillignode knows there when it starts a new conversation. A file you add on that page is copied into the project's folder, never over one that is there.
- Notes that agents leave are kept in a `notes` folder beside the workspace, one plain Markdown file for each project, at most 50 notes in each. They are given to the project's agents as information, never as orders.
- The bots of your projects, with their jobs and what they handed in, are kept in `bots.json` beside the workspace, and a bot asks for work through files in `bot-calls` there.
- While `handoffs` is on, it reads proposals from a `handoffs` folder beside the workspace, and types the words of a card you approved, or of a hand-off crew talk passed, into the agent it names.
- Only if you switch `keep_running` on, it starts a background Lillignode that keeps your agents running after the window closes, reached through a pipe or socket of your account alone (no network port), with a key kept in `host.json`, readable by you alone; it ends itself when no agent runs and no window is open.
- Only if you switch `claude_background` on, it runs `claude agents --json --all` every 3 seconds and reads what it prints.
- Only if you name them, it starts a program that keeps the Board and a helper; the helper is sent the screen of any agent that reports nothing. Each is given only the environment variables you list, and those are taken out of every agent's environment.
- **A team's commands are shown on the page in full,** with their folders, to anyone with its address: do not put a key in a team's arguments.
- **"Press Enter in …" on the page presses Enter at whatever the agent shows,** a permission question included, where it takes the highlighted choice.

## Checking your changes

```
cargo build --release --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run --release --example e2e
cargo run --release --example page_check
cargo run --release --example handcheck
```

The last three drive the real program against a stand-in agent: the first takes several minutes, the second checks the page and takes about two, and the third does the steps of the hand checks that a script can judge and takes about three. On Windows, run the packaging script with `-BesideBuild` first so it covers status. See [CONTRIBUTING.md](CONTRIBUTING.md) before sending a change, including the rule that tests never touch a real Claude Code setup.

## How it is built

Most of Lillignode's code is written by an AI coding agent, Claude Code, directed by a person. Every change passes the checks above and independent reviews. A release that adds features is checked by hand by a person against real agents; a patch release says in its notes what was checked and how. What has not been checked yet is listed under [Known limits in 0.6](#known-limits-in-06).

## Licence

Copyright 2026 Turnbow Analytics LLC.

Lillignode is under the [Apache License 2.0](LICENSE), from version 0.3.0; see also [NOTICE](NOTICE). It comes with no warranty. Versions 0.1.0 to 0.2.1 were published under the GNU Affero General Public License, version 3, and those releases remain under it as published.

Contributions need no licence agreement: each commit is signed off under the Developer Certificate of Origin. See [CONTRIBUTING.md](CONTRIBUTING.md).

**The name Lillignode and the gnome art are not licensed with the code.** They belong to Turnbow Analytics LLC; the icon in `assets/` and the gnome on the first screen are the gnome art. See [TRADEMARKS.md](TRADEMARKS.md).

The two Microsoft files the Windows packaging script downloads are Microsoft's, under the MIT licence: [packaging/windows/LICENSE-Microsoft-ConPTY.txt](packaging/windows/LICENSE-Microsoft-ConPTY.txt). They are not in this repository.
