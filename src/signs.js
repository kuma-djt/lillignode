// The signs, program shapes and colours both pages draw with: kept once, here.
// Loaded before the page's own script (next.js, hub.js).
"use strict";
window.LG_SIGNS = (() => {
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
    diamond: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.4 10.6 6 6 10.6 1.4 6z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    triangle: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.8 10.6 10H1.4z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    square: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><rect x="2" y="2" width="8" height="8" rx="1" stroke="currentColor" stroke-width="1.5"/></svg>',
    pentagon: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.5 10.6 4.9 8.8 10.3H3.2L1.4 4.9z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    star: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.2 7.4 4.6 10.8 6 7.4 7.4 6 10.8 4.6 7.4 1.2 6 4.6 4.6z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>',
    moon: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M10.3 7.4A4.6 4.6 0 1 1 4.6 1.7a3.7 3.7 0 0 0 5.7 5.7z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    spark: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.5v9M1.5 6h9M2.9 2.9l6.2 6.2M9.1 2.9 2.9 9.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>',
  };
  const HAT = (w = 11) => `<svg class="hat" width="${w}" height="${w}" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 10.2C3 7 4.6 3.6 7.4 1.6c.9-.6 2 .1 1.6 1.1L7.2 6.4 9.6 10.2z" fill="${C.copper}"/><rect x="0.6" y="9.4" width="10.8" height="2" rx="1" fill="${C.copper}"/></svg>`;
  const MARK = `<svg width="16" height="16" viewBox="0 0 18 18" fill="none" aria-hidden="true"><path d="M3 14.5 9 2.5l6 12" stroke="${C.copper}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/><path d="M2 14.5h14" stroke="${C.copper}" stroke-width="2.2" stroke-linecap="round"/></svg>`;

  // What each kind of agent can do, as Lillignode's table of abilities says: set from each state read.
  let kinds = [];
  const useKinds = (k) => { if (Array.isArray(k)) kinds = k; };
  const kindNamed = (name) => kinds.find((k) => k.name === name) || kinds.find((k) => k.name === "program") || { name: "program", shape: "spark", questions: true, model: { at_start: false, names: [], live: null, resumes: false }, inventory: [] };
  const kindOf = (a) => kindNamed(a.kind_name);
  // Every row, in the table's order, the plain program's last.
  const kindList = () => kinds;
  // The program's shape, from its row: shapes only, no product's logo.
  const progOf = (a) => kindOf(a).shape;
  const progOfName = (name) => kindNamed(name).shape;
  // The program a command line runs, by its file's name (quoted or not), not by a name it was given:
  // its file, and the row whose program it is, if any.
  const runsOf = (runs) => {
    const first = (runs || "").match(/^\s*("[^"]+"|\S+)/);
    const file = first ? first[1].replace(/"/g, "").split(/[\\/]/).pop() : "";
    const stem = file.replace(/\.[a-z0-9]+$/i, "").toLowerCase();
    return { file, row: stem ? kinds.find((k) => k.command && k.command === stem) || null : null };
  };
  const progOfRuns = (runs) => { const { file, row } = runsOf(runs); return file ? (row ? row.shape : "spark") : null; };
  function stateOf(a) {
    if (!a.running) return a.state === "not-started" ? "stop" : "exit";
    return { "needs-you": "need", working: "work", done: "done", idle: "idle", starting: "start", error: "stop", "usage-limit": "stop", unknown: "unknown" }[a.state] || "unknown";
  }
  // A seat's model in words: the one source for the header, the hub and the Agents view. As read, by
  // the name people use; while it starts, "starting"; else "model not read" and the engine's why.
  function modelWord(a, withWhy) {
    if (a.model) return a.model_name || a.model;
    if (!a.running) return "";
    if (a.state === "starting" || (kindOf(a).banner && !a.agent_version)) return "starting";
    return "model not read" + (withWhy !== false && a.model_why ? ": " + a.model_why : "");
  }

  // ---------- motion: from where it was to where it goes ----------
  // The page and the hub move by one set of lengths and curves, named in tokens.css and read here.
  // A part shown fades in and rises a little into its place. A part taken off fades out where it was,
  // quicker than anything comes, and nothing in it can be pressed. A part the change moved slides from
  // where it was. Only opacity and a transform play, so nothing else is pushed while they do. Under
  // reduced motion nothing plays and every change happens at once.
  //
  //   flow.on()                     whether motion plays here and now
  //   flow.enter(el, rise, length)  fade `el` in, rising unless `rise` is false
  //   flow.places(box)              where each child of `box` is, before a change
  //   flow.leave(el, box, was)      fade out a child taken off `box`, where `places` saw it
  //   flow.move(el, was)            slide `el` from where `places` saw it to where it is now
  //   flow.over(el)                 fade a sheet in and out as its `hidden` changes
  //   flow.views(parts, watch)      fade in whichever of `parts` comes into view
  //
  // Each motion is a Web Animation whose id starts with "flow-", so a check can tell them from the rest.
  const flow = (() => {
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const root = () => getComputedStyle(document.documentElement);
    // A length or curve token's value: "220ms" as 220, a curve as written.
    const ms = (name) => parseFloat(root().getPropertyValue(name)) || 0;
    const curve = (name) => root().getPropertyValue(name).trim() || "ease";
    const on = () => !reduced.matches && typeof Element.prototype.animate === "function";
    // Plays `frames` on `el` for the length token `len` on the curve token `ease`, or nothing when motion is off.
    const play = (el, frames, len, ease, id, more) => {
      if (!on() || !el.isConnected) return null;
      const a = el.animate(frames, Object.assign({ duration: ms(len), easing: curve(ease) }, more || {}));
      a.id = id;
      return a;
    };
    // An element made a ghost: no one finds it, presses it or reads it while it fades.
    const unname = (el) => {
      delete el.kept;
      for (const e of [el, ...el.querySelectorAll("[id],[data-id]")]) { e.removeAttribute("id"); e.removeAttribute("data-id"); }
      el.inert = true; el.setAttribute("aria-hidden", "true"); el.classList.add("flow-gone");
    };
    const api = { on, ms };
    // A part shown: it fades in, rising by --rise unless `rise` is false, for the length token `len`,
    // after `wait` ms (hidden meanwhile).
    api.enter = (el, rise = true, len = "--d-enter", wait = 0) =>
      play(el, [{ opacity: 0, transform: rise ? "translateY(" + ms("--rise") + "px)" : "none" }, { opacity: 1, transform: "none" }], len, "--ease", "flow-enter", { delay: wait, fill: "backwards" });
    // Where each part of `box` is now, to leave in place or to slide from after a change.
    api.places = (box) => {
      // Places are read against the box itself, so a part left behind is put back exactly there.
      if (getComputedStyle(box).position === "static") box.style.position = "relative";
      return new Map([...box.children].map((c) => [c, { top: c.offsetTop, left: c.offsetLeft, width: c.offsetWidth, height: c.offsetHeight, at: c.getBoundingClientRect() }]));
    };
    // A part taken off `box`, faded out where it was (from `places`), then gone.
    api.leave = (el, box, was) => {
      if (!on() || !was || !was.height) return false;
      unname(el);
      Object.assign(el.style, { position: "absolute", top: was.top + "px", left: was.left + "px", width: was.width + "px", height: was.height + "px", margin: "0", pointerEvents: "none", zIndex: "0" });
      box.append(el);
      const a = play(el, [{ opacity: 1 }, { opacity: 0, transform: "translateY(" + -ms("--rise") / 2 + "px)" }], "--d-leave", "--ease-out", "flow-leave", { fill: "forwards" });
      if (!a) { el.remove(); return false; }
      a.onfinish = a.oncancel = () => el.remove();
      return true;
    };
    // A part the change moved: it slides from where it was, added to any motion of its own, after `wait`
    // ms held where it was. Its box's drawn size over its laid-out size is the page's zoom, which the
    // slide is measured in.
    api.move = (el, was, wait = 0) => {
      if (!was) return null;
      const box = el.parentElement, scale = box.offsetHeight ? box.getBoundingClientRect().height / box.offsetHeight : 1;
      const now = el.getBoundingClientRect(), dx = (was.at.left - now.left) / scale, dy = (was.at.top - now.top) / scale;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return null;
      return play(el, [{ transform: "translate(" + dx + "px," + dy + "px)" }, { transform: "none" }], "--d-move", "--ease-move", "flow-move", { composite: "add", delay: wait, fill: "backwards" });
    };
    // Something over the page (a sheet, a record): its ground fades in and the sheet rises into place; when
    // it is put away it is gone at once for the keyboard and the page, and a copy of it fades out.
    api.over = (el, sheet = ".sheet") => {
      let shown = !el.hidden;
      new MutationObserver(() => {
        if (el.hidden === !shown) return;
        shown = !el.hidden;
        if (shown) {
          play(el, [{ opacity: 0 }, { opacity: 1 }], "--d-enter", "--ease", "flow-over");
          const s = el.querySelector(sheet);
          if (s) play(s, [{ opacity: 0, transform: "translateY(" + ms("--rise") * 2 + "px) scale(.985)" }, { opacity: 1, transform: "none" }], "--d-enter", "--ease", "flow-over");
        } else if (on()) {
          const copy = el.cloneNode(true);
          copy.hidden = false; unname(copy); copy.style.pointerEvents = "none";
          document.body.append(copy);
          const a = play(copy, [{ opacity: 1 }, { opacity: 0 }], "--d-leave", "--ease-out", "flow-over-out", { fill: "forwards" });
          if (a) a.onfinish = a.oncancel = () => copy.remove(); else copy.remove();
        }
      }).observe(el, { attributes: true, attributeFilter: ["hidden"] });
    };
    // Parts of a page that take each other's place (Home and a project; on a phone the list, an agent and
    // the Board): the one that comes into view fades in. `parts` are read after every change of what shows.
    api.views = (parts, watch) => {
      const seen = new Set(parts().filter((e) => e.getClientRects().length));
      const look = () => {
        for (const e of parts()) {
          const showing = !!e.getClientRects().length;
          if (showing && !seen.has(e)) { seen.add(e); api.enter(e, false, "--d-swap"); }
          else if (!showing) seen.delete(e);
        }
      };
      const ob = new MutationObserver(look);
      for (const w of watch) ob.observe(w, { attributes: true, attributeFilter: ["class", "hidden"] });
      matchMedia("(max-width: 767px)").addEventListener("change", look);
    };
    return api;
  })();

  // ---------- keeping elements across a redraw ----------
  // The agent list's way, for any part of either page: a redraw makes its elements as before, then
  // keep() puts them in `box`, and where one would be drawn as the element already there is drawn, the
  // one there stays, with its keyboard, its typed text and anything turning in it. An element is matched
  // by its data-id, else by `el.keep` (set where it is made), else by how it is drawn. One with a `keep`
  // that differs is not replaced: it takes the new one's attributes, and its insides are kept the same
  // way. Anything else that differs is replaced whole, so a button never keeps another button's action.
  // `el.keepData` is added to how an element is drawn: the data its buttons act on. `dropped` hears of
  // every element taken off the page or not used. A box with `flow` set moves as flow() says: `gone`, a
  // part with a name of its own that no longer is drawn fades out where it was; `enter`, a part with a new
  // name fades in; `move`, a part kept that the change put elsewhere slides there. Parts drawn alike but
  // with other words (an age, a count) change in place, with no motion.
  const drawnAs = (n) => (n.nodeType === 1 ? n.outerHTML + (n.keepData || "") : "#" + n.nodeType + n.data);
  const typedIn = (n) => (n.nodeType !== 1 ? "" : [...(n.matches("input,textarea,select") ? [n] : []), ...n.querySelectorAll("input,textarea,select")]
    .map((x) => (x.type === "checkbox" || x.type === "radio" ? String(x.checked) : x.value)).join("\u0001"));
  const keyOf = (n) => (n.nodeType !== 1 ? null : n.keep != null ? "k:" + n.keep : n.dataset && n.dataset.id ? "i:" + n.dataset.id : null);
  function keep(box, kids, dropped) {
    const fl = box.flow && flow.on() ? box.flow : null;
    const named = (k) => k && !k.startsWith("h:");
    const was = fl ? flow.places(box) : null;
    const before = new Set(fl ? [...box.children].filter((c) => c.kept).map((c) => c.kept.key) : []);
    const old = new Map();
    for (const c of box.childNodes) if (c.kept) old.set(c.kept.key, c);
    const used = new Set(), count = new Map();
    const out = kids.filter((n) => n != null).map((n) => {
      // Already here and kept by its maker (the header's buttons).
      if (n.kept && n.parentNode === box && !used.has(n)) { used.add(n); return n; }
      const drawn = drawnAs(n), typed = typedIn(n);
      const k = keyOf(n) || "h:" + drawn, nth = count.get(k) || 0; count.set(k, nth + 1);
      const key = k + "#" + nth, o = old.get(key);
      if (o && !used.has(o)) {
        if (o.kept.drawn === drawn && typedIn(o) === typed) { used.add(o); if (dropped) dropped(n); return o; }
        if (n.keep != null && o.nodeName === n.nodeName) {
          for (const at of [...o.attributes]) if (!n.hasAttribute(at.name)) o.removeAttribute(at.name);
          for (const at of [...n.attributes]) if (o.getAttribute(at.name) !== at.value) o.setAttribute(at.name, at.value);
          if (n.flow) o.flow = n.flow;
          keep(o, [...n.childNodes], dropped);
          o.kept = { key, drawn }; o.keepData = n.keepData; used.add(o); return o;
        }
      }
      n.kept = { key, drawn }; used.add(n);
      // Its insides are marked too, so the next redraw can keep them.
      if (n.keep != null) keep(n, [...n.childNodes], dropped);
      return n;
    });
    // What is not kept goes first, so a kept part is never moved: moving it would start its motion again.
    const stays = new Set(out), after = new Set(out.map((n) => n.kept && n.kept.key));
    const ghosts = [];
    for (const gone of [...box.childNodes]) if (!stays.has(gone)) {
      const k = gone.kept && gone.kept.key;
      if (fl && fl.gone && gone.nodeType === 1 && named(k) && !after.has(k) && !gone.classList.contains("flow-gone")) ghosts.push(gone);
      gone.remove(); if (dropped) dropped(gone);
    }
    out.forEach((n, i) => { if (box.childNodes[i] !== n) box.insertBefore(n, box.childNodes[i] || null); });
    if (!fl) return;
    // In turn, so nothing is drawn over anything else: what goes fades out where it was, then what stays
    // slides into the room it left, then what is new fades in where the slides have made room.
    const left = ghosts.filter((g) => flow.leave(g, box, was.get(g))).length;
    const moved = fl.move ? out.filter((n) => was.has(n) && flow.move(n, was.get(n), left ? flow.ms("--d-leave") : 0)).length : 0;
    const wait = (left ? flow.ms("--d-leave") : 0) + (moved ? flow.ms("--d-move") / 2 : 0);
    if (fl.enter && before.size) for (const n of out) if (n.nodeType === 1 && !was.has(n) && named(n.kept.key) && !before.has(n.kept.key)) flow.enter(n, true, "--d-enter", wait);
  }
  // ---------- signing in to an agent ----------
  // The agent's own sign-in, started by a press here and finished on its maker's page in the browser.
  // Lillignode sees none of it: this shows only where it stands, and that agent's own word on whether it
  // is signed in. A code to paste back goes in the agent's own screen, never in a box here.
  // `k.own_screen`: an agent that signs in on its own screen only.
  // `o`: the page's token (none: the settings keep signing in off the page); `own`, the way to the
  // agent's own screen, if there is one; `tiny` buttons; `redraw`, and `changed` to read and draw again.
  // Why a press started nothing is said in its place, until the next press or until that sign-in moves on.
  const signedOut = (k) => !!k && k.found && k.sign_in === "not signed in";
  const asking = new Set(), refused = new Map();
  // The button the keyboard was on when a redraw began. One change can draw a place more than once, and
  // the first drawing takes the button away: the last drawing is the one that has to give it back.
  let held = null;
  function signIn(k, o) {
    const el = (tag, cls, words) => { const e = document.createElement(tag); e.className = cls; e.textContent = words; return e; };
    const box = el("div", "signin", ""); box.keep = "signin:" + k.name; box.setAttribute("role", "group"); box.setAttribute("aria-label", "Sign in to " + k.name);
    const at = asking.has(k.name) ? "starting" : k.signing_in;
    const post = (action) => fetch("signin", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ token: o.token, agent: k.name, action }), signal: AbortSignal.timeout(30000) })
      .then((r) => (r.ok ? null : r.text())).catch(() => "No answer from Lillignode, so it is not known whether that reached " + k.name + ". Look again in a moment.")
      .then((why) => { asking.delete(k.name); if (why) refused.set(k.name, { why, at: k.signing_in }); return o.changed(); });
    const button = (words, kind, act, name) => { const b = el("button", "btn " + kind + (o.tiny ? " tiny" : ""), words); b.type = "button"; if (name) b.setAttribute("aria-label", name); b.addEventListener("click", act); return b; };
    const start = () => { if (asking.has(k.name)) return; asking.add(k.name); refused.delete(k.name); o.redraw(); post("start"); };
    // A redraw does not take the keyboard away from someone using these buttons.
    const on = document.activeElement, from = on && on.closest(".signin");
    if (from) { held = { keep: from.keep, words: on.textContent }; queueMicrotask(() => { held = null; }); }
    const kept = held && held.keep === box.keep && held.words;
    if (kept) queueMicrotask(() => {
      const now = document.activeElement;
      if (!box.isConnected || (now && now !== document.body)) return;
      const all = [...box.querySelectorAll("button")], b = all.find((x) => x.textContent === kept) || all[0];
      if (b) b.focus({ preventScroll: true });
    });
    const ownScreen = (act) => button("Use its own screen", "qui", act);
    if (!o.token || k.own_screen) {
      box.append(el("p", "d", "Sign in to " + k.name + (o.own ? " on its own screen" : " in a terminal") + "; this page sees it by itself once you have."));
      if (o.own) { const acts = el("div", "acts", ""); acts.append(ownScreen(o.own)); box.append(acts); }
      return box;
    }
    const no = refused.get(k.name), stale = no && no.at !== k.signing_in;
    if (stale) refused.delete(k.name);
    const words = (no && !stale && no.why) || {
      starting: "Starting " + k.name + "'s own sign-in…",
      waiting: "Waiting for you in the browser. Finish on " + k.name + "'s own page; this changes by itself.",
      "not-finished": "That sign-in did not finish: " + k.name + " still says it is not signed in.",
      unsaid: "That sign-in ended, and " + k.name + " did not say whether it worked. This page asks it again by itself.",
      cancelled: "Cancelled. Nothing waits in the browser any more; close its page there.",
      "timed-out": "Nobody finished that sign-in in ten minutes, so it was ended.",
    }[at] || "Opens " + k.name + "'s own page in your browser. Lillignode sees no password, key or code.";
    const say = el("p", "d", words); say.setAttribute("role", "status");
    const acts = el("div", "acts", ""), waits = at === "waiting";
    if (waits || at === "starting") acts.append(button("Cancel", "sec", () => post("cancel"), "Cancel signing in to " + k.name));
    else acts.append(button(at === "not-finished" || at === "timed-out" || at === "unsaid" ? "Try again" : "Sign in", "sec", start, "Sign in to " + k.name));
    if (o.own && at !== "starting" && at !== "idle") {
      acts.append(ownScreen(() => (waits ? post("cancel") : Promise.resolve()).then(o.own)));
      box.append(say, acts, el("p", "d", (waits ? "No page opened, or it shows a code to paste?" : "Did its page show a code to paste?") + " That goes in " + k.name + "'s own screen, not here."));
    } else box.append(say, acts);
    return box;
  }
  // How soon to ask again where the sign-ins stand, in milliseconds; 0 while every agent is signed in.
  const signInEvery = (kinds) => ((kinds || []).some((k) => k.signing_in === "waiting" || k.signing_in === "starting") ? 1500 : (kinds || []).some(signedOut) ? 4000 : 0);
  // The agents that said they were not signed in before, and now are.
  const newlyIn = (was, now) => (now || []).filter((k) => k.found && k.sign_in && !signedOut(k) && signedOut((was || []).find((x) => x.name === k.name))).map((k) => k.name);
  return { signedOut, signIn, signInEvery, newlyIn, C, SIGN, WORD, PROG, HAT, MARK, progOf, progOfRuns, progOfName, stateOf, useKinds, kindOf, kindNamed, kindList, runsOf, modelWord, keep, flow };
})();
