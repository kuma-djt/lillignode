"use strict";
// The agent hub: it reads the state Lillignode publishes and draws it. What an agent
// wrote goes on the page as text, never as markup. A figure not reported says Unknown;
// a sentence that explains sits behind the "?" of its section.
(() => {
  const $ = (id) => document.getElementById(id);
  const h = (tag, cls, words) => { const e = document.createElement(tag); if (cls) e.className = cls; if (words != null) e.textContent = words; return e; };
  const svg = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; };
  const C = { orange: "#E39A55", teal: "#4FB3A5", copper: "#C17B3E" };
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
  const WORDED = ["need", "stop", "unknown", "start", "exit"];
  const PROG = {
    ring: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="4" stroke="currentColor" stroke-width="1.6"/><circle cx="6" cy="6" r="1.3" fill="currentColor"/></svg>',
    hex: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.3 10.2 3.7v4.6L6 10.7 1.8 8.3V3.7z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    prompt: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M2 3.5 5 6 2 8.5M6.5 9h4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    spark: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.5v9M1.5 6h9M2.9 2.9l6.2 6.2M9.1 2.9 2.9 9.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>',
  };
  const HAT = `<svg class="hat" width="10" height="10" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 10.2C3 7 4.6 3.6 7.4 1.6c.9-.6 2 .1 1.6 1.1L7.2 6.4 9.6 10.2z" fill="${C.copper}"/><rect x="0.6" y="9.4" width="10.8" height="2" rx="1" fill="${C.copper}"/></svg>`;
  const MARK = `<svg width="16" height="16" viewBox="0 0 18 18" fill="none" aria-hidden="true"><path d="M3 14.5 9 2.5l6 12" stroke="${C.copper}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/><path d="M2 14.5h14" stroke="${C.copper}" stroke-width="2.2" stroke-linecap="round"/></svg>`;
  const CHEV = '<svg class="chev" viewBox="0 0 10 10" fill="none" aria-hidden="true"><path d="M3.5 2 6.5 5 3.5 8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const CLOCK = '<svg viewBox="0 0 12 12" fill="none" aria-hidden="true"><circle cx="6" cy="6" r="4.6" stroke="currentColor" stroke-width="1.2"/><path d="M6 3.4V6l1.8 1.2" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>';

  // Claude Code's model names, as its own /model takes them.
  const CLAUDE_MODELS = ["fable", "opus", "sonnet", "haiku"];
  // A report older than this is drawn faded, with Ask again.
  const OLD_MS = 15 * 60 * 1000;
  // Each section's own command in its program, as its slash menu lists it: pressed, it is typed into the agent's pane.
  const CMD = { "claude-code": { servers: "/mcp", plugins: "/plugin", skills: "/skills", hooks: "/hooks" }, codex: { servers: "/mcp", plugins: "/plugins", skills: "/skills", hooks: "/hooks" } };

  let state = null, teams = null, heardAt = Date.now();
  let find = "", scope = Number(new URLSearchParams(location.search).get("seat")) || null;
  let level = localStorage.getItem("hub-level") === "glance" ? "glance" : "detail";
  const shut = new Set(JSON.parse(localStorage.getItem("hub-shut") || "[]"));
  const helpOpen = new Set(), more = new Set();
  let under = null; // { key, what: "pick" | "ask" | "setup" }
  const files = new Map(); // seat key → the files it reads, as the about answer lists them
  const fileText = new Map(); // "key/i" → the text of one, once read
  const chosen = new Map(); // seat key → model chosen in its open choice

  const progOf = (a) => (a.kind === "claude-code" ? "ring" : a.kind === "codex" ? "hex" : /grok/i.test(a.kind_name || a.name || "") ? "prompt" : "spark");
  function stateOf(a) {
    if (!a.running) return a.state === "not-started" ? "stop" : "exit";
    return { "needs-you": "need", working: "work", done: "done", idle: "idle", starting: "start", error: "stop", "usage-limit": "stop", unknown: "unknown" }[a.state] || "unknown";
  }
  function sign(s) { const e = h("span", "sg" + (s === "work" ? " work" : s === "start" ? " start" : "")); e.title = WORD[s]; e.append(svg(SIGN[s])); return e; }
  function ico(prog, lead) { const e = h("span", "ico"); e.append(svg(PROG[prog])); if (lead) e.append(svg(HAT)); return e; }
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
  function unknownWord(why) {
    const e = h(why ? "button" : "span", "unkw"); if (why) { e.type = "button"; e.title = why; e.addEventListener("click", () => said(why)); }
    e.append(h("span", "qq", "?"), document.createTextNode("Unknown")); return e;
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
  function planHead(p) {
    const head = h("div", "uh"); head.append(planIco(p), h("b", "", p.kind_name));
    if (p.known && p.tier) head.append(document.createTextNode(p.tier));
    if (p.known) {
      const asof = h("span", "ago" + (isOld(p) ? " old" : "")); asof.append(svg(CLOCK), document.createTextNode("as of " + clock(p.as_of) + " · " + short(now() - p.as_of))); asof.title = "Read from " + p.read_from; head.append(asof);
      if (isOld(p)) { const re = h("button", "refresh", "Ask again"); re.type = "button"; re.addEventListener("click", () => askAgain(p)); head.append(re); }
    }
    return head;
  }
  function planBlock(p) {
    const b = h("div", "ub" + (isOld(p) ? " old" : "")); b.append(planHead(p));
    if (!p.known) { const r = h("div", "win"); r.append(h("span", "", "plan"), h("span", "tr unk"), unknownWord(p.why)); b.append(r); return b; }
    for (const w of p.windows) b.append(winRow(w));
    return b;
  }
  // A plan's program, by its kind's name: the same shapes as a seat's.
  const planIco = (p) => ico(/claude/i.test(p.kind_name) ? "ring" : /codex/i.test(p.kind_name) ? "hex" : /grok/i.test(p.kind_name) ? "prompt" : "spark");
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
    const s = h("section", "sec"); s.dataset.section = id;
    const head = h("div", "sh"), tg = h("button", "tg"); tg.type = "button";
    const open = find ? true : !shut.has(id);
    tg.setAttribute("aria-expanded", String(open));
    tg.append(svg(CHEV), h("span", "ti", title)); if (n != null && n !== "") tg.append(h("span", "n", String(n)));
    if (src) tg.append(h("span", "src", src));
    tg.addEventListener("click", () => { if (shut.has(id)) shut.delete(id); else shut.add(id); localStorage.setItem("hub-shut", JSON.stringify([...shut])); draw(); });
    head.append(tg);
    for (const e of (extra && extra.acts) || []) head.append(e);
    if (extra && extra.help) {
      const q = h("button", "qmark", "?"); q.type = "button"; q.setAttribute("aria-label", "About " + title); q.setAttribute("aria-expanded", String(helpOpen.has(id)));
      q.addEventListener("click", () => { if (helpOpen.has(id)) helpOpen.delete(id); else helpOpen.add(id); draw(); });
      head.append(q);
    }
    s.append(head);
    if (extra && extra.help && helpOpen.has(id)) s.append(h("p", "help", extra.help));
    if (open) { const b = h("div", "sb"); b.append(...[].concat(body())); s.append(b); }
    return s;
  }

  // ---------- seats ----------
  const missing = (a) => a.state === "not-started" && teams && teams.agents && teams.agents.some((t) => t.name === a.kind_name && t.found === false);
  const canChoose = (a) => ["Claude Code", "Codex", "Grok Build"].includes(a.kind_name);
  const canSwitch = (a) => a.kind_name === "Claude Code" && a.running;
  // The model a seat runs, as Claude Code's own names: "claude-opus-4-5" is opus.
  function sameModel(runs, asked) { if (!runs) return false; const r = String(runs).replace(/\[1m\]$/, "").toLowerCase(); return r === asked || r.startsWith("claude-" + asked + "-"); }
  function seatMatches(a) { return !find || [a.name, a.kind_name, a.model, a.model_name, a.folder_shown].join(" ").toLowerCase().includes(find); }
  function seatRow(a) {
    const st = stateOf(a), row = h("div", "seat"); row.dataset.agent = a.key;
    if (scope === a.key) row.classList.add("on");
    if (st === "exit" || st === "stop") row.classList.add("exited");
    if (a.needs_you) row.classList.add("needs");
    const who = h("div", "who");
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
    const wd = a.needs_you ? "need" : st; if (WORDED.includes(wd)) who.append(h("span", "wd", WORD[wd]));
    // A question Lillignode read on its screen, whether or not the agent reported that it waits.
    if (a.needs_you || a.question) who.append(btn("Answer", "sec tiny", () => toggleUnder(a, "ask")));
    const mdl = h("div", "mdlc"), name = a.model_name || a.model;
    const chip = h(canChoose(a) ? "button" : "span", "mchip" + (name ? "" : " unk") + (under && under.key === a.key && under.what === "pick" ? " on" : ""));
    chip.append(h("span", "m", name || "model not reported"));
    if (a.next_model) chip.append(h("span", "nx", a.next_model + " next start"));
    if (canChoose(a)) { chip.type = "button"; chip.append(svg(CHEV)); chip.setAttribute("aria-expanded", String(!!(under && under.key === a.key && under.what === "pick"))); chip.title = "Choose its model"; chip.addEventListener("click", () => toggleUnder(a, "pick")); }
    else chip.title = name ? "Its model, as it reported it" : "Its model was not reported";
    mdl.append(chip);
    const lft = h("div", "lft"), p = planOf(a);
    if (p && p.known && p.windows.length) { const v = h("span"); v.append(h("b", "", Math.round(tightest(p)) + "%"), document.createTextNode(" left")); lft.append(mini(p, true), v, ago(p)); }
    else lft.append(mini(p, true), unknownWord(p && p.why));
    row.append(who, mdl, lft); return row;
  }
  function toggleUnder(a, what) { under = under && under.key === a.key && under.what === what ? null : { key: a.key, what }; draw(); }
  function underPart(a) {
    const box = h("div", "under"); box.dataset.under = under.what;
    if (under.what === "setup") {
      const t = teams.agents.find((x) => x.name === a.kind_name);
      box.append(h("div", "quote", a.kind_name + " is not on this machine."));
      if (t && t.install) {
        box.append(h("div", "line", t.install));
        const acts = h("div", "acts");
        acts.append(btn("Copy", "sec tiny", () => navigator.clipboard.writeText(t.install).then(() => said("Copied. Run it in a terminal of your own, then start " + a.name + " again.")).catch(() => said("It could not be copied here. Select the line and copy it."))));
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
    if (a.kind_name === "Claude Code") {
      pick = chosen.get(a.key) || CLAUDE_MODELS.find((m) => sameModel(a.next_model || a.model, m)) || "sonnet";
      const list = h("div"); list.setAttribute("role", "radiogroup"); list.setAttribute("aria-label", "Model for " + a.name);
      for (const m of CLAUDE_MODELS) {
        const o = h("button", "opt"); o.type = "button"; o.setAttribute("role", "radio"); o.setAttribute("aria-checked", String(m === pick));
        const dd = h("span", "d"); if (sameModel(a.model, m)) dd.append(h("b", "", "now"));
        o.append(h("span", "r"), h("span", "n", m), dd);
        o.addEventListener("click", () => { chosen.set(a.key, m); draw(); });
        list.append(o);
      }
      box.append(list);
    } else {
      const f = h("label", "typed"), inp = h("input"); inp.dataset.focus = "model-" + a.key; inp.setAttribute("aria-label", "Model for " + a.name);
      inp.value = chosen.has(a.key) ? chosen.get(a.key) : a.next_model || a.model || "";
      inp.placeholder = "its model's name"; inp.spellcheck = false;
      inp.addEventListener("input", () => chosen.set(a.key, inp.value.trim()));
      f.append(inp); box.append(f); pick = inp.value.trim();
    }
    const acts = h("div", "acts");
    const chosenNow = () => (a.kind_name === "Claude Code" ? pick : (chosen.get(a.key) ?? pick));
    if (canSwitch(a)) acts.append(btn("Switch now", "pri", () => { const m = chosenNow(); under = { key: a.key, what: "ask" }; sendTo(a, { text: "/model " + m }, "Typing /model " + m + " into " + a.name + "'s screen.", "switch its model"); }, "Types /model into its screen; its conversation carries on"));
    acts.append(btn("At its next start", canSwitch(a) ? "sec" : "pri", () => {
      const m = chosenNow(); if (!m) { said("Type a model's name first. Nothing was changed."); return; }
      sendTo(a, { next_model: m }, "Keeping " + m + " for " + a.name + "'s next start.", "keep a model for its next start").then(() => { under = null; chosen.delete(a.key); draw(); });
    }, "Lillignode keeps it and passes it when " + a.name + " starts again. No settings file is written."));
    acts.append(h("span", "grow"), btn("Cancel", "qui", () => { under = null; chosen.delete(a.key); draw(); }));
    box.append(acts);
    if (runs == null && a.kind_name !== "Claude Code") box.append(h("p", "help", "Its model was not reported."));
    return box;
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
      for (const c of choices) { const b = btn(c.label, "sec tiny", () => sendTo(a, { answer: c.key, check: q.check }, "Choosing \"" + c.label + "\" for " + a.name + ".", "answer")); b.dataset.choice = c.key; acts.append(b); }
    } else {
      for (const c of choices) acts.append(h("span", "ownbtn", "[" + c.label + "]"));
      const go = h("a", "btn sec tiny", "Answer in its pane"); go.href = "./"; acts.append(go);
    }
    box.append(acts); return box;
  }
  function setScope(key) {
    scope = key; const u = new URL(location.href);
    if (key) u.searchParams.set("seat", key); else u.searchParams.delete("seat");
    history.replaceState(null, "", u); draw();
  }

  // ---------- usage ----------
  function usageBody() {
    const hub = state.hub, out = [];
    if (!hub.plans.length) { out.push(h("p", "none", "No plan to read yet.")); }
    else if (level === "glance") {
      for (const p of hub.plans) {
        const r = h("div", "glrow"); r.append(planIco(p), h("b", "", p.kind_name), mini(p, true));
        if (p.known && p.windows.length) { const v = h("span"); v.append(h("b", "", Math.round(tightest(p)) + "%"), document.createTextNode(" left")); r.append(v, ago(p)); }
        else r.append(unknownWord(p.why));
        out.push(r);
      }
    } else {
      const u = h("div", "use"); for (const p of hub.plans) u.append(planBlock(p)); out.push(u);
    }
    out.push(h("div", "sub", "Cost, per project"));
    const cost = h("div", "cost");
    for (const p of hub.projects) {
      const v = h("span", "v");
      if (!hub.cost_on) v.append(unknownWord("Cost is off in Lillignode's settings."));
      else if (p.dollars == null) v.append(unknownWord("No cost was read for this project's agents yet."));
      else { v.append(h("b", "", "$" + p.dollars.toFixed(2))); if (p.not_counted) { v.append(document.createTextNode(" + ?")); v.title = p.not_counted + " of its agents not counted yet"; } }
      cost.append(h("span", "f", p.folder), v);
    }
    if (!hub.projects.length) cost.append(h("span", "f", "No project yet."));
    out.push(cost);
    return out;
  }
  function levelSwitch() {
    const box = h("span", "lvl");
    for (const [k, w] of [["glance", "Glance"], ["detail", "Detail"]]) {
      const b = h("button", "", w); b.type = "button"; b.setAttribute("aria-pressed", String(level === k));
      b.addEventListener("click", () => { level = k; localStorage.setItem("hub-level", k); draw(); }); box.append(b);
    }
    return box;
  }

  // ---------- what a seat has ----------
  function itemMatches(i) { return !find || (i.name + " " + i.whose + " " + i.what).toLowerCase().includes(find); }
  function inventoryParts() {
    const invs = state.hub.inventories.filter((x) => !scope || x.agent === scope);
    const one = scope && state.agents.find((a) => a.key === scope);
    const ids = []; for (const inv of invs) for (const s of inv.sections) if (!ids.some((x) => x.id === s.id)) ids.push({ id: s.id, title: s.title });
    if (!invs.length) return [h("p", "none", scope ? "Nothing read for this seat yet." : "Nothing read yet.")];
    return ids.map(({ id, title }) => {
      const parts = invs.map((inv) => ({ agent: state.agents.find((a) => a.key === inv.agent), s: inv.sections.find((x) => x.id === id) })).filter((x) => x.s);
      const known = parts.filter((x) => !x.s.problem), unknown = parts.length - known.length;
      const shown = known.flatMap((x) => x.s.items.filter(itemMatches).map((i) => ({ i, a: x.agent })));
      if (find && !shown.length) return null;
      const total = known.reduce((n, x) => n + x.s.items.length, 0);
      const n = find ? shown.length + " of " + total : unknown && !total ? "?" : total + (unknown ? "+?" : "");
      const src = [...new Set(parts.map((x) => x.s.read_from))].join(" · ");
      const cmd = one && (CMD[one.kind] || {})[id], acts = [];
      if (cmd && one.running && state.typing) { const b = h("button", "cmd", cmd); b.type = "button"; b.title = "Types " + cmd + " into " + one.name + "'s pane"; b.addEventListener("click", () => sendTo(one, { text: cmd }, "Typing " + cmd + " into " + one.name + "'s pane.", "type " + cmd)); acts.push(b); }
      const help = "Read from " + src + ". Reading changes nothing." + (cmd ? " " + cmd + " opens its own screen for this." : "")
        + (unknown ? " " + parts.filter((x) => x.s.problem).map((x) => (x.agent ? x.agent.name + ": " : "") + x.s.problem).join(" ") : "");
      return section("inv-" + id, title, n, src, () => {
        const out = [];
        const cap = more.has(id) || find ? shown.length : 6;
        for (const { i, a } of shown.slice(0, cap)) {
          const r = h("div", "it"); r.append(h("span", "nm", i.name)); r.append(h("span", "w", scope ? i.whose : (a ? a.name : "") + " · " + i.whose));
          if (i.what) r.append(h("span", "d", i.what)); out.push(r);
        }
        if (shown.length > cap) { const m = h("button", "more"); m.type = "button"; m.append(svg(CHEV), document.createTextNode((shown.length - cap) + " more")); m.addEventListener("click", () => { more.add(id); draw(); }); out.push(m); }
        if (!shown.length && !unknown) out.push(h("p", "none", "None found."));
        if (unknown) { const r = h("div", "it"); r.append(unknownWord(help)); out.push(r); }
        return out;
      }, { acts, help });
    }).filter(Boolean).concat(one && teams && teams.about ? [filesPart(one)] : []);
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
  function drawHeader() {
    const gl = $("glance"); gl.replaceChildren();
    for (const p of state.hub ? state.hub.plans : []) { const o = h("span", "one"); o.append(planIco(p), mini(p)); if (!p.known) o.append(h("span", "qm", "?")); gl.append(o); }
    gl.append(h("span", "lbl", "Usage"));
    const needing = state.agents.filter((a) => a.needs_you), need = $("need");
    need.hidden = !needing.length; need.replaceChildren();
    if (needing.length) { need.append(sign("need"), h("b", "num", String(needing.length))); need.title = needing.length + " need you"; }
  }

  // ---------- drawing ----------
  function draw() {
    if (!state) return;
    // The field being typed in keeps its place through a redraw.
    const act = document.activeElement, focusKey = act && act.dataset ? act.dataset.focus : null;
    const caret = focusKey && act.selectionStart;
    drawHeader();
    const left = $("left"), right = $("right");
    if (!state.hub) { left.replaceChildren(h("p", "none", "The hub has no readings yet.")); right.replaceChildren(); return; }
    if (scope && !state.agents.some((a) => a.key === scope)) scope = null;
    const sc = $("scope"); sc.replaceChildren();
    const one = scope && state.agents.find((a) => a.key === scope);
    if (one) {
      const chip = h("span", "scope"); chip.append(ico(progOf(one), one.lead), h("span", "nm", one.name));
      const x = h("button", "", "×"); x.type = "button"; x.setAttribute("aria-label", "Show every seat's"); x.addEventListener("click", () => setScope(null)); chip.append(x); sc.append(chip);
    }
    const seats = state.agents.filter(seatMatches);
    const seatsSec = section("seats", "Seats", state.agents.length, "", () => {
      const box = h("div", "seats");
      for (const a of seats) { box.append(seatRow(a)); if (under && under.key === a.key) box.append(underPart(a)); }
      if (!seats.length) box.append(h("p", "none", state.agents.length ? "No seat matches." : "No agents yet."));
      return box;
    }, { help: "Each agent here, its model, and what is left on its plan. Switch now types /model into Claude Code's screen; its conversation carries on, and Claude Code also keeps that model as its own default for new conversations. At its next start is kept by Lillignode and passed when the agent starts again: no agent's settings are written. Pick a seat to see its own things." });
    const useSec = section("usage", "Usage", "", "", usageBody, { acts: [levelSwitch()],
      help: "Each plan as its program reports it. The mark on a bar is how far through the window it is; hatching is use ahead of that pace. A report older than 15 minutes is faded: Ask again reads it again. Unknown is not reported, never zero. A plan's share per seat is not reported, so none is shown." });
    left.replaceChildren(seatsSec, useSec);
    right.replaceChildren(...inventoryParts());
    $("all").textContent = shut.size ? "Open all" : "Close all";
    if (focusKey) { const back = document.querySelector('[data-focus="' + focusKey + '"]'); if (back) { back.focus(); if (caret != null) back.setSelectionRange(caret, caret); } }
  }

  function read(again) {
    return fetch("state", { cache: "no-store" }).then((r) => r.json()).then((got) => { state = got.state; heardAt = Date.now(); draw(); })
      .catch(() => { if (!state) $("left").replaceChildren(h("p", "none", "No answer from Lillignode. It may have stopped; start it again and reload this page.")); else if (again) said("No answer from Lillignode. Nothing was read again."); });
  }
  function readTeams() { return fetch("teams", { cache: "no-store" }).then((r) => r.json()).then((t) => { teams = t; draw(); }).catch(() => {}); }

  $("mark").append(svg(MARK));
  $("find").addEventListener("input", (e) => { find = e.target.value.trim().toLowerCase(); draw(); });
  $("all").addEventListener("click", () => {
    const ids = [...document.querySelectorAll("section.sec")].map((s) => s.dataset.section);
    if (shut.size) shut.clear(); else ids.forEach((id) => shut.add(id));
    localStorage.setItem("hub-shut", JSON.stringify([...shut])); draw();
  });
  $("glance").addEventListener("click", () => { shut.delete("usage"); level = "detail"; localStorage.setItem("hub-level", level); draw(); document.querySelector('[data-section="usage"]').scrollIntoView({ block: "start", behavior: "smooth" }); });
  $("need").addEventListener("click", () => { const a = state.agents.find((x) => x.needs_you); if (!a) return; shut.delete("seats"); under = { key: a.key, what: "ask" }; draw(); const r = document.querySelector('.seat[data-agent="' + a.key + '"]'); if (r) r.scrollIntoView({ block: "center" }); });
  document.addEventListener("keydown", (e) => { if (e.key === "/" && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { e.preventDefault(); $("find").focus(); } });
  (function loop() { read().finally(() => setTimeout(loop, 3000)); })();
  readTeams(); setInterval(readTeams, 30000);
})();
