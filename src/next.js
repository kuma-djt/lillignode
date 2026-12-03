// Lillignode's page, the next look (page_look "next"). The same data and the same
// ways of sending as the page beside it: what an agent wrote is put on the page as
// text, never as markup; nothing is sent unless Lillignode's settings allow it and
// its token came with the data.
"use strict";

(() => {
  const $ = (id) => document.getElementById(id);
  const h = (tag, cls, words) => { const e = document.createElement(tag); if (cls) e.className = cls; if (words !== undefined) e.textContent = words; return e; };
  const svg = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; };
  const C = { orange: "#E39A55", teal: "#4FB3A5", copper: "#C17B3E" };

  // ---------- signs, icons, the cap ----------
  const SIGN = {
    work: `<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><path d="M6 1.25a4.75 4.75 0 1 1-4.75 4.75" stroke="${C.teal}" stroke-width="1.8" stroke-linecap="round"/></svg>`,
    need: `<svg width="12" height="12" viewBox="0 0 12 12"><rect x="5" y="1" width="2" height="6.5" rx="1" fill="${C.orange}"/><circle cx="6" cy="9.8" r="1.15" fill="${C.orange}"/></svg>`,
    done: '<svg width="12" height="12" viewBox="0 0 12 12"><circle cx="6" cy="6" r="3.75" fill="currentColor"/></svg>',
    idle: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="3.5" stroke="currentColor" stroke-opacity=".6" stroke-width="1.5"/></svg>',
    stop: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><rect x="1" y="1" width="10" height="10" rx="2" stroke="currentColor" stroke-width="1.4"/><path d="M4 4l4 4M8 4l-4 4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg>',
    unknown: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="5" stroke="currentColor" stroke-opacity=".45" stroke-width="1.2" stroke-dasharray="2 1.6"/><path d="M4.7 4.6a1.4 1.4 0 1 1 1.9 1.3c-.4.2-.6.4-.6.8v.2" stroke="currentColor" stroke-opacity=".7" stroke-width="1.1" stroke-linecap="round"/><circle cx="6" cy="8.6" r=".7" fill="currentColor" fill-opacity=".7"/></svg>',
    start: '<svg width="12" height="12" viewBox="0 0 12 12"><circle cx="2" cy="6" r="1.2" fill="currentColor"/><circle cx="6" cy="6" r="1.2" fill="currentColor"/><circle cx="10" cy="6" r="1.2" fill="currentColor"/></svg>',
    exit: '<svg width="12" height="12" viewBox="0 0 12 12"><rect x="2.5" y="5.3" width="7" height="1.4" rx=".7" fill="currentColor" fill-opacity=".45"/></svg>',
  };
  const WORD = { work: "Working", need: "Needs you", done: "Done", idle: "Idle", stop: "Stopped", unknown: "No report", start: "Starting", exit: "Exited" };
  const PROG = {
    ring: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="4" stroke="currentColor" stroke-width="1.6"/><circle cx="6" cy="6" r="1.3" fill="currentColor"/></svg>',
    hex: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.3 10.2 3.7v4.6L6 10.7 1.8 8.3V3.7z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    prompt: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M2 3.5 5 6 2 8.5M6.5 9h4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    spark: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.5v9M1.5 6h9M2.9 2.9l6.2 6.2M9.1 2.9 2.9 9.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>',
  };
  const HAT = (w = 11) => `<svg class="hat" width="${w}" height="${w}" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 10.2C3 7 4.6 3.6 7.4 1.6c.9-.6 2 .1 1.6 1.1L7.2 6.4 9.6 10.2z" fill="${C.copper}"/><rect x="0.6" y="9.4" width="10.8" height="2" rx="1" fill="${C.copper}"/></svg>`;
  const MARK = `<svg width="16" height="16" viewBox="0 0 18 18" fill="none" aria-hidden="true"><path d="M3 14.5 9 2.5l6 12" stroke="${C.copper}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/><path d="M2 14.5h14" stroke="${C.copper}" stroke-width="2.2" stroke-linecap="round"/></svg>`;

  // The program, by its kind and name: shapes only, no product's logo.
  const progOf = (a) => (a.kind === "claude-code" ? "ring" : a.kind === "codex" ? "hex" : /grok/i.test(a.name || "") ? "prompt" : "spark");
  // From the program a setup runs, not from a name it was given.
  const progOfRuns = (runs) => { const r = (runs || "").toLowerCase(); return /claude/.test(r) ? "ring" : /codex/.test(r) ? "hex" : /grok/.test(r) ? "prompt" : r ? "spark" : null; };
  const progOfName = (name) => (/claude/i.test(name) ? "ring" : /codex/i.test(name) ? "hex" : /grok/i.test(name) ? "prompt" : "spark");
  function stateOf(a) {
    if (!a.running) return a.state === "not-started" ? "stop" : "exit";
    return { "needs-you": "need", working: "work", done: "done", idle: "idle", starting: "start", error: "stop", "usage-limit": "stop", unknown: "unknown" }[a.state] || "unknown";
  }
  function sign(s) { const e = h("span", "sg" + (s === "work" ? " work" : s === "start" ? " start" : "")); e.title = WORD[s]; e.append(svg(SIGN[s])); return e; }
  // A project is its full folder path, never its last name: two folders called "work" are two projects.
  function proj(a) { return (a && (a.folder_shown || a.folder)) || ""; }
  function sameProj(x, y) { return proj(x) === proj(y); }
  // The same folder however it is written: either slash, any case on Windows, a separator at the
  // end, "." and "..". The engine checks again with the folder as it is on disk.
  function folderKey(p) {
    let t = String(p || "").trim(); if (!t) return "";
    const win = /^[a-zA-Z]:/.test(t) || t.includes("\\");
    t = t.replace(/\\/g, "/");
    const root = t.startsWith("//") ? "//" : t.startsWith("/") ? "/" : "";
    const out = [];
    for (const part of t.split("/")) { if (!part || part === ".") continue; if (part === "..") out.pop(); else out.push(part); }
    t = root + out.join("/");
    return win ? t.toLowerCase() : t;
  }
  // The crew running in a folder, if one is: its project as the list shows it, its lead, and
  // whether the folder was written another way than the project's own.
  function crewAt(typed) {
    const k = folderKey(typed); if (!k) return null;
    const there = (state ? state.agents : []).filter((a) => a.running && (folderKey(a.folder_path) === k || folderKey(a.folder_shown) === k));
    if (!there.length) return null;
    const lead = there.find((a) => a.lead);
    return { key: k, shown: proj(there[0]), name: projName(there[0]) || proj(there[0]), lead: lead ? lead.name : "", other: ![there[0].folder_path, there[0].folder_shown].includes(String(typed).trim()) };
  }
  // The sentences that say so, the same everywhere a crew can start.
  const crewThereLine = (c) => c.shown + " already has a crew running, " + (c.lead ? "led by " + c.lead : "with no lead") + ".";
  const joinsLine = (c, first) => "Joins " + c.name + ". " + (c.lead ? c.lead + " stays the lead." : "It has no lead: " + (first || "the first") + " becomes its lead.");
  // The shortest ending of a project's path that no other open project shares ("work", or "shop\work").
  function projName(a) {
    const full = proj(a); if (!full) return "";
    const parts = (p) => p.split(/[\\/]+/).filter(Boolean);
    const mine = parts(full);
    const others = [...new Set((state ? state.agents : []).map(proj))].filter((p) => p && p !== full).map(parts);
    for (let n = 1; n <= mine.length; n++) {
      const tail = mine.slice(-n).join("/");
      if (!others.some((o) => o.slice(-n).join("/") === tail)) return mine.slice(-n).join(full.includes("\\") ? "\\" : "/");
    }
    return full;
  }
  function ico(prog, lead, big) { const e = h("span", "ico" + (big ? " big" : "")); e.append(svg(PROG[prog])); if (lead) e.append(svg(HAT(big ? 13 : 10))); return e; }

  // Ages: by Lillignode's clock up to the state, then this page's since it came.
  function since(at) { if (at == null || !state) return null; return state.taken_at - at + (Date.now() - heardAt); }
  function short(ms) {
    if (ms == null) return "";
    const s = Math.max(0, Math.floor(ms / 1000));
    if (s < 45) return "now";
    const m = Math.round(s / 60); if (m < 60) return m + "m";
    const hrs = Math.floor(m / 60); if (hrs < 24) return hrs + "h";
    return Math.floor(hrs / 24) + "d";
  }

  // ---------- state, as the page beside this one hears it ----------
  let state = null, heardAt = 0, run = null, lastEvent = 0, stream = null, lostAt = null, movedOn = false, retry = null;
  let chosen = null, asked = undefined, filterNeed = false, findWords = "";
  // The Agents view (pass 8's agent tiles): shown or not, and each tile kept by agent.
  let showTiles = false;
  const tileEls = new Map();
  const seen = new Map();      // what of each agent's screen the reader has looked at
  const prevState = new Map(); // each agent's sign when last drawn, to flash a change
  let board = null;

  function shownKey() {
    if (!state) return null;
    if (chosen !== null && state.agents.some((a) => a.key === chosen)) return chosen;
    const lead = state.agents.find((a) => a.lead);
    if (lead) return lead.key;
    const front = state.agents.find((a) => a.front);
    return front ? front.key : state.agents.length ? state.agents[0].key : null;
  }
  function listen() {
    if (stream) stream.close();
    asked = shownKey();
    const q = "?after=" + lastEvent + (run === null ? "" : "&run=" + run) + (asked === null ? "" : "&agent=" + asked);
    const mine = new EventSource("stream" + q);
    stream = mine;
    mine.addEventListener("state", (e) => { if (stream === mine) heard(JSON.parse(e.data)); });
    mine.addEventListener("ended", () => { if (stream === mine) lost(); });
    mine.onerror = () => { if (stream === mine) lost(); };
  }
  function heard(message) {
    heardAt = Date.now(); lostAt = null;
    if (message.state) {
      const next = message.state;
      if (run !== null && next.run !== run) { lastEvent = 0; chosen = null; }
      run = next.run;
      const events = next.events || [];
      for (const ev of events) lastEvent = Math.max(lastEvent, ev.n);
      const before = state;
      state = next;
      onEvents(events, before);
    }
    if (state) state.taken_at = message.at;
    draw();
    if (state) { handoffPass(); sceneTend(); }
    if (state) { firstStart(); tendNotify(); if (teams === null && !teamsAsked) { teamsAsked = true; readTeams().then(draw); setTimeout(() => readTeams(), 2500); setTimeout(() => readTeams(), 6000); } }
    if (state && asked !== shownKey()) listen();
  }
  function lost() {
    if (stream) stream.close();
    stream = null;
    if (lostAt === null) lostAt = Date.now();
    draw();
    if (movedOn) return;
    clearTimeout(retry);
    retry = setTimeout(() => {
      fetch("state", { cache: "no-store", signal: AbortSignal.timeout(5000) })
        .then((a) => (a.status === 404 ? a.text() : null))
        .then((said) => { if (said !== null && said.includes("Lillignode shows its page's address")) { movedOn = true; draw(); } else listen(); })
        .catch(() => lost());
    }, 2000);
  }

  // ---------- the one count ----------
  // Agents whose Needs-you is not a card, plus cards waiting on the person's decision here.
  // A card held, on hold, sent, or the Hub's own is not counted, and carries no "!".
  const counted = (c) => !c.sent && !c.hub_only && (c.status === "queued" || c.status === "more");
  const quietRecord = (c) => !!(c.extra && c.extra.finished && c.extra.finished.waits === false);
  const handWaiting = (c) => (c.state === "waiting" || c.state === "not-sent") && !quietRecord(c); // held here still waits: still counted; a record that waits on nobody does not
  function decideCards() {
    const hand = state && state.handoffs ? state.handoffs.cards.filter(handWaiting) : [];
    const dec = board && board.decide ? board.decide.filter(counted) : [];
    return hand.length + dec.length;
  }
  function agentsNeeding() { return state ? state.agents.filter((a) => a.running && a.needs_you).length : 0; }
  function needCount() { return agentsNeeding() + decideCards(); }
  const heldHere = new Set(); // hand-off cards the person put on Hold on this page
  const answering = new Set(); // agents whose option was just pressed, until Lillignode answers

  // ---------- header ----------
  const brand = $("brand");
  brand.append(svg(MARK), h("span", "", "Lillignode"));
  brand.addEventListener("click", () => openStart());
  const need = $("need");
  function drawHeader() {
    const n = needCount();
    need.replaceChildren(svg(SIGN.need), h("b", "num", String(n)));
    need.id = "need"; need.querySelector(".num").id = "num";
    need.classList.toggle("on", filterNeed);
    need.setAttribute("aria-pressed", String(filterNeed));
    drawFilterBar(n);
    drawPlan();
    need.title = n ? n + " need you" : "Nothing needs you";
    const lostBar = $("lost");
    if (movedOn) { lostBar.hidden = false; lostBar.textContent = "This page's address has changed. Open the new one from Lillignode."; }
    else if (lostAt !== null) { lostBar.hidden = false; lostBar.textContent = "Lost contact " + short(Date.now() - lostAt).replace("now", "just now") + ". What you see is from then."; }
    else lostBar.hidden = true;
    document.body.classList.toggle("away", lostAt !== null || movedOn);
  }
  need.addEventListener("click", () => { filterNeed = !filterNeed; draw(); });
  // ---------- the Plan pill (pass 7 screen 7, as far as real data goes) ----------
  // Per vendor of the agents here, only what an agent's own status report says: that it reached its
  // usage limit, and when that resets if it says. No vendor reports how much is used, so nothing is
  // shown as a share or a bar, and nothing is estimated: otherwise "not reported".
  const planBtn = h("button", "plan", "Usage"); planBtn.type = "button"; planBtn.id = "plan";
  planBtn.setAttribute("aria-haspopup", "dialog"); planBtn.title = "What each vendor reports about your usage";
  need.before(planBtn);
  let planOpen = false;
  function planRows() {
    const by = new Map();
    for (const a of state ? state.agents : []) {
      const v = a.vendor || a.kind_name || "Unknown";
      if (!by.has(v)) by.set(v, { vendor: v, kinds: new Set(), limit: null });
      const r = by.get(v); r.kinds.add(a.kind_name);
      if (a.running && a.state === "usage-limit") r.limit = a.label + ": " + (a.words || "at its usage limit");
    }
    return [...by.values()];
  }
  function drawPlan() {
    const rows = planRows();
    planBtn.classList.toggle("limit", rows.some((r) => r.limit));
    // No bars: no vendor reports a share used, so nothing here looks like a meter.
    planBtn.replaceChildren(h("span", "", "Usage"));
    planBtn.title = rows.map((r) => r.vendor + ": " + (r.limit || "not reported")).join("\n") || "What each vendor reports about your usage";
    let pop = $("planpop");
    if (!planOpen) { if (pop) pop.remove(); return; }
    if (!pop) { pop = h("div", "planpop"); pop.id = "planpop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", "Usage"); document.body.append(pop); }
    const list = h("div", "grp");
    for (const r of rows) { const li = h("div", "li"); li.append(h("b", "", r.vendor), h("span", "d", [...r.kinds].join(", ")), h("span", "v" + (r.limit ? "" : " d"), r.limit || "not reported")); list.append(li); }
    if (!rows.length) list.append(h("p", "d", "No agents yet."));
    pop.replaceChildren(h("p", "h3", "Usage, as each vendor reports it"), list,
      h("p", "d", "Lillignode shows a limit only when an agent's own status report says it reached one, with the reset time if it gives one. No vendor reports how much of a plan is used, so there is no share, bar or estimate here."));
    const r = planBtn.getBoundingClientRect(); pop.style.top = r.bottom + 6 + "px"; pop.style.right = Math.max(8, innerWidth - r.right) + "px";
  }
  planBtn.addEventListener("click", () => { planOpen = !planOpen; drawPlan(); });
  document.addEventListener("click", (e) => { if (planOpen && !planBtn.contains(e.target) && !(e.target.closest && e.target.closest("#planpop"))) { planOpen = false; drawPlan(); } });
  // Pass 6, screen 6: while the count is pressed, a bar under the header says so, with the count
  // and how to end it (Clear, or Esc). The crew and the Board narrow to what needs you.
  let fbarSig = "";
  function drawFilterBar(n) {
    const bar = $("fbar");
    const agents = agentsNeeding();
    const sig = JSON.stringify([filterNeed, n, agents]);
    if (sig === fbarSig) return;
    fbarSig = sig;
    bar.hidden = !filterNeed;
    if (!filterNeed) { bar.replaceChildren(); return; }
    const what = n === 0 ? "Nothing needs you now." : agents === 0 ? "No agent needs you; " + n + " on the Board." : "Showing only what needs you";
    const parts = [sign("need"), h("span", "", what)];
    if (n) parts.push(h("b", "num", String(n)));
    const clear = btn("Clear", "sec", () => { filterNeed = false; draw(); need.focus(); });
    parts.push(h("span", "grow"), clear, h("kbd", "esc", "Esc"));
    bar.replaceChildren(...parts);
  }
  const find = $("find");
  find.addEventListener("input", () => { findWords = find.value.trim().toLowerCase(); drawSide(); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "/" && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { e.preventDefault(); find.focus(); }
    if (e.key === "Escape") { if (!$("help").hidden) closeHelp(); else if (!$("review").hidden) closeReview(); else if (filterNeed && $("start").hidden && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { filterNeed = false; draw(); } }
  });

  // ---------- the catch-up: what each agent needs, when you come back ----------
  // Lines from the re-entry gnome (a script, no model), only when the lead
  // gnomes are on. Shown when the page comes back after two minutes away,
  // and once on load if something needs you; "Got it" puts it away.
  const catchup = { open: false, hiddenAt: null, shownOnce: false };
  // A test switch (?catchup=now): open the catch-up box on load.
  if (new URLSearchParams(location.search).get("catchup") === "now") catchup.open = true;
  const AWAY_MS = 120000;
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") { catchup.hiddenAt = Date.now(); return; }
    if (catchup.hiddenAt && Date.now() - catchup.hiddenAt >= AWAY_MS && state && state.agents.some((a) => a.catch_up)) { catchup.open = true; drawSide(); }
    catchup.hiddenAt = null;
  });
  function catchupBox() {
    const box = h("section", "catchup");
    box.setAttribute("aria-label", "While you were away");
    const top = h("div", "top");
    top.append(h("span", "h3", "While you were away"), h("span", "grow"), btn("Got it", "qui", () => { catchup.open = false; drawSide(); }));
    box.append(top);
    for (const a of state.agents.filter((x) => x.running && x.catch_up)) {
      const c = a.catch_up;
      // Unsure: the agent's own status, never a guess.
      const line = c.needs === "unsure" || !c.line ? (a.words || WORD[stateOf(a)]) : c.line;
      const row = h("div", "li");
      row.append(ico(progOf(a), a.lead), h("span", "", a.name + ": " + line));
      box.append(row);
    }
    box.append(h("p", "d", "Read from each agent's screen by a script, not a model."));
    return box;
  }

  // ---------- the crew ----------
  // The list keeps one row per agent and changes it in place: a row the
  // person is pressing, or that has the keyboard, is never swapped out under
  // them, however often the state comes in. Rows are added, removed or moved
  // only when the list itself changes.
  const side = $("side");
  const sideTop = h("div", "sidetop"), rowsBox = h("div", "rows");
  const sideHead = h("div", "sidehead");
  // Made here, before the page's button helper exists.
  const tilesBtn = h("button", "btn qui", "Agents"); tilesBtn.type = "button"; tilesBtn.title = "Every agent as a tile, with its gnome";
  tilesBtn.addEventListener("click", () => { showTiles = !showTiles; draw(); });
  sideHead.append(h("span", "grow"), tilesBtn);
  // The Agents view is off in 0.4 unless its switch on the "?" page is on.
  const agentsViewOn = () => { try { return localStorage.getItem("lillignode.agents-view") === "on"; } catch { return false; } };
  sideHead.hidden = !agentsViewOn();
  side.append(sideHead, sideTop, rowsBox);
  const rowEls = new Map(); // key -> { row, sig }
  let topSig = null;
  function filterBar(text, clear) {
    const bar = h("div", "filterbar");
    bar.setAttribute("role", "status");
    bar.append(h("span", "", text), h("span", "grow"), btn("Show all", "qui", clear));
    return bar;
  }
  function drawSide() {
    if (!state) {
      rowEls.clear(); rowsBox.replaceChildren(); topSig = null;
      sideTop.replaceChildren(h("p", "empty", "Waiting for Lillignode."));
      return;
    }
    // On load only: in the page's first eight seconds (the lines come a moment after the first state).
    if (!catchup.shownOnce && performance.now() > 8000) catchup.shownOnce = true;
    if (!catchup.shownOnce && state.agents.some((a) => a.catch_up && (a.catch_up.needs === "permission" || a.catch_up.needs === "answer"))) { catchup.open = true; catchup.shownOnce = true; }
    let list = state.agents;
    if (filterNeed) list = list.filter((a) => a.running && a.needs_you);
    if (findWords) list = list.filter((a) => (a.label || "").toLowerCase().includes(findWords));
    // Above the rows: the catch-up box, and a bar saying any filter is on and how to clear it.
    const showCatchup = catchup.open && state.agents.some((a) => a.running && a.catch_up);
    const onBoard = needCount() - state.agents.filter((a) => a.running && a.needs_you).length;
    const sig = JSON.stringify([showCatchup && state.agents.map((a) => [a.key, a.catch_up, a.words]), filterNeed, findWords, list.length, state.agents.length, onBoard]);
    if (sig !== topSig) {
      topSig = sig;
      const parts = [];
      if (showCatchup) parts.push(catchupBox());
      if (findWords) parts.push(filterBar("Showing agents matching \u201c" + findWords + "\u201d.", () => { find.value = ""; findWords = ""; drawSide(); }));
      if (!list.length && !filterNeed) parts.push(h("p", "empty", state.agents.length ? "None." : "No agents yet."));
      sideTop.replaceChildren(...parts);
    }
    // Helpers sit under the agent they help, in the same folder (pass 6, screen 5).
    {
      const helps = (x) => x.helper_of ? list.find((y) => y !== x && y.name === x.helper_of && sameProj(y, x)) : null;
      const top = list.filter((x) => !helps(x));
      const ordered = [];
      for (const x of top) { ordered.push(x); for (const y of list) if (helps(y) === x) ordered.push(y); }
      list = ordered;
    }
    const shown = shownKey();
    const keep = new Set(list.map((a) => a.key));
    for (const [k, e] of rowEls) if (!keep.has(k)) { e.row.remove(); rowEls.delete(k); }
    list.forEach((a, i) => {
      const s = stateOf(a);
      const lastSeen = seen.get(a.key);
      const fresh = a.key !== shown && a.text_changed_at && lastSeen !== undefined && a.text_changed_at > lastSeen;
      const age = short(since(a.reported_at != null ? a.reported_at : a.text_changed_at));
      const rowSig = JSON.stringify([a.name, projName(a), a.lead, a.kind, s, a.key === shown, fresh, age, a.label, a.words, a.vendor, a.model, a.helper_of]);
      let e = rowEls.get(a.key);
      if (!e) {
        const row = h("button", "arow");
        row.type = "button";
        row.dataset.key = a.key;
        row.addEventListener("click", () => choose(Number(row.dataset.key)));
        row.addEventListener("keydown", (ev) => {
          if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
            ev.preventDefault();
            const rows = [...rowsBox.querySelectorAll(".arow")];
            const j = rows.indexOf(row) + (ev.key === "ArrowDown" ? 1 : -1);
            if (rows[j]) rows[j].focus();
          }
        });
        e = { row, sig: null };
        rowEls.set(a.key, e);
      }
      const row = e.row;
      if (e.sig !== rowSig) {
        e.sig = rowSig;
        row.classList.toggle("on", a.key === shown);
        row.classList.toggle("quiet", s === "idle" || s === "unknown");
        row.classList.toggle("gone", s === "exit");
        row.classList.toggle("new", !!fresh);
        row.classList.toggle("helper", !!a.helper_of && list.some((y) => y.name === a.helper_of && sameProj(y, a)));
        const nm = h("span", "nm", a.name);
        const fd = h("span", "fd", projName(a)); fd.title = proj(a);
        nm.append(fd, h("span", "fd model", (a.helper_of ? "helper of " + a.helper_of + " · " : "") + modelLine(a)));
        // Only the row's insides change: the row itself, and the keyboard on it, stay.
        row.replaceChildren(ico(progOf(a), a.lead), nm, h("span", "age", age), sign(s));
        row.title = a.label + ": " + (a.words || WORD[s]);
      }
      const before = prevState.get(a.key);
      if (before && before !== s) { row.classList.remove("flash"); void row.offsetWidth; row.classList.add("flash"); }
      prevState.set(a.key, s);
      // In order; a row already in its place is not moved.
      if (rowsBox.children[i] !== row) rowsBox.insertBefore(row, rowsBox.children[i] || null);
    });
  }
  function choose(key) {
    // Unsent words stay with the agent they were written for; the one chosen shows its own.
    const from = target();
    if (from !== key) {
      if (msg.value.trim()) drafts.set(from, msg.value); else drafts.delete(from);
      const mine = drafts.get(key) || ""; drafts.delete(key);
      msg.value = mine; draftFor = mine ? key : null;
    }
    chosen = key; showTiles = false;
    document.body.classList.add("view-agent"); document.body.classList.remove("view-board");
    draw();
    if (lostAt === null && !movedOn && asked !== shownKey()) listen();
  }

  // ---------- the conversation ----------
  const NAMED = ["#1b2733", "#d9655f", "#7fbf7a", "#d9c85f", "#6c9bd9", "#b98ad9", "#4fb3a5", "#d8d2c4", "#5d6b78", "#f08a84", "#a3dd9d", "#f0e085", "#93b8ee", "#d3abee", "#7fd6c9", "#f2ead9"];
  const STEPS = [0, 95, 135, 175, 215, 255];
  const hex = (n) => n.toString(16).padStart(2, "0");
  function indexed(i) {
    if (i < 16) return NAMED[i];
    if (i < 232) { const n = i - 16; return "#" + hex(STEPS[Math.floor(n / 36)]) + hex(STEPS[Math.floor(n / 6) % 6]) + hex(STEPS[n % 6]); }
    const g = 8 + (i - 232) * 10; return "#" + hex(g) + hex(g) + hex(g);
  }
  const colour = (c) => (c == null ? null : typeof c === "number" ? indexed(c) : "#" + hex(c[0]) + hex(c[1]) + hex(c[2]));
  let drawn = null;
  const term = $("term"), chead = $("chead");

  // ---------- typing in the pane ----------
  // A click in the agent's pane (or Enter while the pane has the keyboard) sends what is typed
  // there to that agent, key by key, until Esc or a click elsewhere. A bar says who it goes to.
  // Only where the page may type. Tabbing onto the pane alone does not start it.
  const shownAgent = () => (state ? state.agents.find((a) => a.key === shownKey()) : null);
  const paneKeys = { on: false, agent: null, queue: "", timer: null };
  const paneBar = h("div", "panebar"); paneBar.hidden = true; paneBar.setAttribute("role", "status");
  term.parentNode.insertBefore(paneBar, term);
  // Typing goes to a hidden text box while the pane has the keyboard: it takes key presses and text
  // that comes as input (an input method, autocomplete, dictation, typing tools) alike.
  const paneIn = h("textarea", "sr panein"); paneIn.setAttribute("aria-label", "Typing to the agent in front"); paneIn.autocomplete = "off"; paneIn.spellcheck = false;
  term.parentNode.insertBefore(paneIn, term);
  const KEYS = { Enter: "\r", Backspace: "\x7f", Tab: "\t", ArrowUp: "\x1b[A", ArrowDown: "\x1b[B", ArrowRight: "\x1b[C", ArrowLeft: "\x1b[D", Delete: "\x1b[3~", Home: "\x1b[H", End: "\x1b[F", PageUp: "\x1b[5~", PageDown: "\x1b[6~" };
  function paneStart() {
    const a = shownAgent();
    if (!a) return;
    if (!state || !state.typing) { said("This page cannot type to your agents: \"page_can_type\" is off in Lillignode's settings."); return; }
    if (!a.running) { said(a.name + " has stopped; nothing can be typed to it."); return; }
    paneKeys.on = true; paneKeys.agent = a.key;
    term.classList.add("typing");
    paneBar.replaceChildren(h("span", "", "Typing to " + a.label), h("span", "d", "Esc to leave"));
    paneBar.style.top = term.offsetTop + "px"; paneBar.style.right = (term.parentNode.clientWidth - term.offsetLeft - term.offsetWidth + 12) + "px";
    paneBar.hidden = false;
    if (document.activeElement !== paneIn) paneIn.focus({ preventScroll: true });
  }
  function paneStop() {
    if (!paneKeys.on) return;
    paneFlush();
    paneKeys.on = false; paneKeys.agent = null;
    term.classList.remove("typing"); paneBar.hidden = true;
  }
  function paneFlush() {
    clearTimeout(paneKeys.timer); paneKeys.timer = null;
    const keys = paneKeys.queue; paneKeys.queue = "";
    if (!keys || paneKeys.agent === null || !state) return;
    // One batch after another, in the order typed.
    const agent = paneKeys.agent;
    paneKeys.chain = (paneKeys.chain || Promise.resolve()).then(() => fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: state.typing, run: state.run, agent, text: "", agreed: false, keys }), signal: AbortSignal.timeout(10000) })
      .then((r) => r.json().catch(() => ({})))
      .then((heard) => { if (heard.outcome && heard.outcome !== "sent") { said(heard.words || "Not typed."); paneStop(); } })
      .catch(() => { said("No answer from Lillignode; it is not known whether those keys were typed."); paneStop(); }));
  }
  // A click anywhere in the agent's pane gives it the keyboard (a selection made by dragging is kept).
  term.addEventListener("mouseup", (e) => { if (e.button !== 0 || (e.target.closest && e.target.closest("button, a, textarea, input"))) return; if (!String(window.getSelection())) setTimeout(paneStart, 0); });
  term.addEventListener("keydown", (e) => { if (!paneKeys.on && e.key === "Enter" && !e.repeat) { e.preventDefault(); paneStart(); } });
  paneIn.addEventListener("blur", () => paneStop());
  paneIn.addEventListener("paste", (e) => { e.preventDefault(); said("To paste, use the message box below: a paste is not typed key by key."); });
  // Text that came as input, not as a key press: typed as it is.
  paneIn.addEventListener("input", (e) => {
    const t = paneIn.value; paneIn.value = "";
    if (!paneKeys.on || !t || e.isComposing) return;
    if (paneKeys.agent !== shownKey()) { paneStop(); return; }
    paneKeys.queue += t.replace(/\n/g, "\r");
    if (!paneKeys.timer) paneKeys.timer = setTimeout(paneFlush, 40);
  });
  paneIn.addEventListener("compositionend", () => { paneIn.dispatchEvent(new Event("input")); });
  paneIn.addEventListener("keydown", (e) => {
    if (!paneKeys.on) return;
    if (e.key === "Escape") { e.preventDefault(); paneStop(); return; }
    if (e.isComposing || e.metaKey) return;
    // Ctrl+C with text selected copies it; Ctrl+V pastes (pointed to the message box).
    if (e.ctrlKey && /^c$/i.test(e.key) && String(window.getSelection())) return;
    if (e.ctrlKey && /^v$/i.test(e.key)) return;
    let k = null;
    if (e.ctrlKey && !e.altKey && /^[a-z]$/i.test(e.key)) k = String.fromCharCode(e.key.toUpperCase().charCodeAt(0) - 64);
    else if (e.key === "Tab" && e.shiftKey) k = "\x1b[Z";
    else if (KEYS[e.key] !== undefined) k = KEYS[e.key];
    else if (e.key.length === 1 && !e.ctrlKey && !e.altKey) k = e.key;
    if (k === null) return;
    e.preventDefault();
    if (paneKeys.agent !== shownKey()) { paneStop(); return; }
    paneKeys.queue += k;
    if (paneKeys.queue.length > 200) paneFlush();
    else if (!paneKeys.timer) paneKeys.timer = setTimeout(paneFlush, 40);
  });
  // Who makes the agent, and its model: always shown. The model only as the agent's own options or
  // settings file say it; otherwise "model not reported", never a guess.
  // A known agent that names no model in its options, environment or settings runs its own default
  // (its own screen names it); any other program that says nothing is "model not reported".
  const modelLine = (a) => [a.vendor, a.model ? a.model : a.vendor ? "default model" : "model not reported"].filter(Boolean).join(" · ");
  // The agent's whole screen fits its pane, as a terminal shows it: the type is made smaller (to
  // a floor) rather than the screen scrolled, so a redraw from its top never jumps out of view.
  let fitFor = "";
  const charWidth = (() => { let w = 0; return () => { if (!w) { const c = document.createElement("canvas").getContext("2d"); c.font = "13px " + getComputedStyle(term).fontFamily; w = c.measureText("M".repeat(20)).width / 20 || 7.8; } return w; }; })();
  function fitTerm(screen) {
    const rows = screen ? screen.lines.length : 0;
    const cols = screen ? Math.max(1, ...screen.lines.map((runs) => runs.reduce((n, r) => n + [...r.t].length, 0))) : 0;
    const cs = getComputedStyle(term);
    const h = term.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom);
    const w = term.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
    const sign = [rows, cols, h, w].join(",");
    if (sign === fitFor || !rows || h <= 0) return;
    fitFor = sign;
    const k = Math.max(0.6, Math.min(1, h / (rows * 20), w / (cols * charWidth())));
    term.style.fontSize = (13 * k).toFixed(2) + "px"; term.style.lineHeight = (Math.floor(20 * k * 100) / 100) + "px";
  }
  new ResizeObserver(() => { fitFor = ""; if (state && state.screen) fitTerm(state.screen); }).observe(term);
  // The header's buttons, kept from one redraw to the next while they would be the same: a press
  // and its release must land on one button, or the click is lost while the agent redraws.
  let headBtns = [], headSign = "";
  function drawConversation() {
    const key = shownKey();
    const a = state && state.agents.find((x) => x.key === key);
    if (!a) { chead.replaceChildren(); headBtns = []; headSign = ""; term.replaceChildren(h("span", "note", state && state.agents.length ? "Choose an agent." : "No agents yet.")); drawn = null; drawComposer(null); return; }
    const now = () => (state && state.agents.find((x) => x.key === key)) || a;
    const btnSign = [key, a.name, a.lead ? 1 : 0, a.running ? 1 : 0, teams && teams.starting ? 1 : 0, a.folder_shown || a.folder || ""].join("\u0001");
    if (btnSign !== headSign) {
      headSign = btnSign; headBtns = [];
      if (teams && teams.starting && a.running) { const sv = btn("Save as setup", "qui", () => saveSetup(now())); sv.title = "Keep the crew running in " + (a.folder_shown || a.folder) + " as a setup you can start again"; headBtns.push(sv); }
      if (a.lead) { const w = btn(a.name + "'s work", "qui", () => { workFor = key; boardSign = ""; document.body.classList.add("view-board"); document.body.classList.remove("view-agent"); drawBoard(); }); w.title = "What " + a.name + " was asked, handed off, and what is still out"; headBtns.push(w); }
      // Pass 6, screen 3: another agent for this agent's crew, in its folder.
      if (teams && teams.starting) { const add = btn("Add to crew", "qui", () => addToCrew(now())); add.title = "Start another agent in " + (a.folder_shown || a.folder || "this folder") + ", in this crew"; headBtns.push(add); }
    }
    // Everything but the kept buttons is drawn again; the buttons stay where they are, last.
    for (const c of [...chead.childNodes]) if (!headBtns.includes(c)) c.remove();
    const firstBtn = headBtns.find((b) => b.parentNode === chead) || null;
    const put = (...nodes) => { for (const n of nodes) chead.insertBefore(n, firstBtn); };
    const s = stateOf(a);
    const st = h("span", "state");
    st.append(h("span", "age", short(since(a.reported_at != null ? a.reported_at : a.text_changed_at))), sign(s));
    if (s !== "work" && s !== "done" && s !== "idle") st.append(h("span", "", s === "need" ? "Needs you" + (a.needs ? ": " + a.needs : "") : s === "unknown" ? WORD.unknown : a.words || WORD[s]));
    const mdl = h("span", "dim model", modelLine(a));
    if (a.model_from) mdl.title = "Read from " + a.model_from;
    put(ico(progOf(a), a.lead), h("span", "nm", a.name), h("span", "dim", projName(a)), mdl, h("span", "grow"), st);
    if (a.from_home) put(h("span", "dim home", "runs in a home folder"));
    if (a.helper_of) chead.insertBefore(h("span", "dim", "helper of " + a.helper_of), mdl);
    for (const b of headBtns) if (b.parentNode !== chead) chead.append(b);
    seen.set(a.key, a.text_changed_at || 0);
    const screen = state.screen && state.screen.key === key ? state.screen : null;
    if (!screen) { if (drawn !== "none") { term.replaceChildren(h("span", "note", a.program_note || "Waiting for its screen.")); drawn = "none"; } }
    else {
      const text = JSON.stringify(screen);
      if (drawn !== text) {
        drawn = text;
        const atBottom = term.scrollTop + term.clientHeight >= term.scrollHeight - 4;
        term.replaceChildren(...screen.lines.map((runs, row) => {
          const line = h("span");
          for (const r of runs) {
            const sp = h("span", "", r.t);
            let fg = colour(r.fg), bg = colour(r.bg);
            if (r.v) [fg, bg] = [bg || "#0C0D0E", fg || "#ECECEE"];
            if (fg) sp.style.color = fg;
            if (bg) sp.style.backgroundColor = bg;
            if (r.b) sp.style.fontWeight = "700";
            if (r.d) sp.style.opacity = "0.6";
            if (r.i) sp.style.fontStyle = "italic";
            if (r.u) sp.style.textDecoration = "underline";
            line.append(sp);
          }
          line.append(row + 1 < screen.lines.length ? "\n" : "");
          return line;
        }));
        fitTerm(screen);
        if (atBottom) term.scrollTop = term.scrollHeight;
      }
    }
    drawComposer(a);
  }

  // The message box: only where the settings let this page type. From its first letter the
  // text is for the agent shown then, whatever comes to the front after (as the page beside it).
  const composer = $("composer"), msg = $("msg"), saidEl = $("said");
  let sending = false, asking = null, draftFor = null;
  const drafts = new Map();
  const target = () => (draftFor !== null ? draftFor : shownKey());
  function drawComposer() {
    const a = state && state.agents.find((x) => x.key === target());
    // Shown for a stopped agent too: a message to it is answered with what can be done instead.
    const can = !!(state && state.typing && a);
    composer.hidden = !can;
    if (a) msg.placeholder = a.running ? "Message " + a.name : a.name + " has stopped";
    $("enter").disabled = !!(a && !a.running);
    $("send").disabled = sending || !msg.value.trim();
    $("enter").title = a ? "Press Enter in " + a.name : "";
  }
  function said(words, ask) {
    saidEl.replaceChildren(h("span", "", words));
    if (ask) {
      const yes = h("button", "btn pri", "Yes"); yes.type = "button";
      const no = h("button", "btn sec", "No"); no.type = "button";
      yes.addEventListener("click", () => send(ask.agent, ask.text, true, false));
      no.addEventListener("click", () => { asking = null; said("Nothing was sent."); });
      const row = h("div", "acts"); row.append(yes, no); saidEl.append(row);
    }
  }
  // Pass 7, screen 6: "Can't do that." A plain note, not a card: what happened, who can do it
  // instead, and one way to say more. Feedback is kept in this browser; nothing is sent.
  function cantDo(what, other, onGive) {
    const note = h("div", "cantdo"); note.setAttribute("role", "status");
    note.append(h("p", "h3", "Can't do that"), h("p", "", what + (other ? " " + other.name + " (" + other.kind_name + ") can." : "")));
    const acts = h("div", "acts");
    if (other) acts.append(btn("Give it to " + other.name, "pri", () => { note.remove(); onGive(other); }));
    acts.append(btn("Write feedback", "sec", () => {
      const box = h("textarea"); box.placeholder = "What did you want it to do?";
      const keep = btn("Keep it", "sec", () => {
        try { const all = JSON.parse(localStorage.getItem("lillignode-feedback") || "[]"); all.push({ at: Date.now(), what, words: box.value.slice(0, 2000) }); localStorage.setItem("lillignode-feedback", JSON.stringify(all.slice(-50))); } catch {}
        note.replaceChildren(h("p", "d", "Kept in this browser, on this machine. Nothing was sent."));
      });
      acts.replaceWith(box, keep); box.focus();
    }));
    note.append(acts, h("p", "d", "Feedback is saved on this machine. Nothing is sent."));
    saidEl.replaceChildren(note);
  }
  function send(agent, text, agreed, enter) {
    if (!state || !state.typing) return;
    // An agent that has stopped can't take a message: said plainly, with who in its crew can.
    const to = state.agents.find((x) => x.key === agent);
    if (to && !to.running) {
      const other = state.agents.find((x) => x.running && x.key !== to.key && sameProj(x, to) && x.lead) || state.agents.find((x) => x.running && x.key !== to.key && sameProj(x, to));
      cantDo(to.name + " (" + to.kind_name + ") has stopped, so it can't take your message.", other, (o) => { const words = msg.value; choose(o.key); msg.value = words; draftFor = o.key; drawComposer(); msg.focus(); said("Your message is in " + o.name + "'s box. Press Send when you are ready."); });
      return;
    }
    if (sending) { said("Still sending the last one. Nothing more was sent."); return; }
    sending = true; said("Sending."); drawComposer();
    fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: state.typing, run: state.run, agent, text, agreed, enter }), signal: AbortSignal.timeout(10000) })
      .then((r) => (r.ok ? r.json() : r.text().then((words) => ({ outcome: "refused", words }))))
      .then((heard) => {
        sending = false;
        if (heard.outcome === "ask") { asking = { agent, text }; said(heard.words, asking); }
        else { if (heard.outcome === "sent" && !enter && msg.value === text) { msg.value = ""; draftFor = null; } said(heard.words); }
        draw();
      })
      .catch(() => { sending = false; said("No answer from Lillignode, so it is not known whether this was sent. Look at the agent's terminal before sending it again."); draw(); });
  }
  msg.addEventListener("input", () => {
    msg.style.height = "20px"; msg.style.height = Math.min(120, msg.scrollHeight) + "px";
    if (msg.value === "") draftFor = null;
    else if (draftFor === null) { draftFor = shownKey(); chosen = draftFor; }
    drawComposer();
  });
  msg.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing && !e.repeat) { e.preventDefault(); if (msg.value.trim()) send(target(), msg.value, false, false); }
  });
  $("send").addEventListener("click", () => { if (msg.value.trim()) send(target(), msg.value, false, false); });
  $("enter").addEventListener("click", () => send(target(), "", false, true));

  // ---------- the Board ----------
  const boardEl = $("board");
  const UNDO_MS = 10000;
  const SETTLE_MS = 700; // a press just after the Board changed is not taken: the card may have moved
  const receipts = new Map(); // board card id -> { at }
  let revising = null, noteDraft = "", wordsDraft = "", boardSaid = "", busyBoard = false, cardsChangedAt = 0;
  const shownWords = (words) => words.replace(/[\u00AD\u034F\u061C\u115F\u1160\u180B-\u180F\u200B-\u200F\u2028-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]|[\u{E0000}-\u{E0FFF}]/gu, (c) => "[U+" + c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0") + "]");
  const settled = () => { if (Date.now() - cardsChangedAt < SETTLE_MS) { boardSaid = "The Board had only just changed, so that press was not taken. Read the card, then press again."; boardSign = ""; drawBoard(); return false; } return true; };
  function post(path, body) {
    return fetch(path, { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), signal: AbortSignal.timeout(10000) })
      .then((r) => (r.ok ? r.json() : r.text().then((words) => ({ outcome: "refused", words }))))
      .catch(() => ({ outcome: "refused", words: "No answer from Lillignode, so it is not known whether that was done. Look before pressing again." }));
  }
  function hand(body, undo) {
    if (!state || !state.handoffs || busyBoard || (!undo && !settled())) return Promise.resolve(null);
    busyBoard = true;
    return post("handoff", Object.assign({ token: state.handoffs.token }, body)).then((heard) => {
      busyBoard = false; boardSaid = heard.outcome === "sent" ? "" : heard.words; boardSign = ""; drawBoard(); return heard;
    });
  }
  function act(card, action, note, undo) {
    if (!state || !state.acting || busyBoard || (!undo && !settled())) return;
    busyBoard = true;
    post("act", { token: state.acting, card: card.id, action, note, undo, title: card.title, recommendation: card.recommendation === undefined ? null : card.recommendation })
      .then((heard) => {
        busyBoard = false;
        if (heard.outcome !== "sent") boardSaid = heard.words;
        else { boardSaid = ""; if (!undo) receipts.set(card.id, { at: Date.now() }); else receipts.delete(card.id); revising = null; noteDraft = ""; }
        readBoard();
      });
  }
  const btn = (words, cls, onClick, disabledWhy) => { const b = h("button", "btn " + cls, words); b.type = "button"; if (disabledWhy) { b.disabled = true; b.title = disabledWhy; } else b.addEventListener("click", onClick); return b; };
  const agentByLabel = (label) => (state ? state.agents.find((a) => a.label === label) : null);
  // A receipt: one line, Undo with its seconds, and a bar draining for ten. Built once; the
  // ticker below only changes its count and bar, so the button stays under the pointer.
  function receipt(words, at, onUndo) {
    const r = h("div", "receipt"); r.dataset.at = String(at);
    r.append(h("span", "grow", words));
    if (onUndo) { const u = btn("Undo", "sec", onUndo); u.classList.add("undo"); r.append(u); }
    r.append(h("span", "track"), h("span", "bar"));
    tickReceipts(r);
    return r;
  }
  function tickReceipts(root) {
    for (const r of (root ? [root] : document.querySelectorAll(".receipt[data-at]"))) {
      const at = Number(r.dataset.at), left = Math.max(0, UNDO_MS - (Date.now() - at));
      const u = r.querySelector(".undo"); if (u) u.textContent = "Undo · " + Math.max(1, Math.ceil(left / 1000));
      const bar = r.querySelector(".bar"); if (bar) bar.style.width = "calc((100% - 20px) * " + (1 - left / UNDO_MS).toFixed(3) + ")";
    }
  }
  setInterval(() => { tickReceipts(); drawBoard(); }, 250);
  // Pass 6, screen 7: words in the shape "Do: … / Don't: … / Done when: … / Report: …" are shown
  // as that short list; they are still exactly the words that will be typed. Any other words are
  // shown whole, as they are.
  const PARTS = ["Do", "Don't", "Done when", "Report"];
  function handoffWords(words) {
    const shown = shownWords(words);
    const rows = [];
    for (const line of shown.split("\n")) {
      const m = line.match(/^(Do|Don't|Done when|Report): ?(.*)$/);
      if (m && !rows.some((r) => r[0] === m[1]) && (!rows.length || PARTS.indexOf(m[1]) > PARTS.indexOf(rows[rows.length - 1][0]))) rows.push([m[1], m[2]]);
      else if (rows.length) rows[rows.length - 1][1] += "\n" + line;
      else return h("div", "quote", shown);
    }
    if (!rows.length || rows[0][0] !== "Do") return h("div", "quote", shown);
    const list = h("dl", "quote parts"); list.title = "Exactly these words are typed if you approve.";
    for (const [label, text] of rows) list.append(h("dt", "", label), h("dd", "", text));
    return list;
  }
  // A card's full record, read only: finished work's fields, or the words, with who sent it and when.
  function recordView(c) {
    const review = $("review");
    const sheet = h("div", "sheet");
    const top = h("div", "top"); top.append(h("h2", "", shownWords(c.words).split("\n")[0]), h("span", "grow"), btn("×", "qui", closeReview)); sheet.append(top);
    const f = c.extra && c.extra.finished;
    if (f) {
      const list = h("dl", "quote parts");
      for (const [label, k] of [["Asked", "asked"], ["Why", "why"], ["Changed", "changed"], ["Before", "before"], ["After", "after"], ["Checked", "checked"], ["Where", "path"]]) list.append(h("dt", "", label), h("dd", "", f[k] || "not given"));
      sheet.append(list);
    } else sheet.append(h("div", "quote", shownWords(c.words)));
    sheet.append(h("p", "d", "From " + (c.from || "an agent not said") + " · " + short(since(c.made_at)) + " · " + (c.state === "dismissed" ? "done" : c.state)));
    // Finished work can be sent back from its record, whether or not it waited: what to change goes with it.
    if (f && state.handoffs && state.handoffs.token) {
      const acts = h("div", "acts");
      acts.append(btn("Send back", "sec", () => {
        const box = h("textarea"); box.placeholder = "What to change (optional)"; box.maxLength = 2000;
        const go = btn("Send back", "pri", () => hand({ action: "send-back", id: c.id, check: c.check, words: box.value }).then(closeReview));
        const row = h("div", "acts"); row.append(go, btn("Cancel", "qui", closeReview));
        acts.replaceWith(box, row); box.focus();
      }));
      sheet.append(acts);
    }
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
  }
  // Finished work, once nothing waits on it: one quiet line on the Board that opens the full record.
  function finishedLine(c) {
    const n = h("button", "note rec-line"); n.type = "button"; n.title = "Open the full record";
    const title = shownWords(c.words).split("\n")[0].replace(/^Result: /, "");
    n.append(h("span", "dot"), h("span", "grow", "Finished: " + title + ", from " + (c.from || "an agent not said")), h("span", "age", short(since(c.made_at))));
    n.addEventListener("click", () => recordView(c));
    return n;
  }
  function handoffCard(c) {
    const to = agentByLabel(c.to_label), from = state.agents.find((a) => a.label === c.from || a.name === c.from);
    if (c.state === "held") return receipt(c.waiting_for ? "Waiting: you have an unfinished line in " + c.waiting_for : "Sending to " + (c.to_label || c.to), (c.due || Date.now()) - UNDO_MS, () => hand({ action: "undo", id: c.id, check: c.check }, true));
    // A card an agent raised for the person: a decide card to read; Got it puts it away.
    if (String(c.to).trim().toLowerCase() === "you" && (c.state === "waiting" || c.state === "not-sent")) {
      const card = h("div", "card"); card.tabIndex = 0; card.dataset.id = c.id;
      const [first, ...rest] = shownWords(c.words).split("\n");
      const ti = h("div", "ti"); ti.append(sign("need"), h("span", "", first)); card.append(ti);
      const x = c.extra || {};
      const f = x.finished;
      // Finished work: its record as a labelled list, with Where in full. Accept · Send back.
      if (f) {
        const list = h("dl", "quote parts");
        for (const [label, k] of [["Asked", "asked"], ["Why", "why"], ["Changed", "changed"], ["Before", "before"], ["After", "after"], ["Checked", "checked"], ["Where", "path"]]) if (f[k]) list.append(h("dt", "", label), h("dd", "", f[k]));
        card.append(list);
      } else if (x.start) {
        // Agents to start: the count, each kind and model, and the limit it counts against (not reported).
        const list = h("div", "grp");
        for (const a of x.start) { const li = h("div", "li"); li.append(ico(progOfName(a.kind), false), h("span", "", a.kind), h("span", "d", a.model || "its default model"), h("span", "d v", "limit: not reported")); list.append(li); }
        const why = rest.join("\n").split("\n- ")[0].trim(); if (why) card.append(h("div", "rec", why));
        card.append(list);
        // They start in the proposer's folder, so they join its crew: said before the button.
        const from = state.agents.find((a) => c.from && (c.from === a.label || c.from.startsWith(a.name + " (")));
        const at = from ? crewAt(from.folder_path || from.folder_shown) : null;
        if (at) card.append(h("p", "joins", joinsLine(at)));
      } else {
        const body = rest.join("\n").trim(); if (body) card.append(h("div", "rec", body));
      }
      card.append(h("div", "meta", (c.from ? "says it is from " + c.from : "sender not said") + " · " + short(since(c.made_at))));
      if (state.handoffs.token) {
        const acts = h("div", "acts");
        const reply = (action, extra) => hand(Object.assign({ action, id: c.id, check: c.check }, extra || {}));
        if (x.options) {
          // The agent's options; the one it recommends is marked and says so.
          x.options.forEach((o, i) => { const b = btn(o, x.recommended === i ? "pri" : "sec", () => reply("choose", { choice: i })); if (x.recommended === i) b.append(h("span", "tag", " recommended")); acts.append(b); });
        } else if (f) {
          // Send back asks what to change first; that goes to the agent with the line (none is allowed).
          acts.append(btn("Accept", "pri", () => reply("accept")), btn("Send back", "sec", () => {
            const box = h("textarea"); box.placeholder = "What to change (optional)"; box.maxLength = 2000;
            const go = btn("Send back", "pri", () => reply("send-back", { words: box.value }));
            const back = btn("Cancel", "qui", () => { boardSign = ""; drawBoard(); });
            const row = h("div", "acts"); row.append(go, back);
            acts.replaceWith(box, row); box.focus();
          }));
        } else if (x.start && x.start.length === 1) acts.append(btn("Add to crew", "pri", () => reply("approve-all")), h("span", "grow"), btn("Not now", "qui", () => reply("not-now")));
        else if (x.start) acts.append(btn("Add all " + x.start.length + " to crew", "pri", () => reply("approve-all")), btn("Add 1 now", "sec", () => reply("start-one")), h("span", "grow"), btn("Not now", "qui", () => reply("not-now")));
        else acts.append(h("span", "grow"), btn("Got it", "sec", () => hand({ action: "dismiss", id: c.id, check: c.check })));
        card.append(acts);
      }
      return card;
    }
    if (c.state === "sending") { const n = h("div", "note"); n.append(h("span", "dot"), h("span", "grow", "Typed into " + c.sent_to + ". Enter follows once it has taken the words in.")); return n; }
    if (c.state === "dismissed" && String(c.to).trim().toLowerCase() === "you") {
      const f = c.extra && c.extra.finished;
      if (f) return finishedLine(c);
      const n = h("button", "note rec-line"); n.type = "button"; n.title = "Open the full record";
      n.append(h("span", "dot"), h("span", "grow", shownWords(c.words).split("\n")[0] + " · " + (f ? "finished work, from " : "answered, from ") + (c.from || "?")), h("span", "age", short(since(c.made_at))));
      n.addEventListener("click", () => recordView(c));
      return n;
    }
    if (c.state === "sent" || c.state === "dismissed") {
      const n = h("div", "note"); n.append(h("span", "dot"), h("span", "grow", (c.from || "?") + " → " + (c.sent_to || c.to_label || c.to) + " · " + (c.state === "sent" ? "passed" : "dismissed")), h("span", "age", short(since(c.sent_at || c.made_at))));
      return n;
    }
    if (heldHere.has(c.id)) {
      const n = h("div", "note"); n.dataset.id = c.id; n.tabIndex = 0;
      n.append(h("span", "dot"), h("span", "grow", "Held here: " + (c.from || "?") + " → " + (to ? to.name : c.to)));
      n.addEventListener("click", () => { heldHere.delete(c.id); boardSign = ""; drawBoard(); });
      if (state.handoffs.token) { const x = btn("×", "qui", (e) => { e.stopPropagation(); hand({ action: "dismiss", id: c.id, check: c.check }); }); x.setAttribute("aria-label", "Dismiss"); n.append(x); }
      return n;
    }
    const card = h("div", "card"); card.tabIndex = 0; card.dataset.id = c.id;
    const ti = h("div", "ti"); ti.append(sign("need"), h("span", "", "Send this to " + (to ? to.name : c.to) + "?"));
    const who = h("div", "who");
    who.append(from ? ico(progOf(from), from.lead) : h("span", "dim", "?"), h("span", "", c.from ? "says it is from " + c.from : "sender not said"), h("span", "arr", "→"), to ? ico(progOf(to), to.lead) : h("span"), h("span", "", to ? to.name : c.to), h("span", "age", short(since(c.made_at))));
    card.append(ti, who);
    if (c.state === "not-sent") card.append(h("p", "rec", "Not sent: " + c.why + "."));
    if (revising === "hand:" + c.id) {
      const box = h("textarea", "quote"); box.value = wordsDraft; box.spellcheck = false;
      box.addEventListener("input", () => { wordsDraft = box.value; });
      const acts = h("div", "acts");
      acts.append(btn("Send for approval", "pri", () => {
        const words = wordsDraft;
        // The revised words become a new card, waiting like any other; the old one is dismissed.
        hand({ action: "propose", to: c.to_label || c.to, from: (c.from || "Unknown") + ", revised by you", words }).then((heard) => {
          if (heard && heard.outcome === "sent") { revising = null; wordsDraft = ""; hand({ action: "revise", id: c.id, check: c.check }, true); }
        });
      }), btn("Back", "qui", () => { revising = null; boardSign = ""; drawBoard(); }));
      card.append(box, acts);
      setTimeout(() => box.focus(), 0);
      return card;
    }
    card.append(handoffWords(c.words));
    // The hand-off gnome's checklist: read from the sender's record by a script.
    if (c.checklist) card.append(h("p", "d chk", "Checklist for " + (c.from || "its sender") + ", the sender this card names (not checked), read from that agent's record by a script: " + c.checklist));
    const acts = h("div", "acts");
    if (state.handoffs.token) {
      acts.append(btn(c.state === "not-sent" ? "Approve again" : "Approve", "pri", () => hand({ action: "approve", id: c.id, check: c.check })),
        btn("Revise", "sec", () => { revising = "hand:" + c.id; wordsDraft = c.words; boardSign = ""; drawBoard(); }),
        h("span", "grow"),
        btn("Hold", "sec", () => { heldHere.add(c.id); hand({ action: "hold", id: c.id, check: c.check }, true); boardSign = ""; drawBoard(); }));
    }
    card.append(acts);
    return card;
  }
  function meta(c) {
    const m = h("div", "meta");
    const owner = c.raised_by ? agentByLabel(c.raised_by) : null;
    if (owner) m.append(ico(progOf(owner), owner.lead));
    m.append(h("span", "", (owner ? owner.name : c.raised_by || "Unknown") + " · " + short(c.created_at ? Date.now() - c.created_at : null)));
    if (c.hub_only) m.append(h("span", "", "· on the Hub"));
    return m;
  }
  function boardCard(c) {
    const r = receipts.get(c.id);
    if (r && Date.now() - r.at < UNDO_MS && c.sent) {
      const did = { approve: "Approved", revise: "Sent back", hold: "Held", done: "Done", "got-it": "Got it" }[c.sent.action] || "Done";
      return receipt(did + ": " + c.title, r.at, () => act(c, c.sent.action, "", true));
    }
    if (c.sent) { const n = h("div", "note"); n.append(h("span", "dot"), h("span", "grow", c.title), h("span", "age", "sent")); return n; }
    const card = h("div", "card"); card.tabIndex = 0; card.dataset.id = c.id;
    const ti = h("div", "ti"); if (counted(c)) ti.append(sign("need")); ti.append(h("span", "", c.title));
    card.append(ti);
    if (c.recommendation) card.append(h("div", "rec", c.recommendation));
    card.append(meta(c));
    if (c.status && c.status !== "queued") card.append(h("div", "meta", { revise: "Being revised", hold: "On hold", more: "More was asked for" }[c.status] || c.status));
    if (c.hub_only || !state.acting) return card;
    if (revising === c.id) {
      const note = h("textarea"); note.placeholder = "What should change?"; note.maxLength = 280; note.value = noteDraft;
      note.addEventListener("input", () => { noteDraft = note.value; });
      const acts = h("div", "acts"); acts.append(btn("Send", "pri", () => act(c, "revise", noteDraft, false)), btn("Back", "qui", () => { revising = null; boardSign = ""; drawBoard(); }));
      card.append(note, acts);
      setTimeout(() => note.focus(), 0);
      return card;
    }
    const acts = h("div", "acts");
    const can = (a) => (c.actions || []).includes(a);
    if (can("approve")) acts.append(btn("Approve", "pri", () => act(c, "approve", "", false)));
    if (can("revise")) acts.append(btn("Revise", "sec", () => { revising = c.id; boardSign = ""; drawBoard(); }));
    acts.append(h("span", "grow"));
    if (can("hold")) acts.append(btn("Hold", "sec", () => act(c, "hold", "", false)));
    card.append(acts);
    return card;
  }
  // A to-do: a hollow circle you tick (Done).
  function todoCard(c) {
    const r = receipts.get(c.id);
    if (r && Date.now() - r.at < UNDO_MS && c.sent) return receipt("Done: " + c.title, r.at, () => act(c, c.sent.action, "", true));
    const card = h("div", "card todo"); card.tabIndex = 0; card.dataset.id = c.id;
    const box = h("button", "box"); box.type = "button"; box.setAttribute("aria-label", "Done: " + c.title);
    const can = state.acting && !c.hub_only && !c.sent && (c.actions || []).includes("done");
    if (can) box.addEventListener("click", () => act(c, "done", "", false)); else box.disabled = true;
    const body = h("div", "grow"); body.append(h("div", "ti", c.title));
    if (c.recommendation) body.append(h("div", "rec", c.recommendation));
    body.append(meta(c));
    if (c.sent) body.append(h("div", "meta", "Sent"));
    card.append(box, body);
    return card;
  }
  // A note: a dim dot, the words, an age, and × (Got it).
  function noteCard(c) {
    const n = h("div", "note"); n.dataset.id = c.id;
    n.append(h("span", "dot"), h("span", "grow", c.title), h("span", "age", short(c.created_at ? Date.now() - c.created_at : null)));
    if (state.acting && !c.hub_only && !c.sent && (c.actions || []).includes("got-it")) { const x = btn("×", "qui", () => act(c, "got-it", "", false)); x.setAttribute("aria-label", "Got it: " + c.title); n.append(x); }
    return n;
  }
  let boardSign = "", boardSeeded = false, cardIds = "";
  const known = new Set();

  // ---------- the lead's work (pass 6, screen 5): a tab beside the Board ----------
  // What the person asked the lead (sent from this page; what is typed in its pane is not kept),
  // what it handed off and to whom, and what is still out: helpers and receivers at work, and
  // the lead's own cards waiting on the person.
  let workFor = null;
  const fromLead = (c, lead) => !!c.from && (c.from === lead.label || c.from === lead.name || c.from.startsWith(lead.name + " ("));
  function workPanel(lead) {
    const box = h("div", "work");
    const ago = (ms) => short(since(ms));
    const asked = h("div", "grp"); asked.append(h("p", "h3", "Asked"));
    const said = lead.asked || [];
    if (!said.length) asked.append(h("p", "d", "Nothing sent from this page yet. What is typed in its pane is not kept."));
    for (const a of said) { const li = h("div", "li"); li.append(h("span", "mono wk", shownWords(a.words).split("\n")[0]), h("span", "age v", ago(a.at))); asked.append(li); }
    box.append(asked);
    const hands = (state.handoffs ? state.handoffs.cards : []).filter((c) => fromLead(c, lead));
    const off = h("div", "grp"); off.append(h("p", "h3", "Handed off"));
    if (!hands.length) off.append(h("p", "d", "No hand-offs from " + lead.name + "."));
    for (const c of hands) {
      const to = agentByLabel(c.to_label) || state.agents.find((x) => x.name === c.to || x.label === c.to);
      const li = h("div", "li");
      const what = c.state === "sent" ? (to ? sign(stateOf(to)) : h("span", "d", "sent")) : c.state === "waiting" || c.state === "not-sent" ? sign("need") : h("span", "d", c.state);
      li.append(to ? ico(progOf(to), to.lead) : h("span"), h("b", "", to ? to.name : c.to), h("span", "wk", shownWords(c.words).split("\n")[0].replace(/^Do: /, "")), h("span", "age v", ago(c.made_at)), what);
      off.append(li);
    }
    box.append(off);
    // Finished work that waits on nobody: a row each, with where it is in full.
    const done = (state.handoffs ? state.handoffs.cards : []).filter((c) => c.extra && c.extra.finished && state.agents.some((x) => sameProj(x, lead) && c.from && (c.from === x.label || c.from.startsWith(x.name + " ("))));
    if (done.length) {
      const fin = h("div", "grp"); fin.append(h("p", "h3", "Finished"));
      for (const c of done) { const li = h("button", "li rec-line"); li.type = "button"; li.title = "Open the full record"; const f = c.extra.finished; li.append(sign("done"), h("span", "wk", shownWords(c.words).split("\n")[0].replace(/^Result: /, "")), h("span", "age v", ago(c.made_at))); li.addEventListener("click", () => recordView(c)); fin.append(li); if (f.path) fin.append(h("p", "d mono", f.path)); }
      box.append(fin);
    }
    const out = h("div", "grp"); out.append(h("p", "h3", "Still out"));
    const sentTo = new Set(hands.filter((c) => c.state === "sent").map((c) => c.to_label));
    const busy = state.agents.filter((x) => x.key !== lead.key && x.running && (x.helper_of === lead.name && sameProj(x, lead) || sentTo.has(x.label)) && stateOf(x) === "work");
    for (const x of busy) { const li = h("div", "li"); li.append(sign("work"), h("b", "", x.name), h("span", "d wk", x.words || WORD.work), h("span", "age v", ago(x.reported_at || x.text_changed_at))); out.append(li); }
    const mine = hands.filter((c) => c.state === "waiting" || c.state === "not-sent");
    for (const c of mine) { const li = h("div", "li"); li.append(sign("need"), h("span", "wk", "Send this to " + (c.to_label || c.to) + "?"), h("span", "grow"), btn("Open", "sec", () => { workFor = null; boardSign = ""; focusCard(c.id); })); out.append(li); }
    if (!busy.length && !mine.length) out.append(h("p", "d", "Nothing is out."));
    box.append(out);
    return box;
  }

  // ---------- save and edit a setup (pass 6, screen 4): a tab beside the Board ----------
  // "Save as setup" opens the form unsaved: the running crew (its agents and its lead), a name, one
  // Save. Once saved it says where it lives, with Show it, and an Undo that waits for no clock. The
  // same tab renames a saved setup and edits its crew, lead and first message.
  let setupFor = null, setupDraft = null, setupNew = null, setupJustSaved = false;
  function setupPost(body) {
    return post("start", { token: teams && teams.starting, run: String(state ? state.run : ""), ...body });
  }
  function saveSetup(a) {
    if (!teams || !teams.starting) { said("This page may not save setups: \"page_can_start\" is off in Lillignode's settings."); return; }
    const crew = state.agents.filter((x) => x.running && sameProj(x, a));
    const lead = crew.find((x) => x.lead);
    setupNew = { from: a.key, lead: lead ? lead.name : "", agents: crew.map((x) => ({ label: x.label, kind: x.kind_name || "" })) };
    setupFor = ""; workFor = null; setupJustSaved = false;
    setupDraft = { name: (projName(a) || "My") + " crew", keep: crew.map((x) => x.name), lead: lead ? lead.name : "", first: false };
    document.body.classList.add("view-board"); document.body.classList.remove("view-agent");
    boardSign = ""; drawBoard();
  }
  function closeSetup() { setupFor = null; setupNew = null; setupJustSaved = false; boardSign = ""; drawBoard(); }
  function openSetup(name) {
    const t = teams && teams.teams ? teams.teams.find((x) => x.name.toLowerCase() === name.toLowerCase()) : null;
    // Saved, but not read back (the file sits where Lillignode does not trust it): said, with why.
    if (!t) { said(teams && teams.problem ? teams.problem + "." : "That setup could not be read back."); return; }
    setupFor = t.name; setupNew = null; workFor = null;
    setupDraft = { name: t.name, keep: t.agents.map((x) => x.label.replace(/ \([^)]*\)$/, "")), lead: t.lead || "", first: !!t.first_message };
    setupDraft.was = draftSig(setupDraft);
    document.body.classList.add("view-board"); document.body.classList.remove("view-agent");
    boardSign = ""; drawBoard();
  }
  // What a setup's form says, to tell a change from what is saved.
  function draftSig(d) { return JSON.stringify([d.name.trim(), [...d.keep].sort(), d.lead, d.first]); }
  function setupPanel() {
    const t = setupNew ? { name: "", agents: setupNew.agents.map((x) => ({ label: x.label, runs: "", kind: x.kind })) }
      : teams && teams.teams ? teams.teams.find((x) => x.name === setupFor) : null;
    const box = h("div", "work setup");
    if (!t) { box.append(h("p", "d", "That setup is no longer saved.")); return box; }
    const d = setupDraft;
    let quiet = () => {};
    if (setupNew) box.append(h("p", "d", "Not saved yet. Name it, choose who is in it, then Save."));
    else {
      const w = h("div", "lives");
      w.append(h("span", "", "Saved. It lives on the start page, under your setups, as \u201c" + t.name + "\u201d."), h("span", "grow"));
      const go = btn("Show it", "sec", () => { openStart(t.name); }); go.title = "Open the start page at this setup";
      w.append(go);
      if (setupJustSaved) {
        const undo = btn("Undo", "qui", () => {
          setupPost({ setup: { action: "remove", name: t.name } }).then((heard) => { said(heard.words); readTeams().then(closeSetup); });
        });
        undo.title = "Remove this setup again";
        w.append(undo);
      }
      box.append(w);
    }
    const ng = h("div", "grp"); ng.append(h("p", "h3", "Name"));
    const nm = h("input", "field"); nm.value = d.name; nm.maxLength = 60; nm.spellcheck = false; nm.setAttribute("aria-label", "The setup's name");
    nm.addEventListener("input", () => { d.name = nm.value; quiet(); });
    ng.append(nm); box.append(ng);
    const cg = h("div", "grp"); cg.append(h("p", "h3", "Crew"));
    for (const a of t.agents) {
      const name = a.label.replace(/ \([^)]*\)$/, "");
      const kept = d.keep.includes(name);
      const li = h("div", "li" + (kept ? "" : " off"));
      const prog = a.runs ? programOf(a.runs) : a.kind || "program";
      li.append(ico(a.runs ? progOfRuns(a.runs) : progOfName(a.kind), d.lead === name), h("span", "", name), h("span", "d v", prog + (d.lead === name ? " · lead" : "")));
      if (kept && d.lead !== name) li.append(btn("Make lead", "qui", () => { d.lead = name; boardSign = ""; drawBoard(); }));
      li.append(btn(kept ? "Leave out" : "Keep", "qui", () => { d.keep = kept ? d.keep.filter((k) => k !== name) : [...d.keep, name]; if (!d.keep.includes(d.lead)) d.lead = ""; boardSign = ""; drawBoard(); }));
      cg.append(li);
    }
    box.append(cg);
    if (!setupNew) {
      const rg = h("div", "grp"); rg.append(h("p", "h3", "Rules"));
      const free = t.agents.filter((a) => rulesOf(a.runs).length).length;
      const r1 = h("div", "li"); r1.append(h("span", "", "Without asking, by its options"), h("span", "d v", String(free)));
      const r2 = h("div", "li"); r2.append(h("span", "", "Its own settings decide what it asks"), h("span", "d v", String(t.agents.length - free)));
      rg.append(r1, r2); box.append(rg);
    }
    const fg = h("div", "grp"); fg.append(h("p", "h3", "First message"));
    const fl = h("div", "li"); const sw = h("button", "sw"); sw.type = "button"; sw.setAttribute("role", "switch"); sw.setAttribute("aria-checked", String(d.first)); sw.setAttribute("aria-label", "Asked each run");
    sw.addEventListener("click", () => { d.first = !d.first; sw.setAttribute("aria-checked", String(d.first)); quiet(); });
    fl.append(h("span", "", "Asked each run"), sw); fg.append(fl); box.append(fg);
    const acts = h("div", "acts"); const why = h("p", "why");
    if (setupNew) {
      // One Save: the crew running beside that agent is saved under the name, then what was changed here.
      const from = setupNew.from;
      acts.append(btn("Save", "pri", () => {
        const name = d.name.trim();
        if (!name) { why.textContent = "Give it a name first."; return; }
        setupPost({ beside: from, setup: { action: "save", name } }).then((heard) => {
          if (heard.outcome !== "sent") { said(heard.words); why.textContent = heard.words; return; }
          // As the crew runs: nothing more to write.
          const same = d.keep.length === setupNew.agents.length && !d.first && d.lead === setupNew.lead;
          const then = same ? Promise.resolve(heard) : setupPost({ setup: { action: "update", name, new_name: name, keep: d.keep, lead: d.lead, first_message: d.first } });
          then.then((h2) => {
            said(h2.outcome === "sent" ? heard.words : h2.words);
            setupNew = null; setupJustSaved = true;
            readTeams().then(() => openSetup(name));
          });
        });
      }), btn("Cancel", "qui", closeSetup));
      box.append(acts, why);
      return box;
    }
    // Nothing changed since it was saved: nothing to save or discard.
    quiet = () => { for (const b of acts.children) b.disabled = draftSig(d) === d.was; };
    acts.append(btn("Save changes", "pri", () => {
      setupPost({ setup: { action: "update", name: t.name, new_name: d.name.trim(), keep: d.keep, lead: d.lead, first_message: d.first } }).then((heard) => {
        said(heard.words);
        if (heard.outcome !== "sent") { why.textContent = heard.words; return; }
        // Changed since it was saved: Undo no longer applies.
        setupJustSaved = false;
        const now = d.name.trim() || t.name; readTeams().then(() => openSetup(now));
      });
    }), btn("Discard", "qui", () => { openSetup(t.name); }));
    quiet();
    box.append(acts, why);
    return box;
  }
  function drawBoard() {
    // Text being written in a card is not redrawn under the reader.
    if (boardEl.contains(document.activeElement) && /^(TEXTAREA|INPUT)$/.test(document.activeElement.tagName)) return;
    const ages = Math.floor(Date.now() / 60000); // ages are in minutes: a redraw a minute is enough
    const live = [...receipts.entries()].map(([id, r]) => id + ":" + (Date.now() - r.at < UNDO_MS)); // a receipt that runs out is redrawn at once
    const asking = state ? state.agents.filter((a) => a.running && a.needs_you) : [];
    const lead = workFor !== null && state ? state.agents.find((x) => x.key === workFor) : null;
    const sign = JSON.stringify([asking.map((a) => [a.key, a.name, a.lead, a.question, a.words]), state && state.handoffs, board, live, [...heldHere], revising, boardSaid, ages, [...answering], workFor, lead && state.agents.map((x) => [x.key, x.state, x.words, x.helper_of, x.asked]), setupFor, !!setupNew, setupJustSaved]);
    if (sign === boardSign) return;
    boardSign = sign;
    const focusId = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.id : null;
    boardEl.replaceChildren();
    // Tabs, while a lead's work or a setup is open: the Board with its count, and that tab, closable.
    if (setupFor !== null && !lead) {
      const tabs = h("div", "rtabs"); tabs.setAttribute("role", "tablist");
      const bt = h("button", "", "Board"); bt.type = "button"; bt.setAttribute("role", "tab");
      const n = needCount(); if (n) bt.append(h("span", "cnt", " ! " + n));
      bt.addEventListener("click", closeSetup);
      const st = h("span", "on", "Setup"); st.setAttribute("role", "tab"); st.setAttribute("aria-selected", "true");
      const x = btn("×", "qui", closeSetup); x.setAttribute("aria-label", "Close the setup");
      st.append(x); tabs.append(bt, st);
      boardEl.append(tabs, setupPanel());
      return;
    }
    if (lead) {
      const tabs = h("div", "rtabs"); tabs.setAttribute("role", "tablist");
      const bt = h("button", "", "Board"); bt.type = "button"; bt.setAttribute("role", "tab"); bt.setAttribute("aria-selected", "false");
      const n = needCount(); if (n) bt.append(h("span", "cnt", " ! " + n));
      bt.addEventListener("click", () => { workFor = null; boardSign = ""; drawBoard(); });
      const wt = h("span", "on", lead.name + "'s work"); wt.setAttribute("role", "tab"); wt.setAttribute("aria-selected", "true");
      const x = btn("×", "qui", () => { workFor = null; boardSign = ""; drawBoard(); }); x.setAttribute("aria-label", "Close " + lead.name + "'s work");
      wt.append(x); tabs.append(bt, wt);
      boardEl.append(tabs, workPanel(lead));
      return;
    }
    if (workFor !== null) workFor = null;
    const hands = state && state.handoffs ? state.handoffs.cards : [];
    const decide = board ? board.decide || [] : [];
    const yours = board ? board.yours || [] : [];
    const know = board ? board.know || [] : [];
    // Told apart by form, not by headings: a decide card has its "!", a to-do a circle, a note a dot.
    // First, each agent that needs you: its own question, as a card. One card per agent, as the header counts them.
    for (const a of asking) boardEl.append(questionCard(a));
    for (const c of [...hands].reverse()) boardEl.append(quietRecord(c) ? finishedLine(c) : handoffCard(c));
    decide.forEach((c) => boardEl.append(boardCard(c)));
    yours.forEach((c) => boardEl.append(todoCard(c)));
    know.forEach((c) => boardEl.append(noteCard(c)));
    if (!asking.length && !hands.length && !decide.length && !yours.length && !know.length) boardEl.append(h("p", "empty", board && board.problem ? board.problem : "Nothing on the Board."));
    if (boardSaid) boardEl.append(h("p", "empty", boardSaid));
    const ids = [...boardEl.querySelectorAll("[data-id]")].map((e) => e.dataset.id).join(",");
    if (ids !== cardIds) { cardIds = ids; cardsChangedAt = Date.now(); }
    // A card that is new since the last look arrives (and a gnome may pat it).
    for (const el of boardEl.querySelectorAll(".card[data-id]")) {
      if (!known.has(el.dataset.id)) { known.add(el.dataset.id); if (boardSeeded) el.classList.add("arrive"); }
    }
    // The first look at the Board (and the hand-offs) is what was already there: nothing arrives then.
    if (board && state) boardSeeded = true;
    if (focusId) { const back = boardEl.querySelector(`[data-id="${CSS.escape(focusId)}"]`); if (back) back.focus(); }
  }
  // ---------- an agent's question, as a card ----------
  // Its own options, word for word, as buttons; a press types that option's key to that agent,
  // only if it still shows the same question. Its plain Yes is the marked choice. Options that
  // could not be read with certainty are not guessed at: the card offers to open the agent.
  function questionCard(a) {
    const q = a.question;
    const card = h("div", "card qcard"); card.tabIndex = 0; card.dataset.id = "q:" + a.key;
    const ti = h("div", "ti"); ti.append(sign("need"), h("span", "", a.name + (q && q.certain ? " asks" : " needs you")));
    const who = h("div", "who"); who.append(ico(progOf(a), a.lead), h("span", "", a.label));
    card.append(ti, who);
    if (q && q.certain) {
      // What it asks about, then the question: both as the agent shows them.
      card.append(h("div", "quote", [...(q.context || []), q.text].join("\n")));
      const acts = h("div", "acts opts");
      for (const c of q.choices) {
        const b = btn(c.label, c.marked ? "pri" : "sec", () => answer(a, q, c), answering.has(a.key) ? "Sending…" : (state && state.typing ? "" : "This page cannot type to your agents."));
        b.title = "Types " + c.key + " in " + a.name + (c.marked ? " (its one-time Yes)" : "");
        acts.append(b);
        // Lillignode's own line under an option that stops future asks: beside it, never inside it.
        if (c.stops_asking) acts.append(h("p", "stops", c.stops_asking === "always" ? "Stops all future asks: " + a.name + " runs without you." : "Stops asks for the rest of this session: " + a.name + " runs without you until it restarts."));
      }
      card.append(acts);
    } else {
      card.append(h("p", "d", (a.words ? a.words + ". " : "") + "Lillignode could not read its options with certainty."));
      const acts = h("div", "acts"); const open = btn("Open " + a.name, "pri", () => openToAnswer(a.key)); open.title = "Show " + a.name + "'s pane, ready for you to answer there"; acts.append(open); card.append(acts);
    }
    return card;
  }
  // Open on a card that needs you: whatever sheet is over the page goes, the agent is shown, and its
  // pane takes the keyboard, ready to answer, even when it was already the one shown.
  function openToAnswer(key) {
    for (const id of ["help", "review"]) $(id).hidden = true;
    if (!$("start").hidden) closeStart();
    choose(key);
    setTimeout(paneStart, 0);
  }
  function answer(a, q, c) {
    answering.add(a.key); drawBoard();
    fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: state.typing, run: state.run, agent: a.key, text: "", agreed: false, answer: c.key, check: q.check }), signal: AbortSignal.timeout(10000) })
      .then((r) => r.json().catch(() => ({ words: "No answer from Lillignode." })))
      .then((heard) => said(heard.words || ""))
      .catch(() => said("No answer from Lillignode; it is not known whether it was typed."))
      .finally(() => { answering.delete(a.key); boardSign = ""; drawBoard(); });
  }
  function readBoard() {
    if (movedOn || lostAt !== null) return;
    fetch("board", { cache: "no-store", signal: AbortSignal.timeout(5000) })
      .then((a) => (a.ok ? a.json() : null))
      .then((heard) => { if (heard && heard.board) { board = heard.board; drawBoard(); drawHeader(); drawTabs(); } })
      .catch(() => {});
  }

  // ---------- events: each agent's gnome follows its own report (see the pixel gnome) ----------
  function onEvents(events) {
    // The engine's "agent started": the switch, on the start page.
    if (events.some((ev) => ev.what === "agent-started") && !$("start").hidden) scene.flip();
  }

  // ---------- the "?" panel: what the signs mean, the Gnomes switch ----------
  function openHelp() {
    const help = $("help");
    const sheet = h("div", "sheet");
    const top = h("div", "top"); top.append(h("h2", "", "What the signs mean"), h("span", "grow"), btn("×", "qui", closeHelp));
    sheet.append(top);
    const signs = h("div", "grp");
    for (const s of ["need", "work", "done", "idle", "stop", "unknown", "start", "exit"]) { const li = h("div", "li"); li.append(sign(s), h("span", "", WORD[s])); signs.append(li); }
    const lead = h("div", "li"); lead.append(ico("ring", true), h("span", "", "The lead")); signs.append(lead);
    sheet.append(signs);
    const g = h("div", "grp"); const li = h("div", "li");
    const sw = h("button", "sw"); sw.type = "button"; sw.setAttribute("role", "switch"); sw.setAttribute("aria-checked", String(gnomes.on)); sw.setAttribute("aria-label", "Gnomes");
    sw.addEventListener("click", () => { gnomes.set(!gnomes.on); sw.setAttribute("aria-checked", String(gnomes.on)); });
    li.append(h("span", "", "Gnomes"), sw);
    g.append(li);
    {
      const al = h("div", "li");
      const as = h("button", "sw"); as.type = "button"; as.setAttribute("role", "switch"); as.setAttribute("aria-checked", String(agentsViewOn())); as.setAttribute("aria-label", "Agents view");
      as.addEventListener("click", () => { const v = !agentsViewOn(); try { localStorage.setItem("lillignode.agents-view", v ? "on" : "off"); } catch {} as.setAttribute("aria-checked", String(v)); sideHead.hidden = !v; if (!v && showTiles) { showTiles = false; draw(); } });
      al.append(h("span", "", "Agents view (tiles with their gnomes)"), as);
      g.append(al);
    }
    {
      const sl = h("div", "li");
      const ss = h("button", "sw"); ss.type = "button"; ss.setAttribute("role", "switch"); ss.setAttribute("aria-checked", String(scene.on())); ss.setAttribute("aria-label", "Workshop scene");
      ss.addEventListener("click", () => { const v = !scene.on(); scene.set(v); ss.setAttribute("aria-checked", String(v)); if (!$("start").hidden) drawStart(); });
      sl.append(h("span", "", "Workshop scene on the start page"), ss);
      g.append(sl);
    }
    if (canNotify) {
      const nl = h("div", "li");
      const ns = h("button", "sw"); ns.type = "button"; ns.setAttribute("role", "switch"); ns.setAttribute("aria-checked", String(notifyChoice() === "on")); ns.setAttribute("aria-label", "Notify me when I'm needed");
      ns.addEventListener("click", () => { const on = notifyChoice() !== "on"; setNotify(on); ns.setAttribute("aria-checked", String(on)); });
      nl.append(h("span", "", "Notify me when I'm needed, while this page is not in front"), ns);
      g.append(nl);
      if (notifyChoice() === "on" && Notification.permission === "denied") g.append(h("p", "d", "Your browser blocks this page's notifications; its site settings allow them."));
    }
    if (gnomes.reduced) g.append(h("p", "d", "Off while this device asks for reduced motion."));
    sheet.append(g);
    const can = h("div", "grp");
    const words = [state && state.typing ? "This page can type to your agents." : "This page cannot type to your agents.", state && state.acting ? "It can act on the Board." : "", state && state.handoffs && state.handoffs.token ? "It can approve hand-offs." : ""].filter(Boolean).join(" ");
    can.append(h("p", "d", words));
    sheet.append(can);
    sheet.append(toolServers());
    help.replaceChildren(sheet); help.hidden = false;
    help.onclick = (e) => { if (e.target === help) closeHelp(); };
    sw.focus();
  }
  function closeHelp() { $("help").hidden = true; $("qbtn").focus(); }
  // A press on the shade closes the sheet and also reaches what the person pressed under it, so a
  // control never seems to do nothing because a sheet was over it.
  $("help").addEventListener("click", (e) => {
    if (e.target !== $("help")) return;
    closeHelp();
    const under = document.elementFromPoint(e.clientX, e.clientY);
    const field = under && under.closest("input,textarea,select");
    if (field) { field.focus(); return; }
    const c = under && under.closest("button,a,[role=button],.tile");
    if (c && c !== $("help")) c.click();
  });

  // The tool servers each agent of yours has, read only, and what
  // Lillignode adds for its own runs. Read when asked: reading runs each
  // agent's own list command, and starts none of the servers.
  function toolServers() {
    const g = h("div", "grp");
    const top = h("div", "li"); top.append(h("span", "", "Your agents' tool servers"));
    const body = h("div", "");
    const show = btn("Show", "qui", () => {
      show.disabled = true; show.textContent = "Reading…";
      fetch("settings", { cache: "no-store", signal: AbortSignal.timeout(40000) })
        .then((a) => (a.ok ? a.json() : a.text().then((t) => { throw new Error(t || "not shown"); })))
        .then((v) => { body.replaceChildren(...serversShown(v)); show.textContent = "Read again"; })
        .catch((e) => { body.replaceChildren(h("p", "d", String(e.message || e))); show.textContent = "Show"; })
        .finally(() => { show.disabled = false; });
    });
    show.title = "Reads each agent's own list of servers. Nothing is changed and no server is started.";
    top.append(show); g.append(top, body);
    return g;
  }
  function serversShown(v) {
    const out = [];
    if (!v.agents || !v.agents.length) { out.push(h("p", "d", "No agent Lillignode knows was found on this machine.")); return out; }
    // Where it was read for: the full folder, the home folder written as ~.
    out.push(h("p", "d", "For the folder " + (v.folder_path || v.folder || "Lillignode started in") + "."));
    if (v.home_start) out.push(h("p", "rec", "Lillignode was started from a home folder. The settings files there are your own, not a project's, and are not read as a project's. Start Lillignode in a project folder to see that project's servers."));
    for (const a of v.agents) {
      out.push(h("p", "h3", a.agent));
      if (a.problem) out.push(h("p", "d", a.problem));
      else if (!a.servers.length) out.push(h("p", "d", "None of its own."));
      for (const n of a.notes || []) out.push(h("p", "d", n));
      for (const s of a.servers) {
        const li = h("div", "li");
        li.append(h("span", "", s.name), h("span", "grow"), h("span", "d", s.scope + " · " + s.state + " · " + s.program));
        out.push(li);
      }
      out.push(h("p", "d", "For each run Lillignode starts, it adds lillignode (list_crew, propose_hand_off, raise_card): " + a.kit + "."));
      if (a.clash) out.push(h("p", "d", "Your " + a.agent + " already has a server named lillignode; Lillignode's own is added for its runs as well, under the same name."));
      out.push(h("p", "d", "Read from " + a.read_from + "."));
      for (const f of a.files || []) out.push(h("p", "d mono", "Read: " + f));
    }
    return out;
  }
  $("qbtn").addEventListener("click", openHelp);


  // ---------- tell me when I'm needed ----------
  // A Windows notification when a card lands (an agent's question, or a hand-off or a card
  // raised for you) while this page is not in front. Off until the person says yes; offered
  // once, on first start. Clicking it brings the page forward on that card. Cards already
  // waiting when the page opened are not notified, and one card is notified once.
  const NOTIFY = "lillignode-notify"; // "on", "off", or unset: not asked yet
  const canNotify = typeof Notification === "function";
  const notifyChoice = () => { try { return localStorage.getItem(NOTIFY); } catch { return null; } };
  const notifyOn = () => canNotify && notifyChoice() === "on" && Notification.permission === "granted";
  function setNotify(on) {
    try { localStorage.setItem(NOTIFY, on ? "on" : "off"); } catch {}
    if (on && canNotify && Notification.permission === "default") Notification.requestPermission().then(() => {}, () => {});
  }
  const notified = new Set();
  let notifySeeded = false;
  function focusCard(id) {
    document.body.classList.add("view-board"); document.body.classList.remove("view-agent");
    drawBoard();
    const el = [...document.querySelectorAll(".card[data-id]")].find((c) => c.dataset.id === id);
    if (el) { el.scrollIntoView({ block: "center" }); el.focus(); }
  }
  function tendNotify() {
    if (!state) return;
    const landed = [];
    for (const a of state.agents.filter((x) => x.running && x.needs_you)) {
      const q = a.question;
      landed.push({ wait: state.run + ":q:" + a.key + ":" + (a.needs_you_since || ""), title: a.label + (q && q.certain ? " asks you" : " needs you"),
        body: q && q.certain ? q.text : "It is waiting for you.", tag: "lillignode-q-" + a.key, open: () => { choose(a.key); focusCard("q:" + a.key); } });
    }
    for (const c of state.handoffs ? state.handoffs.cards.filter(handWaiting) : []) {
      const toYou = String(c.to).trim().toLowerCase() === "you";
      landed.push({ wait: "h:" + c.id, title: toYou ? "A card from " + (c.from || "an agent") : "A hand-off from " + (c.from || "an agent") + " to " + (c.to_label || c.to),
        body: shownWords(c.words).split("\n")[0].slice(0, 160), tag: "lillignode-h-" + c.id, open: () => focusCard(c.id) });
    }
    const inFront = document.visibilityState === "visible" && document.hasFocus();
    for (const n of landed) {
      if (notified.has(n.wait)) continue;
      notified.add(n.wait);
      if (!notifySeeded || inFront || !notifyOn()) continue;
      try {
        const shown = new Notification(n.title, { body: n.body, tag: n.tag });
        shown.onclick = () => { window.focus(); n.open(); shown.close(); };
      } catch {}
    }
    notifySeeded = true;
  }

  // What starting an agent uses, said plainly: what its own sign-in status command reported
  // (how, never who), or, where it has none, the account it is signed in to here.
  const VENDOR = { "Claude Code": "Anthropic", Codex: "OpenAI", "Grok Build": "xAI" };
  // One line for who is used: the kind (and how many), its sign-in as it reported it, and that Lillignode starts it as you.
  function whoLine(kind, n) {
    const k = teams && teams.agents ? teams.agents.find((x) => x.name === kind) : null;
    const said = k && k.sign_in;
    const name = kind + (n > 1 ? " ×" + n : "");
    if (said === "not signed in") return name + ", not signed in: it will ask you to sign in. Lillignode starts it as you.";
    if (said) return name + ", " + said.replace(/ \((.+)\)$/, ", $1") + ". Lillignode starts it as you.";
    return name + ", with the account signed in here. Lillignode starts it as you.";
  }
  function usedLine(kind) {
    const k = teams && teams.agents ? teams.agents.find((x) => x.name === kind) : null;
    const said = k && k.sign_in;
    const vendor = VENDOR[kind];
    if (said === "not signed in") return "Found " + kind + " on this machine; it says it is not signed in. Lillignode starts it as you, and it will ask you to sign in.";
    if (said) return "Found " + kind + ", " + said + " on this machine" + (vendor ? " (" + vendor + ")" : "") + ". Lillignode starts it as you.";
    return "Found " + kind + " on this machine. Lillignode starts it as you, with the account it is signed in to here" + (vendor ? " (" + vendor + ")" : "") + ".";
  }

  // ---------- first start: what is being used, once ----------
  // The first time this page opens, each running agent and what it uses: its own sign-in here,
  // its vendor and its model. "Use it" is remembered; "Back" shows it again next time.
  const USED_SEEN = "lillignode-used-seen";
  let usedShown = false;
  function firstStart() {
    if (usedShown || !state || !state.agents.length) return;
    // After the agents' own sign-in commands have answered (a few seconds at most), so the lines say what they reported.
    const waiting = !teams || (performance.now() < 7000 && (teams.agents || []).some((k) => k.found && VENDOR[k.name] && k.name !== "Grok Build" && !k.sign_in));
    if (waiting) return;
    usedShown = true;
    let seenBefore = false; try { seenBefore = localStorage.getItem(USED_SEEN) === "1"; } catch {}
    const askNotify = canNotify && notifyChoice() === null;
    if (seenBefore && !askNotify) return;
    const help = $("help");
    const sheet = h("div", "sheet");
    const top = h("div", "top"); top.append(h("h2", "", seenBefore ? "Tell you when you're needed?" : "What Lillignode is using"));
    sheet.append(top);
    const g = h("div", "grp"); g.hidden = seenBefore;
    for (const a of state.agents) {
      g.append(h("p", "", usedLine(a.kind_name)));
      g.append(h("p", "d", a.label + ": " + modelLine(a)));
    }
    g.append(h("p", "d", "Lillignode reads no credentials and shows no account names. Every message an agent sends is spent from that agent's own account."));
    sheet.append(g);
    // Notifications: offered once, here. Off until the person says yes.
    if (askNotify) {
      const n = h("div", "grp notify-offer"); n.append(h("p", "h3", "Tell you when you're needed"));
      n.append(h("p", "", "A Windows notification when an agent asks you something or a hand-off waits for you, while this page is not in front. Clicking it opens that card."));
      const say = h("p", "d", "Off unless you say yes. The \"?\" page turns it off again.");
      const yes = btn("Notify me", "sec", () => { setNotify(true); say.textContent = "On. Your browser asks once whether this page may notify you."; yes.disabled = true; no.disabled = true; });
      const no = btn("Not now", "qui", () => { setNotify(false); say.textContent = "Off. The \"?\" page turns it on."; yes.disabled = true; no.disabled = true; });
      const row = h("div", "acts"); row.append(yes, no); n.append(row, say);
      sheet.append(n);
    }
    const acts = h("div", "acts");
    if (seenBefore) acts.append(btn("Close", "qui", () => { help.hidden = true; }));
    else acts.append(btn("Got it", "pri", () => { try { localStorage.setItem(USED_SEEN, "1"); } catch {} help.hidden = true; }));
    sheet.append(acts);
    help.replaceChildren(sheet); help.hidden = false;
  }


  // ---------- the workshop scene (pass 8): the default look's decoration on the start page ----------
  // Full when nothing is running, a band when projects exist; Start stays in view. The stills, their
  // boxes and the timings come from scene/scene.json, so finished art replaces the previews with no
  // change here. Off with the "?" page's switch; the start page works without it. Reduced motion: the
  // rest still, no head turn, no switch.
  const scene = (() => {
    // Every still is a whole frame at one framing, all laid over each other and decoded up front.
    // A change fades the new frame in on top while the old one stays solid underneath, then the old
    // one drops: nothing is ever half-transparent over black (pass 8's approved test page).
    const RM = matchMedia("(prefers-reduced-motion: reduce)");
    let S = null, el = null, stage = null, imgs = {}, glass = null;
    let current = 2, target = 2, timer = 0, flipping = false, screenSig = "", screenSprites = [];
    const on = () => { try { return localStorage.getItem("lillignode.scene") !== "off"; } catch { return true; } };
    const ready = fetch("scene/scene.json", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { S = j; }).catch(() => {});
    function show(name) { for (const [k, i] of Object.entries(imgs)) i.classList.toggle("on", k === name); }
    const headName = (i) => "head-" + (i + 1);
    function build() {
      el = h("div", "scene"); el.setAttribute("aria-hidden", "true");
      stage = h("div", "stage"); imgs = {};
      const add = (name, file) => { const i = h("img", "still"); i.alt = ""; i.src = "scene/" + file; i.decoding = "async"; i.addEventListener("error", () => i.remove()); if (i.decode) i.decode().catch(() => {}); imgs[name] = i; stage.append(i); };
      S.heads.forEach((f, n) => add(headName(n), f));
      add("reach", S.stills.reach); add("on", S.stills.on);
      current = target = 2; show(headName(2));
      glass = h("div", "glass");
      stage.append(glass); el.append(stage);
      screenSig = "";
      return el;
    }
    // The stage is the stills' own aspect, its height the page's, the cabinet's right edge at 97% of the
    // width (on a phone, the keeper and the cabinet fill the box).
    function fit() {
      if (!el || !S || !el.isConnected) return;
      const [W, H] = S.size, cw = el.clientWidth, ch = el.clientHeight;
      let k, left, top;
      if (cw >= 768) { k = ch / H; left = S.focus.full.at * cw - S.focus.full.edge * k; top = 0; }
      else { const [bx, by, bw, bh] = S.focus.phone; k = Math.max(cw / bw, ch / bh); left = (cw - bw * k) / 2 - bx * k; top = (ch - bh * k) / 2 - by * k; }
      Object.assign(stage.style, { width: W * k + "px", height: H * k + "px", left: Math.round(left) + "px", top: Math.round(top) + "px" });
      const [gx, gy, gw, gh] = S.glass;
      for (const b of [glass]) Object.assign(b.style, { left: gx * k + "px", top: gy * k + "px", width: gw * k + "px", height: gh * k + "px", borderRadius: S.glassRadius });
      drawScreen(true);
    }
    // The cabinet's glass: the running count, large, then one small gnome per agent coloured by its
    // state, its name and vendor on hover. Live. The gnomes fit the glass with room around them, at
    // any width; past what fits at a readable size, "+N" says how many more.
    function drawScreen(force) {
      if (!glass || !state) return;
      const running = state.agents.filter((a) => a.running).length;
      const sig = JSON.stringify([state.agents.map((a) => [a.key, a.name, a.vendor, a.state, a.running, a.lead]), glass.style.width]);
      if (!force && sig === screenSig) return;
      screenSig = sig;
      for (const hd of screenSprites) sprite.forget(hd);
      screenSprites = [];
      const count = h("div", "count", String(running)); count.title = running + (running === 1 ? " agent running" : " agents running");
      const row = h("div", "gnomes");
      // How big, and how many: the glass's room less its count and a margin, each gnome's aspect kept.
      const sp = sprite.ready(SCREEN_SPRITE), n = state.agents.length;
      const cs = getComputedStyle(glass);
      const roomW = glass.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight) - 16;
      const roomH = glass.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom) - 36 - 6 - 12;
      let w = 0, fits = n;
      // Until the gnome's sheet has loaded its size is not known: none are shown, and the glass is drawn again.
      if (!sp && n) { fits = 0; setTimeout(() => drawScreen(true), 150); }
      if (sp && n) {
        const MIN = 10, GAP = 2, MORE = 26;
        const tallest = Math.floor(roomH * sp.w / sp.h);
        w = Math.min(sp.w, tallest, Math.floor(roomW / n) - GAP);
        if (w < MIN) {
          w = Math.min(sp.w, tallest);
          fits = w < MIN ? 0 : Math.max(0, Math.min(n, Math.floor((roomW - MORE) / (w + GAP))));
        }
      }
      for (const a of state.agents.slice(0, fits)) {
        const g = h("span", "g " + stateOf(a)); g.title = a.name + (a.vendor ? " · " + a.vendor : "") + " · " + (WORD[stateOf(a)] || "");
        row.append(g);
        screenSprites.push(sprite.mount(g, a.running ? "idle" : "stopped", a.lead, SCREEN_SPRITE, 1, STATE_TINT[stateOf(a)]));
      }
      if (fits < n && sp) { const more = h("span", "more", "+" + (n - fits)); more.title = (n - fits) + " more agents"; row.append(more); }
      glass.replaceChildren(count, row);
      if (w) { row.style.setProperty("--gw", w + "px"); row.style.setProperty("--gh", Math.floor(w * sp.h / sp.w) + "px"); }
    }
    // The keeper's head: five zones across the scene, a buffer at each border, one pose at a time.
    function stepTo() {
      timer = 0;
      if (flipping || current === target) return;
      current += target > current ? 1 : -1;
      show(headName(current));
      if (current !== target) timer = setTimeout(stepTo, S.turn.step);
    }
    function aim(i) { target = i; if (!timer && !flipping) timer = setTimeout(stepTo, 0); }
    function pointTo(x) {
      if (!el || !el.isConnected || RM.matches || !S) return;
      const r = el.getBoundingClientRect();
      const z5 = (x - r.left) / r.width * 5;
      const z = Math.max(0, Math.min(4, Math.floor(z5)));
      // The buffer is only between zones: the scene's own edges are not borders.
      const border = Math.max(1, Math.min(4, Math.round(z5)));
      if (z !== target && Math.abs(z5 - border) > S.turn.buffer) aim(z);
    }
    // The switch: rest, reach, on, then rest (the spec's timing). Not restarted while it plays; no
    // swap under reduced motion. `then` runs once the switch is on.
    function flip(then) {
      if (!el || !el.isConnected || !S || RM.matches || flipping) { if (then) then(); return; }
      flipping = true; clearTimeout(timer); timer = 0;
      show(headName(2)); current = 2;
      setTimeout(() => show("reach"), S.switch.reach);
      setTimeout(() => { show("on"); if (then) then(); }, S.switch.on);
      setTimeout(() => { show(headName(2)); flipping = false; drawScreen(true); aim(target); }, S.switch.rest);
    }
    function into() { if (!on() || !S) { el = null; return null; } const node = build(); requestAnimationFrame(fit); return node; }
    addEventListener("resize", () => fit());
    document.addEventListener("pointermove", (e) => pointTo(e.clientX));
    document.documentElement.addEventListener("pointerleave", () => { if (el) aim(2); });
    return { ready, into, fit, flip, on, drawScreen: () => drawScreen(false), set: (v) => { try { localStorage.setItem("lillignode.scene", v ? "on" : "off"); } catch {} } };
  })();
  // The glass's small gnomes are drawn in their state's colour.
  const STATE_TINT = { work: "--teal", need: "--orange", done: "--text", idle: "--muted", stop: "--dim", exit: "--dim", unknown: "--dim", start: "--muted" };

  // ---------- the start page ----------
  let teams = null, tiles = [], startTyped = "", teamsAsked = false;
  // Why the start box did nothing, said under it on the start page itself (the line at the foot is behind it).
  let startHint = "";
  const start = $("start");
  function readTeams() {
    return fetch("teams", { cache: "no-store", signal: AbortSignal.timeout(5000) }).then((a) => (a.ok ? a.json() : null)).then((t) => { teams = t; }).catch(() => { teams = null; });
  }
  // With a setup's name, the start page opens at that setup's card, marked and focused.
  function openStart(setupName) {
    Promise.all([readTeams(), scene.ready]).then(() => {
      drawStart(); start.hidden = false; start.scrollTop = 0;
      const c = typeof setupName === "string" ? [...start.querySelectorAll(".pc.setup")].find((x) => x.dataset.name === setupName) : null;
      if (c) { c.classList.add("found"); c.scrollIntoView({ block: "nearest" }); c.focus({ preventScroll: true }); setTimeout(() => c.classList.remove("found"), 2400); }
      else $("start-input").focus({ preventScroll: true });
    });
  }
  function closeStart() { start.hidden = true; }
  function crewIcons(progs, leadFirst) { const s = h("span", "crew"); progs.forEach((p, i) => s.append(ico(p, leadFirst && i === 0 && progs.length > 1))); return s; }
  // One icon per kind, in the order first met; a small count on it when there is more than one.
  function kindIcons(runs) {
    const s = h("span", "crew"); const seen = new Map();
    for (const r of runs) { const p = progOfRuns(r); const k = JSON.stringify(p); if (!seen.has(k)) seen.set(k, { p, r, n: 0 }); seen.get(k).n++; }
    for (const { p, r, n } of seen.values()) {
      const i = ico(p, false); i.title = (n > 1 ? n + " \u00d7 " : "") + programOf(r);
      if (n > 1) { const b = h("span", "n", String(n)); b.setAttribute("aria-label", n + " of this kind"); i.append(b); }
      s.append(i);
    }
    return s;
  }
  function worst(agents) {
    const order = ["need", "work", "stop", "unknown", "start", "done", "idle", "exit"];
    return agents.map(stateOf).sort((a, b) => order.indexOf(a) - order.indexOf(b))[0];
  }
  function drawStart() {
    start.replaceChildren();
    const top = h("div", "top"); const b = h("button", "brand"); b.type = "button"; b.append(svg(MARK), h("span", "", "Lillignode")); b.addEventListener("click", closeStart);
    const q = h("button", "qbtn", "?"); q.type = "button"; q.setAttribute("aria-label", "What the signs mean"); q.addEventListener("click", openHelp);
    top.append(b, h("span", "grow"), q);
    const mid = h("div", "mid");
    mid.append(h("h1", "", "Make it yours."));
    // What Lillignode does, in one line (pass 8's hero copy).
    mid.append(h("p", "lede", "It runs your coding agents on this machine and asks you before anything spends your plan."));
    const inp = h("div", "inp"); inp.id = "inp";
    const field = h("input"); field.id = "start-input"; field.placeholder = "What are you building?"; field.value = startTyped; field.autocomplete = "off";
    field.addEventListener("input", () => { startTyped = field.value; });
    const hint = h("p", "hint", startHint); hint.setAttribute("role", "status"); hint.hidden = !startHint;
    field.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.repeat && !e.isComposing) { e.preventDefault(); go(); } });
    const chosen = h("span", "chosen"); chosen.id = "chosen";
    const goBtn = h("button", "go", "→"); goBtn.type = "button"; goBtn.setAttribute("aria-label", "Review the crew"); goBtn.addEventListener("click", go);
    inp.append(field, chosen, goBtn);
    mid.append(inp, hint);
    // Starter sentences the person finishes in their own words (pass 7, screen 1).
    const starters = h("div", "starters");
    for (const w of ["Work in a folder on my computer…", "Fix the failing tests in…", "Review what changed in…", "Plan a new feature for…"]) {
      const sb = btn(w, "sec", () => { field.value = w.replace("…", " "); startTyped = field.value; field.focus(); field.setSelectionRange(field.value.length, field.value.length); });
      starters.append(sb);
    }
    mid.append(starters);
    // The tour: four steps, shown once, skippable at every step. Off once Done or Skip is pressed.
    let toured = true; try { toured = localStorage.getItem("lillignode-tour") === "done"; } catch {}
    if (!toured) mid.append(tourBox());
    // Active projects: the running crew, by folder. Then a hairline. Then saved setups.
    const cards = h("div", "cards"); cards.id = "cards";
    const groups = new Map();
    for (const a of state ? state.agents.filter((x) => x.running) : []) { const k = proj(a); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(a); }
    for (const [folder, agents] of groups) {
      const c = h("button", "pc proj"); c.type = "button"; c.title = folder || "";
      c.append(h("div", "nm", projName(agents[0]) || "here"));
      const stat = h("span", "stat"); stat.append(sign(worst(agents)), h("span", "age", short(since(Math.max(...agents.map((a) => a.reported_at || a.text_changed_at || 0))))));
      const lead = agents.find((a) => a.lead) || agents[0];
      const ordered = [lead, ...agents.filter((a) => a !== lead)];
      c.append(stat, crewIcons(ordered.map(progOf), true));
      c.addEventListener("click", () => { closeStart(); choose(lead.key); });
      cards.append(c);
    }
    const list = teams && teams.teams ? teams.teams : [];
    if (groups.size && list.length) cards.append(h("span", "split"));
    for (const t of list) {
      const c = h("button", "pc setup"); c.type = "button";
      c.dataset.name = t.name;
      c.append(h("div", "nm", t.name), kindIcons(t.agents.map((a) => a.runs)));
      c.addEventListener("click", () => openReview({ team: t }));
      cards.append(c);
    }
    mid.append(cards);
    // Why no setup is shown, when Lillignode would not read them: said, not hidden.
    if (teams && teams.problem) mid.append(h("p", "why", teams.problem + "."));
    if (!teams) mid.append(h("p", "why", "Lillignode's saved setups could not be read just now."));
    // Your agents: one tile each. A tap cycles out → in the crew → lead → out.
    const ag = h("div", "agents"); ag.append(h("div", "lab", "Your agents"));
    const row = h("div", "tiles");
    const known = teams && teams.agents ? teams.agents : [];
    if (!tiles.length) tiles = known.map((a) => ({ name: a.name, found: a.found, on: false, lead: false }));
    tiles.forEach((t, i) => {
      const tile = h("button", "tile" + (t.on ? " in" : "") + (t.found ? "" : " off")); tile.type = "button";
      tile.title = t.name + (t.found ? "" : ": not installed. In Lillignode's window, the menu key then g sets it up.");
      tile.setAttribute("aria-pressed", String(t.on));
      const icon = ico(progOfName(t.name), t.lead); tile.append(icon);
      if (!t.found) tile.append(h("span", "su", "set up"));
      tile.addEventListener("click", () => {
        if (!t.found) { tile.title = tile.title; return; }
        if (!t.on) t.on = true;
        else if (!t.lead) { tiles.forEach((x) => (x.lead = false)); t.lead = true; }
        else { t.on = false; t.lead = false; }
        drawStart(); start.querySelectorAll(".tile")[i].focus();
      });
      row.append(tile);
    });
    ag.append(row); mid.append(ag);
    // The full scene, whether or not agents run; with the scene off, the plain start page.
    const sc = scene.into();
    start.classList.toggle("scene-full", !!sc);
    if (sc) start.append(sc, top, mid);
    else start.append(top, mid);
    const crew = tiles.filter((t) => t.on).sort((a, b) => (b.lead ? 1 : 0) - (a.lead ? 1 : 0));
    chosen.replaceChildren(...crew.map((t) => ico(progOfName(t.name), t.lead)));
  }
  const TOUR = [
    ["Your agents", "Each agent you use is a tile below: Claude Code, Codex, Grok Build. Pick one or more to make a crew."],
    ["What you're building", "Say it in the box above. The first message goes to the crew's lead, and waits for your Send."],
    ["Questions come to the Board", "When an agent asks something, its question and its own options become a card on the Board. Nothing is answered for you."],
    ["Start with a sentence", "Pick one of the sentences above and finish it in your own words."],
  ];
  let tourAt = 0;
  function tourBox() {
    const box = h("div", "tour"); box.setAttribute("role", "region"); box.setAttribute("aria-label", "A short tour");
    const [title, line] = TOUR[tourAt];
    const head = h("p", "step", (tourAt + 1) + " of " + TOUR.length);
    const dots = h("span", "dots"); TOUR.forEach((_, i) => dots.append(h("i", i === tourAt ? "on" : ""))); head.append(dots);
    const end = () => { try { localStorage.setItem("lillignode-tour", "done"); } catch {} box.remove(); };
    const acts = h("div", "acts");
    const last = tourAt === TOUR.length - 1;
    acts.append(btn(last ? "Done" : "Next", "pri", () => { if (last) return end(); tourAt++; box.replaceWith(tourBox()); }));
    if (tourAt > 0) acts.append(btn("Back", "qui", () => { tourAt--; box.replaceWith(tourBox()); }));
    if (!last) acts.append(btn("Skip", "qui", end));
    box.append(head, h("h2", "", title), h("p", "", line), acts);
    return box;
  }
  function go() {
    const crew = tiles.filter((t) => t.on).sort((a, b) => (b.lead ? 1 : 0) - (a.lead ? 1 : 0));
    const list = teams && teams.teams ? teams.teams : [];
    // A setup named the same as what was typed, or the crew chosen from the tiles.
    const named = list.find((t) => t.name.toLowerCase() === startTyped.trim().toLowerCase());
    if (named || crew.length) { startHint = ""; const old = $("start").querySelector(".hint"); if (old) old.hidden = true; }
    if (named) return openReview({ team: named });
    if (crew.length) return scene.flip(() => newCrew(crew));
    // Nothing to start yet: said, not silent.
    const f = $("start-input"); f.focus();
    startHint = "Pick one or more agents below, or type the name of a saved setup, then press Enter.";
    const hint = $("start").querySelector(".hint");
    if (hint) { hint.textContent = startHint; hint.hidden = false; }
    said("Pick one or more agents below, or type the name of a saved setup, then press Enter.");
  }

  // ---------- the setup review: its crew and its rules, and it asks first ----------
  // Options that let an agent act without asking, as each agent's own options word them. What
  // is not on its command line (a launcher script, its own settings file) is not read here.
  const WITHOUT_ASKING = [
    [/--dangerously-skip-permissions\b/, "skips every permission question"],
    [/--permission-mode[ =]+"?(bypassPermissions|dontAsk|auto)\b/, "does not ask before acting"],
    [/--permission-mode[ =]+"?acceptEdits\b/, "edits files without asking"],
    [/--(allowedTools|allowed-tools)\b/, "runs the tools it lists without asking"],
    [/--always-approve\b/, "approves every tool without asking"],
    [/--yolo\b|(^|\s)-y(\s|$)/, "runs without asking"],
    [/--approval-mode[ =]+"?(yolo|auto_edit)\b/, "does not ask before acting"],
    [/--full-auto\b/, "edits and runs in its folder without asking"],
    [/--dangerously-bypass-approvals-and-sandbox\b/, "runs anything, without asking and without its sandbox"],
    [/(--ask-for-approval|(^|\s)-a)[ =]+"?(never|on-failure)\b/, "does not ask before running"],
    [/approval_policy\s*=\s*["']?(never|on-failure)\b/, "does not ask before running"],
    [/(--sandbox|(^|\s)-s)[ =]+"?danger-full-access\b/, "runs without its sandbox"],
    [/--allow-all-tools\b/, "runs every tool without asking"],
    [/(^|\s)(-f|--force)(\s|$)/, "runs without asking"],
  ];
  const rulesOf = (runs) => [...new Set(WITHOUT_ASKING.filter(([re]) => re.test(runs || "")).map(([, w]) => w))];
  // The program as a person reads it: the product's name where it is known.
  const programOf = (runs) => {
    const first = (runs || "").match(/^\s*("[^"]+"|\S+)/);
    if (!first) return "?";
    const file = first[1].replace(/"/g, "").split(/[\\/]/).pop();
    const stem = file.replace(/\.(exe|cmd|bat)$/i, "").toLowerCase();
    return { claude: "Claude Code", codex: "Codex", grok: "Grok Build" }[stem] || file;
  };

  // ---------- a new crew (pass 6, screen 2): how many of each kind, a name each, the lead, the folder ----------
  // The folder is typed in full and remembered here once a crew starts in it. Names follow the
  // engine's own rule; it checks everything again and starts nothing if one thing is wrong.
  const CREW_FOLDER = "lillignode-crew-folder";
  const NAME_OK = /^[A-Za-z0-9][A-Za-z0-9 ._-]{0,31}$/;
  const SHORT = { "Claude Code": "claude", Codex: "codex", "Grok Build": "grok" };
  let crewForm = null;
  function newCrew(picked) {
    const known = teams && teams.agents ? teams.agents : [];
    let remembered = ""; try { remembered = localStorage.getItem(CREW_FOLDER) || ""; } catch {}
    // The default: the folder last used, else the folder Lillignode was started in, but never a folder
    // that already holds a project; then a new folder for it in the projects folder.
    const free = [remembered, teams && teams.start_folder].filter(Boolean).find((f) => !projectAt(f))
      || newProjectFolder(startTyped.trim());
    const counts = new Map(known.map((a) => [a.name, picked.filter((t) => t.name === a.name).length]));
    const leadKind = (picked.find((t) => t.lead) || picked[0] || {}).name;
    crewForm = { folder: crewForm ? crewForm.folder : free, first: crewForm ? crewForm.first : startTyped.trim(), counts, members: [], leadAt: 0, joinAt: null };
    syncMembers(leadKind);
    drawCrewForm();
  }
  // A project is a folder with an agent of the workspace in it, running or not.
  function projectAt(typed) {
    const k = folderKey(typed); if (!k) return false;
    return (state ? state.agents : []).some((a) => folderKey(a.folder_path) === k || folderKey(a.folder_shown) === k);
  }
  // A new folder in the projects folder, named from what the person is building, never one that holds a
  // project. Made by Lillignode only when Start is pressed. "" with no projects folder.
  function newProjectFolder(words) {
    const home = teams && teams.projects_folder; if (!home) return "";
    const sep = home.includes("\\") ? "\\" : "/";
    let name = String(words || "").replace(/[\\/:*?"<>|\u0000-\u001f]/g, " ").replace(/\s+/g, " ").trim().slice(0, 40).replace(/^[. ]+|[. ]+$/g, "");
    if (!name || /^(con|prn|aux|nul|com\d|lpt\d)$/i.test(name)) name = "New project";
    let at = home.replace(/[\\/]+$/, "") + sep + name;
    for (let n = 2; projectAt(at); n++) at = home.replace(/[\\/]+$/, "") + sep + name + " " + n;
    return at;
  }
  // Directly in the projects folder: made on Start without asking, as a new project is.
  function inProjects(typed) {
    const home = teams && teams.projects_folder; if (!home) return false;
    const k = folderKey(typed), parent = k.replace(/\/[^/]*$/, "");
    return !!k && parent !== k && parent === folderKey(home);
  }
  // One member per count, keeping names already typed; the lead stays the lead while it is there.
  // A suggested name is never one an open agent or another member already has.
  function openNames() { return new Set((state ? state.agents : []).map((a) => a.name.toLowerCase())); }
  function syncMembers(leadKind) {
    const old = crewForm.members, out = [], taken = openNames();
    for (const [kind, n] of crewForm.counts) for (const m of old.filter((m) => m.kind === kind).slice(0, n)) taken.add(m.name.trim().toLowerCase());
    for (const [kind, n] of crewForm.counts) {
      const mine = old.filter((m) => m.kind === kind), base = SHORT[kind] || kind.toLowerCase();
      for (let i = 0; i < n; i++) {
        if (mine[i]) { out.push(mine[i]); continue; }
        let k = 1, name = base;
        while (taken.has(name.toLowerCase())) name = base + "-" + ++k;
        taken.add(name.toLowerCase());
        out.push({ kind, name });
      }
    }
    const was = old[crewForm.leadAt];
    let at = was ? out.indexOf(was) : -1;
    if (at < 0 && leadKind) at = out.findIndex((m) => m.kind === leadKind);
    crewForm.members = out; crewForm.leadAt = Math.max(0, at);
  }
  // Whether the person chose to add to the crew running in the folder typed, for that folder.
  const joining = () => { const c = crewAt(crewForm.folder); return !!c && crewForm.joinAt === c.key; };
  function crewProblem() {
    const f = crewForm.folder.trim();
    if (!f) return "Type the folder the crew works in, in full.";
    if (!/^([a-zA-Z]:[\\/]|~([\\/]|$)|\\\\|\/)/.test(f)) return "Give the folder's full path, from the drive.";
    if (crewAt(f) && !joining()) return "A crew is running in that folder: add these agents to it, or pick another folder.";
    if (!crewForm.members.length) return "Add at least one agent.";
    if (crewForm.members.length > 12) return "A crew has at most 12 agents.";
    const seen = new Set(), open = openNames();
    for (const m of crewForm.members) {
      const n = m.name.trim();
      if (!NAME_OK.test(n)) return "\"" + n + "\": a name starts with a letter a to z or a digit, then those, spaces, - _ or . (32 at most).";
      if (seen.has(n.toLowerCase())) return "Two agents are named \"" + n + "\".";
      if (open.has(n.toLowerCase())) return "An agent named \"" + n + "\" is already open. Give this one another name.";
      seen.add(n.toLowerCase());
    }
    return "";
  }
  function drawCrewForm() {
    const review = $("review");
    const sheet = h("div", "sheet newcrew");
    const top = h("div", "top"); top.append(h("h2", "", "New crew")); sheet.append(top);
    // Folder
    const fg = h("div", "grp"); fg.append(h("p", "h3", "Folder"));
    const folder = h("input", "field mono"); folder.value = crewForm.folder; folder.placeholder = "The full path, from the drive letter"; folder.spellcheck = false; folder.autocomplete = "off";
    folder.setAttribute("aria-label", "The folder the crew works in, in full");
    const was = joining();
    folder.addEventListener("input", () => { crewForm.folder = folder.value; if (joining() !== was) { drawCrewForm(); return; } refresh(); });
    fg.append(folder);
    // A folder where a crew runs: said before Start, with the two plain choices. Nothing starts until one is made.
    const there = h("div", "there"); there.setAttribute("role", "status"); fg.append(there);
    // Picks: the folder Lillignode was started in, and the recent ones; a click fills the field.
    const recent = (() => { try { return JSON.parse(localStorage.getItem("lillignode-crew-folders") || "[]"); } catch { return []; } })();
    const picks = [...new Set([teams && teams.start_folder, ...recent].filter(Boolean))].slice(0, 6);
    // Browse: the system's own folder dialog, opened by Lillignode only on this press.
    const browsed = h("p", "d"); browsed.setAttribute("role", "status"); browsed.hidden = true;
    const browseBtn = teams && teams.browse ? btn("Browse\u2026", "sec", () => {
      browseBtn.disabled = true; browseBtn.textContent = "Choosing\u2026"; browsed.hidden = true;
      fetch("folder", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ token: teams.starting, from: crewForm.folder.trim() }), signal: AbortSignal.timeout(30 * 60 * 1000) })
        .then((r) => (r.ok ? r.json() : r.text().then((t) => ({ outcome: "refused", words: t }))))
        .then((heard) => {
          if (heard.outcome === "sent" && heard.folder) { crewForm.folder = heard.folder; crewForm.joinAt = null; drawCrewForm(); return; }
          browseBtn.disabled = false; browseBtn.textContent = "Browse\u2026";
          if (heard.words) { browsed.textContent = heard.words; browsed.hidden = false; }
        })
        .catch(() => { browseBtn.disabled = false; browseBtn.textContent = "Browse\u2026"; browsed.textContent = "Lillignode did not answer. Type the folder's full path instead."; browsed.hidden = false; });
    }) : null;
    if (browseBtn) browseBtn.title = "Opens your system's own folder dialog";
    if (picks.length || browseBtn) {
      const row = h("div", "picks");
      if (browseBtn) row.append(browseBtn);
      for (const f of picks) { const b = btn(f === (teams && teams.start_folder) ? f + "  (Lillignode's folder)" : f, "qui", () => { crewForm.folder = f; folder.value = f; if (joining() !== was) { drawCrewForm(); return; } refresh(); }); b.title = "Use " + f; row.append(b); }
      fg.append(row, browsed);
    }
    if (crewForm.folder && crewForm.folder === (() => { try { return localStorage.getItem(CREW_FOLDER); } catch { return null; } })()) fg.append(h("p", "d", "The folder the last crew started in."));
    sheet.append(fg);
    // Agents: a stepper per kind found on this machine
    const ag = h("div", "grp"); ag.append(h("p", "h3", "Agents"));
    const known = teams && teams.agents ? teams.agents : [];
    for (const a of known) {
      const li = h("div", "li" + (a.found ? "" : " off"));
      li.append(ico(progOfName(a.name), false), h("span", "", a.name));
      if (!a.found) { const s = h("span", "d v", "Set up"); s.title = "Not installed. In Lillignode's window, the menu key then g sets it up."; li.append(s); ag.append(li); continue; }
      const n = crewForm.counts.get(a.name) || 0;
      const step = h("span", "stepper v");
      const minus = h("button", "", "−"); minus.type = "button"; minus.setAttribute("aria-label", "One fewer " + a.name); minus.disabled = n === 0;
      const plus = h("button", "", "+"); plus.type = "button"; plus.setAttribute("aria-label", "One more " + a.name); plus.disabled = n >= 4;
      const num = h("span", "n", String(n)); num.setAttribute("aria-live", "polite");
      const set = (v) => { crewForm.counts.set(a.name, v); syncMembers(); drawCrewForm(); const again = $("review").querySelectorAll(".stepper")[known.filter((x) => x.found).indexOf(a)]; if (again) again.querySelector(v > n ? "button:last-child" : "button:first-child").focus(); };
      minus.addEventListener("click", () => set(Math.max(0, n - 1)));
      plus.addEventListener("click", () => set(Math.min(4, n + 1)));
      step.append(minus, num, plus); li.append(step); ag.append(li);
    }
    sheet.append(ag);
    // Names: one row each, its kind beside it, and who leads
    const ng = h("div", "grp"); ng.append(h("p", "h3", "Names"));
    crewForm.members.forEach((m, i) => {
      const li = h("div", "li");
      const name = h("input", "field"); name.value = m.name; name.spellcheck = false; name.autocomplete = "off"; name.maxLength = 32;
      name.setAttribute("aria-label", "Name of " + m.kind + " " + (i + 1));
      name.addEventListener("input", () => { m.name = name.value; refresh(); });
      li.append(ico(progOfName(m.kind), !was && i === crewForm.leadAt), name, h("span", "d", m.kind));
      // Joining a crew with a lead: that lead stays, so no lead is picked here.
      if (was && crewAt(crewForm.folder).lead) { if (i === 0) li.append(h("span", "d v", "joins " + crewAt(crewForm.folder).lead + "'s crew")); }
      else if (i === crewForm.leadAt) li.append(h("span", "d v", "lead"));
      else { const mk = h("button", "qui v", "Make lead"); mk.type = "button"; mk.addEventListener("click", () => { crewForm.leadAt = i; drawCrewForm(); }); li.append(mk); }
      ng.append(li);
    });
    if (!crewForm.members.length) ng.append(h("p", "d", "Add an agent above."));
    sheet.append(ng);
    // First message, to the lead: put in its box after the start, sent only when you press Send
    const lead = crewForm.members[crewForm.leadAt];
    const mg = h("div", "grp"); mg.hidden = !(state && state.typing);
    mg.append(h("p", "h3", "First message" + (lead ? ", to " + lead.name.trim() : "")));
    const fm = h("textarea"); fm.value = crewForm.first; fm.spellcheck = false;
    fm.addEventListener("input", () => { crewForm.first = fm.value; });
    mg.append(fm, h("p", "d", "Put in " + (was ? (lead ? lead.name.trim() + "'s" : "its") : "the lead's") + " message box once it starts. Nothing is sent until you press Send."));
    sheet.append(mg);
    // Rules: what is true, nothing more
    const rg = h("div", "grp"); rg.append(h("p", "h3", "Rules"), h("p", "", "Each agent starts with no options of its own: its own settings decide what it asks you first."));
    sheet.append(rg);
    const acts = h("div", "acts");
    const why = h("p", "why");
    const go = btn("", "pri", () => {
      const p = crewProblem(); if (p) { why.textContent = p; return; }
      const members = [crewForm.members[crewForm.leadAt], ...crewForm.members.filter((_, i) => i !== crewForm.leadAt)].map((m) => ({ kind: m.kind, name: m.name.trim() }));
      openReview({ members, folder: crewForm.folder.trim(), first: crewForm.first, join: joining() ? crewAt(crewForm.folder) : null, create: inProjects(crewForm.folder) });
    });
    acts.append(go, btn("Back", "qui", closeReview));
    sheet.append(acts, why);
    function refresh() {
      const n = crewForm.members.length;
      const c = crewAt(crewForm.folder), joined = joining();
      there.replaceChildren(); there.hidden = !c;
      if (c && !joined) {
        there.append(h("p", "", crewThereLine(c)));
        if (c.other) there.append(h("p", "d", "\"" + crewForm.folder.trim() + "\" is the same folder, written another way."));
        const row = h("div", "acts");
        row.append(btn("Add these agents to that crew", "sec", () => { crewForm.joinAt = c.key; drawCrewForm(); const g = $("review").querySelector(".acts .pri"); if (g) g.focus(); }),
          btn("Pick another folder", "qui", () => { crewForm.folder = ""; crewForm.joinAt = null; drawCrewForm(); }));
        there.append(row);
      } else if (c) {
        there.append(h("p", "", joinsLine(c, crewForm.members[0] && crewForm.members[0].name.trim())));
        const row = h("div", "acts"); row.append(btn("Pick another folder", "qui", () => { crewForm.folder = ""; crewForm.joinAt = null; drawCrewForm(); })); there.append(row);
      }
      go.textContent = joined ? "Add " + n + " to crew" : "Start " + n + (n === 1 ? " agent" : " agents");
      const p = teams && !teams.starting ? "This page may not start crews: \"page_can_start\" is off in Lillignode's settings." : crewProblem();
      go.disabled = !!p; go.title = p; why.textContent = p;
    }
    refresh();
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
    folder.focus();
  }


  // ---------- add an agent to a running crew (pass 6, screen 3) ----------
  // Kind, name, helper of the lead or crew member, a first message. Its folder is the crew's;
  // it starts with no options of its own. Lillignode checks it all again before starting it.
  function addToCrew(beside) {
    const known = (teams && teams.agents ? teams.agents : []).filter((k) => k.found);
    const crew = state.agents.filter((x) => sameProj(x, beside));
    const lead = crew.find((x) => x.lead);
    const form = { kind: (known[0] || {}).name, name: "", helper: !!lead, first: "" };
    const review = $("review");
    function draw() {
      const sheet = h("div", "sheet newcrew");
      const top = h("div", "top"); top.append(h("h2", "", "Add to the crew in " + (projName(beside) || "this folder"))); sheet.append(top);
      const kg = h("div", "grp"); kg.append(h("p", "h3", "Kind"));
      const kinds = h("div", "kinds");
      for (const k of teams && teams.agents ? teams.agents : []) {
        const t = h("button", "kind" + (form.kind === k.name ? " on" : "") + (k.found ? "" : " off")); t.type = "button";
        t.setAttribute("aria-pressed", String(form.kind === k.name));
        t.append(ico(progOfName(k.name), false, true), h("span", "", k.found ? k.name : "Set up"));
        if (!k.found) { t.disabled = true; t.title = k.name + ": not installed. In Lillignode's window, the menu key then g sets it up."; }
        else t.addEventListener("click", () => { form.kind = k.name; draw(); });
        kinds.append(t);
      }
      kg.append(kinds); sheet.append(kg);
      const ng = h("div", "grp"); ng.append(h("p", "h3", "Name"));
      const name = h("input", "field mono"); name.value = form.name; name.maxLength = 32; name.spellcheck = false; name.autocomplete = "off";
      name.setAttribute("aria-label", "Its name");
      name.addEventListener("input", () => { form.name = name.value; refresh(); });
      ng.append(name); sheet.append(ng);
      const jg = h("div", "grp"); jg.append(h("p", "h3", "Joins as"));
      const seg = h("div", "seg");
      const asHelper = h("button", form.helper ? "on" : "", lead ? "Helper of " + lead.name : "Helper (no lead)"); asHelper.type = "button";
      asHelper.disabled = !lead; asHelper.setAttribute("aria-pressed", String(form.helper));
      if (!lead) asHelper.title = "This crew has no lead to help.";
      const asMember = h("button", form.helper ? "" : "on", "Crew member"); asMember.type = "button"; asMember.setAttribute("aria-pressed", String(!form.helper));
      asHelper.addEventListener("click", () => { form.helper = true; draw(); });
      asMember.addEventListener("click", () => { form.helper = false; draw(); });
      seg.append(asHelper, asMember); jg.append(seg); sheet.append(jg);
      const mg = h("div", "grp"); mg.hidden = !(state && state.typing); mg.append(h("p", "h3", "First message"));
      const fm = h("textarea"); fm.value = form.first; fm.spellcheck = false; fm.addEventListener("input", () => { form.first = fm.value; });
      mg.append(fm, h("p", "d", "Put in its message box once it starts. Nothing is sent until you press Send."));
      sheet.append(mg);
      const sg = h("div", "grp"); sg.append(h("p", "h3", "Same as the crew"));
      const fl = h("div", "li"); fl.append(h("span", "", "Folder"), h("span", "d v mono", beside.folder_shown || beside.folder || "")); sg.append(fl);
      const rl = h("div", "li"); rl.append(h("span", "", "Rules"), h("span", "d v", "no options of its own; its own settings decide what it asks")); sg.append(rl);
      sheet.append(sg);
      // What adding it uses, said plainly (Part B).
      if (form.kind) sheet.append(h("p", "d", usedLine(form.kind)));
      const acts = h("div", "acts"); const why = h("p", "why");
      const go = btn("Add to crew", "pri", () => {
        const p = problem(); if (p) { why.textContent = p; return; }
        go.disabled = true;
        const before = new Set(state.agents.map((a) => a.key));
        post("start", { token: teams.starting, run: String(state.run), beside: beside.key, helper: form.helper, members: [{ kind: form.kind, name: form.name.trim() }] }).then((heard) => {
          if (heard.outcome !== "sent") { why.textContent = heard.words; go.disabled = false; return; }
          closeReview(); said(heard.words);
          const first = form.first.trim(), until = Date.now() + 15000;
          const look = () => {
            const fresh = state ? state.agents.find((a) => !before.has(a.key)) : null;
            if (fresh) { choose(fresh.key); if (first && state.typing && !msg.value.trim()) { msg.value = first; draftFor = fresh.key; drawComposer(); msg.focus(); said(heard.words + " The first message is in " + fresh.name + "'s box: press Send when you are ready."); } return; }
            if (Date.now() < until) setTimeout(look, 300);
          };
          look();
        });
      });
      acts.append(go, btn("Cancel", "qui", closeReview)); sheet.append(acts, why);
      function problem() {
        if (!teams || !teams.starting) return "This page may not start agents: \"page_can_start\" is off in Lillignode's settings.";
        if (!form.kind) return "Pick a kind.";
        const n = form.name.trim();
        if (!NAME_OK.test(n)) return "A name starts with a letter or digit, then letters, digits, spaces, - _ or . (32 at most).";
        if (crew.some((x) => x.name.toLowerCase() === n.toLowerCase())) return "An agent in this crew is already named \"" + n + "\".";
        return "";
      }
      function refresh() { const p = problem(); go.disabled = !!p; go.title = p; why.textContent = form.name ? p : ""; }
      refresh();
      review.replaceChildren(sheet); review.hidden = false;
      review.onclick = (e) => { if (e.target === review) closeReview(); };
      name.focus();
    }
    readTeams().then(() => { if (!form.kind) form.kind = ((teams && teams.agents || []).find((k) => k.found) || {}).name; draw(); });
  }

  let reviewFor = null;
  function openReview(what) {
    const team = what.team;
    const agents = team ? team.agents.map((a) => ({ label: a.label, runs: a.runs, folder: a.folder_path || a.folder || "" }))
      : what.members ? what.members.map((m) => ({ label: m.name, kind: m.kind, runs: "", folder: what.folder }))
      : what.crew.map((t) => ({ label: t.name, kind: t.name, runs: "", folder: "" }));
    if (!agents.length) return;
    reviewFor = what;
    const review = $("review");
    const sheet = h("div", "sheet");
    const top = h("div", "top");
    const name = h("h2", "", team ? team.name : what.join ? "Add to the crew in " + what.join.name : what.members ? "New crew" : startTyped.trim() || "A new crew"); name.id = "review-name";
    top.append(name, crewIcons(agents.map((a) => progOfRuns(a.runs) || progOfName(a.kind || a.label)), what.members));
    sheet.append(top);
    const folder = agents.find((a) => a.folder);
    const first = h("div", "grp"); first.hidden = !(state && state.typing) || (team && !team.first_message); first.append(h("p", "h3", "First message"));
    const fm = h("textarea"); fm.value = team ? "" : what.members ? what.first || "" : startTyped; fm.spellcheck = false;
    first.append(fm);
    sheet.append(first);
    // Only what the person must know to press the button: who is used (one line a kind), where it
    // starts, and who leads. Everything else is under Details, closed.
    const kinds = new Map();
    for (const a of agents) { const prog = a.kind || (programOf(a.runs) !== "?" ? programOf(a.runs) : a.label); kinds.set(prog, (kinds.get(prog) || 0) + 1); }
    for (const [prog, n] of kinds) sheet.append(h("p", "", whoLine(prog, n)));
    // Already running in its folder: not started again.
    const running = (a) => state && state.agents.some((x) => x.running && x.label === a.label);
    // A crew running where this would start: said, and nothing starts until the person chooses to add to it.
    const there = what.join || (team ? agents.filter((a) => !running(a)).map((a) => crewAt(a.folder)).find(Boolean) : null);
    let joined = !!what.join;
    const whereLine = h("p", "");
    const leadLine = h("p", "");
    const leader = what.members ? what.members[0].name : team && team.lead ? team.lead : agents[0].label;
    const placeLines = () => {
      if (there && joined) { whereLine.textContent = joinsLine(there, leader); leadLine.hidden = true; return; }
      whereLine.textContent = "Starts in " + (what.members ? what.folder : folder ? folder.folder : "the folder Lillignode was started in") + (what.members && what.create ? ", a new folder Lillignode makes when you press Start." : ".");
      leadLine.textContent = leader + " leads this crew."; leadLine.hidden = false;
    };
    placeLines();
    sheet.append(whereLine, leadLine);
    const ask = h("div", "there"); ask.setAttribute("role", "status");
    if (there && !joined) {
      ask.append(h("p", "", crewThereLine(there)));
      const row = h("div", "acts");
      row.append(btn("Add these agents to that crew", "sec", () => {
        joined = true; ask.remove(); placeLines();
        const b = $("review").querySelector(".acts .pri"); if (b) { b.disabled = !!why; b.title = why; b.textContent = "Add to crew"; b.focus(); }
        const w = $("review").querySelector(".sheet > .why"); if (w) w.remove();
      }));
      // A setup's folder is part of it: another folder is a New crew, said so; Back leaves without starting.
      if (team) ask.append(row, h("p", "d", "A setup starts in its own folder. To work in another, go Back and start a New crew there."));
      else { row.append(btn("Pick another folder", "qui", closeReview)); ask.append(row); }
      sheet.append(ask);
    }
    const more = h("details", "more"); more.append(h("summary", "", "Details"));
    const crew = h("div", "grp"); crew.append(h("p", "h3", "Crew"));
    for (const a of agents) {
      const li = h("div", "li"); li.title = a.runs;
      li.append(ico(progOfRuns(a.runs) || progOfName(a.kind || a.label), false), h("span", "", a.label), h("span", "d v", (a.kind || programOf(a.runs)) + (running(a) ? " · running" : "")));
      crew.append(li);
    }
    more.append(crew);
    // What starting these spends: each agent's own sign-in on this machine. Said plainly.
    const used = h("div", "grp"); used.append(h("p", "h3", "What is used"));
    for (const prog of kinds.keys()) used.append(h("p", "", usedLine(prog)));
    used.append(h("p", "d", "Lillignode reads no credentials and shows no account names. Each agent shows its model once it runs, as its options or settings file say it."));
    more.append(used);
    const two = h("div", "grp two");
    const free = h("div"); free.append(h("p", "h3", "Without asking, by its options"));
    const own = h("div"); own.append(h("p", "h3", "Its own settings decide"));
    two.title = "Read from each agent's command line only. A launcher script or an agent's own settings file is not read.";
    for (const a of agents) {
      const rules = a.runs ? rulesOf(a.runs) : [];
      if (rules.length) for (const r of rules) free.append(h("div", "rule", a.label + " " + r));
      else own.append(h("div", "rule", a.label));
      // Lillignode's own crew tools: allowed for this run only, where the agent can be told so.
      if (teams && teams.connector) {
        const prog = progOfRuns(a.runs) || progOfName(a.kind || a.label);
        if (prog === "ring" || prog === "hex") free.append(h("div", "rule", a.label + " Lillignode's crew tools (list_crew, propose_hand_off, raise_card, propose_agents), this run only: each makes nothing happen until you press a card's button"));
        else if (prog === "prompt") own.append(h("div", "rule d", a.label + ": Lillignode's crew tools ask, as its own settings say (no way to allow them for one run)"));
      }
    }
    if (free.children.length === 1) free.append(h("div", "rule d", "—"));
    if (own.children.length === 1) own.append(h("div", "rule d", "—"));
    two.append(free, own); more.append(two);
    // What Lillignode itself types into agents, when the settings ask.
    if (teams && teams.tell_sender) {
      const told = h("div", "grp");
      told.append(h("p", "h3", "Lillignode types, as information"), h("p", "", "To the agent that proposed a hand-off: one line saying whether you approved, undid, held or revised it. To the lead: one line when the receiving agent finishes. Only when that agent is idle or done, never while it needs you."));
      more.append(told);
    }
    const spend = h("div", "grp"); spend.append(h("p", "h3", "Spend"), h("p", "", "Unknown: no record of past runs"));
    more.append(spend);
    const acts = h("div", "acts");
    const toStart = agents.filter((a) => !running(a)).length;
    const why = !teams || !teams.starting ? "This page may not start setups: \"page_can_start\" is off in Lillignode's settings."
      : !toStart ? "Every agent in it is already running."
      : "";
    // Nothing to start: no Start at all, the reason on the one dim line.
    if (toStart) {
      const startBtn = btn(joined ? "Add to crew" : "Use it", "pri", () => { if (there && !joined) return; startSetup(team, fm.value, team || what.members ? null : agents.map((a) => a.label), what.members ? what : null, joined); }, why);
      startBtn.title = (joined ? "Adds " : "Starts ") + toStart + (toStart === 1 ? " agent" : " agents") + " as you";
      // Nothing starts in a running crew's folder until the person chooses to add to it.
      if (there && !joined) { startBtn.disabled = true; startBtn.title = "Choose first: add these agents to that crew, or pick another folder."; }
      acts.append(startBtn);
    }
    // A crew picked here starts where Lillignode was started, with no options of its own.
    // Each crew has its own lead: this crew's first. Another crew's lead stays.
    if (what.members) more.append(h("p", "d", "Each crew has its own lead; no other crew's lead changes. Each agent starts with no options of its own; its own settings decide what it asks you first."));
    else if (!team) more.append(h("p", "d", "A crew picked here starts in the folder Lillignode was started in, each agent with no options of its own; its own settings decide what it asks you first."));
    sheet.append(more);
    if (team) acts.append(btn("Edit setup", "qui", () => { closeReview(); closeStart(); setupJustSaved = false; openSetup(team.name); }));
    acts.append(btn("Back", "qui", closeReview));
    sheet.append(acts);
    if (why && (toStart || team)) sheet.append(h("p", "why", toStart ? why : "All running"));
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
    // The keyboard starts in the first message, never on Start.
    fm.focus();
  }
  function closeReview() { $("review").hidden = true; reviewFor = null; }
  function startSetup(team, firstMessage, crew, made, join) {
    const startBtn = $("review").querySelector(".acts .btn.pri"); startBtn.disabled = true;
    const before = new Set(state ? state.agents.map((a) => a.key) : []);
    const body = Object.assign(team ? { name: team.name, shown: team.shown } : made ? { folder: made.folder, members: made.members } : { crew }, join ? { join: true } : {}, made && made.create ? { create: true } : {});
    post("start", { token: teams.starting, run: String(state ? state.run : ""), ...body })
      .then((heard) => {
        if (heard.outcome !== "sent") {
          const p = $("review").querySelector(".why") || h("p", "why"); p.textContent = heard.words; $("review").querySelector(".sheet").append(p); startBtn.disabled = false;
          // A folder that is not there: offered, with one button, and made only by that press.
          if (heard.outcome === "ask" && made && !made.create) {
            p.append(" ", btn("Create it", "sec", () => { made.create = true; p.textContent = ""; startSetup(team, firstMessage, crew, made, join); }));
          }
          return;
        }
        if (made) {
          try {
            localStorage.setItem(CREW_FOLDER, made.folder);
            const recent = JSON.parse(localStorage.getItem("lillignode-crew-folders") || "[]").filter((f) => f !== made.folder);
            localStorage.setItem("lillignode-crew-folders", JSON.stringify([made.folder, ...recent].slice(0, 5)));
          } catch {}
          crewForm = null; tiles = [];
        }
        closeReview(); closeStart();
        said(heard.words);
        // The first message goes into the message box of the first agent this press started,
        // and waits there for Send. Nothing is sent by itself, and no other agent is given it.
        const until = Date.now() + 15000;
        const look = () => {
          const fresh = state ? state.agents.find((a) => !before.has(a.key)) : null;
          if (fresh) {
            choose(fresh.key);
            if (firstMessage.trim() && state.typing && !msg.value.trim()) { msg.value = firstMessage.trim(); draftFor = fresh.key; drawComposer(); msg.focus(); said(heard.words + " The first message is in " + fresh.name + "'s box: press Send when you are ready."); }
            return;
          }
          if (Date.now() < until) return setTimeout(look, 300);
          if (firstMessage.trim()) said(heard.words + " No new agent appeared, so the first message was not put anywhere: " + firstMessage.trim());
        };
        look();
      });
  }


  // ---------- the pixel gnome (pass 7, item 10) ----------
  // One per agent, always on its row: a plain text sprite file drawn at whole pixels in the theme's
  // colours (tokens only). Its state comes only from what the agent reported, or from what Lillignode
  // saw happen: started, exited, a hand-off approved. Nothing is inferred from silence: no report is a
  // still outline. The Gnomes switch empties the canvas without moving anything; reduced motion shows
  // each state's resting frame, still. Not built: the usage spark and the idle fidgets.
  const sprite = (() => {
    // Format 2 (pass 8): the size, the outline token, the layers and what bobs all come from the file.
    // Two files, by what they are for: the tile's gnome and the cabinet screen's. Swapping either file
    // for new art needs no change here.
    const RM = matchMedia("(prefers-reduced-motion: reduce)");
    const LAYER = { h: "hat", f: "beard", t: "tunic", b: "body", l: "handl", r: "handr" };
    const files = {};
    function load(file) {
      if (!files[file]) {
        const f = (files[file] = { sp: null, waiting: [] });
        fetch(file, { cache: "no-store" }).then((r) => (r.ok ? r.text() : "")).then((t) => {
          if (!t) return;
          f.sp = parse(t);
          for (const h of f.waiting.splice(0)) { h.sp = f.sp; size(h); set(h, h.state); }
        }).catch(() => {});
      }
      return files[file];
    }
    const ready = (file) => load(file).sp;
    function parse(text) {
      const lines = text.replace(/\r/g, "").split("\n");
      const out = { palette: {}, template: [], layermap: [], variants: {}, stamps: {}, states: {}, layers: [], bob: [] };
      let i = 0;
      const strip = (l) => l.replace(/\s+#.*$/, "").replace(/^\s*#.*$/, "");
      const grid = (n) => { const g = []; for (let k = 0; k < n; k++) g.push(lines[i++]); return g; };
      while (i < lines.length) {
        const l = strip(lines[i++]).trim(); if (!l) continue;
        const t = l.split(/\s+/);
        if (t[0] === "size") { out.w = +t[1]; out.h = +t[2]; }
        else if (t[0] === "feet") out.feet = +t[1];
        else if (t[0] === "sit") out.sit = +t[1];
        else if (t[0] === "outline") out.outline = t[1];
        else if (t[0] === "layers") out.layers = t.slice(1);
        else if (t[0] === "bob") out.bob = t.slice(1);
        else if (t[0] === "palette") { while (i < lines.length && lines[i].trim()) { const q = strip(lines[i++]).trim(); if (!q) continue; const f = q.split(/\s+/); out.palette[f[0]] = { layer: f[1], token: f[2], mix: f[3] ? +f[3] : null, over: f[4] || "--c-ground" }; } }
        else if (t[0] === "template") out.template = grid(out.h);
        else if (t[0] === "layermap") out.layermap = grid(out.h);
        else if (t[0] === "variant") { const x = +t[2], y = +t[3], rows = []; while (i < lines.length && lines[i].trim() && !/^(stamp|state|variant|#)/.test(lines[i].trim())) rows.push(lines[i++].trim()); out.variants[t[1]] = { x, y, rows }; }
        else if (t[0] === "stamp") { const takes = t.indexOf("takes") > 0 ? t.slice(t.indexOf("takes") + 1) : []; out.stamps[t[1]] = { x: +t[2], y: +t[3], rows: grid(+t[5]), takes }; }
        else if (t[0] === "state") { const st = { play: t[2], frames: [] }; while (i < lines.length && /^\s+\d/.test(lines[i])) { const f = strip(lines[i++]).trim().split(/\s+/); st.frames.push({ ms: +f[0], ops: f.slice(1) }); } out.states[t[1]] = st; }
      }
      return out;
    }
    function colours(sp, el) {
      const probe = document.createElement("i"); probe.style.display = "none"; el.appendChild(probe);
      const read = (css) => { probe.style.color = ""; probe.style.color = css; return getComputedStyle(probe).color; };
      const out = {};
      for (const [ch, p] of Object.entries(sp.palette)) {
        if (p.token === "none") continue;
        out[ch] = read(p.mix == null ? `var(${p.token})` : `color-mix(in srgb, var(${p.token}) ${p.mix}%, var(${p.over}))`);
      }
      out.__outline = read(`var(${sp.outline || "--c-ground"})`);
      out.__text = read("rgb(var(--rgb-text))");
      probe.remove();
      return out;
    }
    function compose(sp, frame, lead) {
      const W = sp.w, H = sp.h;
      let rows = sp.template.slice();
      const v = sp.variants.lead;
      if (lead && v) rows = rows.map((r, y) => { const pr = v.rows[y - v.y]; if (!pr) return r; const a = r.split(""); for (let x = 0; x < pr.length; x++) if (pr[x] !== ".") a[v.x + x] = pr[x]; return a.join(""); });
      const off = {}; for (const L of [...sp.layers, "tool"]) off[L] = [0, 0];
      const hidden = new Set(), stamps = [];
      let dim = 1, ghost = false;
      const ops = frame ? frame.ops : [];
      for (let j = 0; j < ops.length; j++) {
        const o = ops[j];
        if (sp.stamps[o]) { stamps.push(o); sp.stamps[o].takes.forEach((L) => hidden.add(L)); }
        else if (o === "bob") { const n = +ops[++j]; sp.bob.forEach((L) => (off[L][1] += n)); }
        else if (o === "shift") { const L = ops[++j]; const dx = +ops[++j], dy = +ops[++j]; if (off[L]) { off[L][0] += dx; off[L][1] += dy; } }
        else if (o === "sit") { hidden.add("body"); sp.bob.forEach((L) => (off[L][1] += sp.sit)); }
        else if (o === "hide") hidden.add(ops[++j]);
        else if (o === "dim") dim = +ops[++j] / 100;
        else if (o === "ghost") ghost = true;
      }
      const g = Array.from({ length: H }, () => new Array(W).fill("."));
      const put = (x, y, ch) => { if (x >= 0 && y >= 0 && x < W && y < H) g[y][x] = ch; };
      for (const L of sp.layers) {
        if (L === "tool" || hidden.has(L)) continue;
        const [dx, dy] = off[L];
        for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const ch = rows[y][x]; if (ch === ".") continue; if (LAYER[sp.layermap[y][x]] === L) put(x + dx, y + dy, ch); }
      }
      for (const name of stamps) { const st = sp.stamps[name], [dx, dy] = off.tool; st.rows.forEach((r, y) => [...r].forEach((ch, x) => { if (ch !== ".") put(st.x + x + dx, st.y + y + dy, ch); })); }
      return { g, dim, ghost };
    }
    function paint(h, c) {
      const sp = h.sp;
      const dpr = Math.max(1, Math.round(window.devicePixelRatio || 1)), px = h.scale * dpr;
      const ctx = h.cv.getContext("2d"); ctx.clearRect(0, 0, h.cv.width, h.cv.height);
      const W = sp.w, H = sp.h, g = c.g;
      const filled = (x, y) => x >= 0 && y >= 0 && x < W && y < H && g[y][x] !== ".";
      const edge = (x, y) => !filled(x, y) && (filled(x - 1, y) || filled(x + 1, y) || filled(x, y - 1) || filled(x, y + 1));
      // No report: a still outline, never filled in, but strong enough to read as a gnome on a dark tile.
      if (c.ghost) { ctx.fillStyle = h.col.__text; ctx.globalAlpha = 0.8; for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (edge(x, y)) ctx.fillRect(x * px, y * px, px, px); return; }
      ctx.globalAlpha = c.dim;
      ctx.fillStyle = h.col.__outline;
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (edge(x, y)) ctx.fillRect(x * px, y * px, px, px);
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const ch = g[y][x]; if (ch === "." || !h.col[ch]) continue; ctx.fillStyle = h.col[ch]; ctx.fillRect(x * px, y * px, px, px); }
      // Tinted (the cabinet's glass): every filled cell in one colour, the state's.
      if (h.tint) { ctx.globalCompositeOperation = "source-atop"; ctx.globalAlpha = 0.85; ctx.fillStyle = h.col.__tint; ctx.fillRect(0, 0, h.cv.width, h.cv.height); ctx.globalCompositeOperation = "source-over"; ctx.globalAlpha = 1; }
    }
    function draw(h, frame) {
      if (!h.sp) return;
      if (!h.colOk) { if (!h.cv.isConnected) { h.pending = frame; requestAnimationFrame(() => { if (h.cv.isConnected) draw(h, h.pending); }); return; } h.col = colours(h.sp, h.cv.parentElement); if (h.tint) h.col.__tint = getComputedStyle(h.cv.parentElement).getPropertyValue(h.tint).trim() || h.col.__text; h.colOk = true; }
      if (!gnomes.on) { h.cv.getContext("2d").clearRect(0, 0, h.cv.width, h.cv.height); return; }
      paint(h, compose(h.sp, frame, h.lead));
    }
    // The canvas takes the file's size once it is read, and never changes after.
    function size(h) {
      const sp = h.sp, dpr = Math.max(1, Math.round(window.devicePixelRatio || 1));
      h.cv.width = sp.w * h.scale * dpr; h.cv.height = sp.h * h.scale * dpr;
      h.cv.style.width = sp.w * h.scale + "px"; h.cv.style.height = sp.h * h.scale + "px";
    }
    function mount(el, state, lead, file, scale = 1, tint = null) {
      const cv = document.createElement("canvas"); cv.className = "px-gnome"; cv.setAttribute("aria-hidden", "true");
      el.appendChild(cv);
      const f = load(file);
      const h = { cv, scale, lead, timer: 0, state, i: 0, sp: f.sp, tint };
      if (h.sp) { size(h); set(h, state); } else f.waiting.push(h);
      return h;
    }
    function set(h, state, then) {
      clearTimeout(h.timer); h.state = state; h.i = 0;
      if (!h.sp) return;
      const st = h.sp.states[state] || { play: "once", frames: [{ ms: 1, ops: [] }] };
      if (RM.matches) return draw(h, st.play === "loop" ? st.frames[0] : st.frames[st.frames.length - 1]);
      const step = () => {
        draw(h, st.frames[h.i]);
        const last = h.i === st.frames.length - 1;
        if (last && st.play !== "loop") { if (then) h.timer = setTimeout(then, Math.max(400, st.frames[h.i].ms)); return; }
        h.timer = setTimeout(() => { h.i = last ? 0 : h.i + 1; step(); }, st.frames[h.i].ms);
      };
      step();
    }
    // Something crosses between two rows ABOVE the layout (the hand-off paper); nothing on the page moves.
    function fly(fromEl, toEl, stamp, file, scale = 1, ms = 520) {
      const sp = ready(file);
      if (!sp || RM.matches || !gnomes.on || !fromEl || !toEl || !sp.stamps[stamp]) return;
      const g = sp.stamps[stamp].rows, col = colours(sp, document.body);
      const cv = document.createElement("canvas"), dpr = Math.max(1, Math.round(devicePixelRatio || 1)), px = scale * dpr;
      cv.width = g[0].length * px; cv.height = g.length * px;
      Object.assign(cv.style, { position: "fixed", left: 0, top: 0, width: g[0].length * scale + "px", height: g.length * scale + "px", pointerEvents: "none", zIndex: 50 });
      const ctx = cv.getContext("2d");
      g.forEach((r, y) => [...r].forEach((ch, x) => { if (ch !== "." && col[ch]) { ctx.fillStyle = col[ch]; ctx.fillRect(x * px, y * px, px, px); } }));
      document.body.appendChild(cv);
      const a = fromEl.getBoundingClientRect(), b = toEl.getBoundingClientRect();
      const p0 = [Math.round(a.left + a.width / 2), Math.round(a.top + a.height / 2)], p1 = [Math.round(b.left + b.width / 2), Math.round(b.top + b.height / 2)];
      cv.animate([{ transform: `translate(${p0[0]}px,${p0[1]}px)` }, { transform: `translate(${p1[0]}px,${p1[1]}px)` }], { duration: ms, easing: "steps(8, end)" }).finished.then(() => cv.remove(), () => cv.remove());
    }
    const all = new Set();
    return { load, ready, mount: (el, st, lead, file, scale, tint) => { const h = mount(el, st, lead, file, scale, tint); all.add(h); return h; }, set, fly, forget: (h) => { clearTimeout(h.timer); all.delete(h); }, redraw: () => { for (const h of all) set(h, h.state); } };
  })();
  // ---------- the Agents view: one agent tile each (pass 8) ----------
  // A tile is the agent's gnome standing on the tile's ledge (the tile's art is as tall as the gnome
  // file says, plus 8 px), its name, sign and age, vendor and model, and the state in words where it
  // needs them. Opened from the top of the list; a tile press opens that agent.
  const TILE_SPRITE = "gnome-tile.txt", SCREEN_SPRITE = "gnome-screen.txt";
  function drawTiles() {
    const tilesEl = $("tiles");
    tilesEl.hidden = !showTiles; $("pane").hidden = showTiles;
    if (!showTiles || !state) return;
    if (!tilesEl.firstChild) { const top = h("div", "agview-top"); top.append(h("h2", "", "Agents"), h("span", "grow"), btn("Back to " + (state.agents.find((x) => x.key === shownKey()) || { name: "the agent" }).name, "qui", () => { showTiles = false; draw(); })); tilesEl.append(top, h("div", "grid")); }
    const grid = tilesEl.querySelector(".grid");
    const keep = new Set(state.agents.map((a) => a.key));
    for (const [k, t] of tileEls) if (!keep.has(k)) { t.el.remove(); sprite.forget(t.sprite); tileEls.delete(k); }
    state.agents.forEach((a, i) => {
      let t = tileEls.get(a.key);
      if (!t) {
        const el = h("button", "gtile"); el.type = "button";
        el.addEventListener("click", () => { showTiles = false; choose(a.key); });
        const art = h("span", "art"), g = h("span", "g"); art.append(g);
        const sp = sprite.ready(TILE_SPRITE);
        t = { el, art, g, body: h("span", "body"), sprite: sprite.mount(g, spriteState(a), a.lead, TILE_SPRITE), spState: spriteState(a), spLead: a.lead, sig: "" };
        el.append(art, t.body);
        tileEls.set(a.key, t);
      }
      const sp = sprite.ready(TILE_SPRITE);
      if (sp) t.art.style.height = sp.h + 8 + "px";
      const s = stateOf(a);
      const sig = JSON.stringify([a.name, a.lead, s, a.vendor, a.model, a.words, a.needs, short(since(a.reported_at != null ? a.reported_at : a.text_changed_at))]);
      if (sig !== t.sig) {
        t.sig = sig;
        t.el.className = "gtile st-" + s; // prefixed: "need" and "work" are other things' classes
        const who = h("span", "who"); who.append(ico(progOf(a), a.lead), h("span", "nm", a.name), h("span", "grow"), h("span", "age", short(since(a.reported_at != null ? a.reported_at : a.text_changed_at))), sign(s));
        const parts = [who, h("span", "vend" + (a.model ? "" : " nr"), modelLine(a))];
        if (["need", "stop", "exit", "unknown", "start"].includes(s)) parts.push(h("span", "word " + s, s === "need" ? "Needs you" + (a.needs ? ": " + a.needs : "") : WORD[s]));
        t.body.replaceChildren(...parts);
        t.el.title = a.label + ": " + (a.words || WORD[s]);
      }
      // Its gnome follows its report, and only its report.
      const want = spriteState(a);
      if (t.spLead !== a.lead) { t.spLead = a.lead; t.sprite.lead = a.lead; sprite.set(t.sprite, t.spState); }
      if (want !== t.spState && !t.passing) { t.spState = want; sprite.set(t.sprite, want); }
      if (grid.children[i] !== t.el) grid.insertBefore(t.el, grid.children[i] || null);
    });
  }

  // The scene follows the real agents: its screen, and the switch on a process that has just started.
  const runningSeen = new Map();
  let runningSeeded = false;
  function sceneTend() {
    if (!$("start").hidden) scene.drawScreen();
  }

  // The hand-off pass: a card the person has just approved (it waits its ten seconds, held). The
  // sender's gnome passes the paper, it crosses above the page, and the receiver's gnome takes it;
  // then each goes back to what its own report says. Cards held when the page opened do not play.
  const passSeen = new Map();
  let passSeeded = false;
  function handoffPass() {
    for (const c of state.handoffs ? state.handoffs.cards : []) {
      const was = passSeen.get(c.id); passSeen.set(c.id, c.state);
      if (!passSeeded || c.state !== "held" || was === "held") continue;
      const from = state.agents.find((x) => c.from && (x.label === c.from || x.name === c.from || c.from.startsWith(x.name + " (")));
      const to = state.agents.find((x) => x.label === c.to_label || x.name === c.to);
      const fe = from && tileEls.get(from.key), te = to && tileEls.get(to.key);
      const back = (e, a) => () => { e.passing = false; e.spState = spriteState(a); sprite.set(e.sprite, e.spState); };
      if (fe) { fe.passing = true; sprite.set(fe.sprite, "handoff-give", back(fe, from)); }
      if (te) setTimeout(() => { te.passing = true; sprite.set(te.sprite, "handoff-take", back(te, to)); }, 520);
      if (fe && te) sprite.fly(fe.g, te.g, "paper", TILE_SPRITE);
    }
    passSeeded = true;
  }
  // The sprite state for an agent: from its report, or what Lillignode saw. Never a guess.
  function spriteState(a) {
    if (!a.running) {
      if (a.state === "exited") return a.exited_clean === false ? "exited" : "stopped";
      if (a.state === "not-started") return "exited";
      return "stopped";
    }
    return { starting: "starting", working: "working", "needs-you": "needs", done: "done", idle: "idle", error: "exited", "usage-limit": "exited" }[a.state] || "unknown";
  }

  // ---------- the Gnomes switch ----------
  // One style of gnome: the pixel gnome on each agent's row. The switch empties every gnome
  // without moving anything; reduced motion keeps each one still (the sprite reads it).
  const gnomes = (() => {
    let on = (() => { try { return localStorage.getItem("lillignode.gnomes") !== "off"; } catch { return true; } })();
    const RM = matchMedia("(prefers-reduced-motion: reduce)");
    const api = {};
    Object.defineProperty(api, "on", { get: () => on });
    Object.defineProperty(api, "reduced", { get: () => RM.matches });
    api.set = (v) => { on = v; try { localStorage.setItem("lillignode.gnomes", v ? "on" : "off"); } catch {} sprite.redraw(); };
    return api;
  })();

  // ---------- phone tabs ----------
  const phone = matchMedia("(max-width: 767px)");
  function tabWith(el, words, n) { el.replaceChildren(h("span", "", words)); if (n) { const c = h("span", "n"); c.append(svg(SIGN.need), h("b", "", String(n))); el.append(c); } }
  function drawTabs() {
    $("tabs").hidden = !phone.matches;
    tabWith($("tab-agents"), "Crew", agentsNeeding());
    tabWith($("tab-board"), "Board", decideCards());
  }
  $("tab-agents").addEventListener("click", () => { document.body.classList.remove("view-agent", "view-board"); $("tab-agents").classList.add("on"); $("tab-board").classList.remove("on"); });
  $("tab-board").addEventListener("click", () => { document.body.classList.remove("view-agent"); document.body.classList.add("view-board"); $("tab-board").classList.add("on"); $("tab-agents").classList.remove("on"); });

  // ---------- drawing ----------
  function say() {
    const waiting = state ? state.agents.filter((a) => a.running && a.needs_you).map((a) => a.label) : [];
    const words = (lostAt !== null ? "Lost contact with Lillignode. " : "") + (waiting.length ? "Needs you: " + waiting.join(", ") + "." : "");
    if ($("announce").textContent !== words) $("announce").textContent = words;
  }
  function draw() { drawHeader(); drawSide(); drawConversation(); drawTiles(); drawBoard(); drawTabs(); say(); }

  listen();
  setInterval(draw, 1000);
  setInterval(readBoard, 2000);
  readBoard();
  // With no agents yet, the page opens on "Make it yours."
  let opened = false;
  const firstLook = setInterval(() => {
    if (!state) return;
    clearInterval(firstLook);
    if (!opened && state.agents.length === 0) { opened = true; openStart(); }
  }, 200);
})();
