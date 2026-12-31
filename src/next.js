// Lillignode's page. What an agent wrote is put on the page as
// text, never as markup; nothing is sent unless Lillignode's settings allow it and
// its token came with the data.
"use strict";

(() => {
  const $ = (id) => document.getElementById(id);
  const h = (tag, cls, words) => { const e = document.createElement(tag); if (cls) e.className = cls; if (words !== undefined) e.textContent = words; return e; };
  const svg = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; };
  // A motion's length, as the style sheet names it.
  const motionMs = (name) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name)) || 0;
  // A motion played once on an element: its class goes when the last of its animations ends, so the
  // element moved in the page later (a card put after a new one) does not play it again.
  const playOnce = (el, cls) => {
    if (el.classList.contains(cls)) { el.classList.remove(cls); void el.offsetWidth; }
    el.classList.add(cls);
    // With reduced motion nothing plays, and the class goes at once.
    if (!el.getAnimations().length) { el.classList.remove(cls); return; }
    const done = () => { if (!el.getAnimations().some((a) => a.playState === "running")) { el.classList.remove(cls); el.removeEventListener("animationend", done); } };
    el.addEventListener("animationend", done);
  };
  const { SIGN, WORD, PROG, HAT, MARK, progOf, progOfRuns, progOfName, stateOf, useKinds, kindOf: rowOf, kindNamed, kindList, runsOf, modelWord, keep: keepEls, flow, signedOut, signIn, signInEvery, newlyIn } = window.LG_SIGNS;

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
  let state = null, heardAt = 0, run = null, lastEvent = 0, stream = null, lostAt = null, movedOn = false, turnedOff = false, helpFrom = null, retry = null;
  let chosen = null, asked = undefined, filterNeed = false, findWords = "";
  // The Agents view (pass 8's agent tiles): shown or not, and each tile kept by agent.
  let showTiles = false;
  const tileEls = new Map();
  const seen = new Map();      // what of each agent's screen the reader has looked at
  const prevState = new Map(); // each agent's sign when last drawn, to flash a change
  let board = null;

  function shownKey() {
    if (!state) return null;
    const mine = here ? state.agents.filter((a) => agentIn(a, here)) : state.agents;
    if (chosen !== null && mine.some((a) => a.key === chosen)) return chosen;
    const lead = mine.find((a) => a.lead);
    if (lead) return lead.key;
    const front = mine.find((a) => a.front);
    return front ? front.key : mine.length ? mine[0].key : null;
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
      if (run !== null && next.run !== run) { lastEvent = 0; chosen = null; turnedOff = false; lastScreens.clear(); hists.clear(); hist = { key: null, n: null, el: null }; }
      run = next.run;
      const events = next.events || [];
      for (const ev of events) lastEvent = Math.max(lastEvent, ev.n);
      const before = state;
      state = next; useKinds(state.kinds);
      if (seenRecs === null && state.handoffs) keepSeen(); // the first look: what is there already is not new
      onEvents(events, before);
    }
    if (state) state.taken_at = message.at;
    draw();
    if (state) { handoffPass(); sceneTend(); }
    if (state) { tendNotify(); if (teams === null && !teamsAsked) { teamsAsked = true; readTeams().then(draw).then(() => { if (wantSetup()) openStart(); }); setTimeout(() => readTeams(), 2500); setTimeout(() => readTeams(), 6000); } }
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
  // A crew message crew talk holds waits behind its talk's one card (or the person's Pause): no card or count of its own.
  const talkHolds = (c) => !!(state && state.crew_talk && state.crew_talk.talks.some((t) => t.lines.some((l) => l.held && l.card === c.id)));
  // Finished work. A record is new until it is seen: opened, or, loud, ten seconds on
  // screen with the window focused. What has been seen is kept in this browser across reloads; the first
  // time the page ever runs, what is already there counts as seen. A record is loud while it is new and
  // was asked for on this page or waits on the person; any other is a row in Done.
  const SEEN_KEY = "lillignode.seen";
  let seenRecs = (() => { try { const s = localStorage.getItem(SEEN_KEY); return s == null ? null : new Set(JSON.parse(s)); } catch (_) { return new Set(); } })();
  const finishedOf = (c) => (c.extra && c.extra.finished) || null;
  const isNew = (c) => !!finishedOf(c) && seenRecs !== null && !seenRecs.has(c.id);
  const waitsOnYou = (c) => !!finishedOf(c) && !quietRecord(c) && (c.state === "waiting" || c.state === "not-sent") && String(c.to).trim().toLowerCase() === "you";
  const loud = (c) => isNew(c) && (waitsOnYou(c) || askedFor(c));
  function keepSeen() {
    const cards = (state && state.handoffs ? state.handoffs.cards : []).filter(finishedOf);
    if (seenRecs === null) seenRecs = new Set(cards.map((c) => c.id));
    // Only ids still on the record are kept, so the list never grows past it.
    try { localStorage.setItem(SEEN_KEY, JSON.stringify(cards.map((c) => c.id).filter((id) => seenRecs.has(id)))); } catch (_) {}
  }
  function markSeen(c) { if (!isNew(c)) return; seenRecs.add(c.id); keepSeen(); boardSign = ""; drawBoard(); drawHeader(); }
  const newCount = (scope) => (state && state.handoffs ? state.handoffs.cards.filter((c) => isNew(c) && cardIn(c, scopeOf(scope))).length : 0);
  // A record that waits is counted in "! N" once seen; while loud it is counted as new instead.
  const handWaiting = (c) => (c.state === "waiting" || c.state === "not-sent") && !quietRecord(c) && !talkHolds(c) && !loud(c); // held here still waits: still counted; a record that waits on nobody does not
  // Counted for one project (its key), for every project ("*"), or, by default, for what is in view:
  // the project open, or every project on Home. The one function, applied per project.
  function scopeOf(scope) { return scope === undefined ? (here || "*") : scope; }
  function decideCards(scope) {
    const k = scopeOf(scope);
    const hand = state && state.handoffs ? state.handoffs.cards.filter(handWaiting).filter((c) => cardIn(c, k)) : [];
    const dec = board && board.decide ? board.decide.filter(counted).filter((c) => cardIn(c, k)) : [];
    return hand.length + dec.length;
  }
  function agentsNeeding(scope) { const k = scopeOf(scope); return state ? state.agents.filter((a) => a.running && a.needs_you && agentIn(a, k)).length : 0; }
  function needCount(scope) { return agentsNeeding(scope) + decideCards(scope); }

  // ---------- projects (pass 11) ----------
  // A project is a folder Lillignode has started agents in: its record says so (teams.projects.known),
  // and so does any agent of the workspace in it. Each has its own crew, Board, away line and count.
  // `here` is the project open, by its key; null is Home.
  const HERE = "lillignode.here";
  let here = null;
  function projKey(a) { return folderKey(a && (a.folder_shown || a.folder_path || a.folder)); }
  function agentIn(a, k) { return k === "*" || projKey(a) === k; }
  // The agent a card or hand-off belongs to, if it can be told; its project then is the agent's.
  function agentNamed(who) {
    if (!who || !state) return null;
    return state.agents.find((x) => x.label === who) || state.agents.find((x) => who.startsWith(x.name + " (")) || state.agents.find((x) => x.name === who) || null;
  }
  function cardAgent(c) { return agentNamed(c.raised_by) || agentNamed(c.from) || agentNamed(c.to_label) || agentNamed(c.to); }
  // A card no agent can be found for belongs to no project: it is shown, and counted, in each one.
  function cardIn(c, k) {
    if (k === "*") return true;
    if (c.extra && c.extra.crew_talk) return folderKey(c.extra.crew_talk.folder) === k;
    const a = cardAgent(c); return !a || projKey(a) === k;
  }
  const lastPart = (f) => String(f || "").split(/[\\/]+/).filter(Boolean).pop() || String(f || "");
  // Every project: from the record, and from the agents. Name, folder as shown, its agents, its lead,
  // when it was last used, and how many need you in it.
  function projectList() {
    const by = new Map();
    const put = (folder, used) => {
      const k = folderKey(folder); if (!k) return null;
      if (!by.has(k)) by.set(k, { key: k, folder, agents: [], used: 0 });
      const p = by.get(k); if (used) p.used = Math.max(p.used, used); return p;
    };
    const known = teams && teams.projects && teams.projects.known ? teams.projects.known : [];
    for (const r of known) put(r.folder, r.used_at);
    for (const a of state ? state.agents : []) {
      const p = put(a.folder_shown || a.folder_path || a.folder); if (!p) continue;
      p.agents.push(a);
      const at = a.reported_at != null ? a.reported_at : a.text_changed_at;
      if (at && state) p.used = Math.max(p.used, Date.now() - since(at));
    }
    const list = [...by.values()];
    // Names: the folder's last part, or more of it where two share one.
    for (const p of list) {
      const parts = p.folder.split(/[\\/]+/).filter(Boolean);
      let n = 1;
      while (n < parts.length && list.some((o) => o !== p && o.folder.split(/[\\/]+/).filter(Boolean).slice(-n).join("/").toLowerCase() === parts.slice(-n).join("/").toLowerCase())) n++;
      p.name = parts.slice(-n).join(p.folder.includes("\\") ? "\\" : "/") || p.folder;
      p.lead = p.agents.find((a) => a.lead && a.running) || p.agents.find((a) => a.lead) || null;
      p.need = needCount(p.key);
      p.running = p.agents.some((a) => a.running);
    }
    return list;
  }
  const projectByKey = (k) => projectList().find((p) => p.key === k) || null;
  // "active now", "last used 2d": from the agents' own reports and Lillignode's record.
  function usedWords(p) {
    if (p.running && p.agents.some((a) => a.running && stateOf(a) === "work")) return "active now";
    if (!p.used) return p.running ? "open" : "";
    const ago = short(Date.now() - p.used);
    return ago === "now" ? "active now" : "last used " + ago;
  }
  // The line under the message box belongs to one project: each keeps its own last line, and
  // another project never shows it.
  const saidBy = new Map();
  const trustNotes = new Map();
  // Words a project was started with, by its lead's key, until Lillignode says they were sent.
  const firstSent = new Map();
  // The agents the person asked for something from this page: typed to, or sent their first words.
  // Kept for the tab, so a result asked for in it stands out on the Board when it comes back.
  const personAsked = new Set(JSON.parse(sessionStorage.getItem("lillignode.asked") || "[]"));
  function askedOf(key) { personAsked.add(String(key)); try { sessionStorage.setItem("lillignode.asked", JSON.stringify([...personAsked])); } catch (_) {} }
  // The page is drawn at 90% size (body's zoom in next.css). A rectangle the browser measures is in
  // screen pixels; a place set in a style is in the page's own, which the zoom shrinks again. px() turns
  // the first into the second, so a menu opens under its button and not 10% short of it.
  const px = (v) => v / (parseFloat(getComputedStyle(document.body).zoom) || 1);
  function setHere(k) {
    const was = here;
    here = k || null; try { if (here) localStorage.setItem(HERE, here); else localStorage.removeItem(HERE); } catch {}
    if (was !== here) { const s = saidBy.get(here); if (s) drawSaid(s[0], s[1]); else $("said").replaceChildren(); }
  }
  const heldHere = new Set(); // hand-off cards the person put on Hold on this page
  const answering = new Set(); // agents whose option was just pressed, until Lillignode answers

  // ---------- header ----------
  const brand = $("brand");
  brand.addEventListener("click", () => openStart());
  // Inside a project: "Projects" (with the other projects' count) beside the mark goes home; then
  // "/ name ▾", the project menu, and the project's folder. On Home: the mark and "Lillignode".
  const crumbs = h("span", "crumbs"); crumbs.hidden = true;
  const projBtn = h("button", "proj"); projBtn.type = "button"; projBtn.id = "proj";
  projBtn.setAttribute("aria-haspopup", "menu"); projBtn.setAttribute("aria-expanded", "false");
  const projFolder = h("span", "pfold mono");
  crumbs.append(h("span", "sep", "/"), projBtn, projFolder);
  brand.after(crumbs);
  projBtn.addEventListener("click", (e) => { e.stopPropagation(); toggleProjMenu(); });
  const need = $("need");
  let brandSig = "";
  function drawHeader() {
    const n = needCount();
    const p = here ? projectByKey(here) : null;
    if (here && !p) { setHere(null); }
    const others = here ? needCount("*") - n : 0;
    const bsig = JSON.stringify([!!p, p && p.name, p && p.folder, others]);
    if (bsig !== brandSig) {
      brandSig = bsig;
      if (p) {
        const parts = [svg(MARK), h("span", "", "Projects")];
        if (others > 0) { const e = h("span", "else"); e.append(svg(SIGN.need), h("b", "", String(others)), h("span", "", "elsewhere")); parts.push(e); }
        brand.replaceChildren(...parts);
        brand.title = "All projects" + (others ? ": " + others + " need you in other projects" : "");
        brand.setAttribute("aria-label", brand.title);
        projBtn.replaceChildren(h("b", "", p.name), svg('<svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true"><path d="M2.5 4 5 6.5 7.5 4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>'));
        projBtn.title = "Switch project";
        projFolder.textContent = p.folder; projFolder.title = p.folder;
        find.placeholder = "Find in " + p.name;
        find.setAttribute("aria-label", "Find an agent in " + p.name + ", or in all projects");
      } else {
        brand.replaceChildren(svg(MARK), h("span", "", "Lillignode"));
        brand.title = "Home: your projects"; brand.setAttribute("aria-label", "Home: your projects");
        find.placeholder = "Find a project or agent";
        find.setAttribute("aria-label", "Find a project or agent");
      }
      crumbs.hidden = !p;
      fitCrumbs();
    }
    // Nothing to count yet (no project at all): the count waits until there is something to count.
    need.hidden = !here && !projectList().length && n === 0;
    const num = h("b", "num", String(n)); num.id = "num";
    keepEls(need, [svg(SIGN.need), num]);
    need.classList.toggle("on", filterNeed);
    need.setAttribute("aria-pressed", String(filterNeed));
    drawFilterBar(n);
    drawPlan();
    need.title = (n ? n + " need you" : "Nothing needs you") + (p ? " in " + p.name : here ? "" : ", in every project");
    // Beside it, finished work not yet seen, in text colour: it reaches someone on another tab.
    const fresh = $("fresh"), k = newCount();
    fresh.hidden = !k;
    if (k) { keepEls(fresh, [h("span", "dot"), h("b", "", String(k)), newPill()]); fresh.title = k + " finished, not yet seen"; fresh.setAttribute("aria-label", fresh.title); }
    $("offbtn").hidden = !(teams && teams.turning_off) || turnedOff;
    const lostBar = $("lost");
    if (turnedOff && lostAt !== null) { lostBar.hidden = false; lostBar.textContent = "Lillignode is off. To start it again, run lillignode in a terminal."; }
    else if (movedOn) { lostBar.hidden = false; lostBar.textContent = "This page's address has changed. Open the new one from Lillignode."; }
    else if (lostAt !== null) { lostBar.hidden = false; lostBar.textContent = "Lost contact " + short(Date.now() - lostAt).replace("now", "just now") + ". What you see is from then."; }
    else lostBar.hidden = true;
    document.body.classList.toggle("away", lostAt !== null || movedOn);
  }
  // The search box sits in the middle of the header, so the project's name and folder are given only
  // the room left of it: the folder, then the name, end in an ellipsis rather than run under it.
  function fitCrumbs() {
    crumbs.style.maxWidth = "";
    const box = $("search");
    if (crumbs.hidden || !box) return;
    const s = box.getBoundingClientRect(), c = crumbs.getBoundingClientRect();
    if (!s.width || s.left <= c.left) return;
    crumbs.style.maxWidth = Math.max(0, Math.floor(px(s.left - c.left) - 12)) + "px";
  }
  addEventListener("resize", fitCrumbs);
  need.addEventListener("click", () => {
    // On Home the count is every project's: it opens the first project that needs you.
    if (!here) { const p = projectList().filter((x) => x.need).sort((a, b) => b.need - a.need)[0]; if (p) { openProject(p.key); filterNeed = true; draw(); } return; }
    filterNeed = !filterNeed; draw();
  });
  // ---------- the project menu: every project by name, folder and its own count. Never their agents. ----------
  function toggleProjMenu(open) {
    let menu = $("pmenu");
    const want = open === undefined ? !menu : open;
    if (menu) menu.remove();
    projBtn.setAttribute("aria-expanded", String(want));
    if (!want) return;
    menu = h("div", "pmenu"); menu.id = "pmenu"; menu.setAttribute("role", "menu"); menu.setAttribute("aria-label", "Projects");
    const list = projectList().sort((a, b) => (b.need > 0) - (a.need > 0) || b.used - a.used);
    for (const p of list) {
      const it = h("button", "pm" + (p.key === here ? " cur" : "")); it.type = "button"; it.setAttribute("role", "menuitem");
      const t = h("span", "t"); t.append(h("b", "", p.name), h("span", "mono", p.folder));
      it.append(t, h("span", "grow"));
      if (p.key === here) it.append(h("span", "here", "here"));
      if (p.need) { const c = h("span", "pm-need"); c.append(svg(SIGN.need), h("b", "", String(p.need))); it.append(c); }
      else it.append(h("span", "age", usedWords(p).replace(/^last used /, "")));
      it.addEventListener("click", () => { toggleProjMenu(false); openProject(p.key); });
      menu.append(it);
    }
    const foot = h("div", "pm-foot");
    foot.append(btn("All projects", "qui", () => { toggleProjMenu(false); openStart(); }), btn("+ New project", "qui", () => { toggleProjMenu(false); openStart(); openNewProject({}); }));
    menu.append(foot);
    document.body.append(menu);
    const r = projBtn.getBoundingClientRect();
    menu.style.left = Math.max(8, px(r.left)) + "px"; menu.style.top = px(r.bottom) + 6 + "px";
    const first = menu.querySelector(".pm.cur") || menu.querySelector(".pm");
    if (first) first.focus();
    menu.addEventListener("keydown", (e) => {
      const items = [...menu.querySelectorAll("button")];
      const i = items.indexOf(document.activeElement);
      if (e.key === "ArrowDown") { e.preventDefault(); (items[i + 1] || items[0]).focus(); }
      if (e.key === "ArrowUp") { e.preventDefault(); (items[i - 1] || items[items.length - 1]).focus(); }
      if (e.key === "Escape") { e.stopPropagation(); toggleProjMenu(false); projBtn.focus(); }
    });
  }
  document.addEventListener("click", (e) => { const m = $("pmenu"); if (m && e.target.isConnected && !m.contains(e.target) && e.target !== projBtn) toggleProjMenu(false); });
  // Opens a project: its crew, its Board, its count. With an agent, that agent is shown.
  function openProject(k, agentKey) {
    // Whose box this is, read while that agent is still the one shown.
    const from = target();
    if (here !== k) { filterNeed = false; findWords = ""; find.value = ""; rightTab = "board"; workFor = null; }
    setHere(k);
    closeStart(); toggleProjMenu(false); closeFind();
    const p = projectByKey(k);
    const pick = agentKey != null ? agentKey : p && p.lead ? p.lead.key : p && p.agents.length ? p.agents[0].key : null;
    // Unsent words stay with the agent they were written for, across projects too.
    if (from !== pick) {
      if (msg.value.trim()) drafts.set(from, msg.value); else drafts.delete(from);
      const mine = pick != null ? drafts.get(pick) || "" : ""; if (pick != null) drafts.delete(pick);
      msg.value = mine; draftFor = mine ? pick : null;
    }
    chosen = pick;
    if (pick != null) document.body.classList.add("view-agent"); else document.body.classList.remove("view-agent", "view-board");
    boardSign = ""; topSig = null; brandSig = "";
    draw();
  }
  // ---------- the Plan pill (pass 7 screen 7, as far as real data goes) ----------
  // Per vendor of the agents here, only what an agent's own status report says: that it reached its
  // usage limit, and when that resets if it says. Nothing is shown as a share or a bar, and nothing
  // is estimated: otherwise "not reported".
  const planBtn = h("button", "plan", "Usage"); planBtn.type = "button"; planBtn.id = "plan";
  planBtn.setAttribute("aria-haspopup", "dialog"); planBtn.title = "What each vendor reports about your usage";
  need.before(planBtn);
  let planOpen = false;
  function planRows() {
    const by = new Map(), vendorOf = (a) => a.vendor || a.kind_name || "Unknown";
    for (const a of state ? state.agents : []) {
      const v = vendorOf(a);
      if (!by.has(v)) by.set(v, { vendor: v, kinds: new Set(), limit: null, agents: [] });
      const r = by.get(v); r.kinds.add(a.kind_name);
      if (a.running && a.state === "usage-limit") r.limit = a.label + ": " + (a.words || "at its usage limit");
    }
    // What the hub reads of the plan and of each agent's tokens: the one source, so the two never disagree.
    const hub = state && state.hub;
    for (const r of by.values()) {
      const p = hub && hub.plans.find((x) => x.vendor === r.vendor);
      if (p && p.known && p.windows.length) r.plan = (p.tier ? p.tier + " · " : "") + Math.round(Math.min(...p.windows.map((w) => w.left_percent))) + "% left";
      else if (p) { r.why = p.why; r.named = ((teams && teams.agents || []).find((k) => k.name === p.kind_name) || {}).plan; }
    }
    for (const pr of hub ? hub.projects : []) for (const x of pr.agents) {
      const a = state.agents.find((y) => y.key === x.agent), r = a && by.get(vendorOf(a));
      if (r) r.agents.push(x);
    }
    return [...by.values()];
  }
  // Before its first report of use, the plan's name is known from what the agent says of its sign-in.
  const planWords = (r) => r.limit || r.plan || (r.named ? r.named + " plan, use not reported yet" : "not reported");
  function drawPlan() {
    const rows = planRows();
    planBtn.classList.toggle("limit", rows.some((r) => r.limit));
    keepEls(planBtn, [h("span", "", "Usage")]);
    planBtn.title = rows.map((r) => r.vendor + ": " + planWords(r)).join("\n") || "What each vendor reports about your usage";
    let pop = $("planpop");
    if (!planOpen) { if (pop) pop.remove(); return; }
    if (!pop) { pop = h("div", "planpop"); pop.id = "planpop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", "Usage"); document.body.append(pop); }
    const list = h("div", "grp");
    for (const r of rows) {
      const li = h("div", "li"); li.append(h("b", "", r.vendor), h("span", "d", [...r.kinds].join(", ")), h("span", "v" + (r.limit || r.plan ? "" : " d"), planWords(r)));
      list.append(li);
      // Why it is not known, said where it is read, not only on hover.
      if (r.why && !r.plan && !r.limit) list.append(h("p", "d why", r.why));
      // Each agent's tokens, as its own program counts them: never added up across programs.
      for (const x of r.agents) {
        const t = h("div", "li tok"); t.append(h("span", "", x.name));
        if (x.tokens == null) t.append(h("span", "v d", "Unknown: " + (x.why || "not reported")));
        else t.append(h("span", "v", x.tokens.toLocaleString() + " tokens"));
        list.append(t);
      }
    }
    if (!rows.length) list.append(h("p", "d", "No agents yet."));
    // With the hub off nothing is read: said once, with the settings file's own problem where that is why.
    const settings = !state || state.hub ? [] : state.settings_problem
      ? [h("p", "d why", "The agent hub is off, because the settings file was not used. " + state.settings_problem)]
      : [h("p", "d why", "The agent hub is off, so plans and tokens are not read. Add \"hub\": true to the settings file, then start Lillignode again.")];
    keepEls(pop, [h("p", "h3", "Usage, as each vendor reports it"), list, ...settings,
      h("p", "d", "A plan and tokens are shown as each program reports them, the same reading as the hub. A limit shows when an agent's own status report says it reached one.")]);
    const r = planBtn.getBoundingClientRect(); pop.style.top = px(r.bottom) + 6 + "px"; pop.style.right = Math.max(8, px(innerWidth - r.right)) + "px";
  }
  planBtn.addEventListener("click", () => { planOpen = !planOpen; drawPlan(); });
  document.addEventListener("click", (e) => { if (planOpen && e.target.isConnected && !planBtn.contains(e.target) && !(e.target.closest && e.target.closest("#planpop"))) { planOpen = false; drawPlan(); } });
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
  find.addEventListener("input", () => { findWords = find.value.trim().toLowerCase(); drawSide(); drawFind(); });
  find.addEventListener("focus", () => drawFind());
  find.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { const first = $("findpop") && $("findpop").querySelector("button.hit"); if (first) { e.preventDefault(); first.click(); } }
    if (e.key === "ArrowDown") { const first = $("findpop") && $("findpop").querySelector("button"); if (first) { e.preventDefault(); first.focus(); } }
    if (e.key === "Escape") { closeFind(); }
  });
  function closeFind() { const pop = $("findpop"); if (pop) pop.remove(); }
  // What the search finds: projects and agents by name. Inside a project, its own agents first (the
  // list narrows to them); then every other project's matches at once, each under its project's name.
  // An agent in another project opens that project.
  function drawFind() {
    closeFind();
    const w = findWords;
    if (!w || !state) return;
    const pop = h("div", "findpop"); pop.id = "findpop"; pop.setAttribute("role", "listbox"); pop.setAttribute("aria-label", "Found");
    const list = projectList();
    const nameOf = (k) => { const p = list.find((x) => x.key === k); return p ? p.name : ""; };
    const agentHit = (a) => {
      const b = h("button", "hit"); b.type = "button"; b.setAttribute("role", "option");
      b.append(ico(progOf(a), a.lead), h("span", "nm", a.name), sign(stateOf(a)), h("span", "grow"), h("span", "d", nameOf(projKey(a))));
      b.addEventListener("click", () => { const k = projKey(a); find.value = ""; findWords = ""; closeFind(); openProject(k, a.key); });
      return b;
    };
    const match = (t) => String(t || "").toLowerCase().includes(w);
    const mine = here ? state.agents.filter((a) => agentIn(a, here) && match(a.name)) : [];
    const others = state.agents.filter((a) => !(here && agentIn(a, here)) && match(a.name));
    const projs = list.filter((p) => p.key !== here && (match(p.name) || match(p.folder)));
    if (here) {
      const p = list.find((x) => x.key === here);
      pop.append(h("p", "h", (mine.length ? mine.length : "Nothing") + " in " + (p ? p.name : "this project")));
      mine.forEach((a) => pop.append(agentHit(a)));
    }
    if (projs.length) { pop.append(h("p", "h", "Projects")); for (const p of projs) { const b = h("button", "hit"); b.type = "button"; b.setAttribute("role", "option"); b.append(h("b", "", p.name), h("span", "d mono", p.folder), h("span", "grow")); if (p.need) { const c = h("span", "pm-need"); c.append(svg(SIGN.need), h("b", "", String(p.need))); b.append(c); } b.addEventListener("click", () => { find.value = ""; findWords = ""; closeFind(); openProject(p.key); }); pop.append(b); } }
    // Each other project's agents under its own name, in the order the projects are listed.
    const groups = new Map();
    for (const a of others) { const k = projKey(a); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(a); }
    const order = [...groups.keys()].sort((x, y) => list.findIndex((p) => p.key === x) - list.findIndex((p) => p.key === y));
    for (const k of order) { const g = h("p", "h grp", "In " + (nameOf(k) || "another project")); pop.append(g); groups.get(k).forEach((a) => pop.append(agentHit(a))); }
    if (!projs.length && !others.length && !here) pop.append(h("p", "d", "No project or agent is called that."));
    document.body.append(pop);
    const r = $("search").getBoundingClientRect();
    pop.style.left = px(r.left) + "px"; pop.style.top = px(r.bottom) + 6 + "px"; pop.style.width = Math.max(300, px(r.width)) + "px";
    pop.addEventListener("keydown", (e) => {
      const items = [...pop.querySelectorAll("button")]; const i = items.indexOf(document.activeElement);
      if (e.key === "ArrowDown") { e.preventDefault(); (items[i + 1] || items[0]).focus(); }
      if (e.key === "ArrowUp") { e.preventDefault(); if (i <= 0) find.focus(); else items[i - 1].focus(); }
      if (e.key === "Escape") { closeFind(); find.focus(); }
    });
  }
  // A press inside that redrew it is not a press outside: the pressed button is gone from the page by now.
  document.addEventListener("click", (e) => { const pop = $("findpop"); if (pop && e.target.isConnected && !pop.contains(e.target) && !$("search").contains(e.target)) closeFind(); });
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
    top.append(h("span", "h3", "While you were away"), h("span", "grow"), btn("Got it", "qui", () => { catchup.open = false; catchup.expanded = false; drawSide(); }));
    box.append(top);
    for (const a of state.agents.filter((x) => agentIn(x, here || "*") && x.running && x.catch_up)) {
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
    let list = here ? state.agents.filter((a) => agentIn(a, here)) : state.agents;
    if (filterNeed) list = list.filter((a) => a.running && a.needs_you);
    if (findWords) list = list.filter((a) => (a.label || "").toLowerCase().includes(findWords));
    // Above the rows: the catch-up box, and a bar saying any filter is on and how to clear it.
    const mineAll = here ? state.agents.filter((a) => agentIn(a, here)) : state.agents;
    const showCatchup = catchup.open && mineAll.some((a) => a.running && a.catch_up);
    const onBoard = needCount() - agentsNeeding();
    const sig = JSON.stringify([showCatchup && mineAll.map((a) => [a.key, a.catch_up, a.words]), catchup.expanded, filterNeed, findWords, list.length, mineAll.length, onBoard, here, pinnedSig()]);
    if (sig !== topSig) {
      topSig = sig;
      const parts = [];
      const pin = pinned(); if (pin) parts.push(pin);
      if (showCatchup) parts.push(catchup.expanded ? catchupBox() : awayLine());
      if (findWords) parts.push(filterBar("Showing agents matching \u201c" + findWords + "\u201d.", () => { find.value = ""; findWords = ""; closeFind(); drawSide(); }));
      if (!list.length && !filterNeed) parts.push(h("p", "empty", mineAll.length ? "None." : here ? "No agents in this project yet. + Add starts one." : "No agents yet."));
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
    // Where each row is before the change: a row the change moves slides from there, a new row fades in.
    const was = rowsBox.children.length ? flow.places(rowsBox) : null;
    for (const [k, e] of rowEls) if (!keep.has(k)) { e.row.remove(); rowEls.delete(k); }
    list.forEach((a, i) => {
      const s = stateOf(a);
      const lastSeen = seen.get(a.key);
      const fresh = a.key !== shown && a.text_changed_at && lastSeen !== undefined && a.text_changed_at > lastSeen;
      const age = short(since(a.reported_at != null ? a.reported_at : a.text_changed_at));
      const rowSig = JSON.stringify([a.name, a.lead, a.kind, s, a.key === shown, fresh, age, a.label, a.words, a.helper_of]);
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
        // The name has a line to itself, so no status word can cut it short; its sign, its word and its
        // age are under it. Its project is the one open, so no folder.
        const who = h("span", "seatl"), how = h("span", "how");
        how.append(sign(s), h("span", "stw", WORD[s]), h("span", "grow"), h("span", "age", age));
        who.append(h("span", "nm", a.name), how);
        // Only the row's insides change: the row itself, and the keyboard on it, stay.
        row.replaceChildren(ico(progOf(a), a.lead), who);
        row.title = a.label + (a.helper_of ? ", helper of " + a.helper_of : "") + ": " + (a.words || WORD[s]) + " · " + modelLine(a, true);
      }
      const before = prevState.get(a.key);
      if (before && before !== s) {
        row.classList.remove("flash"); void row.offsetWidth; row.classList.add("flash");
        // The new sign and word come in where the old ones were.
        for (const part of row.querySelectorAll(".sg, .stw")) flow.enter(part, false, "--d-quick");
      }
      prevState.set(a.key, s);
      // In order; a row already in its place is not moved.
      if (rowsBox.children[i] !== row) rowsBox.insertBefore(row, rowsBox.children[i] || null);
    });
    if (was) for (const row of rowsBox.children) if (was.has(row)) flow.move(row, was.get(row)); else flow.enter(row);
    addBtn.hidden = !here;
  }
  // + Add, at the foot of the list: an agent, or a helper for the lead, in this project's folder.
  const addBtn = h("button", "add", "+ Add"); addBtn.type = "button"; addBtn.hidden = true;
  addBtn.setAttribute("aria-haspopup", "dialog");
  addBtn.addEventListener("click", () => openAdder());
  side.append(addBtn);
  // While away: one row, "While away: 2 updates · Show"; Show opens what each agent needs.
  function awayLine() {
    const n = state.agents.filter((a) => agentIn(a, here || "*") && a.running && a.catch_up).length;
    const b = h("button", "away"); b.type = "button";
    b.append(h("span", "", "While away:"), h("b", "", n + (n === 1 ? " update" : " updates")), h("span", "grow"), h("span", "show", "Show"));
    b.addEventListener("click", () => { catchup.expanded = true; topSig = null; drawSide(); });
    return b;
  }
  // On a phone, a decision waiting in this project sits above the list, one line, with the way to it.
  function pinnedSig() { const a = phone.matches && state ? state.agents.find((x) => agentIn(x, here || "*") && x.running && x.needs_you) : null; return a ? [a.key, a.question && a.question.title, a.words] : null; }
  function pinned() {
    if (!phone.matches || !state) return null;
    const a = state.agents.find((x) => agentIn(x, here || "*") && x.running && x.needs_you);
    if (!a) return null;
    const b = h("button", "waiting"); b.type = "button";
    const q = (a.question && (a.question.title || a.question.text)) || a.words || "needs you";
    const t = h("span", "t"); t.append(h("b", "", a.name), document.createTextNode(" asks: " + q));
    b.append(sign("need"), t, h("span", "grow"), h("span", "d", "Board \u203a"));
    b.addEventListener("click", () => $("tab-board").click());
    return b;
  }
  function choose(key) {
    // An agent in another project, or chosen from Home, opens its own project: a project only ever
    // shows its own agents and Board. openProject keeps the unsent words.
    const other = state ? state.agents.find((x) => x.key === key) : null;
    if (other && (projKey(other) !== here || !start.hidden)) { showTiles = false; openProject(projKey(other), key); if (lostAt === null && !movedOn && asked !== shownKey()) listen(); return; }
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
  let drawn = null, waitSaid = null;
  const lastScreens = new Map(), hists = new Map(); // by agent: its screen, and its history as drawn
  const term = $("term"), chead = $("chead");
  // What scrolled off the agent's screen, kept above it: rebuilt only when it changes.
  let hist = { key: null, n: null, el: null };
  // Scrolled back from the newest line: a way straight back to it.
  const latest = h("button", "btn sec latest", "Jump to latest ↓"); latest.type = "button"; latest.hidden = true;
  latest.title = "Back to the agent's newest lines (End)";
  const atLatest = () => term.scrollTop + term.clientHeight >= term.scrollHeight - 4;
  const toLatest = () => { term.scrollTop = term.scrollHeight; latest.hidden = true; };
  // Kept at the foot of the pane, over its right corner.
  const showLatest = (on) => {
    latest.hidden = !on;
    if (on) { latest.style.top = (term.offsetTop + term.offsetHeight - 40) + "px"; latest.style.right = (term.parentNode.clientWidth - term.offsetLeft - term.offsetWidth + 16) + "px"; }
  };
  latest.addEventListener("click", () => { toLatest(); if (paneKeys.on) paneIn.focus({ preventScroll: true }); });
  // At the latest when last scrolled stays at the latest when the pane changes size.
  let stuck = true;
  term.addEventListener("scroll", () => { stuck = atLatest(); showLatest(!stuck); });
  if (window.ResizeObserver) new ResizeObserver(() => { if (stuck && !atLatest()) toLatest(); }).observe(term);
  term.addEventListener("keydown", (e) => { if (!paneKeys.on && e.key === "End" && !e.ctrlKey) { e.preventDefault(); toLatest(); } });

  // ---------- typing in the pane ----------
  // A click in the agent's pane (or Enter while the pane has the keyboard) sends what is typed
  // there to that agent, key by key (Esc too), until a click elsewhere. An outline on the pane shows it has the keyboard.
  // Only where the page may type. Tabbing onto the pane alone does not start it.
  const shownAgent = () => (state ? state.agents.find((a) => a.key === shownKey()) : null);
  const paneKeys = { on: false, agent: null, queue: "", timer: null };
  term.parentNode.insertBefore(latest, term.nextSibling);
  // Typing goes to a hidden text box while the pane has the keyboard: it takes key presses and text
  // that comes as input (an input method, autocomplete, dictation, typing tools) alike.
  const paneIn = h("textarea", "sr panein"); paneIn.setAttribute("aria-label", "Typing to the agent in front"); paneIn.autocomplete = "off"; paneIn.spellcheck = false;
  term.parentNode.insertBefore(paneIn, term);
  const KEYS = { Escape: "\x1b", Enter: "\r", Backspace: "\x7f", Tab: "\t", ArrowUp: "\x1b[A", ArrowDown: "\x1b[B", ArrowRight: "\x1b[C", ArrowLeft: "\x1b[D", Delete: "\x1b[3~", Home: "\x1b[H", End: "\x1b[F", PageUp: "\x1b[5~", PageDown: "\x1b[6~" };
  function paneStart() {
    const a = shownAgent();
    if (!a) return;
    if (!state || !state.typing) { said("This page cannot type to your agents: \"page_can_type\" is off in Lillignode's settings."); return; }
    if (!a.running) { said(a.name + " has stopped; nothing can be typed to it."); return; }
    paneKeys.on = true; paneKeys.agent = a.key;
    term.classList.add("typing");
    paneIn.setAttribute("aria-label", "Typing to " + a.label);
    if (document.activeElement !== paneIn) paneIn.focus({ preventScroll: true });
  }
  function paneStop() {
    if (!paneKeys.on) return;
    paneFlush();
    paneKeys.on = false; paneKeys.agent = null;
    term.classList.remove("typing");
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
    if (!atLatest()) toLatest();
    paneKeys.queue += t.replace(/\n/g, "\r");
    if (!paneKeys.timer) paneKeys.timer = setTimeout(paneFlush, 40);
  });
  paneIn.addEventListener("compositionend", () => { paneIn.dispatchEvent(new Event("input")); });
  paneIn.addEventListener("keydown", (e) => {
    if (!paneKeys.on) return;
    // Esc is the agent's own key (it closes the agent's menus), so it goes to the agent. A click outside leaves.
    if (e.key === "Escape") e.stopPropagation();
    if (e.isComposing || e.metaKey) return;
    // Shift with Page Up, Page Down or End moves through what scrolled off; the agent is not sent them.
    if (e.shiftKey && (e.key === "PageUp" || e.key === "PageDown")) { e.preventDefault(); term.scrollBy(0, (e.key === "PageUp" ? -1 : 1) * term.clientHeight * 0.9); return; }
    if (e.shiftKey && e.key === "End") { e.preventDefault(); toLatest(); return; }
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
    // What is typed is seen: the pane goes back to the newest lines.
    if (!atLatest()) toLatest();
    paneKeys.queue += k;
    if (paneKeys.queue.length > 200) paneFlush();
    else if (!paneKeys.timer) paneKeys.timer = setTimeout(paneFlush, 40);
  });
  // Who makes the agent, and its model: always shown, in the one words signs.js gives it.
  // What a seat that needs you waits for: what it said, else the question read on its screen.
  // Its report's kind, but for "question": then the question's own words, when they are read.
  const waitsFor = (a) => (a.needs !== "question" && a.needs) || (a.needs_you && a.question && a.question.text) || a.needs || "";
  // Short where it is read at a glance; with the why where someone points at it.
  const modelLine = (a, why) => [a.vendor, modelWord(a, !!why)].filter(Boolean).join(" · ");
  // What the program of this agent's kind said about itself when Lillignode started (its sign-in).
  const kindOf = (a) => (teams && teams.agents ? teams.agents.find((x) => x.name === a.kind_name) : null) || {};
  // Its plan, or how it is billed: its start banner's words, else that sign-in answer.
  const planWord = (a) => {
    if (a.plan) return a.plan;
    const s = kindOf(a).sign_in || "";
    const m = s.match(/\((.+) plan\)$/) || s.match(/using (.+)$/) || s.match(/^signed in with (\S+)$/);
    return s === "not signed in" ? s : m ? m[1].replace(/^./, (c) => c.toUpperCase()) + (/ plan\)$/.test(s) ? " plan" : "") : "";
  };
  // Billed per use (an API key, not a plan): every turn costs money.
  const perUse = (plan) => /^API |api.?key/i.test(plan);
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
  // Start again, for an agent that has stopped: as the terminal's own key for it. Said on the line.
  const againBusy = new Set();
  function startAgain(a) {
    if (!state || !state.typing || againBusy.has(a.key)) return;
    againBusy.add(a.key); headSign = ""; drawConversation();
    fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: state.typing, run: state.run, agent: a.key, text: "", agreed: false, again: true }), signal: AbortSignal.timeout(10000) })
      .then((r) => r.json().catch(() => ({ words: "No answer from Lillignode." })))
      .then((heard) => said(heard.words || "", null, projKey(a)))
      .catch(() => said("No answer from Lillignode; it is not known whether " + a.name + " was started again.", null, projKey(a)))
      .finally(() => { againBusy.delete(a.key); headSign = ""; drawConversation(); });
  }
  function againButton(a, cls) {
    const b = btn(againBusy.has(a.key) ? "Starting…" : "Start again", cls, () => startAgain(a), state && state.typing ? "" : "This page cannot start your agents again.");
    b.title = "Start " + a.name + " again in " + (a.folder_shown || a.folder || "its folder");
    b.classList.add("again");
    return b;
  }
  // The header's buttons, kept from one redraw to the next while they would be the same: a press
  // and its release must land on one button, or the click is lost while the agent redraws.
  let headBtns = [], headSign = "", swapFrom = null;
  const headTall = new Map();
  function drawConversation() {
    const key = shownKey();
    const a = state && state.agents.find((x) => x.key === key);
    if (!a) { chead.replaceChildren(); headBtns = []; headSign = ""; swapFrom = null; term.replaceChildren(h("span", "note", state && state.agents.length ? "Choose an agent." : "No agents yet.")); drawn = null; drawComposer(null); return; }
    const now = () => (state && state.agents.find((x) => x.key === key)) || a;
    const btnSign = [key, a.name, a.lead ? 1 : 0, a.running ? 1 : 0, againBusy.has(key) ? 1 : 0, state && state.typing ? 1 : 0, teams && teams.starting ? 1 : 0, teams && teams.about ? 1 : 0, a.folder_shown || a.folder || ""].join("\u0001");
    if (btnSign !== headSign) {
      headSign = btnSign; headBtns = [];
      if (!a.running) headBtns.push(againButton(a, "pri"));
      // Its name, its standing instructions and removing it: one place, on the agent itself.
      if (state && state.typing) { const ed = btn("Edit", "qui", () => seatView(now())); ed.id = "seat-edit"; ed.title = "Rename " + a.name + ", give it standing instructions, or remove it"; headBtns.push(ed); }
      // Model: types the agent's own model command, where its kind takes one while it runs; the person picks there.
      const live = rowOf(a).model.live;
      if (live && a.running) { const m = btn("Model", "qui", () => send(key, live, false), state && state.typing ? "" : "This page cannot type to your agents."); if (!m.disabled) m.title = "Types " + live + " in " + a.name + ": pick its model there"; headBtns.push(m); }
      if (teams && teams.starting && a.running) { const sv = btn("Save as setup", "qui", () => saveSetup(now())); sv.title = "Keep the crew running in " + (a.folder_shown || a.folder) + " as a setup you can start again"; headBtns.push(sv); }
      if (a.lead) { const w = btn(a.name + "'s work", "qui", () => { workFor = key; boardSign = ""; document.body.classList.add("view-board"); document.body.classList.remove("view-agent"); drawBoard(); }); w.title = "What " + a.name + " was asked, handed off, and what is still out"; headBtns.push(w); }
      // Pass 6, screen 3: another agent for this agent's crew, in its folder.
      if (teams && teams.starting) { const add = btn("Add to crew", "qui", () => addToCrew(now())); add.title = "Start another agent in " + (a.folder_shown || a.folder || "this folder") + ", in this crew"; headBtns.push(add); }
      // With the hub on, About is the hub, opened on this agent's seat.
      if (state.hub) { const ab = btn("About " + a.name, "qui", () => { location.href = "hub?seat=" + key; }); ab.title = a.name + "'s model, plan, skills and tool servers, in the agent hub"; headBtns.push(ab); }
      else if (teams && teams.about) { const ab = btn("About " + a.name, "qui", () => aboutView(now())); ab.title = "What " + a.name + " is, what it can call, the files it reads, and its work: read only"; headBtns.push(ab); }
      // Each button carries what it was made for, so one made for another agent is never kept in its place.
      for (const b of headBtns) b.keepData = btnSign;
    }
    // The rest is made again and kept where it is drawn the same (the Working arc goes on turning);
    // the buttons stay where they are, last.
    const s = stateOf(a);
    const st = h("span", "state"); st.keep = "state";
    st.append(h("span", "age", short(since(a.reported_at != null ? a.reported_at : a.text_changed_at))), sign(s));
    if (s !== "work" && s !== "done" && s !== "idle") st.append(h("span", "", s === "need" ? "Needs you" + (a.needs ? ": " + a.needs : "") : s === "unknown" ? WORD.unknown : a.words || WORD[s]));
    const mdl = h("span", "dim model", modelLine(a));
    mdl.title = modelLine(a, true) + (a.model_from ? ". Read from " + a.model_from : "");
    const pw = planWord(a), pl = h("span", "plan-w" + (perUse(pw) ? " per-use" : pw === "not signed in" ? " out" : ""), perUse(pw) ? "⚠ " + pw : pw);
    pl.title = perUse(pw) ? "Billed per use: every turn is charged, not covered by a plan" : pw === "not signed in" ? "It is not signed in" : "Its plan";
    const nm = h("span", "nm", a.name); nm.keep = "nm";
    keepEls(chead, [ico(progOf(a), a.lead), nm, h("span", "dim", projName(a)), ...(a.helper_of ? [h("span", "dim", "helper of " + a.helper_of)] : []),
      mdl, ...(pw ? [pl] : []), h("span", "grow"), st, ...(a.from_home ? [h("span", "dim home", "runs in a home folder")] : []), ...headBtns]);
    // Another agent shown: its name fades in where the last one's was. Only the name; the rest of the
    // header, the arc in it and the keys are not held. (Browsers do not play a motion on a text box's
    // placeholder, so "Message <agent>" changes at once.) Its screen fades in with it, by the same length.
    const shownNm = chead.querySelector(".nm");
    const swapped = key !== swapFrom && swapFrom !== null;
    if (swapped && shownNm) playOnce(shownNm, "swap");
    swapFrom = key;
    // A header that took two rows while the agent ran keeps them once it stops: the pane does not move.
    // (Its tallest while running, as its state words come and go.)
    chead.style.minHeight = "";
    if (a.running) headTall.set(key, Math.max(headTall.get(key) || 0, parseFloat(getComputedStyle(chead).height))); else if (headTall.has(key)) chead.style.minHeight = headTall.get(key) + "px";
    seen.set(a.key, a.text_changed_at || 0);
    if (state.screen) lastScreens.set(state.screen.key, state.screen);
    // Its screen as last seen, until the one asked for comes: nothing blinks. Never seen, the pane is empty
    // that long, and says it waits only if it waits.
    const screen = lastScreens.get(key);
    if (swapped && screen || drawn === "none" && screen) flow.enter(term, false, "--m-swap");
    if (!screen) {
      if (drawn !== "none") { term.replaceChildren(); drawn = "none"; clearTimeout(waitSaid); waitSaid = setTimeout(() => { if (drawn === "none") term.replaceChildren(h("span", "note", "Waiting for its screen.")); }, 500); }
      if (a.program_note) { clearTimeout(waitSaid); term.replaceChildren(h("span", "note", a.program_note)); }
    } else {
      const text = JSON.stringify(screen);
      if (drawn !== text) {
        drawn = text;
        const atBottom = !term.firstChild || term.firstChild.classList.contains("note") || atLatest();
        const lineOf = (runs, more) => {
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
          line.append(more ? "\n" : "");
          return line;
        };
        // The history is drawn again only when it changed, or for another agent.
        if (hist.key !== key) { hist = hists.get(key) || { key, n: null, el: null }; hists.set(key, hist); }
        if (screen.history && screen.history_n !== hist.n) {
          hist.n = screen.history_n;
          hist.el = h("span", "hist");
          hist.el.append(...screen.history.map((runs) => lineOf(runs, true)));
        }
        const now = h("span", "live");
        now.append(...screen.lines.map((runs, row) => lineOf(runs, row + 1 < screen.lines.length)));
        term.replaceChildren(...(hist.el ? [hist.el] : []), now);
        fitTerm(screen);
        if (atBottom) toLatest(); else showLatest(true);
      }
    }
    drawStopped(a);
    drawComposer(a);
  }
  // In the pane, under its screen: a stopped agent says so, with Start again beside it. It takes the
  // message box's place and height, so the screen above it neither moves nor shrinks.
  let slotH = 0;
  function drawStopped(a) {
    let bar = $("stopped");
    if (!bar) { bar = h("div", "stopbar"); bar.id = "stopped"; bar.setAttribute("role", "status"); term.after(bar); }
    if (a.running) { bar.hidden = true; bar.replaceChildren(); bar.dataset.sig = ""; return; }
    const sig = [a.key, a.state, a.words || "", againBusy.has(a.key) ? 1 : 0, state && state.typing ? 1 : 0].join("");
    bar.hidden = false;
    bar.style.height = slotH ? slotH + "px" : "";
    if (bar.dataset.sig === sig) return;
    bar.dataset.sig = sig;
    bar.replaceChildren(sign(stateOf(a)), h("span", "", a.name + (a.words ? ": " + a.words : " has stopped.")), againButton(a, "pri"));
  }

  // The message box: only where the settings let this page type. From its first letter the
  // text is for the agent shown then, whatever comes to the front after (as the page beside it).
  const composer = $("composer"), msg = $("msg"), saidEl = $("said");
  let sending = false, asking = null, draftFor = null;
  const drafts = new Map();
  const target = () => (draftFor !== null ? draftFor : shownKey());
  function drawComposer() {
    const a = state && state.agents.find((x) => x.key === target());
    // For the stopped agent shown, its place is the stopped bar's; its words wait in it for Start again.
    const can = !!(state && state.typing && a);
    composer.hidden = !can || (!a.running && a.key === shownKey());
    if (!composer.hidden && composer.offsetHeight) slotH = composer.offsetHeight;
    if (a) msg.placeholder = a.running ? "Message " + a.name : a.name + " has stopped";
    $("enter").disabled = !!(a && !a.running);
    $("send").disabled = sending || !msg.value.trim();
    $("enter").title = a ? "Press Enter in " + a.name : "";
    // Lines Lillignode holds for this agent's information: shown here, typed only with the next message.
    const held = (can && a.running && a.held) || [];
    const hn = $("heldnote"), words = held.length ? "With your next message to " + a.name + ", Lillignode adds: " + held.join(" ") : "";
    if (hn.textContent !== words) hn.textContent = words;
    hn.hidden = !held.length;
  }
  // Said in the project open, unless another is named.
  function said(words, ask, at) {
    const k = at === undefined ? here : at;
    // What Lillignode did for the project (its trust question answered) is said once, then goes.
    const note = trustNotes.get(k); if (note && !words.includes(note)) words += " " + note;
    trustNotes.delete(k);
    saidBy.set(k, [words, ask]);
    if (k === here) drawSaid(words, ask);
  }
  function drawSaid(words, ask) {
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
        else { if (heard.outcome === "sent") askedOf(agent); if (heard.outcome === "sent" && !enter && msg.value === text) { msg.value = ""; draftFor = null; } said(heard.words); }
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
      // What the record gives, each labelled; what it leaves out, named once in one line.
      const list = h("dl", "quote parts whole"), missing = [];
      // Its own words first: they are the answer itself, and end with the facts listed here.
      const all = shownWords(c.words), facts = RECORD_FIELDS.filter(([, k]) => f[k]).map(([label, k]) => "\n" + label + ": " + shownWords(String(f[k]).trim())).join("");
      const said = (facts && all.endsWith(facts) ? all.slice(0, -facts.length) : all).split("\n").slice(1).join("\n").trim();
      if (said) sheet.append(h("div", "quote", said));
      for (const [label, k] of RECORD_FIELDS) {
        if (!f[k]) { missing.push(label); continue; }
        const dd = h("dd", "", f[k]);
        if (k === "path" && canOpen(c)) dd.append(" ", openBtn(c));
        list.append(h("dt", "", label), dd);
      }
      if (list.children.length) sheet.append(list);
      if (missing.length) sheet.append(h("p", "d notgiven", "Not given: " + missing.join(", ") + "."));
      sheet.append(openSaid(c));
    } else sheet.append(h("div", "quote", shownWords(c.words)));
    sheet.append(h("p", "d", "From " + (c.from || "an agent not said") + " · " + short(since(c.made_at)) + " · " + (c.state === "dismissed" ? "done" : c.state)));
    // Finished work can be sent back from its record, whether or not it waited: what to change goes with it.
    // One that waits on the person is accepted here too.
    if (f && state.handoffs && state.handoffs.token) {
      const acts = h("div", "acts");
      // The record sits above the Board, so nothing moves under its buttons: they are taken at once.
      // Once Lillignode has the answer, a tick draws in on Accept and the record closes as it ends; a key or
      // a click meanwhile is taken as ever. Anything but "sent" closes it at once, and the Board says why.
      if (waitsOnYou(c)) {
        const ok = btn("Accept", "pri", () => {
          if (ok.classList.contains("ticked")) return;
          hand({ action: "accept", id: c.id, check: c.check }, true).then((heard) => {
            const close = () => { if (review.firstChild === sheet) closeReview(); };
            if (!heard || heard.outcome !== "sent" || matchMedia("(prefers-reduced-motion: reduce)").matches) return close();
            ok.classList.add("ticked");
            ok.append(svg('<svg class="tick" width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="m3.6 8.4 3 3 6-6.6" pathLength="1" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>'));
            setTimeout(close, motionMs("--m-tick"));
          });
        });
        acts.append(ok);
      }
      if (c.tied) acts.append(btn("Send back", "sec", () => {
        const box = h("textarea"); box.placeholder = "What to change (optional)"; box.maxLength = 2000;
        const go = btn("Send back", "pri", () => hand({ action: "send-back", id: c.id, check: c.check, words: box.value }, true).then(closeReview));
        const row = h("div", "acts"); row.append(go, btn("Cancel", "qui", closeReview));
        acts.replaceWith(box, row); box.focus();
      }));
      sheet.append(acts);
    }
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
    markSeen(c);
  }
  // ---------- Edit an agent ----------
  // One place for what the person changes about an agent: its name, its standing instructions
  // (Lillignode keeps them and sends them as its first message when it starts a new conversation;
  // nothing is written into the agent's own files), and removing it, asked first, as the window does.
  function seatPost(action, a, words) {
    if (!state || !state.typing) return Promise.resolve({ outcome: "refused", words: "This page cannot change your agents." });
    return post("seat", { token: state.typing, action, id: String(a.key), words: words || "" });
  }
  function seatView(a0, saidBefore, renamedTo) {
    const review = $("review");
    const now = () => (state && state.agents.find((x) => x.key === a0.key)) || null;
    // Just renamed, before the next copy of state comes: drawn under the new name.
    const a = Object.assign({}, now() || a0, renamedTo ? { name: renamedTo } : {});
    const sheet = h("div", "sheet seat");
    const top = h("div", "top"); top.append(h("h2", "", "Edit " + a.name), h("span", "grow"), btn("\u00d7", "qui", closeReview)); sheet.append(top);
    const out = h("p", "why", ""); out.setAttribute("role", "status");
    const tell = (heard) => { out.textContent = heard.words || ""; };
    // Name.
    const nameBox = h("input", "field"); nameBox.id = "seat-name"; nameBox.value = a.name; nameBox.maxLength = 40; nameBox.setAttribute("aria-label", "Name");
    const rename = btn("Rename", "sec", () => seatPost("rename", a, nameBox.value).then((heard) => { if (heard.outcome === "sent") seatView(a0, heard, nameBox.value.trim()); else tell(heard); }));
    nameBox.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); rename.click(); } });
    const namePart = h("div", "about-part"); namePart.append(h("h3", "", "Name"), h("p", "d", "Shown in the agent list, on the Board, in hand-offs and to the crew."));
    const nameRow = h("div", "acts"); nameRow.append(nameBox, rename); namePart.append(nameRow);
    // Standing instructions.
    const words = h("textarea", "field"); words.id = "seat-words"; words.value = a.instructions || ""; words.maxLength = 4000; words.placeholder = "For example: Answer briefly. Run the tests before you say a change is done.";
    words.setAttribute("aria-label", "Standing instructions");
    const keep = btn("Save instructions", "sec", () => seatPost("instructions", a, words.value).then(tell));
    const insPart = h("div", "about-part"); insPart.append(h("h3", "", "Standing instructions"),
      h("p", "d", "Lillignode keeps these and sends them as " + a.name + "\u2019s first message each time it starts a new conversation. You see them here and can change them. Nothing is written into its own files."), words);
    const insRow = h("div", "acts"); insRow.append(keep); insPart.append(insRow);
    // Removing it: the words say what it leaves undone, then a second press removes it.
    const remPart = h("div", "about-part"); remPart.append(h("h3", "", "Remove"));
    const asked = h("p", "d", "");
    const remRow = h("div", "acts");
    const ask = btn("Remove " + a.name + "\u2026", "sec", () => seatPost("remove-ask", a).then((heard) => {
      if (heard.outcome !== "ask") return tell(heard);
      asked.textContent = heard.words;
      const yes = btn("Remove", "pri", () => seatPost("remove", a).then((done) => { if (done.outcome === "sent") { closeReview(); said(done.words); } else tell(done); }));
      yes.id = "seat-remove-yes";
      remRow.replaceChildren(yes, btn("Cancel", "qui", () => { asked.textContent = ""; remRow.replaceChildren(ask); }));
      yes.focus();
    }));
    ask.id = "seat-remove";
    remRow.append(ask); remPart.append(asked, remRow);
    sheet.append(namePart, insPart, remPart, out);
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
    if (saidBefore) tell(saidBefore);
    nameBox.focus(); nameBox.select();
  }
  // ---------- About an agent ----------
  // Read only: what it is, the tool servers it can call, the instruction, memory and skill files it
  // reads (each opens as text here), and its finished work and hand-offs. Nothing here changes a setting.
  // Each part's button types the agent's own command for it into its pane, as its kind's row names
  // it: its own screen does the managing. Tool servers show plugins too.
  const commandsFor = (a, ids) => (rowOf(a).inventory || []).filter((x) => ids.includes(x.id) && x.command).map((x) => x.command);
  function manageButtons(a, part) {
    const cmds = commandsFor(a, part === "servers" ? ["servers", "plugins"] : [part]);
    if (!cmds.length || !a.running || !state || !state.typing) return [];
    const box = h("div", "cmds");
    for (const c of cmds) {
      const b = btn(c, "sec cmd", () => { closeReview(); choose(a.key); send(a.key, c, false, false); });
      b.title = "Types " + c + " into " + a.name + "'s pane, where its own screen for it opens";
      box.append(b);
    }
    return [box];
  }
  function aboutView(a) {
    const review = $("review");
    const sheet = h("div", "sheet about");
    const top = h("div", "top"); top.append(h("h2", "", "About " + a.name), h("span", "grow"), btn("\u00d7", "qui", closeReview)); sheet.append(top);
    const s0 = stateOf(a);
    const facts = h("dl", "quote parts");
    const heardAgo = since(a.reported_at != null ? a.reported_at : a.text_changed_at);
    for (const [label, value] of [
      ["Made by", a.vendor || "not said"],
      ["Model", a.model ? a.model + (a.model_from ? " (read from " + a.model_from + ")" : "") : modelWord(a) || "not read"],
      ["Kind", (a.kind_name || "a program") + (a.agent_version ? " " + a.agent_version + " (read from its start banner)" : "")],
      ["Plan", a.plan ? a.plan + " (read from its start banner)" : "not shown"],
      ["Permission mode", a.permission_mode ? a.permission_mode + " (read from " + a.permission_mode_from + ")" : "not shown on its screen"],
      ["Folder", a.folder_shown || a.folder || "not said"],
      ["State", s0 === "need" ? "Needs you" + (a.needs ? ": " + a.needs : "") : a.words || WORD[s0] || s0],
      ["Last heard from", heardAgo == null ? "not yet" : short(heardAgo) === "now" ? "just now" : short(heardAgo) + " ago"],
    ]) facts.append(h("dt", "", label), h("dd", "", value));
    sheet.append(facts);
    const servers = h("div", "about-part"); servers.append(h("h3", "", "Tool servers and plugins"), h("p", "d", "Reading\u2026"));
    const skills = h("div", "about-part"); skills.append(h("h3", "", "Skills"), h("p", "d", "Reading\u2026"));
    const hooks = h("div", "about-part"); hooks.append(h("h3", "", "Hooks"), h("p", "d", "Reading\u2026"));
    const tasks = h("div", "about-part"); tasks.append(h("h3", "", "Scheduled and automated tasks"), h("p", "d", "Reading\u2026"));
    const files = h("div", "about-part"); files.append(h("h3", "", "Files it reads"), h("p", "d", "Reading\u2026"));
    const work = h("div", "about-part"); work.append(h("h3", "", "Finished work and hand-offs"));
    const mineCard = (c) => [a.label, a.name].includes(c.from) || [a.label, a.name].includes(c.to) || c.to_label === a.label;
    const cards = ((state && state.handoffs && state.handoffs.cards) || []).filter(mineCard);
    if (!cards.length) work.append(h("p", "d", "None yet."));
    for (const c of cards) {
      const f = c.extra && c.extra.finished;
      const row = h("div", "li");
      // A record's own "Result: " is not said twice ("Finished: Result: …").
      const title = f ? recTitle(c) : shownWords(c.words).split("\n")[0];
      const by = c.from === a.label || c.from === a.name ? "from " + a.name : "to " + a.name + (c.from ? ", from " + c.from : "");
      row.append(sign(f ? "done" : stateOf(a) === "need" && c.state === "waiting" ? "need" : "idle"), h("span", "wk", (f ? "Finished: " : "Hand-off: ") + title), h("span", "d", by + " \u00b7 " + (c.state === "dismissed" ? "done" : c.state)), h("span", "age v", short(since(c.made_at))));
      if (f) { const look = btn("Record", "qui", () => recordView(c)); row.append(look); if (f.path && canOpen(c)) row.append(openBtn(c)); }
      work.append(row);
      if (f && f.path) work.append(openSaid(c));
    }
    sheet.append(servers, skills, hooks, tasks, files, work, h("p", "d", "Read only. Nothing on this page changes a setting; a command button opens the agent's own screen for it, in its pane."));
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
    fetch("about?agent=" + a.key, { cache: "no-store", signal: AbortSignal.timeout(10000) })
      .then((r) => (r.ok ? r.json() : r.text().then((t) => ({ problem: t }))))
      .then((x) => {
        servers.replaceChildren(h("h3", "", "Tool servers and plugins"));
        if (x.servers_problem || x.problem) servers.append(h("p", "d", x.servers_problem || x.problem));
        for (const sv of x.servers || []) { const row = h("div", "li"); row.append(h("b", "", sv.name), h("span", "d", sv.scope + " \u00b7 " + sv.state), h("span", "d mono", sv.program)); servers.append(row); }
        if (x.servers && !x.servers.length && !x.servers_problem) servers.append(h("p", "d", "None in " + (x.servers_from || "its settings") + "."));
        else if (x.servers_from) servers.append(h("p", "d", "As " + x.servers_from + " list them."));
        if (x.plugins && x.plugins.length) {
          servers.append(h("h4", "", "Plugins"));
          for (const p of x.plugins) { const row = h("div", "li"); row.append(h("b", "", p.name), h("span", "d", p.state)); servers.append(row); }
        } else if ((rowOf(a).inventory || []).some((x) => x.id === "plugins")) servers.append(h("p", "d", "No plugins in its settings."));
        servers.append(...manageButtons(a, "servers"));
        for (const [part, list, unread, key] of [[skills, x.skills, "Lillignode does not know where this program keeps its skills.", "skills"], [hooks, x.hooks, "Lillignode does not know where this program keeps its hooks.", "hooks"], [tasks, x.tasks, null, ""]]) {
          part.replaceChildren(part.firstChild);
          if (list == null) part.append(h("p", "d", unread));
          else if (!list.length) part.append(h("p", "d", "None found in its files."));
          else for (const n of list) { const row = h("div", "li"); row.append(h("b", "", n.name), h("span", "d", [n.what, n.whose].filter(Boolean).join(" \u00b7 "))); part.append(row); }
          part.append(...manageButtons(a, key));
        }
        files.replaceChildren(h("h3", "", "Files it reads"));
        const list = x.files || [];
        if (!list.length) files.append(h("p", "d", x.problem || "None found where " + (a.kind_name || "it") + " reads them."));
        let group = null;
        list.forEach((f, i) => {
          if (f.group !== group) { group = f.group; files.append(h("h4", "", group)); }
          const row = h("div", "li");
          row.append(h("span", "mono", f.path), h("span", "d", f.whose), h("span", "grow"), btn("Read", "sec open", () => readAboutFile(a, i, f)));
          files.append(row);
        });
      })
      .catch(() => { servers.replaceChildren(h("h3", "", "Tool servers and plugins"), h("p", "d", "Lillignode did not answer.")); for (const p of [skills, hooks, tasks]) p.replaceChildren(p.firstChild); files.replaceChildren(h("h3", "", "Files it reads")); });
  }
  // One of its files, as text, read only; Back returns to About.
  function readAboutFile(a, i, f) {
    const review = $("review");
    const sheet = h("div", "sheet about");
    const top = h("div", "top"); top.append(h("h2", "mono", f.path), h("span", "grow"), btn("Back", "qui", () => aboutView((state && state.agents.find((x) => x.key === a.key)) || a)), btn("\u00d7", "qui", closeReview)); sheet.append(top);
    const body = h("pre", "filetext", "Reading\u2026"); sheet.append(body, h("p", "d", "Read only: " + f.group.toLowerCase() + ", in " + f.whose + "."));
    review.replaceChildren(sheet); review.hidden = false;
    fetch("about?agent=" + a.key + "&file=" + i + "&check=" + f.check, { cache: "no-store", signal: AbortSignal.timeout(10000) })
      .then((r) => (r.ok ? r.json() : r.text().then((t) => ({ problem: t }))))
      .then((x) => { body.textContent = x.problem ? x.problem : x.text + (x.cut ? "\n\n[Only the first 256 KB is shown.]" : ""); })
      .catch(() => { body.textContent = "Lillignode did not answer."; });
  }
  // A file a finished record names: opened with its own program on this machine, only on this press,
  // and only as Lillignode allows (inside the agent's folder; a kind not known to be safe shows its
  // folder instead). What happened is said.
  const openWords = new Map();
  function openSaid(c) { const p = h("p", "d opensaid"); p.setAttribute("role", "status"); p.dataset.card = c.id; p.textContent = openWords.get(c.id) || ""; p.hidden = !p.textContent; return p; }
  // Open stands only where Lillignode says the place can be opened now (a file or a folder in the agent's folder).
  const canOpen = (c) => !!(state && state.handoffs && state.handoffs.token) && c.openable === true;
  function openBtn(c) {
    const b = btn("Open", "sec sm open", () => {
      if (!state || !state.handoffs || !state.handoffs.token) return;
      b.disabled = true;
      post("handoff", { token: state.handoffs.token, action: "open", id: c.id, check: c.check }).then((heard) => {
        b.disabled = false;
        openWords.set(c.id, heard.words || (heard.outcome === "sent" ? "Opened." : "Not opened."));
        for (const p of document.querySelectorAll(".opensaid")) if (p.dataset.card === c.id) { p.textContent = openWords.get(c.id); p.hidden = false; }
      }).catch(() => { b.disabled = false; });
    });
    b.title = "Open " + c.extra.finished.path + " on the machine Lillignode runs on: a document, picture or text file with its own program; a folder, or any other kind of file, by showing the folder";
    return b;
  }
  const RECORD_FIELDS = [["Asked", "asked"], ["Why", "why"], ["Changed", "changed"], ["Before", "before"], ["After", "after"], ["Checked", "checked"], ["Where", "path"]];
  // A finished record from an agent the person asked something of on this page: the result they
  // asked for, so it stands out: an accent edge, its title, one line, and Open first.
  function askedFor(c) {
    const from = state.agents.find((a) => c.from && (c.from === a.label || c.from === a.name || c.from.startsWith(a.name + " (")));
    return !!from && personAsked.has(String(from.key));
  }
  const recTitle = (c) => shownWords(c.words).split("\n")[0].replace(/^Result: /, "");
  const newPill = () => h("span", "newp", "new");
  // A result arriving: the gnome, "<agent> finished" and "new", the title, one line of proof,
  // and one button, Open it. Accept and Send back are in the record it opens.
  function loudCard(c) {
    const f = c.extra.finished, by = cardAgent(c);
    const card = h("div", "card loud"); card.tabIndex = 0; card.dataset.id = c.id;
    // Its gnome stops when the card leaves the Board, or when a card already there is kept in its place.
    const g = h("div", "lg"), gnome = sprite.mount(g, "done", !!(by && by.lead), TILE_SPRITE, 1); g.forget = () => sprite.forget(gnome);
    const body = h("div", "lb");
    const who = h("div", "who"); if (by) who.append(ico(progOf(by), by.lead)); who.append(h("span", "", (by ? by.name : c.from || "An agent") + " finished"), newPill());
    body.append(who, h("div", "lt", recTitle(c)));
    const proof = f.checked || f.changed || f.after || f.why || f.path || shownWords(c.words).split("\n").slice(1).join(" ").trim();
    if (proof) { const p = h("div", "proof"); p.append(sign("done"), h("span", "", proof)); body.append(p); }
    const acts = h("div", "acts"); acts.append(btn("Open it", "pri", () => recordView(c))); body.append(acts);
    card.append(g, body);
    return card;
  }
  // Seen, a record that still waits on the person: a row on the Board, counted, until it is answered.
  function waitingRow(c) {
    const n = h("button", "note rec-line"); n.type = "button"; n.title = "Open the record to accept it or send it back"; n.dataset.id = c.id;
    n.append(sign("need"), h("span", "grow", recTitle(c) + " \u00b7 " + ((cardAgent(c) || {}).name || c.from || "an agent not said")), h("span", "age", short(since(c.made_at))));
    n.addEventListener("click", () => recordView(c));
    return n;
  }
  // Seen once it has been on screen ten seconds, in a focused window; never while unseen.
  const onScreenMs = new Map();
  setInterval(() => {
    if (document.visibilityState !== "visible" || !document.hasFocus() || !$("review").hidden) return;
    for (const el of boardEl.querySelectorAll(".card.loud")) {
      const r = el.getBoundingClientRect();
      if (!el.offsetParent || r.bottom <= 0 || r.top >= innerHeight || r.height === 0) continue;
      const ms = (onScreenMs.get(el.dataset.id) || 0) + 1000; onScreenMs.set(el.dataset.id, ms);
      const c = ms >= 10000 && state && state.handoffs && state.handoffs.cards.find((x) => x.id === el.dataset.id);
      if (c) markSeen(c);
    }
  }, 1000);
  // ---------- crew talk ----------
  // The agent a crew talk line names, in the project of the folder given.
  function talkAgent(name, folder) { return state.agents.find((a) => a.name === name && folderKey(proj(a)) === folderKey(folder)) || null; }
  function talkIco(name, folder) { const a = talkAgent(name, folder); return a ? ico(progOf(a), a.lead) : ico("spark", false); }
  const TALK_IC = {
    say: '<svg width="14" height="14" viewBox="0 0 14 14" fill="none"><path d="M2.5 3.5h9v5.5h-5L4 11.5V9H2.5z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/></svg>',
    file: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><path d="M3 1.5h4l2 2v7H3z" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/></svg>',
    arrow: '<svg width="10" height="10" viewBox="0 0 10 10" fill="none"><path d="M1.5 5h7M6 2.5 8.5 5 6 7.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    pause: '<svg width="12" height="12" viewBox="0 0 12 12"><rect x="3" y="2.5" width="2" height="7" rx=".6" fill="currentColor"/><rect x="7" y="2.5" width="2" height="7" rx=".6" fill="currentColor"/></svg>',
    play: '<svg width="12" height="12" viewBox="0 0 12 12"><path d="M3.5 2.5v7l6-3.5z" fill="currentColor"/></svg>',
  };
  function talkPair(a, z, folder, named) {
    const e = h("span", "pr" + (named ? " nm2" : ""));
    e.append(talkIco(a, folder)); if (named) e.append(h("b", "", a));
    e.append(svg(TALK_IC.arrow), talkIco(z, folder)); if (named) e.append(h("b", "", z));
    return e;
  }
  function dots(n, of, full) {
    const e = h("span", "dots" + (full ? " full" : ""));
    for (let i = 0; i < of; i++) e.append(h("i", i < n ? "f" : ""));
    return e;
  }
  // The project's talk: the count and its meter, the two bounds as dots, the last five lines,
  // and Pause (Resume once held), always on screen while crew talk is on.
  function talkPanel(folder) {
    const on = state.crew_talk, b = on.bounds;
    const t = on.talks.find((x) => folderKey(x.folder) === folderKey(folder)) || { folder, count: 0, limit: b.messages, in_a_row: null, quiet: 0, held: null, tripped: false, auto: true, lines: [], earlier: 0 };
    const box = h("section", "talk"); box.setAttribute("aria-label", "Crew talk");
    const hd = h("div", "hd");
    const cnt = h("span", "cnt", String(t.count)); cnt.append(h("span", "", " of " + t.limit));
    hd.append(svg(TALK_IC.say), h("b", "", "Crew talk"), cnt, h("span", "grow"));
    const held = !!t.held;
    const pb = btn("", "sec sm", () => hand({ action: held ? "crew-resume" : "crew-pause", to: t.folder }, true));
    pb.append(svg(held ? TALK_IC.play : TALK_IC.pause), document.createTextNode(held ? " Resume" : " Pause"));
    pb.title = held ? "Pass what is held and go on" : "Hold every crew message in this project until you press Resume";
    hd.append(pb);
    box.append(hd);
    const cells = Math.min(Math.max(t.limit, 1), 60);
    const meter = h("div", "meter"); meter.title = t.count + " of " + t.limit; meter.style.gridTemplateColumns = "repeat(" + cells + ",1fr)";
    for (let i = 0; i < cells; i++) meter.append(h("i", i < t.count ? "f" : i === t.count && held ? "h" : ""));
    box.append(meter);
    const bounds = h("div", "bounds");
    const row = h("span", "b"); row.title = "the same two agents, back and forth";
    const n = t.in_a_row ? Math.min(t.in_a_row.n, b.turns) : 0;
    if (t.in_a_row) row.append(talkPair(t.in_a_row.a, t.in_a_row.z, t.folder, false));
    row.append(dots(n, b.turns, n >= b.turns && t.tripped), h("span", "", n + " of " + b.turns + " in a row"));
    const quiet = h("span", "b"); quiet.title = "messages since a file in the project changed";
    const q = Math.min(t.quiet, b.no_progress);
    quiet.append(svg(TALK_IC.file), dots(q, b.no_progress, q >= b.no_progress && t.tripped), h("span", "", q + " of " + b.no_progress + " with no change"));
    bounds.append(row, quiet);
    box.append(bounds);
    // Who decides each hand-off here: at once by default, with the words that always ask said beside it.
    const ask = h("p", "d auto", t.auto ? "Hand-offs here go at once. " : "You approve each hand-off here. ");
    const sw = h("button", "lnk", t.auto ? "Ask me first" : "Send at once"); sw.type = "button";
    sw.title = t.auto ? "Money, pushing, publishing, production and common delete words still ask, but not every case is caught" : "Hand-offs between this project's agents go without a card to approve";
    sw.addEventListener("click", () => hand({ action: t.auto ? "crew-ask" : "crew-pass", to: t.folder }, true));
    ask.append(sw); box.append(ask);
    if (t.held && !t.tripped) box.append(h("p", "d auto", "Held: " + t.held + "."));
    if (t.lines.length) {
      const stream = h("div", "stream");
      const earlier = t.earlier + Math.max(0, t.lines.length - 5);
      if (earlier) stream.append(h("div", "earlier", earlier + " earlier"));
      for (const l of t.lines.slice(-5)) {
        const ln = h("div", "ln" + (l.held ? " held" : l.dropped ? " dropped" : ""));
        ln.append(talkPair(l.from, l.to, t.folder, true), h("span", "w", l.words), h("span", "a", l.held ? "held" : l.dropped ? "not sent" : short(since(l.at))));
        ln.title = l.from + " to " + l.to + ": " + l.words + (l.dropped ? " (not sent: you stopped it or told them something)" : "");
        stream.append(ln);
      }
      box.append(stream);
    }
    return box;
  }
  // A bound reached: who was talking, the last subject, why it stopped, and three answers.
  function talkCard(c) {
    const x = c.extra.crew_talk, pair = x.pair || [];
    const card = h("div", "card talkcard"); card.tabIndex = 0; card.dataset.id = c.id;
    const kind = h("div", "kind"); kind.append(sign("need"), h("span", "", "Crew talk stopped"));
    if (pair.length === 2) kind.append(talkPair(pair[0], pair[1], x.folder, false));
    card.append(kind);
    const lines = shownWords(c.words).split("\n");
    card.append(h("div", "ti", lines[2] || x.why));
    const last = lines.find((l) => l.startsWith("Last: "));
    if (last) card.append(h("div", "meta", last));
    if (!state.handoffs.token) return card;
    const reply = (action, words) => hand({ action, id: c.id, check: c.check, words: words || "" });
    if (revising === "tell:" + c.id) {
      const form = h("div", "tellf");
      const to = h("div", "to", "To");
      for (const name of pair) to.append(talkIco(name, x.folder), h("span", "", name));
      const box = h("textarea", "in"); box.value = wordsDraft; box.maxLength = 2000; box.placeholder = "What to tell both of them";
      box.addEventListener("input", () => { wordsDraft = box.value; });
      const acts = h("div", "acts");
      acts.append(btn("Send and go on", "pri", () => reply("tell", wordsDraft).then((heard) => {
        // hand() redrew with the form still open, and its box took the focus back: put it away and redraw.
        if (heard && heard.outcome === "sent") { revising = null; wordsDraft = ""; if (document.activeElement) document.activeElement.blur(); boardSign = ""; drawBoard(); }
      })),
        btn("Back", "sec", () => { revising = null; boardSign = ""; drawBoard(); }));
      form.append(to, box, acts);
      card.append(form);
      setTimeout(() => box.focus(), 0);
      return card;
    }
    const acts = h("div", "acts");
    acts.append(btn("Tell them something", "pri", () => { revising = "tell:" + c.id; wordsDraft = ""; boardSign = ""; drawBoard(); }),
      btn("Keep going", "sec", () => reply("keep-going")), h("span", "grow"), btn("Stop", "sec", () => reply("stop")));
    card.append(acts);
    return card;
  }
  function handoffCard(c) {
    const to = agentByLabel(c.to_label), from = state.agents.find((a) => a.label === c.from || a.name === c.from);
    // Approved, it goes at once; it waits only for a line the person has not finished in that agent.
    if (c.state === "held") {
      const n = h("div", "note"); n.append(h("span", "dot"), h("span", "grow", c.waiting_for ? "Waiting: you have an unfinished line in " + c.waiting_for : "Sending to " + (c.to_label || c.to)));
      if (c.waiting_for) n.append(btn("Undo", "sec", () => hand({ action: "undo", id: c.id, check: c.check }, true)));
      return n;
    }
    // A card an agent raised for the person: a decide card to read; Got it puts it away.
    if (String(c.to).trim().toLowerCase() === "you" && c.state === "waiting" && c.extra && c.extra.crew_talk) return talkCard(c);
    if (String(c.to).trim().toLowerCase() === "you" && (c.state === "waiting" || c.state === "not-sent")) {
      const card = h("div", "card"); card.tabIndex = 0; card.dataset.id = c.id;
      const [first, ...rest] = shownWords(c.words).split("\n");
      const ti = h("div", "ti"); ti.append(sign("need"), h("span", "", first)); card.append(ti);
      // Finished work never reaches here: it arrives loud, or as a row, and is answered in its record.
      const x = c.extra || {};
      if (x.start) {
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
        } else if (x.start && teams && !teams.starting) {
          card.append(h("p", "bad", "This page may not start agents: \"page_can_start\" is off in Lillignode's settings."));
          acts.append(h("span", "grow"), btn("Not now", "qui", () => reply("not-now")));
        } else if (x.start && x.start.length === 1) acts.append(btn("Add to crew", "pri", () => reply("approve-all")), h("span", "grow"), btn("Not now", "qui", () => reply("not-now")));
        else if (x.start) acts.append(btn("Add all " + x.start.length + " to crew", "pri", () => reply("approve-all")), btn("Add 1 now", "sec", () => reply("start-one")), h("span", "grow"), btn("Not now", "qui", () => reply("not-now")));
        else acts.append(h("span", "grow"), btn("Got it", "sec", () => hand({ action: "dismiss", id: c.id, check: c.check })));
        card.append(acts);
      }
      return card;
    }
    if (c.state === "sending") { const n = h("div", "note"); n.append(h("span", "dot"), h("span", "grow", "Typed into " + c.sent_to + ". Enter follows once it has taken the words in.")); return n; }
    if (c.state === "dismissed" && String(c.to).trim().toLowerCase() === "you") {
      const n = h("button", "note rec-line"); n.type = "button"; n.title = "Open the full record";
      n.append(h("span", "dot"), h("span", "grow", shownWords(c.words).split("\n")[0] + " · answered, from " + (c.from || "?")), h("span", "age", short(since(c.made_at))));
      n.addEventListener("click", () => recordView(c));
      return n;
    }
    if (c.state === "sent" || c.state === "dismissed") {
      const n = h("div", "note"); n.append(h("span", "dot"), h("span", "grow", (c.from || "?") + " → " + (c.sent_to || c.to_label || c.to) + " · " + (c.state === "sent" ? "sent" : "dismissed")), h("span", "age", short(since(c.sent_at || c.made_at))));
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
      acts.append(btn(c.state === "not-sent" ? "Approve again" : "Approve", "pri", () => hand({ action: "approve", id: c.id, check: c.check })));
      acts.append(btn("Revise", "sec", () => { revising = "hand:" + c.id; wordsDraft = c.words; boardSign = ""; drawBoard(); }),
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
    // What the program that keeps the Board made of the last press here, where that press is not simply on its way.
    const came = ((board.adapter && board.adapter.actions) || []).filter((x) => x.card === c.id).pop();
    if (came && /^(refused|unsure|not-sent)$/.test(came.state)) card.append(h("p", "d", came.words));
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
  const known = new Set(), landed = new Set();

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
      for (const c of done) { const li = h("button", "li rec-line"); li.type = "button"; li.title = "Open the full record"; const f = c.extra.finished; li.append(sign("done"), h("span", "wk", shownWords(c.words).split("\n")[0].replace(/^Result: /, "")), h("span", "age v", ago(c.made_at))); li.addEventListener("click", () => recordView(c)); fin.append(li); if (f.path) { const where = h("p", "d mono", f.path + " "); if (canOpen(c)) where.append(openBtn(c)); fin.append(where, openSaid(c)); } }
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

  // ---------- Done (pass 11): the project's finished work, from every agent ----------
  let rightTab = "board";
  function doneItems() {
    if (!state) return [];
    const scope = here || "*";
    const recs = (state.handoffs ? state.handoffs.cards : []).filter((c) => c.extra && c.extra.finished && cardIn(c, scope)).map((c) => ({ rec: c, at: c.made_at }));
    // An agent that sent a result record is shown by the record, not twice.
    const wrote = new Set(recs.map((r) => (cardAgent(r.rec) || {}).key));
    const agents = state.agents.filter((a) => agentIn(a, scope) && stateOf(a) === "done" && !wrote.has(a.key)).map((a) => ({ agent: a, at: a.reported_at || a.text_changed_at }));
    return [...recs, ...agents].sort((x, y) => (y.at || 0) - (x.at || 0));
  }
  // A record's mark, in the text's colour: unread, opened, accepted, sent back. Which answer it got is
  // Lillignode's, so the mark is the same in any browser. Nothing stopped is in Done, so it has no mark here.
  const g16 = (d) => '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + d + "</svg>";
  const MARK_OF = {
    new: ['<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="4.5" fill="currentColor"/></svg>', "Not opened yet"],
    seen: ['<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="3.2" fill="currentColor"/></svg>', "Opened"],
    accepted: [g16('<path d="m3.6 8.4 3 3 6-6.6"/>'), "Accepted"],
    back: [g16('<path d="M6.2 4.6H10a3 3 0 0 1 0 6H5.4"/><path d="M8 2.4 5.8 4.6 8 6.8"/>'), "Sent back"],
  };
  function recMark(c) {
    const kind = isNew(c) ? "new" : { accept: "accepted", "send-back": "back" }[c.answer] || "seen";
    const m = h("span", "mk"); m.dataset.mark = kind; m.title = MARK_OF[kind][1]; m.append(svg(MARK_OF[kind][0])); return m;
  }
  function donePanel(items) {
    const box = h("div", "work done");
    if (!items.length) box.append(h("p", "empty", "Nothing finished yet" + (here ? " in " + ((projectByKey(here) || {}).name || "this project") : "") + "."));
    for (const it of items) {
      if (it.rec) {
        const c = it.rec, by = cardAgent(c);
        const li = h("button", "li rec-line" + (isNew(c) ? " unread" : "")); li.type = "button"; li.title = "Open the full record";
        const t = h("span", "wk"); t.append(h("b", "", recTitle(c)), h("span", "d", (by ? by.name : c.from || "") + (c.extra.finished.path ? " · " + c.extra.finished.path : "")));
        if (isNew(c)) t.firstChild.append(" ", newPill());
        li.append(recMark(c), t, h("span", "age v", short(since(c.made_at))));
        li.addEventListener("click", () => recordView(c));
        box.append(li);
      } else {
        const a = it.agent;
        const li = h("button", "li"); li.type = "button"; li.title = "Show " + a.name;
        const t = h("span", "wk"); t.append(h("b", "", a.name + " reports Done"), h("span", "d", (a.words && a.words !== WORD.done ? a.words + " · " : "") + "It sent no result record; its pane shows what it did."));
        li.append(sign("done"), t, h("span", "age v", short(since(it.at))));
        li.addEventListener("click", () => choose(a.key));
        box.append(li);
      }
    }
    // The lead's own work (what it was asked, handed off, and what is still out) is one press away.
    const lead = state && state.agents.find((a) => a.lead && agentIn(a, here || "*"));
    if (lead) { const w = btn(lead.name + "'s work", "qui", () => { workFor = lead.key; boardSign = ""; drawBoard(); }); box.append(w); }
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
      w.append(h("span", "", "Saved. It is on Home, under Saved setups, as \u201c" + t.name + "\u201d."), h("span", "grow"));
      const go = btn("Show it", "sec", () => { openStart(t.name); }); go.title = "Open Home at this setup";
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
  let boardView = null;
  function drawBoard() {
    // Text being written in a card is not redrawn under the reader.
    if (boardEl.contains(document.activeElement) && /^(TEXTAREA|INPUT)$/.test(document.activeElement.tagName)) return;
    const ages = Math.floor(Date.now() / 60000); // ages are in minutes: a redraw a minute is enough
    const live = [...receipts.entries()].map(([id, r]) => id + ":" + (Date.now() - r.at < UNDO_MS)); // a receipt that runs out is redrawn at once
    const scope = here || "*";
    const asking = state ? state.agents.filter((a) => a.running && a.needs_you && agentIn(a, scope)) : [];
    const lead = workFor !== null && state ? state.agents.find((x) => x.key === workFor) : null;
    const toSignIn = state ? state.agents.filter((a) => a.running && agentIn(a, scope) && signedOut(kindOf(a))) : [];
    const sign = JSON.stringify([here, rightTab, toSignIn.length && signTurn, toSignIn.map((a) => a.key), asking.map((a) => [a.key, a.name, a.lead, a.question, a.words]), state && state.handoffs, state && state.crew_talk, !!(teams && !teams.starting), board, live, seenRecs && seenRecs.size, [...personAsked], [...heldHere], revising, boardSaid, ages, [...answering], workFor, lead && state.agents.map((x) => [x.key, x.state, x.words, x.helper_of, x.asked]), setupFor, !!setupNew, setupJustSaved]);
    if (sign === boardSign) return;
    boardSign = sign;
    // Where the keyboard is: its card, and the button in it, to find again if that card is made anew.
    const act = document.activeElement, actCard = act && act.closest && boardEl.contains(act) ? act.closest("[data-id]") : null;
    const focusId = actCard ? actCard.dataset.id : null, focusWords = act && act !== actCard ? act.textContent : null;
    // What is drawn is made again, then kept where it is drawn the same, as the agent list does: a card
    // that stays keeps its element, the keyboard and anything turning in it. Each card carries the data
    // its buttons act on, so a card is kept only while that is the same too.
    const out = [];
    const add = (el, data) => { if (data !== undefined) el.keepData = JSON.stringify(data); out.push(el); };
    const main = drawCards(add, scope, asking, lead, toSignIn);
    // Another view of the Board (its Done, a lead's work, a setup, another project): it fades in in place
    // of the last, tabs kept. Within one view, a card that goes fades out where it was and the cards the
    // change moved slide to their places.
    const view = JSON.stringify([here, rightTab, workFor, setupFor]), swapped = boardView !== null && view !== boardView;
    boardView = view;
    boardEl.flow = swapped ? null : { gone: true, move: true };
    const emptyWas = boardEl.querySelector(":scope > p.empty");
    keepEls(boardEl, out, (n) => { if (n.nodeType === 1) for (const e of [n, ...n.querySelectorAll(".lg")]) if (e.forget) e.forget(); });
    if (main) {
      const ids = [...boardEl.querySelectorAll("[data-id]")].map((e) => e.dataset.id).join(",");
      if (ids !== cardIds) { cardIds = ids; cardsChangedAt = Date.now(); }
      // A card that is new since the last look arrives (and a gnome may pat it). Finished work lands
      // instead, the first time it is drawn loud, also when a hand-off already on the Board finishes.
      // A card arrives, and finished work lands, alone: after anything its coming slid on the Board has
      // reached its place, so it is never drawn over a card still on its way.
      const sliding = boardEl.getAnimations({ subtree: true }).some((a) => a.id === "flow-move");
      for (const el of boardEl.querySelectorAll(".card[data-id]")) {
        const id = el.dataset.id, isLoud = el.classList.contains("loud");
        if (!known.has(id)) { known.add(id); if (boardSeeded && !isLoud) { el.style.setProperty("--wait", sliding ? "var(--d-move)" : "0ms"); playOnce(el, "arrive"); } }
        if (isLoud && !landed.has(id)) {
          landed.add(id);
          el.style.setProperty("--wait", sliding ? "var(--d-move)" : "0ms");
          if (boardSeeded) playOnce(el, "land");
        }
      }
      // The first look at the Board (and the hand-offs) is what was already there: nothing arrives then.
      if (board && state) boardSeeded = true;
    }
    if (swapped) for (const part of boardEl.children) if (!part.classList.contains("rtabs")) flow.enter(part, false, "--d-swap");
    // "Nothing on the Board" comes in only once what left has gone and the rest has settled, so a moment
    // between one card going and the next coming does not flash it.
    const empty = boardEl.querySelector(":scope > p.empty");
    if (!swapped && empty && empty !== emptyWas) flow.enter(empty, false, "--d-enter", flow.ms("--d-leave") + flow.ms("--d-move"));
    // The keyboard's card was made anew: the keyboard goes back to the same button in it, or to the card.
    if (focusId && !boardEl.contains(document.activeElement)) {
      const back = boardEl.querySelector(`[data-id="${CSS.escape(focusId)}"]`);
      const same = back && focusWords !== null ? [...back.querySelectorAll("button")].find((b) => b.textContent === focusWords) : null;
      if (same || back) (same || back).focus();
    }
  }
  // The Board's parts, in order, each given to `add` with the data it acts on, from what drawBoard
  // read. True for the Board itself, false for a setup, a lead's work or Done.
  function drawCards(add, scope, asking, lead, toSignIn) {
    // Tabs, while a lead's work or a setup is open: the Board with its count, and that tab, closable.
    if (setupFor !== null && !lead) {
      const tabs = h("div", "rtabs"); tabs.setAttribute("role", "tablist");
      const bt = h("button", "", "Board"); bt.type = "button"; bt.setAttribute("role", "tab");
      const n = needCount(); if (n) bt.append(h("span", "cnt", " ! " + n));
      bt.addEventListener("click", closeSetup);
      const st = h("span", "on", "Setup"); st.setAttribute("role", "tab"); st.setAttribute("aria-selected", "true");
      const x = btn("×", "qui", closeSetup); x.setAttribute("aria-label", "Close the setup");
      st.append(x); tabs.append(bt, st);
      add(tabs); add(setupPanel(), setupFor);
      return false;
    }
    if (lead) {
      const tabs = h("div", "rtabs"); tabs.setAttribute("role", "tablist");
      const bt = h("button", "", "Board"); bt.type = "button"; bt.setAttribute("role", "tab"); bt.setAttribute("aria-selected", "false");
      const n = needCount(); if (n) bt.append(h("span", "cnt", " ! " + n));
      bt.addEventListener("click", () => { workFor = null; boardSign = ""; drawBoard(); });
      const wt = h("span", "on", lead.name + "'s work"); wt.setAttribute("role", "tab"); wt.setAttribute("aria-selected", "true");
      const x = btn("×", "qui", () => { workFor = null; boardSign = ""; drawBoard(); }); x.setAttribute("aria-label", "Close " + lead.name + "'s work");
      wt.append(x); tabs.append(bt, wt);
      add(tabs); add(workPanel(lead), lead.key);
      return false;
    }
    if (workFor !== null) workFor = null;
    const inScope = (c) => cardIn(c, scope);
    const hands = (state && state.handoffs ? state.handoffs.cards : []).filter(inScope);
    const decide = (board ? board.decide || [] : []).filter(inScope);
    const yours = (board ? board.yours || [] : []).filter(inScope);
    const know = (board ? board.know || [] : []).filter(inScope);
    // Two tabs: the Board, with this project's count, and Done, this project's finished work.
    const done = doneItems();
    {
      const tabs = h("div", "rtabs"); tabs.setAttribute("role", "tablist");
      const bt = h("button", rightTab === "board" ? "on" : "", "Board"); bt.type = "button"; bt.setAttribute("role", "tab"); bt.setAttribute("aria-selected", String(rightTab === "board"));
      const n = needCount(); if (n) { const c = h("span", "cnt"); c.append(svg(SIGN.need), h("b", "", String(n))); bt.append(c); }
      bt.addEventListener("click", () => { rightTab = "board"; boardSign = ""; drawBoard(); });
      const dt = h("button", rightTab === "done" ? "on" : "", "Done"); dt.type = "button"; dt.setAttribute("role", "tab"); dt.setAttribute("aria-selected", String(rightTab === "done"));
      if (done.length) dt.append(h("span", "dn", String(done.length)));
      // Rows in Done not yet seen: the same "new" as on the row.
      if (done.some((it) => it.rec && isNew(it.rec) && !loud(it.rec))) dt.append(newPill());
      dt.addEventListener("click", () => { rightTab = "done"; boardSign = ""; drawBoard(); });
      tabs.append(bt, dt);
      add(tabs);
    }
    if (rightTab === "done") { add(donePanel(done)); return false; }
    // What keeps the Board from being whole or from being acted on: said above its cards.
    const from = board && board.adapter;
    const amiss = !board ? "" : [from && from.stopped, from && from.problem,
      from && from.board_quiet_secs >= 60 && "Nothing here can be acted on until " + from.name + " is heard from again.", board.not_read, board.acting_off].filter(Boolean).join(" ");
    if (amiss) add(h("p", "d", amiss));
    for (const r of (from && from.reporting) || []) add(h("p", "d", r.agent + ", through " + from.name + ": " + (r.line || "(nothing said)")));
    // Told apart by form, not by headings: a decide card has its "!", a to-do a circle, a note a dot.
    // First, each agent that needs you: its own question, as a card. One card per agent, as the header counts them.
    for (const a of asking) add(questionCard(a), [a.key, a.name, a.label, a.lead, a.question, a.words, a.needs, answering.has(a.key)]);
    for (const a of toSignIn) add(signInCard(a), a.key);
    // Crew talk: a held talk's card, then the project's talk with its Pause, always on screen.
    const talkHeld = (c) => c.extra && c.extra.crew_talk && c.state === "waiting";
    const talking = !!(state && state.crew_talk && state.handoffs);
    if (talking) for (const c of [...hands].reverse()) if (talkHeld(c)) add(handoffCard(c), c);
    // Then the hand-offs and the Board's cards that wait on you, and, directly under all that needs
    // you, finished work: loud while new, a row while it still waits (it is in Done either way).
    const rest = [...hands].reverse().filter((c) => !(talking && (talkHeld(c) || talkHolds(c))));
    for (const c of rest) if (!finishedOf(c) && handWaiting(c)) add(handoffCard(c), c);
    decide.forEach((c) => add(boardCard(c), c));
    for (const c of rest) if (!loud(c) && waitsOnYou(c)) add(waitingRow(c), c);
    for (const c of rest) if (loud(c)) add(loudCard(c), c);
    // The project's talk with its Pause, always on screen, where there is a crew to talk: two agents or more.
    if (talking) {
      const crew = here ? state.agents.filter((a) => projKey(a) === here) : [];
      const folder = crew.length > 1 ? crew[0].folder_shown : null;
      if (folder) add(talkPanel(folder), folder);
    }
    for (const c of rest) if (!finishedOf(c) && !handWaiting(c)) add(handoffCard(c), c);
    yours.forEach((c) => add(todoCard(c), c));
    know.forEach((c) => add(noteCard(c), c));
    if (!asking.length && !hands.some((c) => !finishedOf(c) || loud(c) || waitsOnYou(c)) && !decide.length && !yours.length && !know.length) add(h("p", "empty", board && board.problem ? board.problem : "Nothing on the Board."));
    if (boardSaid) add(h("p", "empty", boardSaid));
    return true;
  }
  // ---------- an agent's question, as a card ----------
  // Its own options, word for word, as buttons; a press types that option's key to that agent,
  // only if it still shows the same question. Its plain Yes is the marked choice. Options that
  // could not be read with certainty are not guessed at: the card offers to open the agent.
  // An agent whose program is not signed in: said plainly, with the Sign in button. Its own screen is the
  // other way: brought forward, with its own sign-in command typed there where its kind has one.
  function signInCard(a) {
    const card = h("div", "card"); card.dataset.id = "s:" + a.key;
    const ti = h("div", "ti"); ti.append(h("span", "", a.name + " is not signed in"));
    const who = h("div", "who"); who.append(ico(progOf(a), a.lead), h("span", "", a.label));
    card.append(ti, who);
    const login = rowOf(a).login;
    card.append(...signInParts([a.kind_name], () => { if (login && state.typing) send(a.key, login, false); choose(a.key); }));
    return card;
  }
  function questionCard(a) {
    const q = a.question;
    const card = h("div", "card qcard"); card.tabIndex = 0; card.dataset.id = "q:" + a.key;
    const trust = q && q.certain && q.about === "trust-folder";
    const ti = h("div", "ti"); ti.append(sign("need"), h("span", "", trust ? (a.kind_name || a.name) + " asks: trust this folder?" : a.name + (q && q.certain ? " asks" : " needs you")));
    const who = h("div", "who"); who.append(ico(progOf(a), a.lead), h("span", "", a.label));
    card.append(ti, who);
    if (q && q.certain) {
      // What it asks about, then the question: both as the agent shows them. A trust question: the folder it names.
      if (trust) { const f = h("div", "quote mono", q.folder || proj(a)); card.append(f, h("p", "d", "It asks before it reads, edits or runs anything in this folder. Its answer is kept by " + (a.kind_name || a.name) + ", not by Lillignode." + (a.task_waiting ? " Your task is waiting: it goes to " + a.name + " once you answer and " + a.name + " is at its prompt." : ""))); }
      else if (q.about === "its-screen") {
        // A notice with its own buttons: its words and its buttons as it shows them. Lillignode chooses nothing in it.
        card.append(h("div", "quote", [q.text, ...(q.context || [])].join("\n")));
        const own = h("div", "acts opts"); for (const c of q.choices) own.append(h("span", "ownbtn mono", "[" + c.label + "]")); card.append(own);
        const acts = h("div", "acts"); const open = btn("Open " + a.name, "pri", () => openToAnswer(a.key)); open.title = "Its buttons are its own: choose in " + a.name + "'s pane"; acts.append(open); card.append(acts);
        return card;
      }
      else card.append(h("div", "quote", [...(q.context || []), q.text].join("\n")));
      const acts = h("div", "acts opts");
      for (const c of q.choices) {
        const b = btn(c.label, c.marked ? "pri" : "sec", () => answer(a, q, c), answering.has(a.key) ? "Sending…" : (state && state.typing ? "" : "This page cannot type to your agents."));
        // Its name, and under it what it does, as two parts: never run together.
        if (c.detail) { b.textContent = ""; b.classList.add("described"); b.append(h("span", "on", c.label), h("span", "od", c.detail)); }
        b.title = (q.by_arrows ? "Moves to it and presses Enter in " : "Types " + c.key + " in ") + a.name + (c.marked ? " (its one-time Yes)" : "")
          + (trust && c.marked && a.kind_name === "Codex" ? ". Codex loads its crew tools, from .codex\\config.toml in this folder, only once you trust it" : "");
        acts.append(b);
        // Lillignode's own line under an option that stops future asks: beside it, never inside it.
        if (c.stops_asking) acts.append(h("p", "stops", c.stops_asking === "always" ? "Stops all future asks: " + a.name + " runs without you." : "Stops asks for the rest of this session: " + a.name + " runs without you until it restarts."));
      }
      card.append(acts);
      // Its own screen, for a closer look: quiet, beside the answer, never instead of it.
      const look = h("div", "acts"); const open = btn("Open " + a.name, "qui", () => openToAnswer(a.key)); open.title = "Show " + a.name + "'s pane"; look.append(open); card.append(look);
    } else {
      // Its words are shown where they are read, though its options are not certain enough to offer.
      const read = q && q.text;
      if (read) card.append(h("div", "quote", [q.text, ...(q.context || [])].join("\n")));
      card.append(h("p", "d", q && q.about === "in-its-words" ? "It asked in its own words. Answer with a message to " + a.name + "."
        : q && q.about === "could-not-run" ? "Its own record says so. Open its screen to see why and to choose what it may do (/permissions), then ask it again."
        : (a.words && !read ? a.words + ". " : "") + "Lillignode could not read its options with certainty."));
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
    // Claude Code's trust question for a folder Lillignode had just made empty, answered: said on that project's line.
    for (const ev of events.filter((e) => e.what === "trusted-new-folder")) {
      const a = state ? state.agents.find((x) => x.key === ev.agent || x.label === ev.label) : null;
      if (!a) continue;
      const k = projKey(a), was = saidBy.get(k);
      const words = "Trusted the new folder for " + a.name + ".";
      trustNotes.set(k, words);
      said(was && was[0] ? was[0] : "", null, k);
    }
    // Said plainly when it could not answer: the question stays on its card for the person.
    // Its words follow what the Board shows: its card while it still asks; Start again once it has stopped.
    for (const ev of events.filter((e) => e.what === "trust-not-answered")) {
      const a = state ? state.agents.find((x) => x.key === ev.agent || x.label === ev.label) : null;
      if (!a) continue;
      if (a.running && a.needs_you) said("Lillignode could not answer " + a.name + "'s trust question. It is on the Board: choose Yes or No on its card.", null, projKey(a));
      else if (!a.running) said(a.name + " stopped at its trust question, so it did not start. Start it again from its pane.", null, projKey(a));
      else said("Lillignode could not answer " + a.name + "'s trust question. Open " + a.name + " to answer it in its pane.", null, projKey(a));
    }
    // An option chosen on a card that Lillignode did not press: its cursor was never seen on it.
    for (const ev of events.filter((e) => e.what === "choice-not-pressed")) {
      const a = state ? state.agents.find((x) => x.key === ev.agent || x.label === ev.label) : null;
      if (!a) continue;
      said("Lillignode did not press Enter for " + a.name + ": its screen never showed that option chosen. Its question is still on its card.", null, projKey(a));
    }
    // A Codex seat whose program never started Lillignode's connector: said on its project's line, with what to press.
    for (const ev of events.filter((e) => e.what === "no-crew-tools")) {
      const a = state ? state.agents.find((x) => x.key === ev.agent || x.label === ev.label) : null;
      if (a) said(a.name + " has no crew tools: Codex did not start Lillignode's connector for it. It can still work. To give it its crew tools, close it and start it again.", null, projKey(a));
    }
    // A project's first words: sent once its lead was ready, or put back in its box with why.
    for (const ev of events.filter((e) => e.what === "first-message-sent" || e.what === "first-message-not-sent")) {
      const a = state ? state.agents.find((x) => x.key === ev.agent || x.label === ev.label) : null;
      if (!a) continue;
      // Added to the project's line, after what Start and the trust answer said: one line, built up.
      // "Your words go to … when it is ready" was a promise: what happened takes its place.
      const k = projKey(a), was = saidBy.get(k), kept = was && was[0] ? was[0].replace(/ Your words go to [^.]+ when it is ready\./, "") : "", before = kept ? kept + " " : "";
      if (ev.what === "first-message-sent") { askedOf(a.key); said(before + "Sent your words.", null, k); continue; }
      const words = firstSent.get(a.key) || "";
      if (words && shownKey() === a.key && !msg.value.trim()) { msg.value = words; draftFor = a.key; drawComposer(); }
      said(before + "Your words were not sent" + (words && shownKey() === a.key ? "; they are in its box." : "."), null, k);
    }
  }

  // ---------- the "?" panel: what the signs mean, the Gnomes switch ----------
  function openHelp() {
    const help = $("help"); help.setAttribute("aria-label", "What the signs mean"); helpFrom = $("qbtn");
    const sheet = h("div", "sheet");
    const top = h("div", "top"); top.append(h("h2", "", "What the signs mean"), h("span", "grow"), btn("×", "qui", closeHelp));
    sheet.append(top);
    const homes = h("div", "grp"); homes.append(h("p", "h3", "Projects"), projectsHomeEditor());
    sheet.append(homes);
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
      sl.append(h("span", "", "Workshop scene on Home"), ss);
      g.append(sl);
    }
    if (canNotify) {
      const nl = h("div", "li");
      const ns = h("button", "sw"); ns.type = "button"; ns.setAttribute("role", "switch"); ns.setAttribute("aria-checked", String(notifyChoice() === "on")); ns.setAttribute("aria-label", "Notify me when I'm needed");
      ns.addEventListener("click", () => { const on = notifyChoice() !== "on"; setNotify(on); ns.setAttribute("aria-checked", String(on)); });
      nl.append(h("span", "", "Notify me when I'm needed, while this page is not in front"), ns);
      g.append(nl);
      g.append(h("p", "d", "A notification from your browser when an agent asks you something or a hand-off waits for you. Clicking it opens that card. Off unless you turn it on."));
      if (notifyChoice() === "on" && Notification.permission === "denied") g.append(h("p", "d", "Your browser blocks this page's notifications; its site settings allow them."));
    }
    if (gnomes.reduced) g.append(h("p", "d", "Off while this device asks for reduced motion."));
    sheet.append(g);
    if (teams && teams.starting) {
      const t = h("div", "grp"); const tl = h("div", "li");
      const ts = h("button", "sw"); ts.type = "button"; ts.setAttribute("role", "switch"); ts.setAttribute("aria-checked", String(!!teams.trust_new_folders)); ts.setAttribute("aria-label", "Trust new empty folders for Claude Code");
      const tw = h("p", "d", "When Lillignode makes a project's folder, empty, in the same start, it answers Claude Code's question whether to trust it with Yes. Never for a folder that was there before or has anything in it. Nothing is written into Claude Code's settings."); tw.setAttribute("role", "status");
      ts.addEventListener("click", () => {
        const on = ts.getAttribute("aria-checked") !== "true"; ts.disabled = true;
        post("start", { token: teams.starting, run: String(state ? state.run : ""), trust_new_folders: on }).then((heard) => {
          ts.disabled = false;
          if (heard.outcome !== "sent") { tw.textContent = heard.words; return; }
          readTeams().then(() => { ts.setAttribute("aria-checked", String(!!(teams && teams.trust_new_folders))); tw.textContent = heard.words; });
        });
      });
      tl.append(h("span", "", "Trust new empty folders for Claude Code"), ts);
      t.append(tl, tw);
      sheet.append(t);
    }
    const can = h("div", "grp");
    const words = [state && state.typing ? "This page can type to your agents." : "This page cannot type to your agents.", state && state.acting ? "It can act on the Board." : "", state && state.handoffs && state.handoffs.token ? "It can approve hand-offs." : ""].filter(Boolean).join(" ");
    can.append(h("p", "d", words));
    sheet.append(can);
    sheet.append(toolServers());
    if (teams && teams.connector_tools && teams.connector_tools.length) {
      const ct = h("div", "grp");
      ct.append(h("p", "h3", "Lillignode's own tools for Claude Code and Codex"), h("p", "d", "While Lillignode runs them, each agent can call these. None makes anything happen until you press a card's button."));
      for (const tl of teams.connector_tools) { const row = h("div", "li"); row.append(h("b", "mono", tl.name), h("span", "d", tl.what)); ct.append(row); }
      sheet.append(ct);
    }
    help.replaceChildren(sheet); help.hidden = false;
    help.onclick = (e) => { if (e.target === help) closeHelp(); };
    sw.focus();
  }
  function closeHelp() { $("help").hidden = true; helpFrom.focus(); }

  // ---------- turning Lillignode off ----------
  function openOff() {
    helpFrom = $("offbtn");
    const running = state ? state.agents.filter((a) => a.running) : [];
    const busy = running.filter((a) => { const s = stateOf(a); return s === "work" || s === "need"; });
    const sheet = h("div", "sheet offsheet");
    const top = h("div", "top"); top.append(h("h2", "", "Turn off Lillignode?"), h("span", "grow"), btn("×", "qui", closeHelp));
    const n = running.length;
    const g = h("div", "grp");
    g.append(h("p", "", (n ? (n === 1 ? "Its 1 agent stops" : "All " + n + " agents stop") + ", in every project, and nothing of Lillignode is left running." : "Nothing of Lillignode is left running.") + " Your projects and their files stay as they are."));
    if (busy.length) g.append(h("p", "off-busy", "Still at work or waiting for you: " + busy.map((a) => a.name).join(", ") + "."));
    g.append(h("p", "d", "To start it again, run lillignode in a terminal. Your agents reopen then."));
    const why = h("p", "off-why"); why.setAttribute("role", "status"); why.hidden = true; g.append(why);
    const acts = h("div", "acts");
    const yes = btn("Turn off", "pri", () => {
      yes.disabled = true; why.hidden = true;
      turnedOff = true; // from the press: contact can be lost before the answer is heard
      post("off", { token: teams.turning_off, run: String(state ? state.run : "") }).then((heard) => {
        if (heard.outcome === "sent") { closeHelp(); lost(); return; }
        turnedOff = false; draw(); yes.disabled = false; why.textContent = heard.words; why.hidden = false;
      });
    });
    const no = btn("Keep it running", "sec", closeHelp);
    acts.append(yes, no); g.append(acts);
    sheet.append(top, g);
    const help = $("help"); help.setAttribute("aria-label", "Turn off Lillignode"); help.replaceChildren(sheet); help.hidden = false; no.focus();
  }
  $("offbtn").addEventListener("click", openOff);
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
      out.push(h("p", "d", "For each run Lillignode starts, it adds lillignode (list_crew, propose_hand_off, raise_card, propose_agents, lay_out_steps, read_plan, add_note, second_look, open_draft, hand_in_draft): " + a.kit + "."));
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
    // A card in another project, or opened from Home, opens its own project first.
    const all = [...(state && state.handoffs ? state.handoffs.cards : []), ...(board ? [...(board.decide || []), ...(board.yours || []), ...(board.know || [])] : [])];
    const c = all.find((x) => x.id === id);
    const a = c ? cardAgent(c) : null;
    if (a && (projKey(a) !== here || !start.hidden)) openProject(projKey(a));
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
    const vendor = kindNamed(kind).vendor;
    if (said === "not signed in") return "Found " + kind + " on this machine; it says it is not signed in. Lillignode starts it as you, and it will ask you to sign in.";
    if (said) return "Found " + kind + ", " + said + " on this machine" + (vendor ? " (" + vendor + ")" : "") + ". Lillignode starts it as you.";
    return "Found " + kind + " on this machine. Lillignode starts it as you, with the account it is signed in to here" + (vendor ? " (" + vendor + ")" : "") + ".";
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
        const g = h("span", "g " + stateOf(a)); g.title = a.name + " · " + (lastPart(proj(a)) || "") + " · " + (WORD[stateOf(a)] || "");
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
    // The one picture, kept: made again on every drawing of the page, it blinked.
    function into() { if (!on() || !S) { el = null; return null; } const node = el || build(); requestAnimationFrame(fit); return node; }
    addEventListener("resize", () => fit());
    document.addEventListener("pointermove", (e) => pointTo(e.clientX));
    document.documentElement.addEventListener("pointerleave", () => { if (el) aim(2); });
    return { ready, into, fit, flip, on, drawScreen: () => drawScreen(false), set: (v) => { try { localStorage.setItem("lillignode.scene", v ? "on" : "off"); } catch {} } };
  })();
  // The glass's small gnomes are drawn in their state's colour.
  const STATE_TINT = { work: "--teal", need: "--orange", done: "--text", idle: "--muted", stop: "--dim", exit: "--dim", unknown: "--dim", start: "--muted" };

  // ---------- the start page ----------
  let teams = null, startTyped = "", teamsAsked = false;
  // Why the start box did nothing, said under it on the start page itself (the line at the foot is behind it).
  let startHint = "";
  const start = $("start");
  // The hub links here with #setup=<agent>: open New project with that agent's Set up showing.
  // Asked for once, from the address; it stays until its panel is answered (found or Not now).
  let hashSetup;
  function wantSetup() {
    if (hashSetup === undefined) { const m = /^#setup=(.+)$/.exec(location.hash); hashSetup = m ? decodeURIComponent(m[1]) : null; if (m) history.replaceState(null, "", location.pathname + location.search); }
    return hashSetup && teams && (teams.agents || []).some((k) => k.name === hashSetup && !k.found) ? hashSetup : null;
  }
  function readTeams() {
    return fetch("teams", { cache: "no-store", signal: AbortSignal.timeout(5000) }).then((a) => (a.ok ? a.json() : null)).then((t) => { teams = t; }).catch(() => { teams = null; });
  }
  // While an agent says it is not signed in, it is asked again, and at once when the person comes back to the
  // page: signing in elsewhere turns Start on by itself. Nothing typed is redrawn.
  const signIns = () => JSON.stringify(((teams && teams.agents) || []).map((k) => [k.name, k.sign_in, k.signing_in]));
  // Those that became signed in while this page was open: said where their button was.
  const cameIn = new Set();
  let soughtAt = 0;
  function seekSignIn() {
    if (document.hidden || !state || lostAt !== null || !signInEvery(teams && teams.agents)) return;
    soughtAt = Date.now();
    readSignIns();
  }
  // Reads them now, and says what changed. With no answer, the last reading stays.
  function readSignIns() {
    const before = teams, was = signIns();
    return readTeams().then(() => {
      if (!teams) { teams = before; return; }
      for (const name of newlyIn(before.agents, teams.agents)) { cameIn.add(name); said(name + " is signed in." + (state.agents.some((a) => a.running && a.kind_name === name) ? " One already open may need starting again to use it." : "")); }
      if (signIns() !== was) showSignIns();
    });
  }
  setInterval(() => { if (Date.now() - soughtAt >= signInEvery(teams && teams.agents)) seekSignIn(); }, 500);
  addEventListener("focus", seekSignIn);
  // Everywhere the page speaks of signing in, drawn again.
  let signTurn = 0; // the cards are drawn again when this changes
  function showSignIns() {
    signTurn++; draw(); drawGoLine();
    if (np && !np.typing) refreshForm();
    const adder = $("adder"); if (adder && adder.check) adder.check();
    for (const box of document.querySelectorAll(".signbox")) box.fill();
  }
  // The Sign in button for each of these kinds that is not signed in. `own` starts the agent as it is, so
  // that it asks on its own screen.
  function signInParts(kinds, own) {
    return [...new Set(kinds)].map((name) => (teams && teams.agents || []).find((k) => k.name === name)).filter(signedOut)
      .map((k) => signIn(k, { token: teams.signing_in, own: own && (() => own(k.name)), redraw: showSignIns, changed: () => readSignIns().then(showSignIns) }));
  }
  // Those of a crew being set up, or of the one kind chosen. A kind the person takes to its own screen is
  // no longer waited for: it starts signed out, and asks there.
  function crewSignIns(crew, kinds = crew.members.map((m) => m.kind)) {
    const own = crew.own = crew.own || new Set();
    const now = (name) => (teams && teams.agents || []).find((k) => k.name === name);
    const parts = signInParts(kinds.filter((k) => !own.has(k)), (name) => { own.add(name); showSignIns(); });
    for (const name of own) if (kinds.includes(name) && signedOut(now(name))) parts.push(h("p", "d", "Once started, " + name + " asks you to sign in on its own screen."));
    for (const name of cameIn) if (kinds.includes(name) && !signedOut(now(name))) parts.push(h("p", "d", name + " is signed in."));
    return parts;
  }
  // A place that holds them, drawn again as they change.
  function signBox(parts) {
    const box = h("div", "signbox");
    box.fill = () => box.replaceChildren(...parts());
    box.fill();
    return box;
  }
  // Home. With a setup's name, it opens at that setup's row, marked and focused.
  function openStart(setupName) { np = null; showHome(setupName); }
  function showHome(setupName) {
    setHere(null); filterNeed = false; closeFind(); toggleProjMenu(false);
    const a = $("adder"); if (a) a.remove();
    brandSig = ""; drawHeader();
    Promise.all([readTeams(), scene.ready]).then(() => {
      // The tiles' order is set as Home opens: whoever needs you first, then the most recent.
      homeOrder = projectList().sort((x, y) => (y.need > 0) - (x.need > 0) || y.need - x.need || y.used - x.used).map((p) => p.key);
      drawStart(); start.hidden = false; start.scrollTop = 0; document.body.classList.add("home");
      brandSig = ""; drawHeader();
      const c = typeof setupName === "string" ? [...start.querySelectorAll(".setup")].find((x) => x.dataset.name === setupName) : null;
      if (c) { c.classList.add("found"); c.scrollIntoView({ block: "nearest" }); c.focus({ preventScroll: true }); setTimeout(() => c.classList.remove("found"), 2400); }
      else if (np) focusName();
      else if (wantSetup()) { const w = wantSetup(); openNewProject({ more: true }); np.setup = w; drawStart(); }
      else { const f = $("start-input"); if (f) f.focus({ preventScroll: true }); }
    });
  }
  function closeStart() { start.hidden = true; document.body.classList.remove("home"); }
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
  // ---------- Home (pass 11): the box, the person's projects, saved setups ----------
  // "Make it yours." and the box stay at the top. Enter opens New project in the same column, with a
  // name taken from the words. Project tiles under it, sorted when Home opens; saved setups below.
  let homeOrder = [];
  let np = null; // the New project form, while it is open
  function drawStart() {
    start.replaceChildren();
    const mid = h("div", "mid");
    mid.append(...(np && !np.fromHome ? newProjectForm() : homeColumn()));
    const sc = scene.into();
    start.classList.toggle("scene-full", !!sc);
    if (sc) start.append(sc, mid); else start.append(mid);
    // Filled now it is on the page, before a frame is drawn: filled a moment later, the form jumps.
    refreshForm(); drawGoLine();
  }
  // Where new projects go has not been said yet: the default is only a suggestion until it is.
  const homeUnchosen = () => !!(teams && teams.projects && teams.projects.chosen === false);
  const fullPath = (w) => /^([A-Za-z]:[\\/]|\\\\|\/|~([\\/]|$))/.test(w);
  function homeColumn() {
    const out = [];
    out.push(h("h1", "", "Make it yours."));
    out.push(h("p", "lede", "It runs your coding agents on this machine and asks you before anything spends your plan."));
    // The box stays open-ended: what the person is building. Enter makes a project of it.
    const inp = h("div", "inp"); inp.id = "inp";
    const field = h("input"); field.id = "start-input"; field.placeholder = "What are you building?"; field.value = startTyped; field.autocomplete = "off";
    field.setAttribute("aria-label", "What are you building?");
    const hint = h("p", "hint", startHint); hint.setAttribute("role", "status"); hint.hidden = !startHint;
    // Before Enter: what it will do, in one line (goLine).
    const gl = h("div", "goline"); gl.setAttribute("role", "status"); gl.setAttribute("aria-live", "polite"); ui.go = gl;
    field.addEventListener("input", () => { startTyped = field.value; if (startHint) { startHint = ""; hint.hidden = true; } planQuick(); });
    field.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.repeat && !e.isComposing) { e.preventDefault(); go(); } });
    const goBtn = h("button", "go", "→"); goBtn.type = "button"; goBtn.setAttribute("aria-label", "Make a project of this"); goBtn.addEventListener("click", go);
    inp.append(field, goBtn);
    out.push(inp, gl, hint);
    // Starter sentences the person finishes in their own words.
    const starters = h("div", "starters");
    for (const w of ["Work in a folder on my computer…", "Fix the failing tests in…", "Review what changed in…", "Plan a new feature for…"]) {
      starters.append(btn(w, "sec", () => { field.value = w.replace("…", " "); startTyped = field.value; planQuick(); field.focus(); field.setSelectionRange(field.value.length, field.value.length); }));
    }
    out.push(starters);
    const list = projectList();
    // Until it is said where new projects go, Home asks: a folder typed in full in the box answers it.
    if (homeUnchosen()) out.push(h("p", "why", "Where do new projects go? Type a folder in full in the box and press Enter, or Change below. Nothing else is made or started."));
    // Before the first project: where projects will live, said before anything is made.
    if (!list.length || homeUnchosen()) out.push(projectsHomeEditor());
    // The box and Enter make a project; "+ New project" sits with the projects, when there are any.
    if (list.length) {
      const head = h("div", "phead");
      head.append(h("span", "lab", "Projects"), h("span", "grow"), btn("+ New project", "sec", () => openNewProject({})));
      out.push(head);
      const at = (k) => { const i = homeOrder.indexOf(k); return i < 0 ? 1e9 : i; };
      const grid = h("div", "ptiles");
      for (const p of list.sort((a, b) => at(a.key) - at(b.key))) grid.append(projectTile(p));
      out.push(grid);
    }
    const setups = teams && teams.teams ? teams.teams : [];
    if (setups.length) {
      out.push(h("div", "lab setups-h", "Saved setups"));
      const box = h("div", "setups");
      for (const t of setups) {
        const row = h("div", "setup"); row.dataset.name = t.name; row.tabIndex = -1;
        const tx = h("span", "su-t"); tx.append(h("b", "", t.name), h("span", "d", setupWho(t)));
        row.append(kindIcons(t.agents.map((a) => a.runs)), tx, h("span", "grow"),
          btn("New project from it", "sec", () => openNewProject({ team: t })),
          btn("Start as saved", "qui", () => openReview(t)));
        box.append(row);
      }
      out.push(box);
    }
    if (teams && teams.problem) out.push(h("p", "why", teams.problem + "."));
    if (!teams) out.push(h("p", "why", "Lillignode's projects and saved setups could not be read just now."));
    return out;
  }
  // Who is in a saved setup, in words: "reviewer (Claude Code) leads, tests (Codex)".
  function setupWho(t) {
    const nm = (a) => a.label.replace(/ \([^)]*\)$/, "");
    const ordered = [...t.agents].sort((a, b) => (nm(b) === t.lead) - (nm(a) === t.lead));
    return ordered.map((a, i) => nm(a) + " (" + programOf(a.runs) + ")" + (i === 0 && t.lead && nm(a) === t.lead ? " leads" : "")).join(", ");
  }
  // A project tile: its name, folder, lead and how many agents, and whether it needs you or its age.
  function projectTile(p) {
    const t = h("button", "ptile"); t.type = "button"; t.dataset.key = p.key;
    const top = h("span", "pt-top"); top.append(h("b", "pt-name", p.name), h("span", "grow"));
    if (p.need) { const n = h("span", "pt-need"); n.append(svg(SIGN.need), h("b", "", String(p.need)), h("span", "", p.need === 1 ? "needs you" : "need you")); top.append(n); }
    else top.append(h("span", "age", usedWords(p)));
    const fold = h("span", "pt-fold mono", p.folder); fold.title = p.folder;
    const crew = h("span", "pt-crew");
    const n = p.agents.length, count = n + (n === 1 ? " agent" : " agents");
    if (p.lead) { crew.append(ico(progOf(p.lead), true), h("span", "pt-lead", p.lead.name), h("span", "d", "leads · " + count)); if (!p.need) crew.append(h("span", "grow"), sign(stateOf(p.lead))); }
    else crew.append(h("span", "d", n ? count : "No agents open"));
    t.append(top, fold, crew);
    t.title = "Open " + p.name;
    t.addEventListener("click", () => openProject(p.key));
    return t;
  }
  // Enter in the box: a saved setup of that name opens as before; any other words make a new project.
  function go() {
    const words = startTyped.trim();
    const list = teams && teams.teams ? teams.teams : [];
    const named = list.find((t) => t.name.toLowerCase() === words.toLowerCase());
    if (named) return openReview(named);
    // While where projects go is unsaid, a folder in full answers that and does nothing else.
    if (homeUnchosen() && fullPath(words)) {
      if (!teams.starting) return;
      post("start", { token: teams.starting, run: String(state ? state.run : ""), projects_folder: words }).then((heard) => {
        if (heard.outcome !== "sent") { said(heard.words); return; }
        startTyped = ""; quick = null;
        readTeams().then(() => { drawStart(); said(heard.words); });
      });
      return;
    }
    if (!words) {
      startHint = "Say what you're building, then press Enter.";
      const hint = $("start").querySelector(".hint"); if (hint) { hint.textContent = startHint; hint.hidden = false; }
      $("start-input").focus();
      return;
    }
    startHint = "";
    // What the line under the box said is what Enter does: the project starts. Anything in the way
    // opens the full form, where it is said.
    if (np && np.busy) return;
    if (!quick || quick.first !== startTyped) { clearTimeout(quickTimer); quick = makeNp({ words: startTyped }); drawGoLine(); }
    // Pressed before the name was checked: started as soon as it is, or the form if no answer comes.
    if (!quick.check && !quick.picked) {
      const n = quick;
      checkFor(n, () => { drawGoLine(); if (quick === n) go(); });
      setTimeout(() => { if (quick === n && !n.check) openNewProject({ words, more: false }); }, 4000);
      return;
    }
    if (!quickReady()) { const n = quick; openNewProject({ words, more: false }); np.name = n.name; np.check = null; refreshForm(); checkName(); return; }
    np = quick; quick = null; np.fromHome = true;
    startProject();
  }
  // The line under Home's box: the name, "Makes <folder>", who starts, and More for the whole form.
  let quick = null, quickTimer = 0;
  function planQuick() {
    clearTimeout(quickTimer);
    const words = startTyped.trim();
    const list = teams && teams.teams ? teams.teams : [];
    if (!words || list.some((t) => t.name.toLowerCase() === words.toLowerCase()) || (homeUnchosen() && fullPath(words))) { quick = null; drawGoLine(); return; }
    quickTimer = setTimeout(() => {
      quick = makeNp({ words: startTyped });
      drawGoLine();
      if (!quick.picked) checkFor(quick, drawGoLine);
    }, 150);
  }
  // Ready to start from the line: the name checked, nothing in the way.
  // A folder the person has, named in the words, needs no name checked.
  function quickReady() { const c = quick && quick.check; return !!quick && (!!quick.picked || !!c) && !(c && (c.exists || c.problem)) && !crewTroubleOf(quick) && !!(teams && teams.starting); }
  function trustsLine(n) { return !!(teams && teams.trust_new_folders) && !n.picked && n.members.some((m) => m.kind === "Claude Code") ? "Trusts the new folder" : ""; }
  function drawGoLine() {
    const gl = ui.go; if (!gl || !gl.isConnected) return;
    gl.replaceChildren();
    const words = startTyped.trim();
    const setup = (teams && teams.teams ? teams.teams : []).find((t) => t.name.toLowerCase() === words.toLowerCase());
    if (setup) { gl.append(h("span", "d", "Enter opens the saved setup " + setup.name + ".")); gl.hidden = false; return; }
    if (homeUnchosen() && fullPath(words)) { gl.append(h("span", "d", "Enter: new projects go in "), Object.assign(h("span", "mono path", words), { title: words }), h("span", "d", ". Nothing is made or started.")); gl.hidden = false; return; }
    if (!quick || !words) { gl.hidden = true; return; }
    gl.hidden = false;
    const c = quick.check, trouble = crewTroubleOf(quick);
    const home = teams && teams.projects_folder ? teams.projects_folder : "";
    const folder = c ? c.folder : home ? home.replace(/[\\/]+$/, "") + (home.includes("/") && !home.includes("\\") ? "/" : "\\") + quick.name : "";
    const seg = (...parts) => { const s = h("span", "seg"); s.append(h("span", "dot", "·"), ...parts); return s; };
    const where = quick.picked || folder;
    gl.append(h("b", "", quick.name), seg(h("span", "d", quick.picked ? "Works in" : "Makes"), Object.assign(h("span", "mono path", where), { title: where })));
    const [what] = crewSummaryOf(quick);
    gl.append(seg(h("span", "", "Starts " + what + (state && state.typing ? " and sends this" : ""))));
    const t = trustsLine(quick); if (t) gl.append(seg(h("span", "d", t)));
    const more = h("button", "lnk", "More"); more.type = "button"; more.title = "Everything Start sets up: agents, names, the lead, the first message";
    more.addEventListener("click", () => { const n = quick || makeNp({ words: startTyped }); n.more = true; np = n; quick = null; drawStart(); focusName(); checkName(); });
    gl.append(h("span", "grow"), more);
    const why = (c && (c.problem || (c.exists ? "There is already a folder of that name: Enter opens the form." : ""))) || trouble;
    if (why) gl.append(h("p", "bad", why));
    gl.append(...crewSignIns(quick));
    if (why) return;
    if (!(teams && teams.starting)) gl.append(h("p", "bad", "This page may not start projects: \"page_can_start\" is off in Lillignode's settings."));
  }

  // ---------- New project (pass 11): a name and Start; everything else under More ----------
  const LAST_CREW = "lillignode.last-crew";
  function suggestName(words) {
    const w = String(words || "").toLowerCase().replace(/[^a-z0-9 _-]+/g, " ").split(/[\s_]+/).filter(Boolean);
    const skip = new Set(["a", "an", "the", "my", "in", "on", "for", "of", "to", "and", "i", "want", "work", "folder", "computer"]);
    const kept = w.filter((x) => !skip.has(x));
    return (kept.length ? kept : w).slice(0, 4).join("-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "new-project";
  }
  function foundKinds() { return (teams && teams.agents ? teams.agents : []).filter((k) => k.found); }
  function openNewProject({ words = "", team = null, more } = {}) {
    np = makeNp({ words, team });
    if (more !== undefined) np.more = more || !!team;
    quick = null;
    if (start.hidden) showHome(); else drawStart();
    focusName();
    checkName();
  }
  // A New project as it would start: its name from the words, the crew used last (or one of the first kind found).
  function makeNp({ words = "", team = null } = {}) {
    const found = foundKinds();
    let members = [], remembered = false;
    if (team) {
      members = team.agents.map((a) => ({ kind: programOf(a.runs), name: a.label.replace(/ \([^)]*\)$/, "") }));
      const li = team.lead ? members.findIndex((m) => m.name === team.lead) : -1;
      if (li > 0) members.unshift(members.splice(li, 1)[0]);
    } else {
      let last = []; try { last = JSON.parse(localStorage.getItem(LAST_CREW) || "[]"); } catch {}
      last = Array.isArray(last) ? last.filter((k) => found.some((f) => f.name === k)) : [];
      if (last.length) { remembered = true; members = last.map((kind) => ({ kind, name: "" })); }
      else { const first = kindList().map((k) => found.find((f) => f.name === k.name)).find(Boolean) || found[0]; if (first) members = [{ kind: first.name, name: "" }]; }
    }
    const at = team ? null : pathIn(words);
    const made = { name: at ? suggestName(at.split(/[\\/]/).filter(Boolean).pop() || "") : suggestName(words || (team && team.name) || ""), edited: false, first: words, picked: at, typing: false, more: !!team, check: null, problem: "", members, leadAt: 0, remembered, team, busy: false };
    nameMembers(made);
    return made;
  }
  // A folder's full path in the words ("Fix the failing tests in C:\work\shop", or /home/me/shop), in
  // quotes when it has spaces: the folder the project works in. Without quotes, one that starts with /
  // needs two parts (/home/me), so a slash command such as /init is not taken for one. A full stop or
  // comma after it is not part of it.
  function pathIn(words) {
    const m = String(words || "").match(/"((?:[a-zA-Z]:[\\/]|\\\\|~[\\/]|\/)[^"]*)"|(?:^|\s)((?:[a-zA-Z]:[\\/]|\\\\|~[\\/]|\/[^\s\/]+\/)\S*)/);
    if (!m) return null;
    const p = (m[1] || m[2]).replace(/[.,;:!?]+$/, "");
    return /^[a-zA-Z]:[\\/]?$/.test(p) ? null : p;
  }
  function focusName() { const f = $("np-name"); if (f) { f.focus({ preventScroll: true }); f.select(); } }
  // Each member a name of its own, never one an open agent has: "claude", then "claude-2".
  function nameMembers(of = np) {
    const taken = openNames();
    for (const m of of.members) if (m.name) taken.add(m.name.toLowerCase());
    for (const m of of.members) {
      if (m.name) continue;
      const base = shortOf(m.kind) || String(m.kind).toLowerCase().replace(/[^a-z0-9]+/g, "-");
      let k = 1, name = base;
      while (taken.has(name.toLowerCase())) name = base + "-" + ++k;
      taken.add(name.toLowerCase()); m.name = name;
    }
  }
  // What a name would make, asked of Lillignode as it is typed: nothing is made until Start.
  let checkTimer = 0, checkSeq = 0;
  // The same check for the line under Home's box, which has no form yet.
  let quickSeq = 0;
  function checkFor(n, then) {
    if (!n || !teams || !teams.starting) return;
    const seq = ++quickSeq, name = n.name;
    fetch("project", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ token: teams.starting, name }), signal: AbortSignal.timeout(5000) })
      .then((r) => (r.ok ? r.json() : null))
      .then((c) => {
        if (seq !== quickSeq || n !== quick) return;
        if (c && c.exists && !projectAtFolder(c.folder)) { const m = n.name.match(/^(.*?)(?:-(\d+))?$/); n.name = m[1] + "-" + ((Number(m[2]) || 1) + 1); return checkFor(n, then); }
        n.check = c; then();
      })
      .catch(() => {});
  }
  function checkName() {
    clearTimeout(checkTimer);
    checkTimer = setTimeout(() => {
      if (!np || np.picked || !teams || !teams.starting) return;
      const seq = ++checkSeq, name = np.name;
      fetch("project", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ token: teams.starting, name }), signal: AbortSignal.timeout(5000) })
        .then((r) => (r.ok ? r.json() : null))
        .then((c) => {
          if (!np || seq !== checkSeq || name !== np.name) return;
          // A suggested name that is taken by a folder of the person's: the next free one is suggested.
          if (c && c.exists && !np.edited && !projectAtFolder(c.folder)) {
            const m = np.name.match(/^(.*?)(?:-(\d+))?$/); np.name = m[1] + "-" + ((Number(m[2]) || 1) + 1);
            const f = $("np-name"); if (f) f.value = np.name;
            return checkName();
          }
          np.check = c; if (!np.typing) refreshForm();
        })
        .catch(() => { if (np && seq === checkSeq) { np.check = null; if (!np.typing) refreshForm(); } });
    }, 120);
  }
  // The project at a folder, if Lillignode knows it as one.
  function projectAtFolder(folder) { const k = folderKey(folder); return k ? projectList().find((p) => p.key === k) || null : null; }
  // Why Start cannot run for the crew as set: no agent found, or one not signed in. Said, and Start is off.
  function crewTrouble() { return crewTroubleOf(np); }
  function crewTroubleOf(np) {
    const known = teams && teams.agents ? teams.agents : [];
    if (!known.some((k) => k.found)) { const names = kindList().filter((k) => k.command).map((k) => k.name).join(", ").replace(/, ([^,]*)$/, " or $1"); return "No agent was found on this machine. Install " + (names || "an agent") + ", then reload this page."; }
    if (!np.members.length) return "Pick at least one agent under More.";
    for (const m of np.members) {
      const k = known.find((x) => x.name === m.kind);
      if (!k || !k.found) return m.kind + " was not found on this machine. Pick another agent under More.";
      if (signedOut(k) && !(np.own && np.own.has(m.kind))) return m.kind + " is not signed in. Start turns on by itself once it is.";
    }
    const seen = new Set(), open = openNames();
    for (const m of np.members) {
      const n = m.name.trim();
      if (!NAME_OK.test(n)) return "\"" + n + "\": an agent's name starts with a letter or digit, then those, spaces, - _ or . (32 at most).";
      if (seen.has(n.toLowerCase())) return "Two agents are named \"" + n + "\".";
      if (open.has(n.toLowerCase())) return "An agent named \"" + n + "\" is already open. Give this one another name.";
      seen.add(n.toLowerCase());
    }
    if (np.members.length > 12) return "A project starts with at most 12 agents.";
    return "";
  }
  function crewSummary() { return crewSummaryOf(np); }
  function crewSummaryOf(np) {
    const by = new Map(); for (const m of np.members) by.set(m.kind, (by.get(m.kind) || 0) + 1);
    const what = [...by].map(([k, n]) => n + " " + k).join(", ");
    const lead = np.members[np.leadAt];
    const more = np.members.length > 1 ? lead.name + " leads, " + np.members.filter((_, i) => i !== np.leadAt).map((m) => m.name).join(", ") : np.remembered && np.members.length === 1 ? "same as last time" : "";
    return [what, more];
  }
  const ui = {}; // the form's live parts
  function newProjectForm() {
    const out = [];
    const first = !projectList().length;
    if (!first) { const back = btn("‹ Projects", "qui back", () => { np = null; drawStart(); const f = $("start-input"); if (f) f.focus(); }); out.push(back); }
    out.push(h("h1", "", first ? "Your first project" : "New project"));
    if (first) out.push(projectsHomeEditor());
    const form = h("div", "nform");
    const lab = h("label", "f-lab", "Name"); lab.htmlFor = "np-name";
    const name = h("input", "f-name"); name.id = "np-name"; name.value = np.picked ? lastPart(np.picked) : np.name; name.spellcheck = false; name.autocomplete = "off"; name.maxLength = 64;
    name.disabled = !!np.picked;
    name.addEventListener("input", () => { np.name = name.value; np.edited = true; np.check = null; np.problem = ""; refreshForm(); checkName(); });
    name.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); if (!ui.start.disabled && !ui.start.hidden) ui.start.click(); } });
    // The one line under the name: what Start makes, or why it cannot.
    ui.where = h("div", "f-where"); ui.where.setAttribute("role", "status");
    form.append(lab, name, ui.where);
    ui.starts = h("div", "f-starts");
    form.append(ui.starts);
    const crew = np; ui.sign = signBox(() => crewSignIns(crew));
    form.append(ui.sign);
    if (np.more) form.append(moreBody());
    const acts = h("div", "f-acts");
    ui.start = btn("Start", "pri", startProject);
    acts.append(ui.start);
    ui.why = h("p", "why"); ui.why.setAttribute("role", "status");
    form.append(acts, ui.why);
    out.push(form);
    return out;
  }
  function moreBody() {
    const box = h("div", "f-more");
    box.append(h("div", "fm-h", "Agents"));
    for (const k of teams && teams.agents ? teams.agents : []) {
      const row = h("div", "fm-row" + (k.found ? "" : " off"));
      row.append(ico(progOfName(k.name), false), h("span", "", k.name), h("span", "grow"));
      if (!k.found) {
        const s = h("span", "d", "Not on this machine");
        const set = btn("Set up", "sec", () => { np.setup = np.setup === k.name ? null : k.name; drawStart(); });
        set.setAttribute("aria-label", "Set up " + k.name); set.setAttribute("aria-expanded", String(np.setup === k.name));
        row.append(s, set); box.append(row);
        if (np.setup === k.name) box.append(agentSetupPanel(k, () => { hashSetup = null; np.setup = null; np.members.push({ kind: k.name, name: "" }); np.remembered = false; nameMembers(); drawStart(); }, () => { hashSetup = null; np.setup = null; drawStart(); }));
        continue;
      }
      const n = np.members.filter((m) => m.kind === k.name).length;
      const step = h("span", "stepper");
      const minus = h("button", "", "−"); minus.type = "button"; minus.setAttribute("aria-label", "One fewer " + k.name); minus.disabled = n === 0;
      const plus = h("button", "", "+"); plus.type = "button"; plus.setAttribute("aria-label", "One more " + k.name); plus.disabled = n >= 4;
      const num = h("span", "n", String(n)); num.setAttribute("aria-live", "polite");
      const set = (v) => {
        const lead = np.members[np.leadAt];
        if (v > n) np.members.push({ kind: k.name, name: "" });
        else { const i = np.members.map((m) => m.kind).lastIndexOf(k.name); if (i >= 0) np.members.splice(i, 1); }
        np.remembered = false; nameMembers();
        np.leadAt = Math.max(0, np.members.indexOf(lead));
        drawStart();
        const again = $("start").querySelectorAll(".f-more .stepper")[foundKinds().indexOf(k)];
        if (again) again.querySelector(v > n ? "button:last-child" : "button:first-child").focus();
      };
      minus.addEventListener("click", () => set(n - 1)); plus.addEventListener("click", () => set(n + 1));
      step.append(minus, num, plus); row.append(step); box.append(row);
    }
    box.append(h("div", "fm-h", "Names and lead"));
    np.members.forEach((m, i) => {
      const row = h("div", "fm-row");
      const f = h("input", "field"); f.value = m.name; f.maxLength = 32; f.spellcheck = false; f.autocomplete = "off"; f.setAttribute("aria-label", "Name of " + m.kind + " " + (i + 1));
      f.addEventListener("input", () => { m.name = f.value; refreshForm(); });
      row.append(ico(progOfName(m.kind), i === np.leadAt), f, h("span", "d", m.kind));
      const pick = modelPick(m.kind, m.model, (v) => { m.model = v; });
      if (pick) row.append(pick);
      row.append(h("span", "grow"));
      if (i === np.leadAt) row.append(h("span", "d", "lead"));
      else { const mk = btn("Make lead", "qui", () => { np.leadAt = i; drawStart(); }); row.append(mk); }
      box.append(row);
    });
    if (state && state.typing) {
      const lead = np.members[np.leadAt];
      box.append(h("div", "fm-h", "First message" + (lead ? ", to " + lead.name : "")));
      const fm = h("textarea", "fm-msg"); fm.value = np.first; fm.spellcheck = false; fm.setAttribute("aria-label", "First message");
      fm.addEventListener("input", () => { np.first = fm.value; });
      box.append(fm, h("p", "fm-note", "Put in " + (lead ? lead.name + "'s" : "the lead's") + " message box. Nothing is sent until you press Send."));
    }
    box.append(h("div", "fm-h", "Rules"), h("p", "fm-note", "Each agent starts with no options of its own: its own settings decide what it asks you first." + (np.team ? " The setup's own options are not used in a new project." : "")));
    return box;
  }
  function refreshForm() {
    if (!np || !ui.where || !ui.where.isConnected) return;
    const w = ui.where; w.replaceChildren(); w.className = "f-where";
    const useOther = () => { const b = h("button", "lnk", np.picked ? "Use another folder" : "Use a folder I already have"); b.type = "button"; b.addEventListener("click", pickFolder); return b; };
    let shownStart = true, problem = "";
    const existsBox = (p) => {
      w.className = "f-where col";
      const box = h("div", "f-exists");
      const t = h("p", ""); t.append(h("b", "", "This folder is already the project " + p.name + "."), h("span", "", p.agents.length + (p.agents.length === 1 ? " agent" : " agents") + (p.lead ? " · " + p.lead.name + " leads" : "")));
      box.append(p.lead ? ico(progOf(p.lead), true) : h("span"), t, btn("Open it", "pri", () => { np = null; openProject(p.key); }));
      const alt = h("div", "f-where alt");
      const mk = h("button", "lnk", "Make a new folder instead"); mk.type = "button"; mk.addEventListener("click", () => { const taken = !np.picked; np.picked = null; np.check = null; if (taken) { np.name = np.name.trim() + "-2"; np.edited = true; } drawStart(); focusName(); checkName(); });
      alt.append(useOther(), mk);
      w.append(box, alt);
      shownStart = false;
    };
    if (np.picked) {
      const p = projectAtFolder(np.picked);
      w.append(h("span", "d", "You picked"), Object.assign(h("span", "mono path", np.picked), { title: np.picked }));
      if (p) existsBox(p);
      else { const mk = h("button", "lnk", "Make a new folder instead"); mk.type = "button"; mk.addEventListener("click", () => { np.picked = null; drawStart(); focusName(); checkName(); }); w.append(useOther(), mk); }
    } else if (np.typing) {
      // A folder the person already has, typed in full: it works from any device the page is open on.
      const f = h("input", "field mono"); f.placeholder = "The folder's full path, from the drive"; f.spellcheck = false; f.autocomplete = "off"; f.setAttribute("aria-label", "A folder you already have, in full");
      const use = btn("Use it", "sec", () => { const v = f.value.trim(); if (!/^([a-zA-Z]:[\\/]|~([\\/]|$)|\\\\|\/)/.test(v)) { ui.why.textContent = "Give the folder's full path, from the drive."; return; } np.picked = v; np.typing = false; drawStart(); });
      f.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); use.click(); } });
      w.append(f, use);
      // The system's own folder dialog opens on the machine Lillignode runs on, so only on this press.
      if (teams && teams.browse && !np.noDialog) { const b = btn("Browse…", "sec", browseFolder); b.title = "Opens your system's own folder dialog, on the machine Lillignode runs on"; w.append(b); }
      w.append(btn("Cancel", "qui", () => { np.typing = false; refreshForm(); }));
      setTimeout(() => f.focus(), 0);
      shownStart = false;
    } else {
      const c = np.check;
      const home = teams && teams.projects_folder ? teams.projects_folder : "";
      if (c && c.exists) {
        const p = projectAtFolder(c.folder);
        if (p) existsBox(p);
        else {
          w.classList.add("bad");
          w.append(h("span", "", c.problem || "There is already a folder of that name."));
          const there = h("button", "lnk", "Use that folder"); there.type = "button"; there.addEventListener("click", () => { np.picked = c.folder; drawStart(); });
          w.append(there);
          problem = c.problem || "That folder is there already.";
        }
      } else if (c && c.problem) {
        w.classList.add("bad"); w.append(h("span", "", c.problem)); problem = c.problem;
        w.append(useOther());
      } else {
        const folder = c ? c.folder : home ? home.replace(/[\\/]+$/, "") + (home.includes("/") && !home.includes("\\") ? "/" : "\\") + np.name.trim() : "";
        w.append(h("span", "d", "Makes"), Object.assign(h("span", "mono path", folder), { title: folder }), useOther());
        if (!c) problem = "checking";
      }
    }
    if (np.problem) { w.className = "f-where bad"; w.replaceChildren(h("span", "", np.problem), useOther()); problem = np.problem; }
    // The crew line: who starts, or why nothing can.
    const trouble = crewTrouble();
    ui.starts.replaceChildren(h("span", "d", "Starts"));
    if (trouble && !np.members.length) ui.starts.append(h("span", "bad", trouble));
    else {
      const [what, more] = crewSummary();
      ui.starts.append(crewIcons(np.members.map((m) => progOfName(m.kind)), true), h("b", "", what));
      if (more) ui.starts.append(h("span", "d", more));
      const t = trustsLine(np); if (t) ui.starts.append(h("span", "d trusts", "· " + t));
    }
    ui.starts.append(h("span", "grow"));
    const mb = h("button", "more" + (np.more ? " open" : ""), "More"); mb.type = "button"; mb.setAttribute("aria-expanded", String(np.more));
    mb.append(svg('<svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true"><path d="M2.5 4 5 6.5 7.5 4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>'));
    mb.addEventListener("click", () => { np.more = !np.more; drawStart(); const again = $("start").querySelector(".f-starts .more"); if (again) again.focus(); });
    ui.starts.append(mb);
    if (trouble && np.members.length) { const t = h("p", "bad starts-why", trouble); ui.starts.after(t); const old = ui.starts.parentNode.querySelectorAll(".starts-why"); if (old.length > 1) old[0].remove(); }
    else { const old = ui.starts.parentNode && ui.starts.parentNode.querySelector(".starts-why"); if (old) old.remove(); }
    ui.sign.fill();
    const may = teams && teams.starting ? "" : "This page may not start projects: \"page_can_start\" is off in Lillignode's settings.";
    const why = may || trouble || (problem === "checking" ? "" : problem);
    ui.start.hidden = !shownStart;
    ui.start.textContent = np.busy ? "Starting…" : np.members.length > 1 ? "Start " + np.members.length + " agents" : "Start";
    ui.start.disabled = !!why || problem === "checking" || np.busy;
    ui.start.title = why;
    ui.why.textContent = may || "";
  }
  // "Use a folder I already have": the folder is typed in full, with Browse beside it for the dialog.
  function pickFolder() { np.typing = true; refreshForm(); }
  function browseFolder() {
    const was = ui.why.textContent; ui.why.textContent = "Choose the folder in the window that opened.";
    fetch("folder", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: teams.starting, from: np.picked || (teams && teams.projects_folder) || "" }), signal: AbortSignal.timeout(30 * 60 * 1000) })
      .then((r) => (r.ok ? r.json() : r.text().then((t) => ({ outcome: "refused", words: t }))))
      .then((heard) => {
        if (!np) return;
        if (heard.outcome === "sent" && heard.folder) { np.picked = heard.folder; np.problem = ""; drawStart(); return; }
        // No dialog could be shown: the folder is typed in full instead, with the reason kept in view.
        if (heard.type_instead) { np.typing = true; np.noDialog = true; refreshForm(); }
        ui.why.textContent = heard.words || was || "";
      })
      .catch(() => { if (np) ui.why.textContent = "Lillignode did not answer. Try again."; });
  }
  // Start: the keeper reaches and switches on, the folder is made and the crew starts, then the
  // project opens. Lillignode sends the first message to the lead once it is ready.
  function startProject() {
    if (!np || (!np.fromHome && ui.start.disabled)) return;
    const members = [np.members[np.leadAt], ...np.members.filter((_, i) => i !== np.leadAt)].map((m) => ({ kind: m.kind, name: m.name.trim(), model: m.model || "" }));
    const first = np.first.trim();
    // The words go with the start: Lillignode sends them to the lead once it is ready, page open or not.
    const sendFirst = first && state && state.typing ? { first_message: first } : {};
    const body = np.picked ? { folder: np.picked, members, create: false, ...sendFirst } : { project: np.name.trim(), members, ...sendFirst };
    const kinds = members.map((m) => m.kind);
    const before = new Set(state ? state.agents.map((a) => a.key) : []);
    np.busy = true; np.problem = ""; refreshForm();
    const flipped = new Promise((done) => scene.flip(done));
    Promise.all([post("start", { token: teams.starting, run: String(state ? state.run : ""), ...body }), flipped]).then(([heard]) => {
      if (!np) return;
      np.busy = false;
      if (heard.outcome !== "sent") { np.problem = heard.words; if (np.fromHome) { np.fromHome = false; drawStart(); } else refreshForm(); return; }
      try { localStorage.setItem(LAST_CREW, JSON.stringify(kinds)); } catch {}
      np = null; startTyped = "";
      readTeams();
      const until = Date.now() + 15000;
      const look = () => {
        const fresh = state ? state.agents.find((a) => !before.has(a.key)) : null;
        if (fresh) {
          openProject(projKey(fresh), fresh.key);
          if (first) firstSent.set(fresh.key, first);
          said(heard.words);
          return;
        }
        if (Date.now() < until) return setTimeout(look, 300);
        openStart();
        said(first ? heard.words + " No new agent appeared, so the first message was not put anywhere: " + first : heard.words);
      };
      look();
    });
  }
  // "Projects live in": where new projects are made. Changed here or on the "?" page; new projects only.
  function projectsHomeEditor() {
    const box = h("div", "f-home");
    let editing = false;
    const draw = () => {
      const home = teams && teams.projects_folder ? teams.projects_folder : "";
      box.replaceChildren();
      if (!editing) {
        box.append(h("span", "d", "Projects live in"), Object.assign(h("span", "mono path", home || "not set"), { title: home }));
        if (teams && teams.starting) box.append(Object.assign(btn("Change", "lnk", () => { editing = true; draw(); }), {}));
        if (teams && teams.projects && teams.projects.problem) box.append(h("p", "bad", teams.projects.problem));
        return;
      }
      const f = h("input", "field mono"); f.value = home; f.spellcheck = false; f.autocomplete = "off"; f.setAttribute("aria-label", "Where new projects live, in full");
      const why = h("p", "why"); why.setAttribute("role", "status");
      const save = btn("Save", "sec", () => {
        save.disabled = true;
        post("start", { token: teams.starting, run: String(state ? state.run : ""), projects_folder: f.value.trim() }).then((heard) => {
          save.disabled = false;
          if (heard.outcome !== "sent") { why.textContent = heard.words; return; }
          readTeams().then(() => { editing = false; draw(); if (np) { np.check = null; refreshForm(); checkName(); } said(heard.words); });
        });
      });
      f.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); save.click(); } if (e.key === "Escape") { e.stopPropagation(); editing = false; draw(); } });
      box.append(h("span", "d", "Projects live in"), f, save, btn("Cancel", "qui", () => { editing = false; draw(); }), h("p", "d", "Only new projects go there. Projects you already have stay where they are."), why);
      setTimeout(() => { f.focus(); f.select(); }, 0);
    };
    draw();
    return box;
  }

  // ---------- + Add (pass 11): an agent, or a helper for the lead, in this project ----------
  // A model for this launch only, by the names its kind's row lists (for Codex and Grok Build, the models
  // their own list says their sign-in can use, by the names they show), or its default.
  // Nothing is written into the agent's own settings.
  function modelPick(kind, value, set) {
    const { names = [], shown = {} } = kindNamed(kind).model;
    if (!names.length) return null;
    const sel = h("select", "field"); sel.setAttribute("aria-label", "Model, for this start only");
    for (const m of ["", ...names]) { const o = h("option", "", m ? shown[m] || m : "its default"); o.value = m; o.selected = m === (value || ""); sel.append(o); }
    sel.addEventListener("change", () => set(sel.value));
    return sel;
  }
  function openAdder() {
    const old = $("adder"); if (old) { old.remove(); addBtn.classList.remove("open"); return; }
    const p = projectByKey(here); if (!p) return;
    const lead = p.agents.find((a) => a.lead && a.running);
    const kinds = foundKinds();
    const form = { helper: false, kind: (kindList().map((r) => kinds.find((k) => k.name === r.name)).find(Boolean) || kinds[0] || {}).name, name: "", model: "" };
    const pop = h("div", "adder"); pop.id = "adder"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", "Add to " + p.name);
    const unique = (base) => { const taken = openNames(); let k = 1, n = base; while (taken.has(n.toLowerCase())) n = base + "-" + ++k; return n; };
    const draw = () => {
      pop.replaceChildren(h("div", "ad-h", "Add to " + p.name));
      const opt = (on, title, line, pick, disabled) => {
        const b = h("button", "ad-opt" + (on ? " on" : "")); b.type = "button"; b.setAttribute("role", "radio"); b.setAttribute("aria-checked", String(on)); b.disabled = !!disabled;
        const t = h("span", "t"); t.append(h("b", "", title), h("span", on && pick === true ? "why" : "", line));
        b.append(h("span", "radio" + (on ? " on" : "")), t);
        b.addEventListener("click", () => { form.helper = pick; form.name = ""; draw(); });
        return b;
      };
      const group = h("div", "ad-opts"); group.setAttribute("role", "radiogroup");
      group.append(opt(!form.helper, "Agent", "Its own conversation in " + p.name, false),
        opt(form.helper, lead ? "Helper for " + lead.name : "Helper", lead ? "Works for " + lead.name + ": it sits under " + lead.name + " in the list, and what it finishes shows in " + lead.name + "'s work." : "This project has no lead running to help.", true, !lead));
      pop.append(group);
      const row = h("div", "ad-f");
      const seg = h("div", "seg");
      for (const k of kinds) { const b = h("button", form.kind === k.name ? "on" : "", k.name); b.type = "button"; b.setAttribute("aria-pressed", String(form.kind === k.name)); b.addEventListener("click", () => { form.kind = k.name; form.name = ""; form.model = ""; draw(); }); seg.append(b); }
      if (!form.name) form.name = unique(form.helper && lead ? lead.name + "-helper" : shortOf(form.kind) || "agent");
      const name = h("input", "field"); name.value = form.name; name.maxLength = 32; name.spellcheck = false; name.autocomplete = "off"; name.setAttribute("aria-label", "Its name");
      name.addEventListener("input", () => { form.name = name.value; check(); });
      name.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); add.click(); } if (e.key === "Escape") { e.stopPropagation(); close(); } });
      row.append(ico(progOfName(form.kind || ""), false), name);
      const pick = modelPick(form.kind, form.model, (v) => { form.model = v; });
      if (pick) row.append(pick);
      pop.append(seg, row);
      const acts = h("div", "ad-acts"); const why = h("p", "why");
      const add = btn(form.helper ? "Add helper" : "Add agent", "pri", () => {
        const pr = problem(); if (pr) { why.textContent = pr; return; }
        add.disabled = true; why.textContent = "";
        const before = new Set(state.agents.map((a) => a.key));
        const running = p.agents.find((a) => a.running);
        const body = form.helper ? { beside: lead.key, helper: true } : running ? { beside: running.key, helper: false } : { folder: p.folder, join: true };
        post("start", { token: teams.starting, run: String(state.run), ...body, members: [{ kind: form.kind, name: form.name.trim(), model: form.model }] }).then((heard) => {
          if (heard.outcome !== "sent") { why.textContent = heard.words; add.disabled = false; return; }
          close(); said(heard.words);
          const until = Date.now() + 15000;
          const look = () => { const fresh = state ? state.agents.find((a) => !before.has(a.key)) : null; if (fresh) { choose(fresh.key); return; } if (Date.now() < until) setTimeout(look, 300); };
          look();
        });
      });
      acts.append(add, btn("Cancel", "qui", close));
      pop.append(signBox(() => crewSignIns(form, [form.kind])), acts, why);
      const problem = () => {
        if (!teams || !teams.starting) return "This page may not start agents: \"page_can_start\" is off in Lillignode's settings.";
        if (!form.kind) return "No agent was found on this machine.";
        const k = (teams.agents || []).find((x) => x.name === form.kind);
        if (signedOut(k) && !(form.own && form.own.has(form.kind))) return form.kind + " is not signed in. This turns on by itself once it is.";
        const n = form.name.trim();
        if (!NAME_OK.test(n)) return "A name starts with a letter or digit, then letters, digits, spaces, - _ or . (32 at most).";
        if (openNames().has(n.toLowerCase())) return "An agent named \"" + n + "\" is already open.";
        return "";
      };
      const check = pop.check = () => { const pr = problem(); add.disabled = !!pr; add.title = pr; why.textContent = form.name ? pr : ""; };
      check();
      setTimeout(() => { name.focus(); name.select(); }, 0);
    };
    const close = () => { pop.remove(); addBtn.classList.remove("open"); addBtn.focus(); };
    draw();
    document.body.append(pop);
    addBtn.classList.add("open");
    const r = addBtn.getBoundingClientRect();
    if (phone.matches) { pop.classList.add("sheetish"); }
    else { pop.style.left = Math.max(8, px(r.left)) + "px"; pop.style.bottom = Math.max(8, px(innerHeight - r.top) + 6) + "px"; }
    readTeams().then(() => { if (pop.isConnected) draw(); });
  }
  document.addEventListener("click", (e) => { const a = $("adder"); if (a && e.target.isConnected && !a.contains(e.target) && e.target !== addBtn) { a.remove(); addBtn.classList.remove("open"); } });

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
  // The program as a person reads it: its kind's name where a row knows its file.
  const programOf = (runs) => { const { file, row } = runsOf(runs); return row ? row.name : file || "?"; };

  // Names follow the engine's own rule; it checks everything again and starts nothing if one thing is wrong.
  const NAME_OK = /^[A-Za-z0-9][A-Za-z0-9 ._-]{0,31}$/;
  // A kind's short name for its members, as its program's file is named.
  const shortOf = (kind) => kindNamed(kind).command || "";
  // A suggested name is never one an open agent or another member already has.
  function openNames() { return new Set((state ? state.agents : []).map((a) => a.name.toLowerCase())); }


  // ---------- setting up an agent that is not on this machine ----------
  // What it is, its maker's own install line and instructions, where signing in happens, and Check
  // again, with its Sign in button once it is found. Check again asks Lillignode to read
  // PATH as a new terminal would get it, then look again; once found, `found(name)` is called.
  function agentSetupPanel(k, found, leave) {
    const box = h("div", "agent-setup"); box.setAttribute("role", "region"); box.setAttribute("aria-label", "Set up " + k.name);
    const token = teams && teams.starting;
    const can = !!token;
    box.append(h("p", "", k.name + " is not on this computer yet."));
    if (k.what) box.append(h("p", "d", k.what));
    const lines = (k.install || []).join("\n");
    const why = h("p", "why"); why.setAttribute("aria-live", "polite");
    const copyLine = (text, label) => {
      const copy = btn("Copy", "qui", () => {
        const done = () => { copy.textContent = "Copied"; setTimeout(() => { copy.textContent = "Copy"; }, 1500); };
        const no = () => { why.textContent = "Copying was refused here: select the line and copy it yourself."; };
        try { navigator.clipboard.writeText(text).then(done, no); } catch { no(); }
      });
      copy.setAttribute("aria-label", label); return copy;
    };
    // The window: the exact command first, then what it prints, as it prints it.
    const win = h("div", "su-win"); const bar = h("div", "su-bar"); const stat = h("span", "su-stat", "Not started");
    bar.append(h("span", "", "Install " + k.name), h("span", "grow"), stat);
    const scr = h("pre", "su-scr mono"); scr.setAttribute("aria-label", "What the install prints"); scr.setAttribute("aria-live", "off");
    win.append(bar, scr);
    const acts = h("div", "acts"); const fail = h("p", "su-fail"); fail.hidden = true;
    const here = h("div", "su-here");
    const result = h("div", "su-result"); result.setAttribute("aria-live", "polite");
    const post = (action) => fetch("setup", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ token, agent: k.name, action }), signal: AbortSignal.timeout(20000) })
      .then((r) => (r.ok ? r.json() : r.text().then((t) => Promise.reject(new Error(t || "refused")))));
    let timer = null, last = null;
    const STAT = { idle: "Not started", running: "Running", finished: "Finished", failed: "Stopped", stopped: "Stopped" };
    function paint(v) {
      last = v;
      const cmd = v.command || lines;
      scr.replaceChildren(h("span", "dm", "> "), h("span", "cmdl", cmd));
      for (const l of v.lines || []) scr.append(document.createTextNode("\n" + l));
      scr.scrollTop = scr.scrollHeight;
      stat.textContent = STAT[v.state] || v.state; stat.dataset.state = v.state;
      acts.replaceChildren();
      fail.hidden = v.state !== "failed" && v.state !== "stopped";
      if (!fail.hidden) fail.textContent = (v.state === "stopped" ? "You stopped it. " : "The install stopped with an error; the last lines are in the window. ") + "Lillignode changed nothing itself: what the line did before it stopped is shown there. If it asked a question it could not be answered here: run it yourself, beside.";
      if (v.state === "running") acts.append(btn("Stop", "sec", () => { post("stop").then(paint).catch(oops); }));
      else if (v.state === "finished") acts.append(btn("Check it", "pri", check));
      else { acts.append(btn(v.state === "idle" ? "Run it here" : "Try again", "pri", () => { why.textContent = ""; post("run").then((n) => { paint(n); poll(); }).catch(oops); })); acts.append(btn("Not now", "qui", () => { if (leave) leave(); else box.hidden = true; })); }
      if (!can) acts.replaceChildren();
    }
    const oops = (e) => { why.textContent = String((e && e.message) || e).slice(0, 300); };
    function poll() {
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (!box.isConnected) return;
        fetch("setup?agent=" + encodeURIComponent(k.name), { cache: "no-store", signal: AbortSignal.timeout(5000) }).then((r) => r.json())
          .then((v) => { paint(v); if (v.state === "running") poll(); })
          .catch(() => poll());
      }, 700);
    }
    function check() {
      why.textContent = ""; result.replaceChildren(h("p", "d", "Looking…"));
      const asked = can ? post("check").then((v) => v.checked) : fetch("teams?again=1", { cache: "no-store" }).then((a) => a.json()).then((t) => { teams = t; const n = (t.agents || []).find((x) => x.name === k.name); return { installed: n && n.found ? { found: true, version: "" } : { found: false, why: k.name + " is still not found." }, signed_in: null }; });
      asked.then((c) => {
        const r = h("div", "su-found");
        if (!c.installed.found) {
          r.append(h("p", "su-bad", /is there, but/.test(c.installed.why || "") ? c.installed.why : k.name + " is still not found on this machine."), h("p", "d", "Let the install finish, then check again. A program installed after Lillignode started can need Lillignode started again from a new terminal."));
          r.append(btn("Check again", "sec", check)); result.replaceChildren(r); return;
        }
        r.append(h("p", "su-ok", "Found " + (c.installed.version || k.name)));
        const cmd = last && last.sign_in_command;
        if (cmd) {
          const s = c.signed_in;
          r.append(h("p", "d", "Signed in? Lillignode ran " + cmd + ": " + (!s ? "it did not say." : s.ok ? "signed in." : "not signed in" + (s.said ? " (" + s.said + ")" : "") + ".")));
        } else r.append(h("p", "d", "It has no command that says whether you are signed in. Start it once and it asks."));
        if (!(c.signed_in && c.signed_in.ok)) r.append(h("p", "d", (last && last.sign_in) || ("You sign in inside " + k.name + " itself, the first time you start it.")));
        r.append(btn("Back, with " + k.name, "pri", () => { fetch("teams?again=1", { cache: "no-store" }).then((a) => a.json()).then((t) => { teams = t; }).catch(() => {}).finally(() => found(k.name)); }));
        // Its Sign in button, once its own word on that has been read again.
        readTeams().then(() => { if (r.isConnected) r.insertBefore(signBox(() => signInParts([k.name])), r.lastChild); });
        said(k.name + " was found.");
        result.replaceChildren(r);
      }).catch(() => { result.replaceChildren(h("p", "su-bad", "Lillignode did not answer, so nothing was looked for. Try again in a moment.")); });
    }
    const you = h("div", "su-you"); you.append(h("div", "d", "Or run it yourself, in a terminal"));
    const row = h("div", "line"); row.append(h("code", "mono", lines), copyLine(lines, "Copy the install line")); you.append(row);
    you.append(btn("I’ve run it: check", "sec", check));
    here.append(win, acts, fail);
    box.append(h("div", "su-grid"), why);
    box.querySelector(".su-grid").append(here, you);
    box.append(result);
    if (k.docs) {
      const p = h("p", "d"); const a = h("a", "lnk", k.name + "'s own instructions");
      a.href = "https://" + k.docs; a.target = "_blank"; a.rel = "noopener noreferrer";
      p.append(a, document.createTextNode(" (" + k.docs + ")")); box.append(p);
    }
    box.append(h("p", "d", can ? "The line runs in this window, where you can watch it. Lillignode types nothing into it and never sees your sign-in." : "Lillignode cannot run it from here: the page is not set to start things. Run the line yourself, beside, then check."));
    paint({ state: "idle", lines: [], command: lines });
    if (can) fetch("setup?agent=" + encodeURIComponent(k.name), { cache: "no-store" }).then((r) => r.json()).then((v) => { paint(v); if (v.state === "running") poll(); }).catch(() => {});
    return box;
  }

  // ---------- add an agent to a running crew (pass 6, screen 3) ----------
  // Kind, name, helper of the lead or crew member, a first message. Its folder is the crew's;
  // it starts with no options of its own. Lillignode checks it all again before starting it.
  function addToCrew(beside) {
    const known = (teams && teams.agents ? teams.agents : []).filter((k) => k.found);
    const crew = state.agents.filter((x) => sameProj(x, beside));
    const lead = crew.find((x) => x.lead);
    const form = { kind: (known[0] || {}).name, name: "", helper: !!lead, first: "", setup: null };
    const review = $("review");
    function draw() {
      const sheet = h("div", "sheet newcrew");
      const top = h("div", "top"); top.append(h("h2", "", "Add to the crew in " + (projName(beside) || "this folder"))); sheet.append(top);
      const kg = h("div", "grp"); kg.append(h("p", "h3", "Kind"));
      const kinds = h("div", "kinds");
      for (const k of teams && teams.agents ? teams.agents : []) {
        const t = h("button", "kind" + (form.kind === k.name ? " on" : "") + (k.found ? "" : " off")); t.type = "button";
        t.setAttribute("aria-pressed", String(form.kind === k.name));
        t.append(ico(progOfName(k.name), false, true), h("span", "", k.name));
        if (!k.found) {
          // Not on this machine: the tile says so and opens how to set it up.
          t.append(h("span", "tag", "Set up")); t.removeAttribute("aria-pressed");
          t.setAttribute("aria-expanded", String(form.setup === k.name));
          t.title = k.name + " is not on this computer. Shows how to set it up.";
          t.addEventListener("click", () => { form.setup = form.setup === k.name ? null : k.name; draw(); });
        } else t.addEventListener("click", () => { form.kind = k.name; form.setup = null; draw(); });
        kinds.append(t);
      }
      kg.append(kinds);
      const wanted = (teams && teams.agents || []).find((k) => k.name === form.setup && !k.found);
      if (wanted) kg.append(agentSetupPanel(wanted, (name) => { form.setup = null; form.kind = name; draw(); }));
      sheet.append(kg);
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
      if (form.kind) sheet.append(h("p", "d", usedLine(form.kind)), signBox(() => signInParts([form.kind])));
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
      const opened = form.setup && sheet.querySelector('.kind[aria-expanded="true"]');
      if (opened) opened.focus(); else name.focus();
    }
    readTeams().then(() => { if (!form.kind) form.kind = ((teams && teams.agents || []).find((k) => k.found) || {}).name; draw(); });
  }

  // A saved setup, read before it starts.
  function openReview(team) {
    const agents = team.agents.map((a) => ({ label: a.label, runs: a.runs, folder: a.folder_path || a.folder || "" }));
    if (!agents.length) return;
    const review = $("review");
    const sheet = h("div", "sheet");
    const top = h("div", "top");
    const name = h("h2", "", team.name); name.id = "review-name";
    top.append(name, crewIcons(agents.map((a) => progOfRuns(a.runs) || progOfName(a.label))));
    sheet.append(top);
    const folder = agents.find((a) => a.folder);
    const first = h("div", "grp"); first.hidden = !(state && state.typing) || !team.first_message; first.append(h("p", "h3", "First message"));
    const fm = h("textarea"); fm.spellcheck = false;
    first.append(fm);
    sheet.append(first);
    // Only what the person must know to press the button: who is used (one line a kind), where it
    // starts, and who leads. Everything else is under Details, closed.
    const kinds = new Map();
    for (const a of agents) { const prog = programOf(a.runs) !== "?" ? programOf(a.runs) : a.label; kinds.set(prog, (kinds.get(prog) || 0) + 1); }
    for (const [prog, n] of kinds) sheet.append(h("p", "", whoLine(prog, n)), signBox(() => signInParts([prog])));
    // Already running in its folder: not started again.
    const running = (a) => state && state.agents.some((x) => x.running && x.label === a.label);
    // A crew running where this would start: said, and nothing starts until the person chooses to add to it.
    const there = agents.filter((a) => !running(a)).map((a) => crewAt(a.folder)).find(Boolean);
    let joined = false;
    const whereLine = h("p", "");
    const leadLine = h("p", "");
    const leader = team.lead || agents[0].label;
    const placeLines = () => {
      if (there && joined) { whereLine.textContent = joinsLine(there, leader); leadLine.hidden = true; return; }
      whereLine.textContent = "Starts in " + (folder ? folder.folder : "the folder Lillignode was started in") + ".";
      leadLine.textContent = leader + " leads this crew."; leadLine.hidden = false;
    };
    placeLines();
    sheet.append(whereLine, leadLine);
    const ask = h("div", "there"); ask.setAttribute("role", "status");
    if (there) {
      ask.append(h("p", "", crewThereLine(there)));
      const row = h("div", "acts");
      row.append(btn("Add these agents to that crew", "sec", () => {
        joined = true; ask.remove(); placeLines();
        const b = $("review").querySelector(".acts .pri"); if (b) { b.disabled = !!why; b.title = why; b.textContent = "Add to crew"; b.focus(); }
        const w = $("review").querySelector(".sheet > .why"); if (w) w.remove();
      }));
      // A setup's folder is part of it: another folder is a New crew, said so; Back leaves without starting.
      ask.append(row, h("p", "d", "A setup starts in its own folder. To work in another, go Back and start a New crew there."));
      sheet.append(ask);
    }
    const more = h("details", "more"); more.append(h("summary", "", "Details"));
    const crew = h("div", "grp"); crew.append(h("p", "h3", "Crew"));
    for (const a of agents) {
      const li = h("div", "li"); li.title = a.runs;
      li.append(ico(progOfRuns(a.runs) || progOfName(a.label), false), h("span", "", a.label), h("span", "d v", programOf(a.runs) + (running(a) ? " · running" : "")));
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
        const prog = progOfRuns(a.runs) || progOfName(a.label);
        if (prog === "claudecode" || prog === "codex") free.append(h("div", "rule", a.label + " Lillignode's crew tools (list_crew, propose_hand_off, raise_card, propose_agents, lay_out_steps, read_plan, add_note, second_look, open_draft, hand_in_draft), this run only: they read, list steps and keep notes. Anything else is a card for you, unless you let the project's hand-offs or its lead's starts go at once"));
        else if (prog === "grok") own.append(h("div", "rule d", a.label + ": Lillignode's crew tools ask, as its own settings say (no way to allow them for one run)"));
        // Claude Code's own background service runs it, not Lillignode, so it is given no seat key.
        if (teams.untied === "claude-code" && prog === "claudecode") own.append(h("div", "rule d", a.label + ": its proposals are not tied to its seat, since it runs under Claude Code's own background service. They still wait for you"));
      }
    }
    if (free.children.length === 1) free.append(h("div", "rule d", "—"));
    if (own.children.length === 1) own.append(h("div", "rule d", "—"));
    two.append(free, own); more.append(two);
    // What Lillignode itself types into agents, when the settings ask.
    if (state && state.crew_talk) {
      const told = h("div", "grp");
      told.append(h("p", "h3", "Crew talk: Lillignode types, as information"), h("p", "", "To every agent in a project: one line when someone joins or leaves the crew. To the agent that sent a hand-off: one line when the receiver finishes it, with no card. These come with crew talk even while tell_sender is off; tell_sender adds the lines about what you did to a card, and the one to the lead. Only when that agent is idle or done, never while it needs you."));
      more.append(told);
    }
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
      const startBtn = btn("Use it", "pri", () => { if (there && !joined) return; startSetup(team, fm.value, joined); }, why);
      startBtn.title = "Starts " + toStart + (toStart === 1 ? " agent" : " agents") + " as you";
      // Nothing starts in a running crew's folder until the person chooses to add to it.
      if (there) { startBtn.disabled = true; startBtn.title = "Choose first: add these agents to that crew, or pick another folder."; }
      acts.append(startBtn);
    }
    sheet.append(more);
    acts.append(btn("Edit setup", "qui", () => { closeReview(); closeStart(); setupJustSaved = false; openSetup(team.name); }));
    acts.append(btn("Back", "qui", closeReview));
    sheet.append(acts);
    if (why) sheet.append(h("p", "why", toStart ? why : "All running"));
    review.replaceChildren(sheet); review.hidden = false;
    review.onclick = (e) => { if (e.target === review) closeReview(); };
    // The keyboard starts in the first message, never on Start.
    fm.focus();
  }
  function closeReview() { $("review").hidden = true; }
  function startSetup(team, firstMessage, join) {
    const startBtn = $("review").querySelector(".acts .btn.pri"); startBtn.disabled = true;
    const before = new Set(state ? state.agents.map((a) => a.key) : []);
    post("start", { token: teams.starting, run: String(state ? state.run : ""), name: team.name, shown: team.shown, ...(join ? { join: true } : {}) })
      .then((heard) => {
        if (heard.outcome !== "sent") {
          const p = $("review").querySelector(".why") || h("p", "why"); p.textContent = heard.words; $("review").querySelector(".sheet").append(p); startBtn.disabled = false;
          return;
        }
        closeReview(); closeStart();
        // The first message goes into the message box of the first agent this press started,
        // and waits there for Send. Nothing is sent by itself, and no other agent is given it.
        // What was done is said in that agent's project, once it is open.
        const until = Date.now() + 15000;
        const look = () => {
          const fresh = state ? state.agents.find((a) => !before.has(a.key)) : null;
          if (fresh) {
            choose(fresh.key);
            if (firstMessage.trim() && state.typing && !msg.value.trim()) { msg.value = firstMessage.trim(); draftFor = fresh.key; drawComposer(); msg.focus(); said(heard.words + " The first message is in " + fresh.name + "'s box: press Send when you are ready."); }
            else said(heard.words);
            return;
          }
          if (Date.now() < until) return setTimeout(look, 300);
          said(firstMessage.trim() ? heard.words + " No new agent appeared, so the first message was not put anywhere: " + firstMessage.trim() : heard.words);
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
      // Until its file is read it takes no room: a canvas's own 300 by 150 would make its card shrink then.
      if (h.sp) { size(h); set(h, state); } else { cv.style.width = cv.style.height = "0"; f.waiting.push(h); }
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
      const cv = document.createElement("canvas"), dpr = Math.max(1, Math.round(devicePixelRatio || 1)), dot = scale * dpr;
      cv.width = g[0].length * dot; cv.height = g.length * dot;
      Object.assign(cv.style, { position: "fixed", left: 0, top: 0, width: g[0].length * scale + "px", height: g.length * scale + "px", pointerEvents: "none", zIndex: 50 });
      const ctx = cv.getContext("2d");
      g.forEach((r, y) => [...r].forEach((ch, x) => { if (ch !== "." && col[ch]) { ctx.fillStyle = col[ch]; ctx.fillRect(x * dot, y * dot, dot, dot); } }));
      document.body.appendChild(cv);
      const a = fromEl.getBoundingClientRect(), b = toEl.getBoundingClientRect();
      const p0 = [Math.round(px(a.left + a.width / 2)), Math.round(px(a.top + a.height / 2))], p1 = [Math.round(px(b.left + b.width / 2)), Math.round(px(b.top + b.height / 2))];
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
    // The project's own agents only, as its list.
    const mine = state.agents.filter((a) => agentIn(a, here || "*"));
    const keep = new Set(mine.map((a) => a.key));
    for (const [k, t] of tileEls) if (!keep.has(k)) { t.el.remove(); sprite.forget(t.sprite); tileEls.delete(k); }
    mine.forEach((a, i) => {
      let t = tileEls.get(a.key);
      if (!t) {
        const el = h("button", "gtile"); el.type = "button";
        el.addEventListener("click", () => { showTiles = false; choose(a.key); });
        const art = h("span", "art"), g = h("span", "g"); art.append(g);
        sprite.ready(TILE_SPRITE);
        t = { el, art, g, body: h("span", "body"), sprite: sprite.mount(g, spriteState(a), a.lead, TILE_SPRITE), spState: spriteState(a), spLead: a.lead, sig: "" };
        el.append(art, t.body);
        tileEls.set(a.key, t);
      }
      const sp = sprite.ready(TILE_SPRITE);
      if (sp) t.art.style.height = sp.h + 8 + "px";
      const s = stateOf(a);
      const sig = JSON.stringify([a.name, a.lead, s, a.vendor, a.model, a.words, waitsFor(a), short(since(a.reported_at != null ? a.reported_at : a.text_changed_at))]);
      if (sig !== t.sig) {
        t.sig = sig;
        t.el.className = "gtile st-" + s; // prefixed: "need" and "work" are other things' classes
        const who = h("span", "who"); who.append(ico(progOf(a), a.lead), h("span", "nm", a.name), h("span", "grow"), h("span", "age", short(since(a.reported_at != null ? a.reported_at : a.text_changed_at))), sign(s));
        const parts = [who, h("span", "vend" + (a.model ? "" : " nr"), modelLine(a))];
        if (["need", "stop", "exit", "unknown", "start"].includes(s)) parts.push(h("span", "word " + s, s === "need" ? "Needs you" + (waitsFor(a) ? ": " + waitsFor(a) : "") : WORD[s]));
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
  function sceneTend() {
    if (!$("start").hidden) scene.drawScreen();
  }

  // The hand-off pass: a card whose words have just gone to the agent it names. The
  // sender's gnome passes the paper, it crosses above the page, and the receiver's gnome takes it;
  // then each goes back to what its own report says. Cards sent before the page opened do not play.
  const passSeen = new Set();
  let passSeeded = false;
  function handoffPass() {
    for (const c of state.handoffs ? state.handoffs.cards : []) {
      if (!/^sen(ding|t)$/.test(c.state) || passSeen.has(c.id)) continue;
      passSeen.add(c.id);
      if (!passSeeded) continue;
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
  function tabWith(el, words, n, pill) {
    const parts = [h("span", "", words)];
    if (n) { const c = h("span", "n"); c.append(svg(SIGN.need), h("b", "", String(n))); parts.push(c); }
    if (pill) parts.push(newPill());
    keepEls(el, parts);
  }
  function drawTabs() {
    $("tabs").hidden = !phone.matches;
    tabWith($("tab-agents"), "Agents", agentsNeeding());
    tabWith($("tab-board"), "Board", decideCards());
    tabWith($("tab-done"), "Done", 0, !!(state && state.handoffs && state.handoffs.cards.some((c) => isNew(c) && !loud(c) && cardIn(c, scopeOf()))));
  }
  const phoneTab = (which) => {
    for (const t of ["agents", "board", "done"]) $("tab-" + t).classList.toggle("on", t === which);
    document.body.classList.remove("view-agent", "view-board");
    if (which !== "agents") { document.body.classList.add("view-board"); rightTab = which; boardSign = ""; drawBoard(); }
  };
  $("tab-agents").addEventListener("click", () => phoneTab("agents"));
  $("tab-board").addEventListener("click", () => phoneTab("board"));
  $("tab-done").addEventListener("click", () => phoneTab("done"));
  // "N new" in the header: to the Board where a result is loud, or else to Done, where the new rows are.
  $("fresh").addEventListener("click", () => {
    const first = state && state.handoffs ? state.handoffs.cards.find((c) => loud(c) && cardIn(c, scopeOf())) : null;
    if (phone.matches) phoneTab(first ? "board" : "done"); else { rightTab = first ? "board" : "done"; boardSign = ""; drawBoard(); }
    if (first) focusCard(first.id);
  });

  // ---------- drawing ----------
  function say() {
    const waiting = state ? state.agents.filter((a) => a.running && a.needs_you).map((a) => a.label) : [];
    const words = (lostAt !== null ? "Lost contact with Lillignode. " : "") + (waiting.length ? "Needs you: " + waiting.join(", ") + "." : "");
    if ($("announce").textContent !== words) $("announce").textContent = words;
  }
  function draw() { drawHeader(); drawSide(); drawConversation(); drawTiles(); drawBoard(); drawTabs(); say(); }

  // Sent here by the React look, which could not be drawn (react-start.js): said once.
  const wentBack = sessionStorage.getItem("lillignode.went-back");
  if (wentBack !== null) {
    sessionStorage.removeItem("lillignode.went-back");
    const bar = h("div", "lost", "The React page could not be drawn (" + wentBack + "), so this is the page before it. Your agents and settings were not changed. ");
    bar.id = "went-back"; bar.append(btn("OK", "qui", () => bar.remove()));
    $("lost").before(bar);
  }

  // Over the page: a record and the "?" sheet come in and go out. Home and a project, and on a phone the
  // list, an agent and the Board, fade in as each takes the other's place.
  flow.over($("review")); flow.over($("help"));
  flow.views(() => [start, $("cols"), side, $("pane").parentElement, boardEl], [document.body, start]);

  listen();
  setInterval(draw, 1000);
  setInterval(readBoard, 2000);
  readBoard();
  // With no agents yet, the page opens on "Make it yours."
  let opened = false;
  const firstLook = setInterval(() => {
    if (!state) return;
    clearInterval(firstLook);
    if (opened) return;
    opened = true;
    // The project open last time, if it is still a project; otherwise Home.
    let last = null; try { last = localStorage.getItem(HERE); } catch {}
    // The hub links here with #seat=<agent>: open on that agent.
    const m = /^#seat=(\d+)$/.exec(location.hash), seat = m && state.agents.find((a) => a.key === Number(m[1]));
    if (m) history.replaceState(null, "", location.pathname + location.search);
    readTeams().then(() => { if (seat) choose(seat.key); else if (last && projectByKey(last)) openProject(last); else openStart(); });
  }, 200);
})();
