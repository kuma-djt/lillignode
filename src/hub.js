"use strict";
// The agent hub: it reads the state Lillignode publishes and draws it. What an agent
// wrote goes on the page as text, never as markup. A figure not reported says Unknown;
// a sentence that explains opens from the "?" of its section, over the page.
(() => {
  const $ = (id) => document.getElementById(id);
  const h = (tag, cls, words) => { const e = document.createElement(tag); if (cls) e.className = cls; if (words != null) e.textContent = words; return e; };
  const svg = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; };
  const { SIGN, WORD, PROG, HAT, MARK, progOf, progOfName, stateOf, useKinds, kindOf, modelWord, keep } = window.LG_SIGNS;
  const CHEV = '<svg class="chev" viewBox="0 0 10 10" fill="none" aria-hidden="true"><path d="M3.5 2 6.5 5 3.5 8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const CLOCK = '<svg viewBox="0 0 12 12" fill="none" aria-hidden="true"><circle cx="6" cy="6" r="4.6" stroke="currentColor" stroke-width="1.2"/><path d="M6 3.4V6l1.8 1.2" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>';

  // A report older than this is drawn faded, with Ask again.
  const OLD_MS = 15 * 60 * 1000;

  let state = null, teams = null, heardAt = Date.now();
  let find = "", scope = Number(new URLSearchParams(location.search).get("seat")) || null;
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
  function qmark(id, label, words) {
    const w = h("span", "qwrap"), q = h("button", "qmark", "?"); q.type = "button";
    q.setAttribute("aria-label", label); q.setAttribute("aria-expanded", String(noteOpen === id));
    q.addEventListener("click", () => { noteOpen = noteOpen === id ? null : id; draw(); });
    w.append(q);
    if (noteOpen === id) { const n = h("p", "help note", words); n.setAttribute("role", "note"); w.append(n); }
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
    const s = h("section", "sec"); s.dataset.section = id; s.keep = id;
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

  // ---------- seats ----------
  const missing = (a) => a.state === "not-started" && teams && teams.agents && teams.agents.some((t) => t.name === a.kind_name && t.found === false);
  // What a seat offers comes from its kind's row in Lillignode's table, and from nothing else.
  const canChoose = (a) => kindOf(a).model.at_start;
  const live = (a) => (a.running ? kindOf(a).model.live : null);
  // The model a seat runs, by one of its kind's short names: "claude-opus-5-5" is opus.
  function sameModel(a, runs, asked) { if (!runs) return false; const r = String(runs).replace(/\[1m\]$/, "").toLowerCase(); return r === asked || r.startsWith((kindOf(a).command || "") + "-" + asked + "-"); }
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
    row.append(who, mrow); return row;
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
    const k = kindOf(a), names = k.model.names || [];
    if (names.length) {
      pick = chosen.get(a.key) || names.find((m) => sameModel(a, a.next_model || a.model, m)) || names[0];
      const list = h("div"); list.setAttribute("role", "radiogroup"); list.setAttribute("aria-label", "Model for " + a.name);
      for (const m of names) {
        const o = h("button", "opt"); o.type = "button"; o.setAttribute("role", "radio"); o.setAttribute("aria-checked", String(m === pick));
        const dd = h("span", "d"); if (sameModel(a, a.model, m)) dd.append(h("b", "", "now"));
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
      for (const c of choices) { const b = btn(c.label, "sec tiny", () => sendTo(a, { answer: c.key, check: q.check }, "Choosing \"" + c.label + "\" for " + a.name + ".", "answer")); b.dataset.choice = c.key; b.keepData = q.check; acts.append(b); }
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
  function itemMatches(i) { return !find || (i.name + " " + i.whose + " " + i.what).toLowerCase().includes(find); }
  function inventoryParts() {
    const invs = state.hub.inventories.filter((x) => !scope || x.agent === scope);
    const one = scope && state.agents.find((a) => a.key === scope);
    const ids = []; for (const inv of invs) for (const s of inv.sections) if (!ids.some((x) => x.id === s.id)) ids.push({ id: s.id, title: s.title });
    if (!invs.length) return [h("p", "none", scope ? "Nothing read for this seat yet." : "Nothing read yet.")];
    // A section Find hides is null, not left out, so the others keep their places.
    return ids.map(({ id, title }) => {
      const parts = invs.map((inv) => ({ agent: state.agents.find((a) => a.key === inv.agent), s: inv.sections.find((x) => x.id === id) })).filter((x) => x.s);
      const known = parts.filter((x) => !x.s.problem), unknown = parts.length - known.length;
      const shown = known.flatMap((x) => x.s.items.filter(itemMatches).map((i) => ({ i, a: x.agent })));
      if (find && !shown.length) return null;
      const total = known.reduce((n, x) => n + x.s.items.length, 0);
      const n = find ? shown.length + " of " + total : unknown && !total ? "?" : total + (unknown ? "+?" : "");
      const src = [...new Set(parts.map((x) => x.s.read_from))].join(" · ");
      const cmd = one && ((kindOf(one).inventory || []).find((x) => x.id === id) || {}).command, acts = [];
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
    }).concat(one && teams && teams.about ? [filesPart(one)] : []);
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
  function draw() {
    if (!state) return;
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
    const seats = state.agents.filter(seatMatches);
    const seatsSec = section("seats", "Seats", state.agents.length, "", () => {
      const box = h("div", "seats" + (seats.length === 1 ? " one" : "")); box.keep = "seats";
      for (const a of seats) { box.append(seatRow(a)); if (under && under.key === a.key) box.append(underPart(a)); }
      if (!seats.length) box.append(h("p", "none", state.agents.length ? "No seat matches." : "No agents yet."));
      return box;
    }, { help: "Each agent here, its model, and what is left on its plan. Every seat has the same two model buttons; the \"?\" beside them says how Switch now works for that agent. Pick a seat to see its own things." });
    const useSec = section("usage", "Usage", "", "", usageBody, {
      help: "Each plan as its program reports it, with as many windows as it reports. The mark on a bar is how far through the window it is; hatching is use ahead of that pace. A report older than 15 minutes is faded: Ask again reads it again. Tokens are each agent's conversation as its own program counts them; programs count differently, so they are never added up. A cost in dollars shows only for a seat billed per use. Unknown is not reported, never zero." });
    keep(left, [seatsSec, useSec]);
    // Its things in fixed columns, as many as fit. A section's column is its place in the list, so one opening
    // or closing never moves another.
    cols = colsFor(right);
    const boxes = Array.from({ length: cols }, (_, i) => { const b = h("div", "mcol"); b.keep = "col" + i; return b; });
    inventoryParts().forEach((p, i) => { if (p) boxes[i % cols].append(p); });
    right.style.gridTemplateColumns = "repeat(" + cols + ", minmax(0, 1fr))"; right.style.columnGap = GAP + "px";
    keep(right, boxes);
    $("all").textContent = shut.size ? "Open all" : "Close all";
    // An open note near the left edge is moved right until it is all on screen.
    const note = document.querySelector(".note"), nb = note && note.getBoundingClientRect();
    if (nb && nb.left < 8) note.style.right = (parseFloat(getComputedStyle(note).right) + nb.left - 8) + "px";
    // Kept fields keep the keyboard by themselves; one made anew gets it back, at the same place.
    if (focusKey && document.activeElement !== act) { const back = document.querySelector('[data-focus="' + focusKey + '"]'); if (back) { back.focus(); if (caret != null) back.setSelectionRange(caret, caret); } }
  }

  function read(again) {
    return fetch("state", { cache: "no-store" }).then((r) => r.json()).then((got) => { state = got.state; useKinds(state.kinds); heardAt = Date.now(); draw(); })
      .catch(() => { if (!state) $("left").replaceChildren(h("p", "none", "No answer from Lillignode. It may have stopped; start it again and reload this page.")); else if (again) said("No answer from Lillignode. Nothing was read again."); });
  }
  function readTeams() { return fetch("teams", { cache: "no-store" }).then((r) => r.json()).then((t) => { teams = t; draw(); }).catch(() => {}); }

  $("mark").append(svg(MARK));
  // Its things are drawn again only when the number of columns that fit changes.
  new ResizeObserver(() => { if (colsFor($("right")) !== cols) draw(); }).observe($("right"));
  $("find").addEventListener("input", (e) => { find = e.target.value.trim().toLowerCase(); draw(); });
  $("all").addEventListener("click", () => {
    const ids = [...document.querySelectorAll("section.sec")].map((s) => s.dataset.section);
    if (shut.size) shut.clear(); else ids.forEach((id) => shut.add(id));
    localStorage.setItem("hub-shut", JSON.stringify([...shut])); draw();
  });
  $("glance").addEventListener("click", () => { shut.delete("usage"); draw(); document.querySelector('[data-section="usage"]').scrollIntoView({ block: "start", behavior: "smooth" }); });
  $("need").addEventListener("click", () => { const a = state.agents.find((x) => x.needs_you); if (!a) return; shut.delete("seats"); under = { key: a.key, what: "ask" }; draw(); const r = document.querySelector('.seat[data-agent="' + a.key + '"]'); if (r) r.scrollIntoView({ block: "center" }); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && noteOpen) { noteOpen = null; draw(); }
    if (e.key === "/" && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { e.preventDefault(); $("find").focus(); }
  });
  // A press anywhere but on a "?" or its note puts the note away.
  document.addEventListener("click", (e) => { if (noteOpen && !e.target.closest(".qwrap")) { noteOpen = null; draw(); } });
  (function loop() { read().finally(() => setTimeout(loop, 3000)); })();
  readTeams(); setInterval(readTeams, 30000);
})();
