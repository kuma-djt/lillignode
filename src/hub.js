"use strict";
// The agent hub: it reads the state Lillignode publishes and draws it. What an agent
// wrote goes on the page as text, never as markup. A figure not reported says Unknown;
// a sentence that explains opens from the "?" of its section, over the page.
(() => {
  const $ = (id) => document.getElementById(id);
  const h = (tag, cls, words) => { const e = document.createElement(tag); if (cls) e.className = cls; if (words != null) e.textContent = words; return e; };
  const svg = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; };
  const { SIGN, WORD, PROG, HAT, MARK, progOf, progOfName, stateOf, useKinds, kindOf, modelWord, keep, flow, signedOut, signIn, signInEvery, newlyIn } = window.LG_SIGNS;
  const CHEV = '<svg class="chev" viewBox="0 0 10 10" fill="none" aria-hidden="true"><path d="M3.5 2 6.5 5 3.5 8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const CLOCK = '<svg viewBox="0 0 12 12" fill="none" aria-hidden="true"><circle cx="6" cy="6" r="4.6" stroke="currentColor" stroke-width="1.2"/><path d="M6 3.4V6l1.8 1.2" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>';

  // A report older than this is drawn faded, with Ask again.
  const OLD_MS = 15 * 60 * 1000;

  let state = null, teams = null, heardAt = Date.now();
  let find = "", scope = null, tab = null;
  // The address keeps the tab picked and the seat shown, so a reload and Back return to them.
  const fromAddress = () => { const q = new URLSearchParams(location.search); scope = Number(q.get("seat")) || null; tab = q.get("tab"); };
  fromAddress();
  const shut = new Set(JSON.parse(localStorage.getItem("hub-shut") || "[]"));
  const more = new Set();
  let noteOpen = null; // the one "?" note open, by its id
  let under = null; // { key, what: "pick" | "ask" | "setup" }
  const files = new Map(); // seat key → the files it reads, as the about answer lists them
  const fileText = new Map(); // "key/i" → the text of one, once read
  const chosen = new Map(); // seat key → model chosen in its open choice

  function sign(s) { const e = h("span", "sg" + (s === "work" ? " work" : s === "start" ? " start" : "")); e.title = WORD[s]; e.append(svg(SIGN[s])); return e; }
  function ico(prog, lead) { const e = h("span", "ico"); e.append(svg(PROG[prog])); if (lead) e.append(svg(HAT(10))); return e; }
  // A "?" and, while it is open, its note: over the page just under the "?", so nothing on the page moves.
  // The "?" is kept across a redraw, not replaced, so the click that opened it is still inside its "?" when
  // it reaches the page (which closes a note on any click outside one) and its keyboard stays on it.
  function qmark(id, label, words) {
    const w = h("span", "qwrap"), q = h("button", "qmark", "?"); q.type = "button"; q.keep = "q"; w.keep = "q:" + id; w.flow = { enter: true, gone: true };
    q.setAttribute("aria-label", label); q.setAttribute("aria-expanded", String(noteOpen === id));
    q.addEventListener("click", () => { noteOpen = noteOpen === id ? null : id; draw(); });
    w.append(q);
    if (noteOpen === id) { const n = h("p", "help note", words); n.keep = "note"; n.setAttribute("role", "note"); w.append(n); }
    return w;
  }
  function btn(words, cls, act, title) { const b = h("button", "btn " + cls, words); b.type = "button"; if (title) b.title = title; b.addEventListener("click", act); return b; }
  const now = () => (state ? state.taken_at + (Date.now() - heardAt) : Date.now());
  function short(ms) { const s = Math.max(0, Math.floor(ms / 1000)); return s < 45 ? "now" : s < 3600 ? Math.round(s / 60) + "m" : s < 86400 ? Math.floor(s / 3600) + "h " + Math.round((s % 3600) / 60) + "m" : Math.round(s / 86400) + "d"; }
  const clock = (ms) => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const when = (ms) => (Math.abs(ms - now()) < 20 * 3600 * 1000 ? clock(ms) : new Date(ms).toLocaleDateString([], { weekday: "short" }) + " " + clock(ms));
  function said(words) { const s = $("said"); s.textContent = words; clearTimeout(said.t); said.t = setTimeout(() => { if (s.textContent === words) s.textContent = ""; }, 9000); }

  // ---------- plans ----------
  const planOf = (a) => state.hub && state.hub.plans.find((p) => p.kind_name === a.kind_name);
  const isOld = (p) => p && p.known && now() - p.as_of > OLD_MS;
  const tightest = (p) => Math.min(...p.windows.map((w) => w.left_percent));
  function mini(p, wide) {
    const e = h("span", "mini" + (wide ? " w" : ""));
    if (!p || !p.known || !p.windows.length) { e.classList.add("unk"); e.title = (p ? p.kind_name : "Its plan") + ": Unknown, not reported"; return e; }
    if (isOld(p)) e.classList.add("old");
    const i = h("i"); i.style.width = (100 - tightest(p)) + "%"; e.append(i);
    e.title = p.kind_name + ": " + Math.round(tightest(p)) + "% left, as of " + clock(p.as_of);
    return e;
  }
  // Unknown, with why and what to do written beside it, never only in a tooltip.
  function unknownWord(why) {
    const e = h("span", "unkw");
    e.append(h("span", "qq", "?"), document.createTextNode("Unknown"));
    if (why) e.append(h("span", "why", why));
    return e;
  }
  function ago(p) { const e = h("span", "ago" + (isOld(p) ? " old" : "")); e.append(svg(CLOCK), document.createTextNode(short(now() - p.as_of))); e.title = "As of " + clock(p.as_of); return e; }
  // How long a window is, from the name its program gives it; null when the name says no length.
  function spanOf(name) {
    const n = String(name).toLowerCase(), num = parseFloat(n) || 1;
    if (/hour/.test(n)) return num * 3600e3;
    if (/min/.test(n)) return num * 60e3;
    if (/day/.test(n)) return num * 86400e3;
    if (/week/.test(n)) return num * 7 * 86400e3;
    if (/month/.test(n)) return num * 30 * 86400e3;
    return null;
  }
  function winRow(w) {
    const r = h("div", "win"); r.append(h("span", "", w.name));
    const tr = h("span", "tr"), i = h("i"); i.style.width = w.used_percent + "%"; tr.append(i);
    const span = spanOf(w.name);
    if (span && w.resets_at && w.resets_at > now()) {
      const pace = Math.max(0, Math.min(100, (1 - (w.resets_at - now()) / span) * 100));
      if (w.used_percent > pace) { const b = h("b"); b.style.left = pace + "%"; b.style.width = (w.used_percent - pace) + "%"; tr.append(b); }
      const u = h("u"); u.style.left = pace + "%"; tr.append(u);
      tr.title = Math.round(pace) + "% of the window gone, " + Math.round(w.used_percent) + "% used";
    }
    const v = h("span", "v"); v.append(h("b", "", Math.round(w.left_percent) + "%"), document.createTextNode(" left"));
    if (w.resets_at) { const rs = w.resets_at < now() ? "reset passed" : "resets " + when(w.resets_at); v.append(h("span", "rs", " · " + rs.replace(/^resets /, ""))); r.title = w.name + ": " + rs; }
    r.append(tr, v); return r;
  }
  // The plan's name: from its own report of use, or before that from what the agent says of its sign-in.
  const planName = (p) => (p.known && p.tier) || ((teams && teams.agents || []).find((t) => t.name === p.kind_name) || {}).plan || "";
  function planHead(p) {
    const head = h("div", "uh"); head.append(planIco(p), h("b", "", p.kind_name));
    if (planName(p)) head.append(document.createTextNode(planName(p)));
    if (p.known) {
      const asof = h("span", "ago" + (isOld(p) ? " old" : "")); asof.append(svg(CLOCK), document.createTextNode("as of " + clock(p.as_of) + " · " + short(now() - p.as_of))); asof.title = "Read from " + p.read_from; head.append(asof);
      if (isOld(p)) { const re = h("button", "refresh", "Ask again"); re.type = "button"; re.addEventListener("click", () => askAgain(p)); head.append(re); }
    } else if (state.hub && state.hub.read_at) {
      // A plan with no report Lillignode can read still says when Lillignode last looked for one.
      const look = h("span", "ago looked"); look.append(svg(CLOCK), document.createTextNode("looked " + clock(state.hub.read_at))); look.title = "When Lillignode last looked for " + p.kind_name + "'s plan"; head.append(look);
    }
    return head;
  }
  function planBlock(p) {
    const b = h("div", "ub" + (isOld(p) ? " old" : "")); b.append(planHead(p));
    if (!p.known) { const r = h("div", "win"); r.append(h("span", "", "plan"), h("span", "tr unk"), unknownWord(p.why)); b.append(r); return b; }
    for (const w of p.windows) b.append(winRow(w));
    return b;
  }
  const planIco = (p) => ico(progOfName(p.kind_name));
  // Read again: the plan's own report may not have changed, and the page says which.
  function askAgain(p) {
    const was = p.as_of;
    said("Reading " + p.kind_name + "'s report again.");
    read(true).then(() => {
      const q = state.hub && state.hub.plans.find((x) => x.kind_name === p.kind_name);
      if (!q || !q.known) said(p.kind_name + "'s plan is now Unknown." + (q && q.why ? " " + q.why : ""));
      else if (q.as_of === was) said("Still as of " + clock(was) + ": " + p.kind_name + " has written no newer report. It writes one as it works.");
      else said("Read again: as of " + clock(q.as_of) + ".");
    });
  }

  // ---------- sending ----------
  function sendTo(a, fields, doing, cannot) {
    if (!state.typing) { said("This page cannot type to your agents, so it cannot " + cannot + ". Nothing was sent. Lillignode's settings turn this on."); return Promise.resolve(null); }
    said(doing);
    return fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
      body: JSON.stringify(Object.assign({ token: state.typing, run: state.run, agent: a.key, text: "", agreed: false }, fields)) })
      .then((r) => (r.ok ? r.json() : r.text().then((words) => ({ outcome: "refused", words }))))
      .then((heard) => { said(heard.words || "Sent."); read(); return heard; })
      .catch(() => said("No answer from Lillignode, so it is not known whether this reached " + a.name + ". Look at its pane before trying again."));
  }

  // ---------- sections ----------
  function section(id, title, n, src, body, extra) {
    // Opened or closed, its body fades in or out where it is; the sections under it slide (see the columns).
    const s = h("section", "sec"); s.dataset.section = id; s.keep = id; s.flow = { enter: true, gone: true };
    const head = h("div", "sh"), tg = h("button", "tg"); tg.type = "button"; head.keep = "head";
    const open = find ? true : !shut.has(id);
    tg.setAttribute("aria-expanded", String(open));
    tg.append(svg(CHEV), h("span", "ti", title)); if (n != null && n !== "") tg.append(h("span", "n", String(n)));
    if (src) tg.append(h("span", "src", src));
    tg.addEventListener("click", () => { if (shut.has(id)) shut.delete(id); else shut.add(id); localStorage.setItem("hub-shut", JSON.stringify([...shut])); draw(); });
    head.append(tg);
    for (const e of (extra && extra.acts) || []) head.append(e);
    if (extra && extra.help) head.append(qmark(id, "About " + title, extra.help));
    s.append(head);
    if (open) { const b = h("div", "sb"); b.keep = "body"; b.append(...[].concat(body())); s.append(b); }
    return s;
  }

  // ---------- a tab per agent ----------
  // One equal tab for each program here, in the order its first seat was added, or as the person moved them.
  let order = [], drag = null, dropped = false;
  const tabName = (kind) => (kind === "program" ? "Other programs" : kind);
  function tabKinds() {
    const here = [...new Set(state.agents.map((a) => a.kind_name))];
    return [...order.filter((k) => here.includes(k)), ...here.filter((k) => !order.includes(k))];
  }
  // The tab shown: the open thing's own, else the seat's, else the one picked.
  function tabShown() {
    const kinds = tabKinds(), of = (key) => (state.agents.find((a) => a.key === key) || {}).kind_name;
    return (opened && of(opened.agent)) || (scope && of(scope)) || (kinds.includes(tab) ? tab : kinds[0]);
  }
  const seatsIn = (kind) => state.agents.filter((a) => a.kind_name === kind);
  function tabPart(kind, on) {
    const seats = seatsIn(kind), p = planOf(seats[0]), t = h("button", "tab"); t.type = "button"; t.keep = "tab:" + kind; t.dataset.kind = kind;
    t.setAttribute("role", "tab"); t.setAttribute("aria-selected", String(on)); t.setAttribute("aria-controls", "shown"); t.tabIndex = on ? 0 : -1;
    t.setAttribute("aria-keyshortcuts", "Shift+ArrowLeft Shift+ArrowRight"); t.title = "Drag to move it, or press Shift+Left or Shift+Right";
    const who = h("span", "t1"), signs = h("span", "sct"), left = h("span", "t2");
    // A seat that needs the person is never among those left out.
    const states = seats.map((a) => (a.needs_you ? "need" : stateOf(a))).sort((a, b) => (b === "need") - (a === "need"));
    signs.append(...states.slice(0, 5).map(sign), document.createTextNode(seats.length + (seats.length === 1 ? " seat" : " seats")));
    who.append(h("b", "", tabName(kind)), signs); left.append(mini(p, true));
    if (p && p.known && p.windows.length) {
      const w = p.windows.find((x) => x.left_percent === tightest(p)), v = h("span"); v.append(h("b", "", Math.round(w.left_percent) + "%"), document.createTextNode(" left"));
      left.append(v, h("span", "rs", !w.resets_at ? "reset not reported" : w.resets_at < now() ? "reset passed" : "resets " + when(w.resets_at)));
      if (isOld(p)) left.append(ago(p));
    } else left.append(h("span", "", p && planName(p) ? planName(p) + " plan, use not reported yet" : "Plan: Unknown"));
    const icon = h("span", "ki"); icon.append(ico(progOfName(kind))); t.append(icon, who, left); return t;
  }
  function pickTab(kind, focus) {
    tab = kind; scope = null; under = null; opened = null; pushedOpen = false; mode = "read"; asking = null;
    const u = new URL(location.href); u.searchParams.set("tab", kind); u.searchParams.delete("seat"); u.searchParams.delete("open");
    history.replaceState(null, "", u); draw(); if (focus) focusTab(kind);
  }
  // The tab shown stays shown, whatever a seat, an open thing or the order said of it before.
  function keepTab() { tab = tabShown(); if (!tab) return; const u = new URL(location.href); u.searchParams.set("tab", tab); history.replaceState(null, "", u); }
  const tabEls = () => [...$("tabs").children];
  function focusTab(kind) { const t = tabEls().find((x) => x.dataset.kind === kind); if (t) t.focus(); }
  function moveTab(kind, to) {
    const kinds = tabKinds(), from = kinds.indexOf(kind);
    if (to < 0 || to >= kinds.length || to === from) { draw(); return; }
    keepTab(); kinds.splice(to, 0, kinds.splice(from, 1)[0]);
    order = [...kinds, ...order.filter((k) => !kinds.includes(k))]; draw();
    said(tabName(kind) + " moved to place " + (to + 1) + " of " + kinds.length + ".");
    const notKept = (why) => said("The tabs are moved on this page only. " + why);
    if (!state.typing) { notKept("This page cannot change anything kept; Lillignode's settings turn this on (\"page_can_type\")."); return; }
    fetch("tabs", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ token: state.typing, order }) })
      .then((r) => (r.ok ? null : r.text().then(notKept))).catch(() => notKept("Lillignode did not answer."));
  }
  function readTabs() { return fetch("tabs", { cache: "no-store" }).then((r) => r.json()).then((got) => { if (!drag) { order = got.order; draw(); } }).catch(() => {}); }
  // Dragging: the tab follows the pointer and the others make room. A finger holds it first, so a swipe still scrolls.
  function lift() {
    const all = tabEls(); drag.all = all; drag.slots = all.map((t) => t.getBoundingClientRect()); drag.from = drag.to = all.indexOf(drag.el); drag.on = true;
    drag.el.setPointerCapture(drag.id); drag.el.classList.add("lifted"); $("tabs").classList.add("moving");
  }
  function dragTo(x, y) {
    const { slots, from } = drag, mid = (r) => [r.left + r.width / 2, r.top + r.height / 2], [cx, cy] = mid(slots[from]);
    const far = slots.map((r) => { const [a, b] = mid(r); return Math.hypot(a - cx - x, b - cy - y); });
    const to = drag.to = far.indexOf(Math.min(...far));
    drag.all.forEach((t, i) => {
      const at = i > from && i <= to ? i - 1 : i < from && i >= to ? i + 1 : i;
      t.style.transform = i === from ? `translate(${x}px, ${y}px)` : `translate(${slots[at].left - slots[i].left}px, ${slots[at].top - slots[i].top}px)`;
    });
  }
  function drop(keepIt) {
    if (!drag) return; const d = drag; drag = null; clearTimeout(d.hold); if (!d.on) return;
    d.all.forEach((t) => { t.style.transform = ""; }); d.el.classList.remove("lifted"); $("tabs").classList.remove("moving");
    dropped = true;
    moveTab(d.el.dataset.kind, keepIt ? d.to : d.from);
  }

  // ---------- seats ----------
  const missing = (a) => a.state === "not-started" && teams && teams.agents && teams.agents.some((t) => t.name === a.kind_name && t.found === false);
  // What a seat offers comes from its kind's row in Lillignode's table, and from nothing else.
  const canChoose = (a) => kindOf(a).model.at_start;
  const live = (a) => (a.running ? kindOf(a).model.live : null);
  // The model a seat runs, by one of its kind's short names: "claude-opus-5-5" is opus.
  // A program that lists its own models: by its id or the name it shows ("GPT-6-Luna" is gpt-6-luna).
  function sameModel(a, runs, asked) { if (!runs) return false; const r = String(runs).replace(/\[1m\]$/, "").toLowerCase(), k = kindOf(a); return r === asked || r === String(k.model.shown?.[asked] || "").toLowerCase() || r.startsWith((k.command || "") + "-" + asked + "-"); }
  function seatMatches(a) { return !find || [a.name, a.kind_name, a.model, a.model_name, a.folder_shown].join(" ").toLowerCase().includes(find); }
  function seatRow(a) {
    const st = stateOf(a), row = h("div", "seat"); row.dataset.agent = a.key; row.keep = "seat:" + a.key;
    if (scope === a.key) row.classList.add("on");
    if (st === "exit" || st === "stop") row.classList.add("exited");
    if (a.needs_you) row.classList.add("needs");
    const who = h("div", "who"); who.keep = "who";
    if (missing(a)) {
      row.className = "seat missing";
      const g = h("span", "ghost"); g.append(svg(PROG[progOf(a)])); who.append(g, h("span", "nm", a.name), h("span", "kd", a.kind_name + " · not on this machine"));
      const act = h("div", "act"); act.append(btn("Set up", "sec tiny", () => toggleUnder(a, "setup")));
      row.append(who, act); return row;
    }
    const pickme = h("button", "pickme"); pickme.type = "button"; pickme.title = "Show " + a.name + "'s own things";
    pickme.append(sign(a.needs_you ? "need" : st), ico(progOf(a), a.lead), h("span", "nm", a.name));
    pickme.addEventListener("click", () => setScope(scope === a.key ? null : a.key));
    who.append(pickme);
    // Every card says its state in a word beside its sign.
    who.append(h("span", "wd", WORD[a.needs_you ? "need" : st]));
    // What it waits for, in its own words: a question read on its screen.
    if (a.needs_you && a.question && a.question.text) who.append(h("span", "waits", a.question.text));
    // A question Lillignode read on its screen, whether or not the agent reported that it waits.
    if (kindOf(a).questions && (a.needs_you || a.question)) who.append(btn("Answer", "sec tiny", () => toggleUnder(a, "ask")));
    const mdl = h("div", "mdlc"), name = a.model_name || a.model; mdl.keep = "model";
    const chip = h(canChoose(a) ? "button" : "span", "mchip" + (name ? "" : " unk") + (under && under.key === a.key && under.what === "pick" ? " on" : ""));
    chip.append(h("span", "m", modelWord(a, false) || "model not read"));
    if (a.next_model) chip.append(h("span", "nx", a.next_model + " next start"));
    if (canChoose(a)) { chip.type = "button"; chip.append(svg(CHEV)); chip.setAttribute("aria-expanded", String(!!(under && under.key === a.key && under.what === "pick"))); chip.title = "Choose its model"; chip.addEventListener("click", () => toggleUnder(a, "pick")); }
    else chip.title = name ? "Its model, as it reported it" : "Its model was not read";
    mdl.append(chip);
    // Why it was not read, and where to see it: in place, not only in a tooltip.
    if (!name && a.model_why) mdl.append(h("span", "why", a.model_why));
    const lft = h("div", "lft"), p = planOf(a); lft.keep = "left";
    if (p && p.known && p.windows.length) { const v = h("span"); v.append(h("b", "", Math.round(tightest(p)) + "%"), document.createTextNode(" left")); lft.append(mini(p, true), v, ago(p)); }
    else lft.append(mini(p, true), unknownWord(p && p.why));
    const mrow = h("div", "mrow"); mrow.keep = "mrow"; mrow.append(mdl, lft);
    row.append(who, mrow);
    const k = teams && (teams.agents || []).find((t) => t.name === a.kind_name);
    // Its own screen is on the page, not here.
    if (signedOut(k)) row.append(h("p", "out", a.kind_name + " is not signed in."), signIn(k, { token: teams.signing_in, tiny: true, redraw: draw, changed: readTeams, own: () => { location.href = "./#seat=" + a.key; } }));
    return row;
  }
  function toggleUnder(a, what) { under = under && under.key === a.key && under.what === what ? null : { key: a.key, what }; draw(); }
  function underPart(a) {
    const box = h("div", "under"); box.dataset.under = under.what; box.keep = "under:" + a.key + ":" + under.what;
    if (under.what === "setup") {
      const t = teams.agents.find((x) => x.name === a.kind_name);
      box.append(h("div", "quote", a.kind_name + " is not on this machine."));
      if (t && t.install) {
        box.append(h("div", "line", t.install));
        const acts = h("div", "acts");
        acts.append(btn("Copy", "sec tiny", () => navigator.clipboard.writeText(t.install).then(() => said("Copied. Run it in a terminal of your own, then start " + a.name + " again.")).catch(() => said("It could not be copied here. Select the line and copy it."))));
        const go = h("a", "btn pri tiny", "Set up " + a.kind_name); go.href = "./#setup=" + encodeURIComponent(a.kind_name); go.title = "Opens its Set up on the page: the install line in a window you can watch, and a check."; acts.append(go);
        if (t.docs) { const d = h("a", "btn qui tiny", "Its instructions"); d.href = t.docs; d.target = "_blank"; d.rel = "noopener"; acts.append(d); }
        box.append(acts);
      }
      return box;
    }
    if (under.what === "ask") return askPart(a, box);
    // The model choice: its plan, then each model, then the two ways to switch.
    const p = planOf(a);
    if (p) { const pl = h("div", "plan"); pl.append(planBlock(p)); box.append(pl); }
    const runs = a.model_name || a.model;
    let pick;
    const k = kindOf(a), names = k.model.names || [], shown = (m) => k.model.shown?.[m] || m;
    if (names.length) {
      const now = names.find((m) => sameModel(a, a.next_model || a.model, m));
      pick = chosen.get(a.key) || now || names[0];
      // The same radio rows for every agent. A long list (Grok Build's is fifty and more) scrolls in its own
      // box, with the one it runs or starts on next first, so it is in view.
      const list = h("div", "opts"); list.keep = "opts"; list.setAttribute("role", "radiogroup"); list.setAttribute("aria-label", "Model for " + a.name);
      for (const m of now && names.length > 12 ? [now, ...names.filter((m) => m !== now)] : names) {
        const o = h("button", "opt"); o.type = "button"; o.setAttribute("role", "radio"); o.setAttribute("aria-checked", String(m === pick));
        const dd = h("span", "d"); if (sameModel(a, a.model, m)) dd.append(h("b", "", "now"));
        o.append(h("span", "r"), h("span", "n", shown(m)), dd);
        o.addEventListener("click", () => { chosen.set(a.key, m); draw(); });
        list.append(o);
      }
      box.append(list);
    } else {
      // No list was read: the name is typed. It starts empty, not as the name the agent shows, which its
      // program may not take ("GPT-6.3-Astra" is not a model Codex takes; "gpt-6.3-astra" is).
      const f = h("label", "typed"), inp = h("input"); inp.dataset.focus = "model-" + a.key; inp.setAttribute("aria-label", "Model for " + a.name);
      inp.value = chosen.has(a.key) ? chosen.get(a.key) : a.next_model || "";
      inp.placeholder = "a model's name, as its own /model lists it"; inp.spellcheck = false;
      inp.addEventListener("input", () => chosen.set(a.key, inp.value.trim()));
      f.append(inp); box.append(f); pick = inp.value.trim();
    }
    // Redrawn for another choice, so its buttons send the one now chosen.
    const acts = h("div", "acts"); acts.dataset.for = pick;
    const chosenNow = () => (names.length ? pick : (chosen.get(a.key) ?? pick));
    // The same two buttons on every seat. Switch now types the model's command where the agent takes one while it
    // runs; elsewhere Lillignode starts it again on the model, continuing its conversation where its program can.
    acts.append(btn("Switch now", "pri", () => {
      const m = chosenNow(); if (!m) { said("Type a model's name first. Nothing was changed."); return; }
      const cmd = live(a);
      if (cmd) { under = { key: a.key, what: "ask" }; sendTo(a, { text: cmd + " " + m }, "Typing " + cmd + " " + m + " into " + a.name + "'s screen.", "switch its model"); }
      else sendTo(a, { switch_model: m }, "Starting " + a.name + " again on " + m + ".", "start it again on another model").then(() => { under = null; chosen.delete(a.key); draw(); });
    }));
    acts.append(btn("At its next start", "sec", () => {
      const m = chosenNow(); if (!m) { said("Type a model's name first. Nothing was changed."); return; }
      sendTo(a, { next_model: m }, "Keeping " + m + " for " + a.name + "'s next start.", "keep a model for its next start").then(() => { under = null; chosen.delete(a.key); draw(); });
    }));
    acts.append(h("span", "grow"), qmark("switch-" + a.key, "How Switch now works for " + a.name, switchHelp(a)), btn("Cancel", "qui", () => { under = null; chosen.delete(a.key); draw(); }));
    box.append(acts);
    if (runs == null && !names.length) box.append(h("p", "help", modelWord(a) || "Its model was not read."));
    return box;
  }
  // How Switch now works for this seat's kind, said behind its "?".
  function switchHelp(a) {
    const k = kindOf(a), cmd = k.model.live;
    const now = cmd
      ? "Switch now types " + cmd + " and the model into " + a.name + "'s screen while it runs; its conversation carries on." + (k.name === "Claude Code" ? " Claude Code also keeps that model as its own default for new conversations." : "")
      : k.name + " takes no model while it runs, so Switch now stops it and starts it again on the model" + (k.model.resumes ? ", continuing its conversation." : ". It cannot be asked to continue a conversation, so it begins a new one.");
    return now + " At its next start is kept by Lillignode and passed when it starts again. No agent's settings are written.";
  }

  // Its question, while it asks one. Its own buttons are its own: Lillignode chooses nothing in them.
  function askPart(a, box) {
    const q = a.question;
    if (!q) { box.append(h("div", "quote", a.name + " asks nothing now.")); return box; }
    const quote = h("div", "quote", q.text || "");
    if (q.context && q.context.length) quote.append(h("span", "ctx", [].concat(q.context).join("\n")));
    box.append(quote);
    const acts = h("div", "acts"), choices = (q.choices || []);
    if (q.certain && choices.length && choices.every((c) => c.typed)) {
      for (const c of choices) {
        const b = btn(c.label, "sec tiny", () => sendTo(a, { answer: c.key, check: q.check }, "Choosing \"" + c.label + "\" for " + a.name + ".", "answer"));
        // Its name, and under it what it does, as two parts: never run together.
        if (c.detail) { b.textContent = ""; b.classList.add("described"); b.append(h("span", "on", c.label), h("span", "od", c.detail)); }
        b.dataset.choice = c.key; b.dataset.check = q.check; acts.append(b);
      }
    } else {
      for (const c of choices) acts.append(h("span", "ownbtn", "[" + c.label + "]"));
      const go = h("a", "btn sec tiny", "Answer in its pane"); go.href = "./"; acts.append(go);
    }
    box.append(acts); return box;
  }
  function setScope(key) {
    keepTab(); scope = key; const u = new URL(location.href);
    if (key) u.searchParams.set("seat", key); else u.searchParams.delete("seat");
    history.replaceState(null, "", u); draw();
  }

  // ---------- usage ----------
  function usageBody() {
    // A strip: the plans side by side, then the tokens.
    const hub = state.hub, strip = h("div", "ustrip" + (hub.plans.length > 1 ? "" : " one")); strip.keep = "strip";
    if (!hub.plans.length) strip.append(h("p", "none", "No plan to read yet."));
    for (const p of hub.plans) strip.append(planBlock(p));
    // Each project's agents and the tokens each ran, as its own program counts them: never added up across programs.
    const tok = h("div", "tokens"); tok.keep = "tokens"; tok.append(h("div", "sub", "Tokens, per project"));
    for (const p of hub.projects) {
      const head = h("div", "tf", p.folder); head.title = p.folder; tok.append(head);
      for (const x of p.agents) {
        const a = state.agents.find((y) => y.key === x.agent), r = h("div", "trow");
        const v = h("span", "v");
        if (x.tokens == null) v.append(unknownWord(x.name + ": " + (x.why || "not reported")));
        else { v.append(h("b", "", x.tokens.toLocaleString()), document.createTextNode(" tokens")); if (x.read_from) v.title = "Read from " + x.read_from; }
        if (x.dollars != null) v.append(h("span", "usd", " · $" + x.dollars.toFixed(2)));
        r.append(a ? ico(progOf(a), a.lead) : ico(progOfName(x.kind_name)), h("span", "nm", x.name), v);
        tok.append(r);
      }
    }
    if (!hub.projects.length) tok.append(h("span", "tf", "No project yet."));
    strip.append(tok);
    return strip;
  }

  // ---------- what a seat has ----------
  const itemMatches = (i, words) => !words || (i.name + " " + i.whose + " " + i.what + " " + (i.tag || "")).toLowerCase().includes(words);
  // The program's own command for a section ("/plugins"), where it has one.
  const commandOf = (a, id) => ((kindOf(a).inventory || []).find((x) => x.id === id) || {}).command;
  // Where a thing lives, on every row: in this project, or in a folder every project uses.
  function tagChip(tag) { const t = h("span", "tag" + (tag === "Everywhere" ? " ev" : ""), tag); t.title = tag === "This project" ? "In this project's folder" : "In a folder every project uses"; return t; }
  // A skill's switch. It opens the card that says what would change; nothing is changed by pressing it.
  function onOff(i, press) {
    const b = h("button", "sw"); b.type = "button"; b.dataset.id = "sw:" + i.id; b.setAttribute("role", "switch"); b.setAttribute("aria-checked", String(!i.off)); b.setAttribute("aria-label", i.name);
    b.title = "Turn " + i.name + (i.off ? " on" : " off") + ": shows the change first"; b.append(h("i")); b.addEventListener("click", press); return b;
  }
  // A section's state, each in its own words: can't read, none found, has none of its own, waits for trust.
  function stateLine(kind, head, words) { const p = h("div", "st " + kind); p.dataset.state = kind; p.append(h("b", "", head)); if (words) p.append(document.createTextNode(" " + words)); return p; }
  // What was read of these seats, a section at a time: the columns and a section's card are drawn from it.
  function sectionsOf(seats) {
    const invs = state.hub.inventories.filter((x) => seats.some((a) => a.key === x.agent));
    const ids = []; for (const inv of invs) for (const s of inv.sections) if (!ids.some((x) => x.id === s.id)) ids.push({ id: s.id, title: s.title });
    return ids.map(({ id, title }) => {
      const parts = invs.map((inv) => ({ agent: state.agents.find((a) => a.key === inv.agent), s: inv.sections.find((x) => x.id === id) })).filter((x) => x.s);
      const known = parts.filter((x) => !x.s.problem), unknown = parts.length - known.length;
      // A note per kind, said even beside what is read: what its program has none of, and what it keeps unread.
      const ownless = known.filter((x) => x.s.none_of_its_own), unread = known.filter((x) => x.s.kept_unread);
      // A thing two seats both have is one row.
      const things = new Map();
      for (const { agent: a, s } of known) for (const i of s.items) {
        const k = i.id || [i.name, i.whose, i.what, i.tag === "Everywhere" ? "" : a.folder_shown].join("\n"), t = things.get(k);
        if (t) t.who.push(a); else things.set(k, { i, who: [a] });
      }
      const src = [...new Set(parts.map((x) => x.s.read_from).filter(Boolean))].join(" · ");
      const help = (src ? "Read from " + src + ". " : "") + "Reading changes nothing."
        + (unknown ? " " + parts.filter((x) => x.s.problem).map((x) => (x.agent ? x.agent.name + ": " : "") + x.s.problem).join(" ") : "");
      return { id, title, parts, known, unknown, ownless, unread, things: [...things.values()], seats: invs.length, src, help };
    });
  }
  // A section's rows, then its state in words. `finding` is whether Find leaves some of its things out.
  function listOf(sec, shown, finding, moreOf) {
    const { known, unknown, ownless, unread, things } = sec, out = [];
    for (const { i, who } of shown) {
      const a = who[0];
      // A skill opens in the pane beside the list; the rest are read here.
      const on = opened && opened.id === i.id;
      const r = h(i.id ? "button" : "div", "it" + (i.id ? " opens" : "") + (on ? " on" : ""));
      if (i.id) { r.type = "button"; r.dataset.id = "sk:" + a.key + ":" + i.id; r.title = "Open " + i.name; r.setAttribute("aria-pressed", String(!!on)); r.addEventListener("click", () => openSkill(a.key, i.id)); }
      r.append(h("span", "nm", i.name));
      const w = h("span", "w"); if (who.length < sec.seats) w.append(h("span", "who", who.map((x) => x.name).join(", ")));
      if (i.waits_for_trust) { const t = h("span", "tag trust", "Waits for trust"); t.title = "On disk; its program runs it only once you say so there"; w.append(t); }
      if (i.tag) w.append(tagChip(i.tag));
      if (i.off) { r.classList.add("off"); w.prepend(h("span", "offw", "Off")); }
      r.append(w);
      if (i.what) r.append(h("span", "d", i.what));
      if (!i.id) { out.push(r); continue; }
      const row = h("div", "itr"); row.keep = "row:" + a.key + ":" + i.id; row.append(r, onOff(i, () => openSkill(a.key, i.id, "switch"))); out.push(row);
    }
    if (moreOf) out.push(moreOf);
    const waiting = things.filter(({ i }) => i.waits_for_trust).length;
    if (waiting) out.push(stateLine("trust", "Waits for trust:", waiting + (waiting === 1 ? " is" : " are") + " on disk, and " + (waiting === 1 ? "its" : "their") + " program runs " + (waiting === 1 ? "it" : "them") + " only once you say so in that program."));
    // One kind, so one reason for every seat here.
    if (ownless.length) out.push(stateLine("ownless", "Has none of its own.", ownless[0].s.none_of_its_own));
    if (unread.length) { const r = h("div", "st cant"); r.dataset.state = "cant"; r.append(h("b", "", "Can't read all of them."), unknownWord(unread[0].s.kept_unread)); out.push(r); }
    // One state for what is not listed: a seat that cannot be read leaves "none found" untrue.
    if (!unknown && !unread.length && !finding && known.length > ownless.length && !things.length) out.push(stateLine("none", "None found.", ""));
    if (unknown) { const r = h("div", "st cant"); r.dataset.state = "cant"; r.append(h("b", "", "Can't read."), unknownWord(sec.help)); out.push(r); }
    return out;
  }
  function inventoryParts(kind) {
    const seats = seatsIn(kind).filter((a) => !scope || a.key === scope), one = seats.length === 1 && seats[0], secs = sectionsOf(seats);
    if (!secs.length) return [h("p", "none", "Nothing read for " + (one ? one.name : "these seats") + " yet.")];
    // A section Find hides is null, not left out, so the others keep their places.
    return secs.map((sec) => {
      const { id, title, parts, unknown, ownless, unread, src } = sec;
      const shown = sec.things.filter(({ i }) => itemMatches(i, find)), total = sec.things.length;
      if (find && !shown.length) return null;
      const n = find ? shown.length + " of " + total : unknown && !total ? "?" : ownless.length === parts.length && !total ? "none" : total + (unknown || unread.length ? "+?" : "");
      const cmd = one && commandOf(one, id), acts = [];
      if (cmd) { const b = h("button", "cmd", cmd); b.type = "button"; b.dataset.id = "cmd:" + id; b.dataset.for = one.key; b.title = "Shows all of " + one.name + "'s " + title.toLowerCase() + " here"; b.setAttribute("aria-haspopup", "dialog"); b.addEventListener("click", () => openCard(one.key, id)); acts.push(b); }
      if (id === "skills" && kindOf(seats[0]).makes_skills) {
        const b = btn("+", "sec tiny", () => openSkill(seats[0].key, "new"), "Make a new skill for " + tabName(kind)); b.dataset.id = "sk:" + seats[0].key + ":new"; b.setAttribute("aria-label", "New skill"); acts.push(b);
      }
      const cap = more.has(id) || find ? shown.length : 6;
      return section("inv-" + id, title, n, src, () => {
        const m = h("button", "more"); m.type = "button"; m.append(svg(CHEV), document.createTextNode((shown.length - cap) + " more")); m.addEventListener("click", () => { more.add(id); draw(); });
        return listOf(sec, shown.slice(0, cap), !!find, shown.length > cap ? m : null);
      }, { acts, help: sec.help + (cmd ? " " + cmd + " shows the whole list, and opens its own screen from there." : "") });
    }).concat(one && teams && teams.about ? [filesPart(one)] : []);
  }
  // ---------- a section's card ----------
  // What a section's button opens: all of one seat's list, over the page, with its own Find. The
  // program's own screen for it is the second way, from inside the card.
  const cardEl = $("card"), behind = [document.querySelector(".hdr"), document.querySelector(".hub")];
  let card = null; // { agent, id, find, said, sending }
  function openCard(agent, id) {
    card = { agent, id, find: "", said: "", sending: false };
    // Drawn from nothing: what the last card left has its words in Find, and its command on the button.
    cardEl.replaceChildren(); drawCard(); cardEl.hidden = false; for (const e of behind) e.inert = true;
    (cardEl.querySelector("input") || cardEl.querySelector(".sheet")).focus({ preventScroll: true });
  }
  function closeCard() {
    if (!card) return;
    const id = card.id; card = null; cardEl.hidden = true; for (const e of behind) e.inert = false;
    const from = document.querySelector('[data-id="cmd:' + id + '"]'); if (from) from.focus({ preventScroll: true });
  }
  // Its own command is typed into its pane, and the page opens on that pane.
  function ownScreen(a, cmd) {
    const mine = card; mine.sending = true; drawCard();
    sendTo(a, { text: cmd }, "Typing " + cmd + " into " + a.name + "'s pane.", "type " + cmd).then((heard) => {
      if (heard && heard.outcome === "sent") { location.href = "./#seat=" + a.key; return; }
      if (card === mine) { card.sending = false; card.said = $("said").textContent; drawCard(); }
    });
  }
  function drawCard() {
    if (!card) return;
    const a = state.agents.find((x) => x.key === card.agent), sec = a && sectionsOf([a]).find((x) => x.id === card.id);
    if (!sec) { closeCard(); said("That list closed: its agent is no longer here."); return; }
    const words = card.find.trim().toLowerCase(), shown = sec.things.filter(({ i }) => itemMatches(i, words)), total = sec.things.length;
    const sheet = h("div", "sheet"); sheet.keep = "sheet"; sheet.tabIndex = -1;
    const top = h("div", "top"), name = h("h2", "", sec.title), x = h("button", "x", "×"); top.keep = "top"; name.id = "card-name";
    x.type = "button"; x.title = "Close"; x.setAttribute("aria-label", "Close " + sec.title); x.addEventListener("click", closeCard);
    top.append(ico(progOf(a), a.lead), name, h("span", "of", a.name), x); sheet.append(top);
    if (total) {
      const row = h("div", "field"), q = h("input"); row.keep = "find"; q.keep = "q"; q.type = "search"; q.value = card.find; q.placeholder = "Find in " + sec.title.toLowerCase(); q.setAttribute("aria-label", q.placeholder); q.autocomplete = "off";
      q.addEventListener("input", () => { card.find = q.value; drawCard(); });
      row.append(q, h("span", "n", words ? shown.length + " of " + total : String(total))); sheet.append(row);
    }
    const list = h("div", "clist"); list.keep = "list"; list.append(...listOf(sec, shown, !!words, null));
    if (words && !shown.length) list.prepend(h("p", "none", "Nothing here matches \u201c" + card.find.trim() + "\u201d."));
    sheet.append(list);
    const cmd = commandOf(a, sec.id);
    if (cmd) {
      const own = h("div", "own"); own.keep = "own";
      const cannot = !a.running ? a.name + " is not running, so it has no screen to open." : !state.typing ? "This page cannot type to your agents, so it cannot open it. Lillignode's settings turn this on." : "";
      const b = btn("Open in its own screen", "sec", () => ownScreen(a, cmd)); b.disabled = !!cannot || card.sending;
      // One element through every redraw, so a screen reader hears its words change.
      const why = h("span", "why", card.said || cannot || "Types " + cmd + " into " + a.name + "'s pane and goes there."); why.keep = "why"; why.setAttribute("role", "status");
      own.append(b, why); sheet.append(own);
    }
    keep(cardEl, [sheet]);
  }
  // The files it reads, each readable here as text: what About showed, read only.
  function filesPart(a) {
    if (!files.has(a.key)) { files.set(a.key, null); fetch("about?agent=" + a.key, { cache: "no-store" }).then((r) => (r.ok ? r.json() : r.text().then((t) => ({ problem: t })))).then((x) => { files.set(a.key, x); draw(); }).catch(() => { files.set(a.key, { problem: "Lillignode did not answer." }); draw(); }); }
    const x = files.get(a.key), list = (x && x.files) || [];
    const shown = list.map((f, i) => ({ f, i })).filter(({ f }) => !find || (f.path + " " + f.whose + " " + f.group).toLowerCase().includes(find));
    if (find && !shown.length) return null;
    return section("files", "Files it reads", x ? (x.problem && !list.length ? "?" : shown.length) : "", "", () => {
      if (!x) return [h("p", "none", "Reading.")];
      if (!list.length) return [x.problem ? unknownWord(x.problem) : h("p", "none", "None found.")];
      const out = [];
      for (const { f, i } of shown) {
        const r = h("div", "it"), k = a.key + "/" + i, b = h("button", "more", fileText.has(k) ? "Close" : "Read"); b.type = "button";
        b.addEventListener("click", () => {
          if (fileText.has(k)) { fileText.delete(k); draw(); return; }
          fileText.set(k, "Reading."); draw();
          fetch("about?agent=" + a.key + "&file=" + i + "&check=" + f.check, { cache: "no-store" }).then((r) => (r.ok ? r.json() : r.text().then((t) => ({ problem: t }))))
            .then((t) => { fileText.set(k, t.problem ? t.problem : t.text + (t.cut ? "\n\n[Only the first 256 KB is shown.]" : "")); draw(); })
            .catch(() => { fileText.set(k, "Lillignode did not answer."); draw(); });
        });
        r.append(h("span", "nm mono", f.path), b, h("span", "d", f.group + " · " + f.whose)); out.push(r);
        if (fileText.has(k)) out.push(h("pre", "filetext", fileText.get(k)));
      }
      return out;
    }, { help: "The instruction, memory and skill files it reads, each readable here as text. Read only." });
  }

  // ---------- the header ----------
  // ---------- a skill, open beside the list ----------
  // What is open lives in the address (?open=<seat>.<id>, or .new for one being made), so the phone's Back closes it.
  const openedFrom = (q) => { const m = /^(\d+)\.([0-9a-f]{16}|new)$/.exec(new URLSearchParams(q).get("open") || ""); return m ? { agent: Number(m[1]), id: m[2] } : null; };
  let opened = openedFrom(location.search), toPane = !!opened; // opened from the address: shown once it is drawn
  let mode = "read"; // "read" | "edit" | "review" | "copy" | "switch"
  let asking = null; // a copy that asks first: { to, plan, name_as }
  let pane = null; // { agent, id, got } — got is the open answer, or null while it is read
  const receipts = []; // what was done here, newest first, each with its Undo
  // What is typed in a skill stays through every redraw, and through a reload of the page.
  const drafts = new Map(JSON.parse(sessionStorage.getItem("skill-drafts") || "[]"));
  const keepDrafts = () => sessionStorage.setItem("skill-drafts", JSON.stringify([...drafts]));
  let pushedOpen = false; // this page put the open skill in the address, so Back takes it out
  const openKey = () => opened.agent + "." + opened.id;

  // On a phone the open thing is the whole page: the head and the tabs go, and Back returns to the same place in the list.
  let listAt = null;
  function backToList(was) {
    if (!was || opened) return;
    // A skill opened from the card may be past the rows shown here: then the section's own button.
    const row = document.querySelector('.hub [data-id="sk:' + was.agent + ":" + was.id + '"]') || document.querySelector('.hub [data-id="cmd:skills"]'); if (row) row.focus({ preventScroll: true });
    if (listAt != null && matchMedia("(max-width:767px)").matches) scrollTo(0, listAt);
    listAt = null;
  }

  // A skill turned off or on goes by another id where its folder moved. The hub's list says so a few seconds later.
  // Kept through a reload, which can come before that.
  const flips = JSON.parse(sessionStorage.getItem("skill-flips") || "[]");
  function flipped() {
    for (const f of [...flips]) {
      if (state.hub.read_at > f.at + 6000) { flips.splice(flips.indexOf(f), 1); continue; }
      for (const inv of state.hub.inventories) for (const s of inv.sections) for (const i of s.items) if (i.id && i.id === f.from) { i.id = f.id; i.off = f.off; }
    }
  }
  function flip(from, id, off) {
    flips.push({ from, id, off, at: state.hub.read_at }); sessionStorage.setItem("skill-flips", JSON.stringify(flips)); flipped(); files.clear();
    if (!opened || opened.id !== from) return;
    const was = openKey(); opened.id = id; mode = "read";
    if (drafts.has(was) && id !== from) { drafts.set(openKey(), drafts.get(was)); drafts.delete(was); keepDrafts(); }
    const u = new URL(location.href); u.searchParams.set("open", openKey()); history.replaceState(null, "", u);
  }

  function openSkill(agent, id, how) {
    closeCard();
    const was = opened; if (!was) listAt = scrollY; opened = { agent, id }; mode = how || "read"; asking = null; if (pane) pane.plan = null;
    const u = new URL(location.href); u.searchParams.set("open", openKey());
    if (was) history.replaceState(null, "", u); else { history.pushState(null, "", u); pushedOpen = true; }
    draw();
    const r = document.querySelector(".pane"); if (r) { (r.querySelector(".fresh input") || r).focus({ preventScroll: true }); $("right").scrollIntoView({ block: "start" }); }
  }
  function closeSkill() {
    if (pushedOpen) { pushedOpen = false; history.back(); return; }
    const was = opened; keepTab(); opened = null; mode = "read"; asking = null;
    const u = new URL(location.href); u.searchParams.delete("open"); history.replaceState(null, "", u); draw(); backToList(was);
  }

  function skillCall(ask) {
    if (!state.typing) return Promise.resolve({ problem: "This page cannot change files, so nothing was changed. Lillignode's settings turn this on (\"page_can_type\")." });
    return fetch("skill", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify(Object.assign({ token: state.typing, agent: opened.agent }, ask)) })
      .then((r) => (r.ok ? r.json() : r.text().then((t) => ({ problem: t }))))
      .catch(() => ({ problem: "Lillignode did not answer, so nothing is known to have changed. Open the skill again to see its text." }));
  }
  function readPane(force) {
    if (!force && pane && pane.agent === opened.agent && pane.id === opened.id) return;
    const want = { agent: opened.agent, id: opened.id };
    pane = { agent: want.agent, id: want.id, got: null, targets: null };
    if (want.id === "new") return;
    fetch("skill?agent=" + want.agent + "&id=" + want.id, { cache: "no-store" })
      .then((r) => (r.ok ? r.json() : r.text().then((t) => ({ problem: t }))))
      .catch(() => ({ problem: "Lillignode did not answer." }))
      .then((got) => { if (pane && pane.agent === want.agent && pane.id === want.id) { pane.got = got; draw(); } });
  }

  // The lines that changed, as a line diff: each line is " ", "-" or "+".
  function lineDiff(a, b) {
    const both = a.endsWith("\n") && b.endsWith("\n"), x = (both ? a.slice(0, -1) : a).split("\n"), y = (both ? b.slice(0, -1) : b).split("\n");
    let s = 0; while (s < x.length && s < y.length && x[s] === y[s]) s++;
    let ex = x.length, ey = y.length; while (ex > s && ey > s && x[ex - 1] === y[ey - 1]) { ex--; ey--; }
    const X = x.slice(s, ex), Y = y.slice(s, ey), out = [];
    for (let i = Math.max(0, s - 2); i < s; i++) out.push([" ", x[i], i + 1]);
    if (X.length * Y.length > 250000) { X.forEach((l, i) => out.push(["-", l, s + i + 1])); Y.forEach((l) => out.push(["+", l])); }
    else {
      const L = Array.from({ length: X.length + 1 }, () => new Uint32Array(Y.length + 1));
      for (let i = X.length - 1; i >= 0; i--) for (let j = Y.length - 1; j >= 0; j--) L[i][j] = X[i] === Y[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
      let i = 0, j = 0;
      while (i < X.length || j < Y.length) {
        if (i < X.length && j < Y.length && X[i] === Y[j]) { out.push([" ", X[i], s + i + 1]); i++; j++; }
        else if (j < Y.length && (i >= X.length || L[i][j + 1] >= L[i + 1][j])) { out.push(["+", Y[j]]); j++; }
        else { out.push(["-", X[i], s + i + 1]); i++; }
      }
    }
    for (let i = ex; i < Math.min(x.length, ex + 2); i++) out.push([" ", x[i], i + 1]);
    return out;
  }
  function counted(d) { const m = d.filter((l) => l[0] === "-").length, p = d.filter((l) => l[0] === "+").length; return [p && p + (p === 1 ? " line added" : " lines added"), m && m + (m === 1 ? " line taken out" : " lines taken out")].filter(Boolean).join(", "); }

  function receiptRow(r) {
    const row = h("div", "rcpt" + (r.undone ? " undone" : "")); row.dataset.receipt = r.receipt;
    row.append(h("span", "", r.words));
    if (r.problem) row.append(h("span", "bad", r.problem));
    else if (!r.undone) row.append(btn("Undo", "qui tiny", () => {
      skillCall({ do: "undo", receipt: r.receipt }).then((x) => {
        if (x.problem) { r.problem = x.problem; said(x.problem); } else {
          r.undone = true; r.words = "Undone: " + r.words; said("Undone. " + x.path + " is as it was.");
          if (r.made && opened && opened.id === r.made) { closeSkill(); read(); return; } // there is nothing left to show
          if (r.flip) flip(r.flip.id, x.id || r.flip.id, !r.flip.off);
        }
        readPane(true); read();
      });
    }, "Puts it back as it was, if no one has changed it since"));
    return row;
  }

  // The lines a change takes out and puts in, each with its sign.
  function diffPart(lines) {
    const diff = h("pre", "diff");
    for (const [s, l, n] of lines) { const r = h("span", "dl " + (s === "+" ? "add" : s === "-" ? "del" : "same")); r.append(h("i", "", n ? String(n) : ""), h("b", "", s === " " ? " " : s), document.createTextNode(l)); diff.append(r); }
    return diff;
  }
  function factsPart(list) { const facts = h("ul", "facts"); list.forEach((s) => facts.append(h("li", "", s))); return facts; }

  // The card for turning it off or on: the file, the change, when it reaches the agent, and what else it touches.
  function switchPart(got) {
    const on = got.off, word = "Turn " + (on ? "on " : "off ") + got.name, done = () => { mode = "read"; pane.plan = null; draw(); };
    if (!pane.plan) { pane.plan = "reading"; skillCall({ do: "switch_plan", id: opened.id, on }).then((x) => { pane.plan = x; draw(); }); }
    const p = pane.plan, card = h("div", "card"); card.setAttribute("role", "group"); card.setAttribute("aria-label", word);
    if (p === "reading") { card.append(h("p", "none", "Reading.")); return card; }
    if (p.problem) { card.append(h("p", "st cant", p.problem), btn("Close", "qui", done)); return card; }
    const title = h("h3", "", word); title.append(tagChip(p.tag)); card.append(title);
    if (p.lines) card.append(h("p", "csub", p.path), diffPart(p.lines));
    else { const m = h("dl", "moved"); m.append(h("dt", "", "From"), h("dd", "", p.from), h("dt", "", "To"), h("dd", "", p.to)); card.append(h("p", "csub", "Its folder is moved. Nothing in it changes."), m); }
    const acts = h("div", "pacts"), go = btn(on ? "Turn on" : "Turn off", "pri", () => {
      const { agent, id } = opened;
      skillCall({ do: "switch", id, on, was: p.was || "" }).then((x) => {
        if (x.problem) { said(x.problem); pane.plan = null; draw(); return; }
        receipts.unshift({ agent, receipt: x.receipt, words: "Turned " + (on ? "on " : "off ") + x.name + ". When: " + x.when, flip: { id: x.id, off: !on } });
        said(x.name + " is turned " + (on ? "on." : "off.") + " Undo puts it back."); flip(id, x.id, !on); readPane(true); draw(); read();
      });
    });
    acts.append(go, btn("Cancel", "qui", done));
    card.append(factsPart(["When: " + p.when, ...p.notes, p.lines ? "Undo: takes this one change back, while no one has changed the file since. The file itself is not kept, since it can hold keys." : "Undo: moves the folder back."]), acts);
    return card;
  }

  // A new skill: its name, what it says and where it goes, then the card with the whole file.
  const fresh = JSON.parse(sessionStorage.getItem("skill-new") || "{}"); // what is typed, for each kind
  const keepFresh = () => sessionStorage.setItem("skill-new", JSON.stringify(fresh));
  function field(label, e, typed, key) {
    const l = h("label", "field"); l.keep = "f:" + key; e.keep = key; e.dataset.focus = "new-" + key; e.spellcheck = false; e.autocomplete = "off"; e.value = typed[key] || "";
    e.addEventListener("input", () => { typed[key] = e.value; keepFresh(); pane.why = null; }); l.append(h("span", "", label), e); return l;
  }
  function newPart(a) {
    const kind = a.kind_name, typed = fresh[kind] || (fresh[kind] = {}), box = h("div", "fresh"); box.keep = "fresh";
    const folders = new Map(); for (const s of seatsIn(kind)) if (!folders.has(s.folder_shown)) folders.set(s.folder_shown, s.key);
    const wheres = [...folders].map(([folder, agent]) => ({ key: folder, words: folders.size > 1 ? folder : "This project", agent, everywhere: false }));
    wheres.push({ key: "everywhere", words: "Everywhere", agent: a.key, everywhere: true });
    // Read when it is asked: a button kept from an earlier drawing must not keep an earlier choice.
    const to = () => wheres.find((w) => w.key === typed.where) || wheres.find((w) => w.key === a.folder_shown) || wheres[0];
    const call = (what) => skillCall({ do: what, agent: to().agent, name: (typed.name || "").trim(), says: typed.says || "", everywhere: to().everywhere });
    if (mode === "review" && pane.plan) {
      const p = pane.plan, card = h("div", "card"), title = h("h3", "", "Make " + p.name); card.setAttribute("role", "group"); card.setAttribute("aria-label", "The new skill");
      title.append(tagChip(p.tag)); card.append(title, h("p", "csub", "A new file: " + p.path), diffPart(p.text.replace(/\n$/, "").split("\n").map((l) => ["+", l])));
      const acts = h("div", "pacts");
      acts.append(btn("Make it", "pri", () => { const agent = to().agent; call("make").then((x) => {
        if (x.problem) { said(x.problem); return; }
        delete fresh[kind]; keepFresh();
        receipts.unshift({ agent, receipt: x.receipt, made: x.id, words: "Made " + x.name + ". " + kind + " reads it from its " + x.takes_effect + "." });
        said("Made. Undo takes it away."); openSkill(agent, x.id); read();
      }); }), btn("Back to editing", "qui", () => { mode = "read"; draw(); }));
      card.append(factsPart(["When: " + kind + " reads it from its " + p.takes_effect + ".", ...p.notes, "Undo: takes it away, while no one has changed it since."]), acts);
      return card;
    }
    const name = h("input"); name.type = "text"; name.maxLength = 64; name.placeholder = "check-links";
    const says = h("textarea", "pedit"); says.placeholder = "When to use it, on the first line. Then the steps.";
    const set = h("fieldset", "seg"); set.keep = "where"; set.append(h("legend", "", "Where"));
    for (const w of wheres) {
      const l = h("label"), r = h("input"); r.type = "radio"; r.name = "where"; r.checked = w === to(); r.dataset.focus = "new-where-" + w.key; l.dataset.id = "where:" + w.key + (w === to());
      r.addEventListener("change", () => { typed.where = w.key; keepFresh(); draw(); }); l.append(r, h("span", "", w.words)); set.append(l);
    }
    const acts = h("div", "pacts");
    acts.append(btn("Review it", "pri", () => call("make_plan").then((x) => { pane.why = x.problem; if (!x.problem) { pane.plan = x; mode = "review"; } else said(x.problem); draw(); })),
      btn("Cancel", "qui", () => { delete fresh[kind]; keepFresh(); closeSkill(); }, "Puts the typed text away; nothing is made"));
    box.append(field("Name", name, typed, "name"), field("What it says", says, typed, "says"), set);
    if (pane.why) box.append(h("p", "st cant", pane.why));
    box.append(acts); return box;
  }

  function closeX(what) { const x = h("button", "x", "×"); x.type = "button"; x.title = "Close"; x.setAttribute("aria-label", "Close " + what); x.addEventListener("click", closeSkill); return x; }

  function panePart() {
    readPane();
    const a = state.agents.find((x) => x.key === opened.agent), got = pane.got;
    const box = h("aside", "pane"); box.keep = "pane"; box.tabIndex = -1; box.setAttribute("aria-label", "A skill, open");
    // On a phone the pane is the whole screen: Back says where it goes.
    const back = h("button", "back", "‹ " + (a ? a.name : "Agent") + " · Skills"); back.type = "button"; back.addEventListener("click", closeSkill); box.append(back);
    if (opened.id === "new") {
      const head = h("div", "phead"); head.append(h("h2", "pname", "New skill for " + a.kind_name), closeX("the new skill"));
      box.setAttribute("aria-label", "A new skill"); box.append(head, newPart(a)); return box;
    }
    if (!got) { box.append(h("p", "none", "Reading.")); return box; }
    if (got.problem) { box.append(h("p", "st cant", got.problem)); return box; }
    const head = h("div", "phead"); head.append(h("h2", "pname", got.name), tagChip(got.tag));
    head.append(onOff({ id: opened.id, name: got.name, off: got.off }, () => { mode = mode === "switch" ? "read" : "switch"; pane.plan = null; draw(); }));
    head.append(closeX(got.name));
    box.append(head, h("div", "ppath", got.path));
    if (got.off) box.append(h("p", "note-line", "Turned off: " + (a ? a.kind_name : "its program") + " does not read it."));
    const key = openKey(), draft = drafts.has(key) ? drafts.get(key) : null;
    const whom = (a ? a.name : "This agent") + " reads the new text from its " + got.takes_effect + ".";
    if (mode === "read") {
      const acts = h("div", "pacts");
      if (got.editable) acts.append(btn(draft != null && draft !== got.text ? "Go on editing" : "Edit", "sec", () => { mode = "edit"; draw(); }));
      acts.append(btn("Copy to…", "sec", () => { mode = "copy"; asking = null; pane.targets = null; draw(); }));
      box.append(acts);
      if (!got.editable) box.append(h("p", "note-line", got.kept_by ? "It is " + got.kept_by + ": Codex puts it back as it was when it updates, so the hub does not edit it. It can be read, turned off and copied here." : "It is over " + got.most_edit_kb + " KB, more than the hub edits. It can be read and copied here."));
      const lines = got.text.replace(/\n$/, "").split("\n"), text = h("pre", "ptext");
      lines.forEach((l, i) => { const r = h("span", "ln"); r.append(h("i", "", String(i + 1)), document.createTextNode(l)); text.append(r); });
      box.append(text); if (!got.off) box.append(h("p", "effect", "A change takes effect at its " + got.takes_effect + "."));
    } else if (mode === "edit") {
      const ta = h("textarea", "pedit"); ta.dataset.focus = "skill-" + key; ta.spellcheck = false; ta.keep = "edit";
      ta.value = draft != null ? draft : got.text; ta.setAttribute("aria-label", "The text of " + got.name);
      ta.addEventListener("input", () => { drafts.set(key, ta.value); keepDrafts(); });
      const acts = h("div", "pacts");
      acts.append(btn("Review the change", "pri", () => { const t = drafts.has(key) ? drafts.get(key) : got.text; if (t === got.text) { said("Nothing has changed yet."); return; } mode = "review"; draw(); }));
      acts.append(btn("Cancel", "qui", () => { drafts.delete(key); keepDrafts(); mode = "read"; draw(); }, "Puts the typed text away; the file is not touched"));
      box.append(ta, acts);
    } else if (mode === "review") {
      const t = draft != null ? draft : got.text, d = lineDiff(got.text, t);
      const card = h("div", "card"); card.setAttribute("role", "group"); card.setAttribute("aria-label", "The change");
      card.append(h("h3", "", "Save this change to " + got.name + "?"), h("p", "csub", counted(d) + " in " + got.path));
      const facts = factsPart(["When: " + whom, "Backup first: the file as it is now is kept in Lillignode's folder before anything is written.", "Undo: puts that backup back, while no one has changed the file since."]);
      const acts = h("div", "pacts");
      acts.append(btn("Save it", "pri", () => {
        skillCall({ do: "save", id: opened.id, was: got.sum, text: t }).then((x) => {
          if (x.problem) { said(x.problem); return; }
          drafts.delete(key); keepDrafts(); mode = "read";
          receipts.unshift({ agent: opened.agent, receipt: x.receipt, words: "Saved " + x.name + ". " + whom });
          said("Saved. The old text is kept, and Undo puts it back."); readPane(true); read();
        });
      }), btn("Back to editing", "qui", () => { mode = "edit"; draw(); }));
      card.append(diffPart(d), facts, acts); box.append(card);
    } else if (mode === "copy") box.append(copyPart(got, a));
    else if (mode === "switch") box.append(switchPart(got));
    const mine = receipts.filter((r) => r.agent === opened.agent);
    if (mine.length) { const rs = h("div", "rcpts"); mine.slice(0, 5).forEach((r) => rs.append(receiptRow(r))); box.append(rs); }
    return box;
  }

  function copyPart(got, a) {
    const wrap = h("div", "copy"); wrap.keep = "copy";
    if (!pane.targets) {
      pane.targets = "reading";
      skillCall({ do: "targets", id: opened.id }).then((x) => { pane.targets = x; draw(); });
    }
    wrap.append(h("h3", "", "Copy " + got.name + " to"));
    if (pane.targets === "reading") { wrap.append(h("p", "none", "Reading.")); return wrap; }
    if (pane.targets.problem) { wrap.append(h("p", "st cant", pane.targets.problem)); return wrap; }
    const done = (x, to) => {
      if (x.problem) { said(x.problem); return; }
      if (x.asks) { asking = { to, plan: x.asks }; draw(); return; }
      asking = null; mode = "read";
      receipts.unshift({ agent: opened.agent, receipt: x.receipt, words: "Copied " + x.name + " to " + to + ": " + x.path + ". " + to + " reads it from its " + x.copied.takes_effect + "." });
      said("Copied. Undo takes the copy away."); pane.targets = null; draw(); read();
    };
    const go = (to, extra) => skillCall(Object.assign({ do: "copy", id: opened.id, to }, extra)).then((x) => done(x, to));
    for (const t of pane.targets.targets) {
      const row = h("div", "tgt"); row.dataset.kind = t.kind;
      row.append(h("b", "", t.kind));
      if (t.problem) { row.append(h("span", "bad", t.problem)); wrap.append(row); continue; }
      const p = t.plan; row.append(h("span", "w", p.path), tagChip(p.tag));
      if (p.taken) row.append(h("span", "bad", t.kind + " has a skill of this name there already; the hub does not write over it."));
      else if (!p.asks.length) row.append(btn("Copy", "sec tiny", () => go(t.kind, {}), "One press: a new file, nothing written over. Undo takes it away."));
      else row.append(btn("Copy…", "sec tiny", () => { asking = { to: t.kind, plan: p }; draw(); }));
      if (t.everywhere) row.append(btn("Everywhere…", "qui tiny", () => go(t.kind, { everywhere: true }), "Into " + t.everywhere + ", which every project uses: it asks first"));
      wrap.append(row);
    }
    if (asking) {
      const p = asking.plan, card = h("div", "card"); card.setAttribute("role", "group");
      card.append(h("h3", "", "Copy " + got.name + " to " + asking.to + "?"), h("p", "csub", "It would be written to " + p.path + "."));
      card.append(factsPart([...p.asks, asking.to + " reads it from its " + p.takes_effect + ". Undo takes the copy away."]));
      const acts = h("div", "pacts"), everywhere = p.tag === "Everywhere";
      if (p.reads_it) {
        const as = got.name + "-" + asking.to.split(" ")[0].toLowerCase();
        acts.append(btn("Leave it as it is", "sec", () => { asking = null; mode = "read"; said("Nothing was copied."); draw(); }), btn("Copy as " + as, "qui", () => go(asking.to, { name_as: as, everywhere, agreed: true })));
      } else acts.append(btn("Copy it", "pri", () => go(asking.to, { everywhere, agreed: true })), btn("Cancel", "qui", () => { asking = null; draw(); }));
      card.append(acts); wrap.append(card);
    }
    wrap.append(btn("Done", "qui", () => { mode = "read"; asking = null; draw(); }));
    return wrap;
  }

  function drawHeader() {
    const parts = [];
    for (const p of state.hub ? state.hub.plans : []) { const o = h("span", "one"); o.append(planIco(p), mini(p)); if (!p.known) o.append(h("span", "qm", "?")); parts.push(o); }
    keep($("glance"), [...parts, h("span", "lbl", "Usage")]);
    const needing = state.agents.filter((a) => a.needs_you), need = $("need");
    need.hidden = !needing.length;
    keep(need, needing.length ? [sign("need"), h("b", "num", String(needing.length))] : []);
    if (needing.length) need.title = needing.length + " need you";
  }

  // ---------- drawing ----------
  // Its things' columns: at least this wide, with this gap, up to three.
  const COL = 380, GAP = 28;
  let cols = 0;
  const colsFor = (e) => Math.max(1, Math.min(3, Math.floor((e.clientWidth + GAP) / (COL + GAP))));
  // Nothing in this tab matches Find: the tabs where something does, each one press away.
  function elsewhere(kind) {
    const has = (k) => seatsIn(k).some((a) => seatMatches(a) || state.hub.inventories.some((x) => x.agent === a.key && x.sections.some((s) => s.items.some((i) => itemMatches(i, find)))));
    const p = h("div", "acts"), others = tabKinds().filter((k) => k !== kind && has(k));
    p.append(h("span", "none", "No skill, server or hook of " + tabName(kind) + "'s matches." + (others.length ? " There is a match in:" : "")));
    for (const k of others) p.append(btn(tabName(k), "sec tiny", () => pickTab(k)));
    return p;
  }
  let shownView = null, shownKind; // what was shown last: the view, and the tab
  function draw() {
    // A tab being dragged keeps its place under the pointer: the page is drawn again when it is let go.
    if (!state || (drag && drag.on)) return;
    if (state.hub) drawCard();
    // The field being typed in keeps its place through a redraw.
    const act = document.activeElement, focusKey = act && act.dataset ? act.dataset.focus : null;
    const caret = focusKey && act.selectionStart;
    drawHeader();
    const left = $("left"), right = $("right");
    if (!state.hub) { left.replaceChildren(h("p", "none", "The hub has no readings yet.")); right.replaceChildren(); return; }
    if (scope && !state.agents.some((a) => a.key === scope)) scope = null;
    const one = scope && state.agents.find((a) => a.key === scope), chips = [];
    if (one) {
      const chip = h("span", "scope"); chip.append(ico(progOf(one), one.lead), h("span", "nm", one.name));
      const x = h("button", "", "×"); x.type = "button"; x.setAttribute("aria-label", "Show every seat's"); x.addEventListener("click", () => setScope(null)); chip.append(x); chips.push(chip);
    }
    keep($("scope"), chips);
    // Opened from the address: what it names may be gone.
    if (opened && !state.agents.some((a) => a.key === opened.agent)) opened = null;
    const kind = tabShown();
    keep($("tabs"), tabKinds().map((k) => tabPart(k, k === kind)));
    $("tabs").style.setProperty("--n", $("tabs").children.length);
    $("shown").setAttribute("aria-label", kind ? tabName(kind) : "No agents yet");
    const all = seatsIn(kind), seats = all.filter(seatMatches);
    const seatsSec = section("seats", "Seats", all.length, "", () => {
      const box = h("div", "seats" + (seats.length === 1 ? " one" : "")); box.keep = "seats";
      // Within one tab seats come, go and move; another tab's seats fade in whole with the rest of it.
      box.flow = kind === shownKind ? { enter: true, gone: true, move: true } : null;
      for (const a of seats) { box.append(seatRow(a)); if (under && under.key === a.key) box.append(underPart(a)); }
      if (!seats.length) box.append(h("p", "none", all.length ? "No seat matches." : "No agents yet."));
      return box;
    }, { help: "Each " + (kind === "program" ? "agent here" : tabName(kind) + " agent here") + ", its model, and what is left on its plan. Every seat has the same two model buttons; the \"?\" beside them says how Switch now works for that agent. Pick a seat to see its own things." });
    const useSec = section("usage", "Usage", "", "", usageBody, {
      help: "Each plan as its program reports it, with as many windows as it reports. The mark on a bar is how far through the window it is; hatching is use ahead of that pace. A report older than 15 minutes is faded: Ask again reads it again. Tokens are each agent's conversation as its own program counts them; programs count differently, so they are never added up. A cost in dollars shows only for a seat billed per use. Unknown is not reported, never zero." });
    // What sits under the seats and the sections, where it is now: when a section closes above it, it
    // waits while what closed fades out, then slides to its new place. When one opens it goes at once.
    const below = [$("right"), $("foot")].map((e) => [e, { at: e.getBoundingClientRect() }]);
    keep(left, [seatsSec]); keep($("foot"), [useSec]);
    // Its things in fixed columns, as many as fit. A section's column is its place in the list, so one opening
    // or closing never moves another.
    // A thing open: its list in one column, and the thing beside it; on a phone the thing alone.
    document.body.classList.toggle("opened", !!opened);
    cols = opened ? 1 : colsFor(right);
    const boxes = Array.from({ length: cols }, (_, i) => { const b = h("div", "mcol"); b.keep = "col" + i; b.flow = { move: true }; return b; });
    const parts = kind ? inventoryParts(kind) : [];
    parts.forEach((p, i) => { if (p) boxes[i % cols].append(p); });
    if (find && !parts.some(Boolean)) boxes[0].append(elsewhere(kind));
    right.style.gridTemplateColumns = opened ? "" : "repeat(" + cols + ", minmax(0, 1fr))"; right.style.columnGap = GAP + "px";
    right.classList.toggle("split", !!opened);
    keep(right, opened ? [...boxes, panePart()] : boxes);
    $("all").textContent = shut.size ? "Open all" : "Close all";
    // Another tab, or a thing opened or put away: what is shown fades in in place of what was.
    const view = JSON.stringify([kind, opened && [opened.agent, opened.id]]);
    if (shownView !== null && view !== shownView) for (const part of [$("shown"), $("foot")]) flow.enter(part, false, "--d-swap");
    else for (const [e, was] of below) flow.move(e, was, left.querySelector(".flow-gone") ? flow.ms("--d-leave") : 0);
    shownView = view; shownKind = kind;
    const shownPane = toPane && document.querySelector(".pane .phead"); if (shownPane) { toPane = false; $("right").scrollIntoView({ block: "start" }); }
    // An open note near the left edge is moved right until it is all on screen.
    const note = document.querySelector(".note"), nb = note && note.getBoundingClientRect();
    if (nb && nb.left < 8) note.style.right = (parseFloat(getComputedStyle(note).right) + nb.left - 8) + "px";
    // Kept fields keep the keyboard by themselves; one made anew gets it back, at the same place.
    if (focusKey && document.activeElement !== act) { const back = document.querySelector('[data-focus="' + focusKey + '"]'); if (back) { back.focus(); if (caret != null) back.setSelectionRange(caret, caret); } }
  }

  function read(again) {
    return fetch("state", { cache: "no-store" }).then((r) => r.json()).then((got) => { state = got.state; useKinds(state.kinds); heardAt = Date.now(); if (state.hub) flipped(); draw(); })
      .catch(() => { if (!state) $("left").replaceChildren(h("p", "none", "No answer from Lillignode. It may have stopped; start it again and reload this page.")); else if (again) said("No answer from Lillignode. Nothing was read again."); });
  }
  function readTeams() { return fetch("teams", { cache: "no-store" }).then((r) => r.json()).then((t) => { const was = teams; teams = t; for (const name of newlyIn(was && was.agents, t.agents)) said(name + " is signed in. One already open may need starting again to use it."); draw(); }).catch(() => {}); }
  // While an agent is not signed in, its own word on that is asked for again, sooner while its sign-in is open.
  let soughtAt = 0;
  const seekSignIn = () => { if (document.hidden || !signInEvery(teams && teams.agents)) return; soughtAt = Date.now(); readTeams(); };

  $("mark").append(svg(MARK));
  // Its things are drawn again only when the number of columns that fit changes.
  new ResizeObserver(() => { if (!opened && colsFor($("right")) !== cols) draw(); }).observe($("right"));
  // The phone's own back gesture closes an open thing, as Back does.
  window.addEventListener("popstate", () => { const was = opened; pushedOpen = false; fromAddress(); opened = openedFrom(location.search); mode = "read"; asking = null; draw(); backToList(was); });
  const tabs = $("tabs");
  tabs.addEventListener("click", (e) => { const t = e.target.closest(".tab"); if (t && !(dropped && e.detail)) pickTab(t.dataset.kind); }); // letting go of a dragged tab is not a press on it
  tabs.addEventListener("keydown", (e) => {
    const t = e.target.closest(".tab"), step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key]; if (!t || (!step && e.key !== "Home" && e.key !== "End")) return;
    const kinds = tabKinds(), at = kinds.indexOf(t.dataset.kind); e.preventDefault();
    if (e.shiftKey) { if (step) { moveTab(t.dataset.kind, at + step); focusTab(t.dataset.kind); } return; }
    pickTab(kinds[e.key === "Home" ? 0 : e.key === "End" ? kinds.length - 1 : (at + step + kinds.length) % kinds.length], true);
  });
  tabs.addEventListener("pointerdown", (e) => {
    dropped = false; const el = e.target.closest(".tab"); if (!el || e.button || drag) return;
    drag = { el, id: e.pointerId, x: e.clientX, y: e.clientY, on: false, touch: e.pointerType === "touch" };
    if (drag.touch) drag.hold = setTimeout(lift, 350);
  });
  document.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return; const x = e.clientX - drag.x, y = e.clientY - drag.y;
    if (!drag.on) { if (Math.hypot(x, y) < 6) return; if (drag.touch) { drop(false); return; } lift(); }
    dragTo(x, y);
  });
  document.addEventListener("pointerup", (e) => { if (drag && e.pointerId === drag.id) drop(true); });
  document.addEventListener("pointercancel", (e) => { if (drag && e.pointerId === drag.id) drop(false); });
  tabs.addEventListener("touchmove", (e) => { if (drag && drag.on) e.preventDefault(); }, { passive: false });
  tabs.addEventListener("contextmenu", (e) => { if (drag) e.preventDefault(); });
  $("find").addEventListener("input", (e) => { find = e.target.value.trim().toLowerCase(); draw(); });
  $("all").addEventListener("click", () => {
    const ids = [...document.querySelectorAll("section.sec")].map((s) => s.dataset.section);
    if (shut.size) shut.clear(); else ids.forEach((id) => shut.add(id));
    localStorage.setItem("hub-shut", JSON.stringify([...shut])); draw();
  });
  $("glance").addEventListener("click", () => { shut.delete("usage"); draw(); document.querySelector('[data-section="usage"]').scrollIntoView({ block: "start", behavior: "smooth" }); });
  $("need").addEventListener("click", () => { const a = state.agents.find((x) => x.needs_you); if (!a) return; pickTab(a.kind_name); shut.delete("seats"); under = { key: a.key, what: "ask" }; draw(); const r = document.querySelector('.seat[data-agent="' + a.key + '"]'); if (r) r.scrollIntoView({ block: "center" }); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && drag && drag.on) { drop(false); return; }
    if (card) { if (e.key === "Escape") closeCard(); return; }
    if (e.key === "Escape" && noteOpen) { noteOpen = null; draw(); return; }
    if (e.key === "Escape" && opened && !/TEXTAREA/.test(document.activeElement.tagName)) { if (asking) { asking = null; draw(); } else if (mode !== "read") { mode = "read"; draw(); } else closeSkill(); }
    if (e.key === "/" && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { e.preventDefault(); $("find").focus(); }
  });
  // A press anywhere but on a "?" or its note puts the note away.
  document.addEventListener("click", (e) => { if (noteOpen && !e.target.closest(".qwrap")) { noteOpen = null; draw(); } });
  // A press on the page behind closes the card; one that began inside it, such as selecting text, does not.
  let pressed = null;
  flow.over(cardEl); cardEl.addEventListener("pointerdown", (e) => { pressed = e.target; });
  cardEl.addEventListener("click", (e) => { if (e.target === cardEl && pressed === cardEl) closeCard(); });
  readTabs().then(function loop() { read().finally(() => setTimeout(loop, 3000)); });
  readTeams(); setInterval(() => { readTeams(); readTabs(); }, 30000);
  setInterval(() => { if (Date.now() - soughtAt >= signInEvery(teams && teams.agents)) seekSignIn(); }, 500); addEventListener("focus", seekSignIn);
})();
