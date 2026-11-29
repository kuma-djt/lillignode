// Lillignode's page. It listens to Lillignode on this machine and shows what
// it hears. It sends nothing back, with one exception that Lillignode's
// settings must allow: the Send button under the terminal, which passes on
// the text in its box for the agent named beside it.
//
// Everything an agent wrote is put on the page as text, never as markup.
"use strict";

(() => {
  const el = (id) => document.getElementById(id);
  const contact = el("contact");
  const blocking = el("blocking");
  const blockingList = el("blocking-list");
  const agentsList = el("agents");
  const noAgents = el("no-agents");
  const terminal = el("terminal");
  const terminalNote = el("terminal-note");
  const announce = el("announce");
  let announced = "";
  // Say aloud only what has changed: who is waiting, and whether there is
  // contact. The counts that tick each second are not said.
  function say() {
    const waiting = state ? state.agents.filter((s) => s.running && s.needs_you).map((s) => s.label) : [];
    const words =
      (lostAt !== null ? "Lost contact with Lillignode. " : "") +
      (waiting.length ? "Needs you: " + waiting.join(", ") + "." : "");
    if (words !== announced) {
      announced = words;
      announce.textContent = words;
    }
  }
  const terminalName = el("terminal-name");
  const blockingTitle = el("blocking-title");
  const standing = el("standing");
  const typing = el("typing");
  const typingTo = el("typing-to");
  const typingText = el("typing-text");
  const typingSend = el("typing-send");
  const typingEnter = el("typing-enter");
  const typingSaid = el("typing-said");
  const typingAsk = el("typing-ask");
  const typingQuestion = el("typing-question");

  const READ_ONLY = "Read only. This page shows what Lillignode shows and sends nothing back.";
  const CAN_TYPE =
    "This page can type to your agents: what you send from the message box goes to the agent named on it, " +
    "as if you had typed it in Lillignode.";
  const CAN_ACT =
    "This page can act on your Board: what you press on a card is passed to Lillignode, which adds it to " +
    "the Board's outbox.";
  const CAN_BOTH =
    "This page can type to your agents and act on your Board. Text goes to the agent named on the " +
    "message box; what you press on a card goes to the Board's outbox.";
  const NO_ANSWER =
    "No answer from Lillignode, so it is not known whether this was sent. Look at the agent's terminal " +
    "before sending it again.";
  // Stands for an agent of an earlier run of Lillignode: no agent has it.
  const GONE = Number.MAX_SAFE_INTEGER;

  // After this long without a word, the header says so. Lillignode sends
  // one at least every second.
  const LATE_MS = 3000;
  const RETRY_MS = 2000;

  let stream = null;
  let state = null;        // the last state heard
  let heardAt = null;      // when it was heard, by this page's clock
  let lostAt = null;       // when contact was lost, if it is
  let everHeard = false;
  let chosen = null;       // the agent the reader chose; null follows the agent in front
  let asked = undefined;   // the agent the open stream was asked for
  let run = null;
  let lastEvent = 0;
  let retry = null;        // the one pending look after contact was lost
  // Set once Lillignode is found answering under another word: the word
  // was replaced, so this page's address will never work again.
  let movedOn = false;
  // The agent the text in the box was written for. The box never changes
  // whom it is for by itself: only the reader choosing another agent does.
  let draftFor = null;
  let sending = false;
  let asking = null;       // the send the reader is being asked about: its agent and text
  let drawn = null;        // the screen now drawn in the terminal
  let saidFor = null;      // the agent what is said under the box is about

  // The 16 colours a terminal names, in the order terminals number them.
  const NAMED = [
    // The yellows lean to yellow, away from the orange that means needs you.
    "#1b2733", "#d9655f", "#7fbf7a", "#d9c85f", "#6c9bd9", "#b98ad9", "#4fb3a5", "#d8d2c4",
    "#5d6b78", "#f08a84", "#a3dd9d", "#f0e085", "#93b8ee", "#d3abee", "#7fd6c9", "#f2ead9",
  ];
  const STEPS = [0, 95, 135, 175, 215, 255];
  const hex = (n) => n.toString(16).padStart(2, "0");
  function indexed(i) {
    if (i < 16) return NAMED[i];
    if (i < 232) {
      const n = i - 16;
      return "#" + hex(STEPS[Math.floor(n / 36)]) + hex(STEPS[Math.floor(n / 6) % 6]) + hex(STEPS[n % 6]);
    }
    const grey = 8 + (i - 232) * 10;
    return "#" + hex(grey) + hex(grey) + hex(grey);
  }
  // A colour as it came: nothing for the terminal's own, a number for one
  // of the 256, or three numbers.
  function colour(c) {
    if (c === null || c === undefined) return null;
    if (typeof c === "number") return indexed(c);
    return "#" + hex(c[0]) + hex(c[1]) + hex(c[2]);
  }

  function ago(ms) {
    const s = Math.max(0, Math.floor(ms / 1000));
    if (s < 60) return s + " s";
    const m = Math.floor(s / 60);
    if (m < 60) return m + " min";
    const h = Math.floor(m / 60);
    return h + " h " + (m % 60) + " min";
  }
  const clock = (date) => date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

  // How long ago something Lillignode timed happened: by Lillignode's own
  // clock up to the state, then by this page's clock since it arrived.
  function since(at) {
    if (at === null || at === undefined || !state) return null;
    // Once contact is lost nothing more is known: the count stops there.
    const now = lostAt === null ? Date.now() : lostAt.getTime();
    return state.taken_at - at + (now - heardAt);
  }

  function shownKey() {
    if (!state) return null;
    if (chosen !== null && state.agents.some((s) => s.key === chosen)) return chosen;
    // Not chosen yet: the lead, where there is one, so a message goes to
    // the lead unless another agent is chosen.
    const lead = state.agents.find((s) => s.lead);
    if (lead) return lead.key;
    const front = state.agents.find((s) => s.front);
    return front ? front.key : state.agents.length ? state.agents[0].key : null;
  }

  // Minutes as days, hours and minutes, the largest two that are not zero,
  // as the terminal says them (status.rs, span_minutes).
  function limitSpan(minutes) {
    const d = Math.floor(minutes / 1440), h = Math.floor(minutes / 60) % 24, m = minutes % 60;
    if (d === 0 && h === 0) return m + " min";
    if (d === 0) return m === 0 ? h + " h" : h + " h " + m + " min";
    return h === 0 ? d + " d" : d + " d " + h + " h";
  }

  // An agent's initials: the first letters of its first two words, or the
  // first two letters of one word. "Claude Code" is CC, "reporter" RE.
  function initials(name) {
    const words = String(name || "?").split(/[\s_\-./\\]+/).filter(Boolean);
    // By character, not by half of one: a name with an emoji keeps it whole.
    const first = (w) => Array.from(w)[0] || "";
    const two = words.length > 1 ? first(words[0]) + first(words[1]) : Array.from(words[0] || "?").slice(0, 2).join("");
    return two.toUpperCase();
  }

  // What a row says after the name: the state, and how old it is.
  function stateWords(agent) {
    if (!agent.running) return [agent.words, ""];
    if (agent.needs_you) {
      const waited = since(agent.needs_you_since);
      return ["Needs you", waited === null ? "" : ", waiting " + ago(waited)];
    }
    // A usage limit: when the agent said it resets, at the reader's own
    // time of day, and how far off that is by Lillignode's clock. Past it,
    // what the agent said is still all that is known.
    if (agent.state === "usage-limit") {
      if (agent.resets_at === null || agent.resets_at === undefined) return ["Usage limit", ", reset time not given"];
      const gone = since(agent.resets_at);
      // A day or more ahead, the day is said too.
      const far = gone !== null && -gone >= 86400000;
      const at = new Date(agent.resets_at).toLocaleString([], far
        ? { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }
        : { hour: "numeric", minute: "2-digit" });
      if (gone === null) return ["Usage limit", ", resets " + at];
      if (Math.abs(gone) < 60000) return ["Usage limit", ", resets within a minute (" + at + ")"];
      // Ahead, minutes counted up; past it, whole minutes gone: as the
      // terminal counts them (status.rs, resets_words).
      if (gone < 0) return ["Usage limit", ", resets " + at + " (in " + limitSpan(Math.ceil(-gone / 60000)) + ")"];
      return ["Usage limit", ", the time it gave, " + at + ", passed " + limitSpan(Math.floor(gone / 60000)) + " ago"];
    }
    // A helper's guess: marked as one, after what the agent itself says.
    if (agent.guess && agent.state === "unknown") {
      const still = since(agent.text_changed_at);
      return [agent.words, " · a helper guesses: " + agent.guess + (still === null ? "" : " (screen still " + ago(still) + ")")];
    }
    const age = since(agent.reported_at);
    return [agent.words, age === null ? "" : ", " + ago(age) + " ago"];
  }

  function agentClass(agent) {
    if (!agent.running) return "gone";
    if (agent.needs_you) return "needs-you";
    return agent.state === "working" ? "working" : "";
  }

  function text(tag, cls, words) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    node.textContent = words;
    return node;
  }

  function drawAgents() {
    const shown = shownKey();
    noAgents.hidden = !state || state.agents.length > 0;
    // With no agents: what Lillignode is and the one next step, in place of
    // an empty terminal.
    // Not while contact is lost or the page has stopped: what it would
    // promise ("it appears here at once") would not be so.
    const none = !!state && state.agents.length === 0 && lostAt === null && !movedOn;
    el("first-run").hidden = !none;
    terminal.hidden = none;
    const rows = state ? state.agents : [];
    // Rows are kept and changed in place, so a row keeps the keyboard's
    // place while its words change.
    while (agentsList.children.length > rows.length) agentsList.lastChild.remove();
    rows.forEach((agent, i) => {
      let li = agentsList.children[i];
      if (!li) {
        li = document.createElement("li");
        const button = document.createElement("button");
        button.type = "button";
        const name = text("span", "agent-name", "");
        name.append(text("span", "agent-title", ""), text("span", "agent-folder", ""));
        const line = text("span", "agent-state", "");
        line.append(text("span", "word", ""), text("span", "age", ""));
        button.append(name, line);
        button.addEventListener("click", () => choose(Number(li.dataset.key)));
        li.append(button);
        agentsList.append(li);
      }
      li.dataset.key = String(agent.key);
      // The initials a look may show in a round picture slot, or the
      // agent's own picture where the user has put one in the faces folder.
      li.firstChild.dataset.initials = initials(agent.name);
      if (agent.face) {
        li.firstChild.dataset.face = agent.face;
        li.firstChild.style.setProperty("--face", 'url("face/' + encodeURIComponent(agent.face) + '")');
      } else if (li.firstChild.dataset.face) {
        delete li.firstChild.dataset.face;
        li.firstChild.style.removeProperty("--face");
      }
      li.className = agentClass(agent);
      const button = li.firstChild;
      button.setAttribute("aria-pressed", agent.key === shown ? "true" : "false");
      button.querySelector(".agent-title").textContent = agent.name;
      let badge = button.querySelector(".lead-badge");
      if (agent.lead && !badge) {
        badge = text("span", "lead-badge", "Lead");
        button.querySelector(".agent-name").prepend(badge);
      } else if (!agent.lead && badge) {
        badge.remove();
      }
      button.querySelector(".agent-folder").textContent = agent.folder ? "  " + agent.folder : "";
      const [word, age] = stateWords(agent);
      button.querySelector(".word").textContent = word;
      button.querySelector(".age").textContent = age;
    });
  }

  // Claude Code's own background sessions, only where the settings ask:
  // each one's name and what Claude Code's list says, never a guess. A
  // list that could not be read leaves every session on it Unknown.
  function drawBackground() {
    const list = state ? state.background : null;
    el("background").hidden = !list;
    if (!list) return;
    const read = list.read_at === null ? "" : " Read " + ago(Math.max(0, state.taken_at - list.read_at)) + " ago.";
    let note = "Sessions Claude Code runs on its own (claude --bg). What its list says; answer one in Claude Code, with claude attach." + read;
    if (list.read_at === null) note = "Not read yet.";
    else if (list.unknown) note = "Unknown: " + list.unknown + "." + read + " The names below are from the last time it could be read.";
    el("background-note").textContent = note;
    const none = list.sessions.length === 0 && list.read_at !== null && !list.unknown;
    const rows = none ? [{ title: "None", words: "", state: "", folder: null }] : list.sessions;
    el("background-list").replaceChildren(...rows.map((s) => {
      const li = text("li", "background-row" + (s.state === "needs-you" ? " needs-you" : s.state === "unknown" ? " unknown" : s.state === "failed" ? " failed" : ""), "");
      li.append(text("span", "background-title", s.title));
      if (s.folder) li.append(text("span", "agent-folder", "  in " + s.folder));
      li.append(text("span", "background-state", s.words));
      if (s.state === "unknown" && s.why) li.append(text("p", "reporting-line", s.why));
      if (s.state === "needs-you" && s.id) li.append(text("p", "reporting-line", "Answer it in Claude Code: claude attach " + s.id));
      return li;
    }));
  }

  // Hand-offs, where the settings allow them: one card each, the words
  // shown whole, what became of it, and only the buttons its state allows.
  let handingNow = false;
  function shownWords(words) {
    // Lillignode refuses words with characters that do not show; any that
    // reach here anyway are shown as what they are.
    return words.replace(/[\u00AD\u034F\u061C\u115F\u1160\u180B-\u180F\u200B-\u200F\u2028-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]|[\u{E0000}-\u{E0FFF}]/gu, (c) => "[U+" + c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0") + "]");
  }
  function hand(body, said) {
    if (handingNow || !state || !state.handoffs) return;
    handingNow = true;
    fetch("handoff", {
      method: "POST",
      cache: "no-store",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(Object.assign({ token: state.handoffs.token }, body)),
      signal: AbortSignal.timeout(10000),
    })
      .then((answer) => (answer.ok ? answer.json() : answer.text().then((words) => ({ outcome: "refused", words }))))
      .then((heard) => {
        handingNow = false;
        said(heard.words || (heard.outcome === "sent" ? "Done." : "Nothing was sent."), heard.outcome === "sent");
        draw();
      })
      .catch(() => {
        handingNow = false;
        said("Lillignode did not answer. Nothing was sent.", false);
      });
  }
  // What the last press came to; taken down once the card it was about
  // changes, so it never says "sending" of a card already sent.
  let saidAbout = null;
  function handSaid(words, good, card) {
    const p = el("handoffs-said");
    p.hidden = false;
    p.textContent = words;
    p.classList.toggle("refused", !good);
    saidAbout = card ? { id: card.id, state: card.state } : null;
  }
  function drawHandoffs() {
    const h = state ? state.handoffs : null;
    el("handoffs").hidden = !h;
    el("make-lead").hidden = !h;
    if (!h) return;
    if (saidAbout) {
      const now = h.cards.find((c) => c.id === saidAbout.id);
      if (!now || (now.state !== saidAbout.state && now.state !== "held")) {
        el("handoffs-said").hidden = true;
        saidAbout = null;
      }
    }
    const list = el("handoffs-list");
    // Oldest first, and each card kept where it is: a new one is added at
    // the end, never above the one under the pointer, and a card is drawn
    // again only when what it says changes.
    const cards = h.cards;
    const drawn = new Map([...list.children].filter((li) => li.dataset.id).map((li) => [li.dataset.id, li]));
    [...list.children].filter((li) => !li.dataset.id).forEach((li) => li.remove());
    cards.forEach((c) => {
      const sign = c.state + "|" + c.check + "|" + (c.to_label || "") + "|" + (c.why || "");
      const old = drawn.get(c.id);
      drawn.delete(c.id);
      if (old && old.dataset.sign === sign) {
        if (c.state === "held") old.querySelector(".handoff-state").textContent = "Sending in " + Math.max(0, Math.ceil((c.due - Date.now()) / 1000)) + " s.";
        return;
      }
      const li = cardItem(c);
      li.dataset.sign = sign;
      if (old) old.replaceWith(li);
      else list.append(li);
    });
    drawn.forEach((li) => li.remove());
    function cardItem(c) {
      const li = text("li", "handoff " + c.state, "");
      li.dataset.id = c.id;
      // A card an agent raised for the person: read, never typed anywhere.
      const forYou = String(c.to).trim().toLowerCase() === "you";
      const to = forYou ? "you" : c.to_label || c.to + " (no agent has this name now)";
      li.append(text("p", "handoff-who", (forYou ? "For you" : "To " + to) + (c.from ? " · says it is from " + c.from : " · from: not said")));
      li.append(text("p", "handoff-words", shownWords(c.words)));
      const st = text("p", "handoff-state", "");
      if (c.state === "waiting") st.textContent = forYou ? "For you to read." : "Waiting for you. Nothing has been typed.";
      if (c.state === "held") {
        const left = Math.max(0, Math.ceil((c.due - Date.now()) / 1000));
        st.textContent = c.waiting_for ? "Waiting: you have an unfinished line in " + c.waiting_for + "." : "Sending in " + left + " s.";
      }
      if (c.state === "sending") st.textContent = "Typed into " + c.sent_to + ". Enter follows once it has taken the words in.";
      if (c.state === "sent") st.textContent = "Typed into " + c.sent_to + " at " + new Date(c.sent_at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" }) + ".";
      if (c.state === "not-sent") st.textContent = "Not sent: " + c.why + ".";
      if (c.state === "dismissed") st.textContent = "Dismissed. Nothing was typed.";
      li.append(st);
      const act = (action) => () => hand({ action, id: c.id, check: c.check }, (w, g) => handSaid(w, g, c));
      if (forYou && c.state === "waiting") {
        li.append(button("Got it", "dismiss", act("dismiss")));
      } else if (c.state === "waiting" || c.state === "not-sent") {
        // Approve types into another agent: said on the button, and set
        // apart from Dismiss.
        li.append(button(c.state === "waiting" ? "Approve: type it into " + to : "Approve again", "approve", act("approve")));
        li.append(button("Dismiss", "dismiss", act("dismiss")));
      }
      if (c.state === "held") li.append(button("Undo", "undo", act("undo")));
      return li;
    }
    if (!cards.length) list.replaceChildren(text("li", "quiet", "No hand-offs. An agent proposes one with lillignode handoff; or propose one below."));
    // The form's choices: the crew by name, the lead first for "To".
    const to = el("handoff-to");
    const from = el("handoff-from");
    const names = h.crew.map((a) => a.label + (a.lead ? " (lead)" : ""));
    const keep = (select, options) => {
      const was = select.value;
      if ([...select.options].map((o) => o.value).join("|") === options.map((o) => o[0]).join("|")) return;
      select.replaceChildren(...options.map(([value, words]) => {
        const o = document.createElement("option");
        o.value = value;
        o.textContent = words;
        return o;
      }));
      if (options.some((o) => o[0] === was)) select.value = was;
    };
    keep(to, h.crew.map((a, i) => [a.label, names[i]]));
    keep(from, [["", "You"]].concat(h.crew.map((a, i) => [a.label, names[i]])));
    // Make lead: for the agent the page shows.
    const shown = state.agents.find((a) => a.key === shownKey());
    el("make-lead").hidden = !shown;
    if (shown) el("make-lead").textContent = shown.lead ? "Stop being the lead" : "Make lead";
  }

  el("handoff-add").addEventListener("click", () => {
    const words = el("handoff-words").value;
    hand({ action: "propose", to: el("handoff-to").value, from: el("handoff-from").value, words }, (said, good) => {
      handSaid(said, good);
      if (good) el("handoff-words").value = "";
    });
  });
  el("make-lead").addEventListener("click", () => {
    const shown = state && state.agents.find((a) => a.key === shownKey());
    if (shown) hand({ action: "lead", to: shown.label }, handSaid);
  });

  function drawBlocking() {
    const waiting = state ? state.agents.filter((s) => s.running && s.needs_you) : [];
    const bgWaiting = state && state.background ? state.background.sessions.filter((s) => s.state === "needs-you") : [];
    blockingTitle.textContent = lostAt === null ? "Blocking now" : "Blocking when last heard";
    blockingList.replaceChildren(
      ...waiting.map((agent) => {
        const waited = since(agent.needs_you_since);
        const what = agent.needs ? " needs you: " + agent.needs + "." : " needs you.";
        // A tap on who is waiting opens that agent: a real button, in a list.
        const li = document.createElement("li");
        const open = document.createElement("button");
        open.type = "button";
        open.className = "blocking-open";
        open.textContent = agent.label + what + (waited === null ? "" : " Waiting " + ago(waited) + ".");
        open.addEventListener("click", () => choose(agent.key));
        li.append(open);
        return li;
      }),
      // Claude Code's background sessions shown below that need you: counted
      // here too, and answered in Claude Code.
      ...bgWaiting.map((s) => text("li", "blocking-background", s.title + " (Claude Code session) needs you" + (s.words.includes(": ") ? ": " + s.words.split(": ")[1] : "") + ". Answer it in Claude Code: claude attach " + s.id + ".")),
    );
    const count = waiting.length + bgWaiting.length;
    blocking.hidden = count === 0;
    document.title = count ? "(" + count + " need you) Lillignode" : "Lillignode";
  }

  function drawTerminal() {
    const shown = shownKey();
    const agent = state && state.agents.find((s) => s.key === shown);
    const screen = state && state.screen && state.screen.key === shown ? state.screen : null;
    terminalName.textContent = agent ? agent.label : "";
    if (!agent) {
      terminalNote.textContent = state && state.agents.length ? "Choose an agent to see its terminal." : "";
      terminalNote.hidden = false;
      terminal.replaceChildren();
      drawn = null;
      return;
    }
    const notes = [];
    if (agent.program_note) notes.push(agent.program_note);
    // Why an agent at a usage limit is quiet, where its terminal is seen.
    if (agent.running && agent.state === "usage-limit") notes.push(stateWords(agent).join("") + ".");
    // A helper's guess, where its terminal is seen: said to be a guess.
    if (agent.running && agent.guess && agent.state === "unknown") {
      notes.push("It reports nothing. A helper guesses it is " + agent.guess + ": a guess from its screen, not its own word.");
    }
    if (!screen) notes.push("Waiting for its screen.");
    else if (screen.scrolled_back) {
      notes.push("Someone is reading this agent's history in Lillignode. This is what they see, not its live screen.");
    }
    terminalNote.textContent = notes.join(" ");
    terminalNote.hidden = notes.length === 0;
    if (!screen) {
      terminal.replaceChildren();
      drawn = null;
      return;
    }
    // The same screen as is already drawn: left alone, so text a reader
    // has selected in it stays selected.
    const text = JSON.stringify(screen);
    if (drawn === text) return;
    drawn = text;
    const lines = screen.lines.map((runs, row) => {
      const line = document.createElement("span");
      for (const run of runs) {
        const span = document.createElement("span");
        span.textContent = run.t;
        let fg = colour(run.fg);
        let bg = colour(run.bg);
        if (run.v) [fg, bg] = [bg || "#0E1820", fg || "#F2EAD9"];
        if (fg) span.style.color = fg;
        if (bg) span.style.backgroundColor = bg;
        if (run.b) span.style.fontWeight = "700";
        if (run.d) span.style.opacity = "0.6";
        if (run.i) span.style.fontStyle = "italic";
        if (run.u) span.style.textDecoration = "underline";
        line.append(span);
      }
      line.append(row + 1 < screen.lines.length ? "\n" : "");
      return line;
    });
    terminal.replaceChildren(...lines);
  }

  // One dot and a few words in the header; the whole sentence when contact
  // is lost, since then it matters most.
  const contactWords = el("contact-words");
  function drawContact() {
    document.body.classList.toggle("stale", lostAt !== null);
    contact.title = "";
    if (movedOn) {
      contact.className = "lost";
      contactWords.textContent =
        "This page's address was replaced with a new one, so this page has stopped and will not change again. " +
        "Open the address Lillignode shows now: its menu key, then s.";
      return;
    }
    if (lostAt !== null) {
      contact.className = "lost";
      contactWords.textContent = everHeard
        ? "Lost contact with Lillignode at " + clock(lostAt) + ". What is below is as it was then, and may be wrong now. Trying again."
        : "Cannot reach Lillignode. Nothing is shown. Trying again.";
      return;
    }
    if (heardAt === null) {
      contact.className = "";
      contactWords.textContent = "Waiting to hear from Lillignode.";
      return;
    }
    const quiet = Date.now() - heardAt;
    if (quiet >= LATE_MS) {
      contact.className = "late";
      contactWords.textContent = "No word for " + ago(quiet);
      contact.title = "No word from Lillignode for " + ago(quiet) + ". What is shown may be out of date.";
    } else {
      contact.className = "live";
      // "Last heard" is left out at phone width, where the dot says it.
      contactWords.replaceChildren(text("span", "long", "Last heard "), text("span", "short", "Heard "), ago(quiet) + " ago");
      contact.title = "Last heard from Lillignode " + ago(quiet) + " ago.";
    }
  }

  // The agent a Send would go to: the one the text was written for, or,
  // with the box empty, the one shown.
  function target() {
    return draftFor !== null ? draftFor : shownKey();
  }

  function drawTyping() {
    const token = state ? state.typing : null;
    const acts = !!(state && state.acting);
    standing.textContent = token && acts ? CAN_BOTH : token ? CAN_TYPE : acts ? CAN_ACT : READ_ONLY;
    // Where a program keeps the Board, a press goes to it, not to a file.
    if (acts && board && board.adapter) {
      const onward = board.adapter.name + ", ten seconds later unless you undo it.";
      standing.textContent = token
        ? "This page can type to your agents and act on your Board. Text goes to the agent named on the " +
          "message box; what you press on a card goes to " + onward
        : "This page can act on your Board: what you press on a card is passed to Lillignode, which sends it to " + onward;
    }
    // Starting a saved team is said too, and the page is not called read
    // only while it can.
    const starts = !!(teams && teams.starting);
    if (starts) {
      standing.textContent = standing.textContent === READ_ONLY
        ? "This page can start your saved teams in Lillignode. It sends nothing else."
        : standing.textContent + " It can also start your saved teams.";
    }
    // A helper the settings name is sent agents' screens: said here too,
    // since "sends nothing back" is about the page, not about the helper.
    if (state && state.helper) {
      const h = state.helper;
      standing.textContent += h.stopped
        ? " The helper you named (" + h.name + ") has stopped: no guesses are shown."
        : " A helper you named (" + h.name + ") is sent the screen of any agent that reports nothing, and its guesses are marked as guesses.";
    }
    // The same, in a few words, for a look that cuts the header on a phone.
    const short = [token && acts ? "Can type and act" : token ? "Can type to agents" : acts ? "Can act on the Board" : "Read only"];
    if (acts && board && board.adapter) short.push("sends to " + board.adapter.name);
    if (starts) short.push("starts teams");
    if (state && state.helper) short.push(state.helper.stopped ? "helper stopped" : "helper on");
    standing.dataset.short = short.join(" · ");
    standing.className = token || acts || starts ? "can-type" : "";
    const key = target();
    typing.hidden = !token || key === null;
    if (typing.hidden) return;
    const agent = state.agents.find((s) => s.key === key);
    typingTo.textContent = agent ? "To " + agent.label : "To an agent that is no longer open in Lillignode";
    typingEnter.textContent = agent ? "Press Enter in " + agent.label : "Press Enter";
    typingEnter.disabled = sending || asking !== null || lostAt !== null || movedOn || !agent;
    // Read only, not disabled, while sending or asking: it keeps the keyboard.
    typingText.readOnly = sending || asking !== null;
    typingSend.disabled =
      sending || asking !== null || lostAt !== null || movedOn || typingText.value === "";
    typingAsk.hidden = asking === null;
    // What came of a send is said under that agent's box only.
    typingSaid.hidden = saidFor !== null && saidFor !== key;
  }

  function said(outcome, words) {
    typingSaid.className = outcome;
    typingSaid.textContent = outcome === "ask" ? "" : words;
    typingQuestion.textContent = outcome === "ask" ? words : "";
  }

  // Pass on the text for one agent. `agreed`: the reader was asked whether
  // it may go line by line, and said yes. `enter`: Enter alone, with no
  // text. What Lillignode says came of it is shown as it was said.
  function send(agent, text, agreed, enter = false) {
    if (!state || !state.typing || agent === null || (text === "") !== enter || sending) return;
    sending = true;
    asking = null;
    saidFor = agent;
    said("", "Sending.");
    drawTyping();
    fetch("send", {
      method: "POST",
      cache: "no-store",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: state.typing, run: state.run, agent, text, agreed, enter }),
      signal: AbortSignal.timeout(10000),
    })
      .then((answer) => (answer.ok ? answer.json() : answer.text().then((words) => ({ outcome: "refused", words }))))
      .then((heard) => {
        sending = false;
        if (heard.outcome === "ask") {
          asking = { agent, text };
        } else if (heard.outcome === "sent" && !enter && typingText.value === text) {
          typingText.value = "";
          draftFor = null;
        }
        said(heard.outcome, heard.words);
        drawTyping();
      })
      .catch(() => {
        sending = false;
        said("refused", NO_ANSWER);
        drawTyping();
      });
  }

  typingText.addEventListener("input", () => {
    if (typingText.value === "") {
      draftFor = null;
    } else if (draftFor === null) {
      // From the first letter the text is for the agent shown now, and
      // the page stops following the agent in front.
      draftFor = shownKey();
      chosen = draftFor;
    }
    drawTyping();
  });
  // Ctrl+Enter (or Cmd+Enter) sends; Enter alone makes a new line.
  typingText.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
      e.preventDefault();
      if (!typingSend.disabled) typingSend.click();
    }
  });
  // Enter alone, in the agent named on the button. Never focused for the
  // reader: nothing moves the keyboard to it.
  typingEnter.addEventListener("click", () => {
    const key = target();
    if (key === null || typingEnter.disabled) return;
    // A click leaves the keyboard on the button, where a stray Enter would
    // press it again: it goes back to the box.
    typingText.focus();
    send(key, "", false, true);
  });
  typingSend.addEventListener("click", () => {
    // Text that got into the box without being typed there (dropped, or
    // put back by the browser) is for the agent named beside it now, and
    // stays for that one.
    if (draftFor === null) {
      draftFor = shownKey();
      chosen = draftFor;
    }
    send(draftFor, typingText.value, false);
  });
  el("typing-yes").addEventListener("click", () => {
    if (asking) send(asking.agent, asking.text, true);
  });
  el("typing-no").addEventListener("click", () => {
    asking = null;
    said("refused", "Nothing was sent.");
    drawTyping();
  });

  // What the page can do, said once on the first visit and after that
  // behind "?". Remembered in this browser only; where it cannot be, it is
  // shown once each time the page is opened.
  const about = el("about");
  const aboutOpen = el("about-open");
  const SEEN = "lillignode.about.seen";
  let seen = false;
  try {
    seen = localStorage.getItem(SEEN) === "1";
  } catch {}
  function setAbout(open) {
    about.hidden = !open;
    aboutOpen.setAttribute("aria-expanded", open ? "true" : "false");
    if (!open) {
      seen = true;
      try {
        localStorage.setItem(SEEN, "1");
      } catch {}
    }
  }
  aboutOpen.addEventListener("click", () => setAbout(about.hidden));
  el("about-close").addEventListener("click", () => setAbout(false));
  setAbout(!seen);

  // A notification when an agent comes to need the reader: only where the
  // settings say "page_notify", only after the reader turned it on, which
  // the page offers once, and never more than one for one wait. Waits that
  // began before the page was opened are not notified. Clicking it opens
  // that agent.
  const notifyOffer = el("notify-offer");
  const ASKED = "lillignode.notify.asked";
  let notifyAsked = false;
  try {
    notifyAsked = localStorage.getItem(ASKED) === "1";
  } catch {}
  const canNotify = typeof Notification === "function";
  const notified = new Set();
  let notifySeeded = false;
  let sound = null;
  function chime() {
    try {
      if (!sound) sound = new AudioContext();
      if (sound.state === "suspended") sound.resume();
      const now = sound.currentTime;
      for (const [hz, at] of [[880, 0], [660, 0.18]]) {
        const tone = sound.createOscillator();
        const level = sound.createGain();
        tone.frequency.value = hz;
        level.gain.setValueAtTime(0.12, now + at);
        level.gain.exponentialRampToValueAtTime(0.001, now + at + 0.16);
        tone.connect(level).connect(sound.destination);
        tone.start(now + at);
        tone.stop(now + at + 0.17);
      }
    } catch {}
  }
  function askedNotify() {
    notifyAsked = true;
    try {
      localStorage.setItem(ASKED, "1");
    } catch {}
  }
  el("notify-on").addEventListener("click", () => {
    askedNotify();
    // The sound is made ready now, while the reader is pressing something:
    // a browser lets a page play one only after that.
    try {
      if (!sound) sound = new AudioContext();
    } catch {}
    if (canNotify) Notification.requestPermission().then(drawNotify, drawNotify);
    drawNotify();
  });
  el("notify-later").addEventListener("click", () => {
    askedNotify();
    drawNotify();
  });
  function drawNotify() {
    const on = !!(state && state.notify) && !movedOn;
    notifyOffer.hidden = !on || notifyAsked || !canNotify || Notification.permission !== "default";
    if (!on || !state) return;
    const waiting = state.agents.filter((a) => a.running && a.needs_you);
    const waitOf = (a) => state.run + ":" + a.key + ":" + a.needs_you_since;
    const allowed = canNotify && Notification.permission === "granted" && lostAt === null;
    for (const agent of waiting) {
      const wait = waitOf(agent);
      if (notified.has(wait)) continue;
      notified.add(wait);
      if (!notifySeeded || !allowed) continue;
      const shown = new Notification(agent.label + " needs you", {
        body: agent.needs ? "It needs you: " + agent.needs + "." : "It is waiting for you.",
        tag: "lillignode-" + agent.key,
        silent: false,
      });
      shown.onclick = () => {
        window.focus();
        choose(agent.key);
        shown.close();
      };
      chime();
    }
    notifySeeded = true;
  }

  function draw() {
    drawContact();
    drawBlocking();
    drawAgents();
    drawBackground();
    if (typeof drawHandoffs === "function") drawHandoffs();
    drawPhone();
    drawTerminal();
    drawTyping();
    drawNotify();
    say();
  }

  // At phone width the page is one thing at a time: the list of agents,
  // one agent (its terminal, with the message box at the bottom like a
  // chat), or the Board. Tabs at the bottom switch between the list and the
  // Board; the Board's tab carries how many cards wait. Same page, same
  // data: only what is shown changes.
  const phoneWidth = window.matchMedia("(max-width: 760px)");
  let phoneView = "list";
  const boardCount = el("board-count");
  const tabBadge = document.querySelector("#tab-board .badge");
  function toAct() {
    return board ? [...(board.decide || []), ...(board.yours || [])].filter((c) => !c.sent).length : 0;
  }
  function drawPhone() {
    const phone = phoneWidth.matches;
    const agent = state && state.agents.find((s) => s.key === shownKey());
    // An agent that has gone leaves its view, and its history entry.
    if (phone && phoneView === "agent" && state && !agent) {
      phoneView = "list";
      if (history.state && history.state.lillignode === "agent") history.back();
    }
    document.body.classList.toggle("phone", phone);
    document.body.dataset.view = phone ? phoneView : "";
    // The header, and who is blocking under it, are pinned at the top: their
    // heights, from the layout, so the strip sits below the header.
    const header = document.querySelector("header");
    const headerHeight = phone ? Math.round(header.offsetHeight) : 0;
    const blockingHeight = phone && !blocking.hidden ? Math.round(blocking.offsetHeight) : 0;
    const root = document.documentElement.style;
    root.setProperty("--pinned-header", headerHeight + "px");
    root.setProperty("--pinned-all", headerHeight + blockingHeight + "px");
    root.setProperty("--typing-height", phone && phoneView === "agent" && !typing.hidden ? Math.round(typing.offsetHeight) + "px" : "0px");
    const open = toAct();
    boardCount.hidden = open === 0;
    boardCount.textContent = open + " to act on";
    tabBadge.hidden = open === 0;
    tabBadge.textContent = String(open);
    el("tab-board").setAttribute("aria-label", open ? "Board, " + open + " to act on" : "Board");
    el("tab-agents").setAttribute("aria-pressed", phoneView !== "board" ? "true" : "false");
    el("tab-board").setAttribute("aria-pressed", phoneView === "board" ? "true" : "false");
    el("back-to-agents").textContent = "\u2190 All agents" + (state && state.agents.length > 1 ? " (" + state.agents.length + ")" : "");
  }
  function showAgentView() {
    if (!phoneWidth.matches) return;
    if (phoneView !== "agent") history.pushState({ lillignode: "agent" }, "");
    phoneView = "agent";
    drawPhone();
    window.scrollTo(0, 0);
  }
  function showList() {
    phoneView = "list";
    drawPhone();
    window.scrollTo(0, 0);
  }
  function showBoard() {
    if (history.state && history.state.lillignode === "agent") history.replaceState(null, "");
    phoneView = "board";
    drawPhone();
    window.scrollTo(0, 0);
  }
  el("tab-agents").addEventListener("click", showList);
  el("tab-board").addEventListener("click", showBoard);
  // The count in the header: on a phone the Board's tab; wider, the Board
  // itself, brought into view.
  boardCount.addEventListener("click", () => {
    if (phoneWidth.matches) return showBoard();
    const first = document.querySelector("#board li");
    el("board").scrollIntoView({ block: "start" });
    if (first) first.focus();
  });
  el("back-to-agents").addEventListener("click", () => {
    if (history.state && history.state.lillignode === "agent") history.back();
    else showList();
  });
  // The phone's own Back takes the agent's terminal back to the list.
  window.addEventListener("popstate", () => showList());
  phoneWidth.addEventListener("change", () => drawPhone());
  window.addEventListener("resize", () => drawPhone());
  // A reload while an agent was open starts at the list, with no entry left
  // over for Back to land on.
  if (history.state && history.state.lillignode === "agent") history.replaceState(null, "");

  function choose(key) {
    showAgentView();
    chosen = key;
    // The reader's own choice is the one thing that changes whom the text
    // in the box is for; the label beside it says so.
    if (draftFor !== null) draftFor = key;
    // A question about text for another agent is not left standing under
    // this one's name: it is asked again, of this one, on the next Send.
    if (asking !== null && asking.agent !== key) {
      asking = null;
      said("refused", "Nothing was sent.");
    }
    draw();
    // The stream carries one agent's screen: ask for this one's. While
    // contact is lost the look already pending will ask for it.
    if (lostAt === null && !movedOn && asked !== shownKey()) listen();
  }

  function heard(message) {
    heardAt = Date.now();
    everHeard = true;
    lostAt = null;
    if (message.state) {
      const next = message.state;
      // Lillignode was started again: its address is the same, but agents'
      // keys and event numbers have begun again. Nothing chosen before
      // names the same agent now, so nothing is carried over: text in the
      // box is kept, for no agent, until the reader chooses one.
      if (run !== null && next.run !== run) {
        lastEvent = 0;
        chosen = null;
        asking = null;
        if (draftFor !== null) draftFor = GONE;
      }
      run = next.run;
      for (const event of next.events) lastEvent = Math.max(lastEvent, event.n);
      state = next;
    }
    if (state) state.taken_at = message.at;
    draw();
    // The agent in front changed and the reader has chosen none: follow it.
    if (state && asked !== shownKey()) listen();
  }

  function lost() {
    if (stream) stream.close();
    stream = null;
    if (lostAt === null) lostAt = new Date();
    draw();
    if (movedOn) return;
    clearTimeout(retry);
    retry = setTimeout(lookAgain, RETRY_MS);
  }

  // Ask once, plainly, before listening again. Lillignode started again
  // answers under the same word, and the page carries on; a refusal that
  // is Lillignode's own means the word was replaced.
  function lookAgain() {
    retry = null;
    fetch("state", { cache: "no-store", signal: AbortSignal.timeout(5000) })
      .then((answer) => (answer.status === 404 ? answer.text() : null))
      .then((said) => {
        if (said !== null && said.includes("Lillignode shows its page's address")) {
          movedOn = true;
          draw();
          return;
        }
        listen();
      })
      .catch(() => lost());
  }

  function listen() {
    if (stream) stream.close();
    asked = shownKey();
    const query = "?after=" + lastEvent + (run === null ? "" : "&run=" + run) + (asked === null ? "" : "&agent=" + asked);
    // Beside the page, under its word.
    const mine = new EventSource("stream" + query);
    stream = mine;
    mine.addEventListener("state", (e) => {
      if (stream === mine) heard(JSON.parse(e.data));
    });
    mine.addEventListener("ended", () => {
      if (stream === mine) lost();
    });
    mine.onerror = () => {
      if (stream === mine) lost();
    };
  }

  // The Board: read from Lillignode, which reads it from a file of the
  // user's, every few seconds. What a card says is put on the page as text.
  // Where Lillignode's settings allow it, a card has buttons: what is done
  // is passed to Lillignode, which adds a line to the Board's outbox. This
  // page writes nothing itself.
  const BOARD_MS = 2000;
  const UNDO_MS = 10000;
  const boardNote = el("board-note");
  const boardNotRead = el("board-not-read");
  const boardSaid = el("board-said");
  const KIND_WORDS = { decide: "Decide", fire: "Fire", question: "Question" };
  const ACTION_WORDS = { approve: "Approve", revise: "Revise", hold: "Hold", done: "Done", "got-it": "Got it" };
  const STATUS_WORDS = { revise: "being revised", hold: "on hold", more: "more was asked for" };
  const HELP_WORDS = { approve: "Approve: go ahead.", revise: "Revise: send it back with your note.", hold: "Hold: not now." };
  const HUB = "Approve this one on the Hub";
  // Cards opened whole by a tap, by id.
  const opened = new Set();
  let board = null;        // the Board last heard
  let boardDrawn = "";     // what the Board on the page was drawn from
  let revising = null;     // the card a note is being written for
  let noteDraft = "";      // that note, so far
  let actingNow = false;   // something done to a card is on its way

  // A card due on a day is shown as that day wherever the reader is; one
  // due at a moment, as the day that moment falls on here.
  const day = (ms, whole) =>
    new Date(ms).toLocaleDateString([], { day: "numeric", month: "short", ...(whole ? { timeZone: "UTC" } : {}) });
  // Buttons are offered only where Lillignode's settings allow acting, and
  // not while Lillignode cannot tell which cards were already acted on.
  const canAct = () => !!(state && state.acting) && !(board && board.acting_off);
  // A word from one of the tables above, and nothing for a key it has not.
  const word = (table, key) => (Object.hasOwn(table, key) ? table[key] : "");
  // A click that lands within this long of the Board changing is not taken:
  // the card under the pointer may not be the one that was read.
  const SETTLE_MS = 700;
  let cardsDrawn = "";     // the cards as last drawn, apart from what is waiting
  let cardsChangedAt = 0;  // when they last changed
  const undoable = (card) => !!card.sent && Date.now() - card.sent.at < UNDO_MS;

  // What is said under a card's title: what it is, who raised it, when it
  // is due, and where it stands if it is not simply waiting its turn.
  function metaWords(card, withKind) {
    const parts = [];
    if (withKind) parts.push(word(KIND_WORDS, card.kind) + (card.tier === "next" ? ", next" : ""));
    parts.push("Raised by " + card.raised_by);
    if (card.due_at !== null && card.due_at !== undefined) parts.push("Due " + day(card.due_at, card.due_whole_day));
    if (word(STATUS_WORDS, card.status)) parts.push(word(STATUS_WORDS, card.status));
    return parts.join(" · ");
  }

  function button(words, cls, onClick) {
    const b = text("button", cls, words);
    b.type = "button";
    b.disabled = actingNow || lostAt !== null || movedOn;
    b.addEventListener("click", onClick);
    return b;
  }

  // Pass on what was done to a card, or the undoing of it, and show what
  // Lillignode said came of it.
  function act(card, action, note, undo) {
    if (!canAct() || actingNow) return;
    if (!undo && Date.now() - cardsChangedAt < SETTLE_MS) {
      boardSaid.hidden = false;
      boardSaid.textContent = "The Board had only just changed, so that press was not taken. Read the card, then press again.";
      return;
    }
    actingNow = true;
    drawBoard();
    fetch("act", {
      method: "POST",
      cache: "no-store",
      headers: { "Content-Type": "application/json" },
      // With what was shown of the card: Lillignode refuses if the card
      // with that id now says something else.
      body: JSON.stringify({
        token: state.acting,
        card: card.id,
        action,
        note,
        undo,
        title: card.title,
        recommendation: card.recommendation === undefined ? null : card.recommendation,
      }),
      signal: AbortSignal.timeout(10000),
    })
      .then((answer) => (answer.ok ? answer.json() : answer.text().then((words) => ({ outcome: "refused", words }))))
      .then((heard) => {
        actingNow = false;
        if (heard.outcome === "sent" && revising === card.id) {
          revising = null;
          noteDraft = "";
        }
        // What came of it is said on the card itself; only a refusal by
        // Lillignode, which leaves the card as it was, is said here.
        boardSaid.hidden = heard.outcome === "sent";
        boardSaid.textContent = heard.outcome === "sent" ? "" : heard.words;
        readBoard();
        drawBoard();
      })
      .catch(() => {
        actingNow = false;
        boardSaid.hidden = false;
        boardSaid.textContent =
          "No answer from Lillignode, so it is not known whether this was sent. Wait for the card to change before doing it again.";
        drawBoard();
      });
  }

  // What stands where a card's buttons would: that it was sent and waits,
  // with Undo while there is still time.
  function sentLine(card) {
    const did = word(ACTION_WORDS, card.sent.action) || "something";
    // Where a program keeps the Board: held for its ten seconds first.
    const onward = board && board.adapter ? (board.adapter.actions || []).filter((a) => a.card === card.id).pop() : null;
    const keeper = board && board.adapter ? board.adapter.name : null;
    const left = Math.max(1, Math.ceil((UNDO_MS - (Date.now() - card.sent.at)) / 1000));
    const gone = " It leaves this list when " + keeper + " closes it.";
    const state = onward ? onward.state : "earlier";
    const said = !keeper
      ? (undoable(card) ? did + ": written to the outbox. Undo takes it back." : "Sent, waiting: " + did + ".")
      : {
          held: did + ": goes to " + keeper + " when the count ends.",
          sent: "Sent to " + keeper + ": " + did + ". Waiting for its answer.",
          late: "No answer from " + keeper + " yet: " + did + ".",
          taken: "Taken by " + keeper + ": " + did + "." + gone,
          unsure: "Not known whether " + keeper + " has it: " + did + ". Look there before acting again.",
          earlier: "Sent to " + keeper + " earlier: " + did + "." + gone,
        }[state] || "Sent to " + keeper + ": " + did + ".";
    const line = text("p", "card-sent", said);
    if (canAct() && undoable(card)) {
      line.append(" ", button("Undo (" + left + " s)", "undo", () => act(card, card.sent.action, "", true)));
    }
    return line;
  }

  // The newest thing the Board's keeper said of an action on this card,
  // when it was a refusal (or the action never went), not yet dismissed.
  const dismissed = new Map();
  function refusalOf(card) {
    if (!board || !board.adapter || card.sent) return null;
    const mine = (board.adapter.actions || []).filter((a) => a.card === card.id);
    const last = mine[mine.length - 1];
    if (!last || (last.state !== "refused" && last.state !== "not-sent")) return null;
    const key = mine.length + "|" + last.words;
    return dismissed.get(card.id) === key ? null : { ...last, key };
  }
  // On the card: that it was refused, why in the keeper's own words, and
  // what to do now.
  function refusalBox(card, refusal) {
    const keeper = board.adapter.name;
    const box = text("div", "card-refused", "");
    box.setAttribute("role", "status");
    const lead = "Refused by " + keeper + ": ";
    const why = refusal.state === "refused" && refusal.words.startsWith(lead) ? refusal.words.slice(lead.length) : refusal.words;
    const did = word(ACTION_WORDS, refusal.action) || refusal.action;
    box.append(text("strong", "", refusal.state === "refused" ? "Refused by " + keeper : did + " was not sent"));
    box.append(text("p", "card-refused-why", why));
    box.append(text("p", "card-help", "Dismiss this, try again, or open it on " + keeper + " yourself."));
    const row = text("div", "card-actions", "");
    row.append(
      button("Dismiss", "main", () => {
        dismissed.set(card.id, refusal.key);
        drawBoard();
      }),
      button("Try again", "", () => {
        dismissed.set(card.id, refusal.key);
        if (refusal.action === "revise") {
          revising = card.id;
          noteDraft = "";
          drawBoard();
        } else {
          act(card, refusal.action, "", false);
        }
      }),
    );
    box.append(row);
    return box;
  }

  function decideCard(card) {
    const li = document.createElement("li");
    li.className = "card " + (Object.hasOwn(KIND_WORDS, card.kind) ? card.kind : "") + (card.sent ? " waiting" : "") + (undoable(card) ? " held" : "");
    li.dataset.id = card.id;
    li.append(text("strong", "card-title", card.title));
    if (card.recommendation) {
      const said = text("p", "card-recommendation", card.recommendation);
      said.title = card.recommendation;
      li.append(said);
    }
    const meta = text("p", "card-meta", "");
    meta.append(text("span", "card-kind", word(KIND_WORDS, card.kind) + (card.tier === "next" ? ", next" : "")));
    meta.append(" · " + metaWords(card, false));
    li.append(meta);
    const refusal = refusalOf(card);
    if (card.sent) {
      li.append(sentLine(card));
    } else if (refusal && revising !== card.id) {
      li.append(refusalBox(card, refusal));
    } else if (canAct() && revising === card.id) {
      const row = text("div", "card-actions", "");
      const note = document.createElement("input");
      note.className = "note";
      note.type = "text";
      note.maxLength = 280;
      note.value = noteDraft;
      note.placeholder = "What should change?";
      note.setAttribute("aria-label", "What should change in: " + card.title);
      note.addEventListener("input", () => {
        noteDraft = note.value;
      });
      const sendNote = () => act(card, "revise", noteDraft, false);
      note.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          sendNote();
        }
      });
      row.append(note, button("Send note", "main", sendNote), button("Cancel", "", () => {
        revising = null;
        noteDraft = "";
        drawBoard();
      }));
      li.append(row);
    } else if (card.hub_only) {
      // Not from here, whatever the settings: Lillignode refuses it too.
      li.append(text("p", "card-hub", HUB));
    } else if (canAct()) {
      // The buttons this card allows as it stands: a card on hold is not
      // offered Hold. Lillignode says which, and refuses any other.
      const allowed = (card.actions || []).filter((a) => Object.hasOwn(HELP_WORDS, a));
      const row = text("div", "card-actions", "");
      for (const a of allowed) {
        if (a === "approve") row.append(button("Approve", "main", () => act(card, "approve", "", false)));
        if (a === "revise") {
          row.append(
            button("Revise", "", () => {
              revising = card.id;
              noteDraft = "";
              drawBoard();
              const note = document.querySelector("#board input.note");
              if (note) note.focus();
            }),
          );
        }
        if (a === "hold") row.append(button("Hold", "", () => act(card, "hold", "", false)));
      }
      li.append(row, text("p", "card-help", allowed.map((a) => HELP_WORDS[a]).join(" ")));
    }
    openable(li, card);
    return li;
  }

  // A tap on a card, not on one of its buttons or its note, opens it whole:
  // its title and recommendation, not cut. Another tap closes it. It can be
  // reached and opened from the keyboard too.
  function openable(li, card) {
    li.tabIndex = 0;
    li.setAttribute("aria-expanded", opened.has(card.id) ? "true" : "false");
    if (opened.has(card.id)) li.classList.add("opened");
    const toggle = () => {
      if (opened.has(card.id)) opened.delete(card.id);
      else opened.add(card.id);
      drawBoard();
      const again = [...document.querySelectorAll("#board li")].find((x) => x.dataset.id === card.id);
      if (again) again.focus();
    };
    li.addEventListener("click", (e) => {
      if (e.target.closest("button, input")) return;
      toggle();
    });
    li.addEventListener("keydown", (e) => {
      if (e.target === li && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault();
        toggle();
      }
    });
  }

  // A row of one of the two lists: its title, who raised it, and the one
  // thing that can be done to it.
  function listRow(card, action, words) {
    const li = document.createElement("li");
    li.dataset.id = card.id;
    li.className = ((card.sent ? "waiting" : "") + (undoable(card) ? " held" : "")).trim();
    li.append(text("span", "card-title", card.title));
    const foot = text("div", "card-foot", "");
    foot.append(text("span", "card-meta", metaWords(card, false) + (card.tier === "next" && action === "done" ? " · next" : "")));
    const refusal = refusalOf(card);
    if (card.sent) foot.append(sentLine(card));
    else if (refusal) {
      // said under the row, below
    } else if (card.hub_only) foot.append(text("span", "card-hub", HUB));
    else if (canAct() && (card.actions || []).includes(action)) foot.append(button(words, "", () => act(card, action, "", false)));
    li.append(foot);
    if (refusal) li.append(refusalBox(card, refusal));
    openable(li, card);
    return li;
  }

  function drawBoard() {
    if (!board) return;
    // Drawn again only when what it would show has changed, so text a
    // reader has selected, or a note being written, is left alone.
    // The seconds left to undo each card: so a countdown is drawn again.
    const now = [...board.decide, ...board.yours, ...board.know]
      .filter(undoable)
      .map((c) => c.id + ":" + Math.ceil((UNDO_MS - (Date.now() - c.sent.at)) / 1000));
    const from = JSON.stringify([board, canAct(), now, revising, actingNow, lostAt !== null, movedOn, [...opened], [...dismissed]]);
    if (from === boardDrawn) return;
    boardDrawn = from;
    // When the cards themselves last changed: what each says and where it
    // stands, not whether one is waiting or can still be undone.
    const cards = JSON.stringify([board.decide, board.yours, board.know].map((part) => part.map((c) => [c.id, c.title, c.recommendation])));
    if (cards !== cardsDrawn) {
      if (cardsDrawn !== "") cardsChangedAt = Date.now();
      cardsDrawn = cards;
    }
    const focused = document.activeElement && document.activeElement.classList.contains("note");
    boardNote.hidden = !(board.problem || board.empty);
    boardNote.textContent = board.problem || (board.empty ? emptyBoardWords() : "");
    const part = (id, cards, row) => {
      el(id).hidden = cards.length === 0;
      el(id + "-list").replaceChildren(...cards.map(row));
    };
    // A note is for a card that is still there to be revised.
    if (revising !== null && !board.decide.some((c) => c.id === revising && !c.sent)) {
      revising = null;
      noteDraft = "";
    }
    part("board-decide", board.decide, decideCard);
    part("board-yours", board.yours, (card) => listRow(card, "done", "✓ Done"));
    part("board-know", board.know, (card) => listRow(card, "got-it", "Got it"));
    drawAdapter();
    const under = [board.not_read, board.acting_off].filter(Boolean).join(" ");
    boardNotRead.hidden = under === "";
    boardNotRead.textContent = under;
    if (focused) {
      const note = document.querySelector("#board input.note");
      if (note) note.focus();
    }
  }

  // Where an adapter keeps the Board: who reports through it, and what came
  // of each action. Ages are counted against Lillignode's clock, not the
  // page's, so a page whose own clock is wrong still says them right; the
  // times themselves are the service's.
  function drawAdapter() {
    const adapter = board.adapter;
    const reporting = adapter ? adapter.reporting || [] : [];
    el("reporting").hidden = reporting.length === 0;
    el("reporting-title").textContent = "Reporting through " + (adapter ? adapter.name : "the adapter");
    el("reporting-list").replaceChildren(...reporting.map((r) => {
      const li = text("li", "reporting-row", "");
      li.append(text("span", "reporting-agent", r.agent));
      const age = r.at === null || r.at === undefined ? "" : " " + ago(Math.max(0, adapter.now - r.at)) + " ago";
      li.append(text("span", "reporting-age quiet", age));
      li.append(text("p", "reporting-line", r.line || "(nothing said)"));
      return li;
    }));
    // What came of each action is said on its card, not in a list here.
    const quiet = adapter && adapter.board_quiet_secs !== null && adapter.board_quiet_secs >= 15
      ? "The Board was last heard from " + adapter.name + " " + ago(adapter.board_quiet_secs * 1000) + " ago" +
        (adapter.board_quiet_secs >= 60 ? "; nothing on it can be acted on until it is heard from again." : ".")
      : null;
    const trouble = adapter && adapter.problem
      ? adapter.problem + " The Board below is as it last came" +
        (adapter.board_quiet_secs !== null ? ", " + ago(adapter.board_quiet_secs * 1000) + " ago" : "") +
        "; nothing on it can be acted on until it comes through again."
      : quiet;
    const said = adapter && [adapter.stopped, trouble].filter(Boolean).join(" ");
    if (said && !board.problem) {
      boardNote.hidden = false;
      boardNote.textContent = said;
    }
    boardNote.classList.toggle("board-trouble", !!said);
  }

  // What an empty Board says: where cards come from, so a reader who has
  // none yet knows how they would appear.
  function emptyBoardWords() {
    if (board.adapter) return "Nothing on the Board at " + board.adapter.name + ".";
    if (!board.no_file) return "Nothing open on the Board.";
    return "Nothing on the Board. The Board shows things to decide and to do, from a file you keep " +
      "(board.json, beside your workspace: lillignode --where says where) or from a program your settings name. " +
      "None is needed to run agents.";
  }

  // The saved teams: read every few seconds, as the Board is. Start is
  // offered only where the settings allow it, with the token that came
  // with the list.
  let teams = null;
  let startingNow = false;
  // The team whose Start was pressed once and waits for "Yes, start", and
  // what the last start of each team came to, with when.
  let askingFor = null;
  const teamSaid = new Map();
  // How many of a team's agents are running now, as the agents' list has them.
  function runningOf(team) {
    if (!state) return 0;
    const free = state.agents.filter((a) => a.running).map((a) => a.label);
    let n = 0;
    for (const agent of team.agents) {
      const at = free.indexOf(agent.label);
      if (at >= 0) { free.splice(at, 1); n += 1; }
    }
    return n;
  }
  // What a team's agent runs, with its program by name, not its whole
  // path; the whole of it is kept for a pointer resting on it.
  function shortRuns(runs) {
    const quoted = runs.startsWith('"');
    const end = quoted ? runs.indexOf('"', 1) : runs.indexOf(" ");
    const program = quoted ? runs.slice(1, end < 0 ? undefined : end) : runs.slice(0, end < 0 ? undefined : end);
    const rest = end < 0 ? "" : runs.slice(end + (quoted ? 1 : 0));
    return program.split(/[\\/]/).pop() + rest;
  }
  // How long a team's "Started" stays under it.
  const STARTED_MS = 8000;
  function drawTeams() {
    const section = el("teams");
    const list = teams ? teams.teams || [] : [];
    section.hidden = list.length === 0 && !(teams && teams.problem);
    if (askingFor && !list.some((t) => t.name === askingFor)) askingFor = null;
    const rows = list.map((team) => {
      const li = text("li", "team-row", "");
      const head = text("div", "team-head", "");
      head.append(text("span", "team-name", team.name));
      const running = runningOf(team);
      head.append(text("span", "team-running quiet", running + " of " + team.agents.length + " running"));
      const off = startingNow || lostAt !== null || movedOn;
      if (teams.starting && askingFor !== team.name) {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "team-start";
        b.textContent = "Start";
        b.disabled = off;
        b.setAttribute("aria-label", "Start the team " + team.name);
        b.addEventListener("click", () => { askingFor = team.name; drawTeams(); });
        head.append(b);
      }
      // What each agent runs, in full, and where: what Start starts.
      const agents = document.createElement("ul");
      agents.className = "team-agents";
      for (const agent of team.agents) {
        const line = text("li", "team-agent", "");
        const runs = text("code", "team-runs", shortRuns(agent.runs));
        runs.title = agent.runs;
        line.append(runs);
        if (agent.folder) {
          const folder = text("span", "quiet", " in the folder " + agent.folder);
          if (agent.folder_path) folder.title = agent.folder_path;
          line.append(folder);
        }
        agents.append(line);
      }
      li.append(head, agents);
      // Start asks first, here, under the team: one tap never starts programs.
      if (teams.starting && askingFor === team.name) {
        const toStart = team.agents.length - running;
        const ask = text("div", "team-ask", "");
        ask.append(text("p", "", toStart === 0
          ? "All of it is running already: nothing would start."
          : "Start " + (toStart === 1 ? "1 program" : toStart + " programs") + " as listed above, each in a new conversation?"));
        const yes = document.createElement("button");
        yes.type = "button";
        yes.className = "team-yes";
        yes.textContent = "Yes, start";
        yes.disabled = off || toStart === 0;
        yes.addEventListener("click", () => startTeam(team));
        const no = document.createElement("button");
        no.type = "button";
        no.className = "team-no";
        no.textContent = "Cancel";
        no.addEventListener("click", () => { askingFor = null; drawTeams(); });
        ask.append(yes, no);
        li.append(ask);
      }
      const said = teamSaid.get(team.name);
      // A start that went through is said for a few seconds, then the team
      // is as it was; a refusal stays until the next press.
      if (said && said.ok && Date.now() - said.at.getTime() > STARTED_MS) teamSaid.delete(team.name);
      else if (said) {
        const line = text("p", "team-said", said.words + " (" + clock(said.at) + ")");
        line.setAttribute("role", "status");
        li.append(line);
      }
      return li;
    });
    if (teams && teams.problem) rows.push(text("li", "team-problem", teams.problem));
    el("teams-list").replaceChildren(...rows);
  }
  function startTeam(team) {
    if (!teams || !teams.starting || !state || startingNow) return;
    startingNow = true;
    askingFor = null;
    drawTeams();
    const say = (words, ok = false) => teamSaid.set(team.name, { words, at: new Date(), ok });
    fetch("start", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: teams.starting, run: String(state.run), name: team.name, shown: team.shown }),
      signal: AbortSignal.timeout(15000),
    })
      .then((answer) => (answer.ok ? answer.json() : answer.text().then((words) => ({ outcome: "refused", words }))))
      .then((heard) => say(heard.words, heard.outcome === "sent"))
      .catch(() => say("No answer from Lillignode, so it is not known whether the team was started. Look at the agents before pressing it again."))
      .finally(() => {
        startingNow = false;
        drawTeams();
        readTeams();
      });
  }
  function readTeams() {
    if (movedOn || lostAt !== null) return;
    fetch("teams", { cache: "no-store", signal: AbortSignal.timeout(5000) })
      .then((answer) => (answer.ok ? answer.json() : null))
      .then((heard) => {
        if (heard) {
          teams = heard;
          drawTeams();
        }
      })
      .catch(() => {});
  }
  setInterval(readTeams, BOARD_MS);
  readTeams();

  function readBoard() {
    if (movedOn || lostAt !== null) return;
    fetch("board", { cache: "no-store", signal: AbortSignal.timeout(5000) })
      .then((answer) => (answer.ok ? answer.json() : null))
      .then((heard) => {
        if (heard && heard.board) {
          board = heard.board;
          drawBoard();
        }
      })
      .catch(() => {});
  }

  setInterval(drawBoard, 1000);
  setInterval(draw, 1000);
  setInterval(readBoard, BOARD_MS);
  draw();
  listen();
  readBoard();
})();
