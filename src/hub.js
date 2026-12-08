"use strict";
// The hub, plain: it reads the state Lillignode publishes and draws it.
// Nothing is guessed: a figure not reported says so.
const CLAUDE_MODELS = ["fable", "opus", "sonnet", "haiku"];
let state = null, find = "", openState = new Map(), picks = new Map();
const $ = (id) => document.getElementById(id);
function el(tag, text, attrs) { const e = document.createElement(tag); if (text != null) e.textContent = text; for (const k in attrs || {}) e.setAttribute(k, attrs[k]); return e; }
function ago(ms) { const s = Math.max(0, Math.round((Date.now() - ms) / 1000)); return s < 60 ? s + " s ago" : s < 3600 ? Math.round(s / 60) + " min ago" : Math.round(s / 3600) + " h ago"; }
function at(ms) { return new Date(ms).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" }); }
function drawPlans(hub) {
  const box = $("plans"); box.replaceChildren();
  if (!hub.plans.length) { box.append(el("p", "No agent here yet whose plan Lillignode reads.")); return; }
  for (const p of hub.plans) {
    const d = el("div", null, { "data-vendor": p.kind_name }); d.append(el("h3", p.vendor + " (" + p.kind_name + ")" + (p.tier ? ", " + p.tier : "")));
    if (!p.known) { d.append(el("p", "Unknown: " + p.why)); box.append(d); continue; }
    const ul = el("ul");
    for (const w of p.windows) {
      const reset = w.resets_at == null ? "reset time not given" : w.resets_at < Date.now() ? "its reset time (" + at(w.resets_at) + ") has passed since this was read" : "resets " + at(w.resets_at);
      ul.append(el("li", w.name + ": " + Math.round(w.left_percent) + "% left (" + Math.round(w.used_percent) + "% used), " + reset));
    }
    d.append(ul, el("p", "As of " + at(p.as_of) + " (" + ago(p.as_of) + "), from " + p.read_from + "."));
    box.append(d);
  }
}
function drawProjects(hub) {
  const box = $("projects"); box.replaceChildren();
  if (!hub.cost_on) { box.append(el("p", "Unknown: cost is off in Lillignode's settings.")); }
  const t = el("table"); const head = el("tr"); for (const c of ["Project", "Agents", "Cost"]) head.append(el("th", c)); t.append(head);
  for (const p of hub.projects) {
    const r = el("tr"); r.append(el("td", p.folder), el("td", String(p.agents)));
    let cost = p.dollars == null ? "Unknown" : "$" + p.dollars.toFixed(2);
    if (p.dollars != null && p.not_counted) cost += " (" + p.not_counted + " of its agents not counted)";
    r.append(el("td", cost)); t.append(r);
  }
  box.append(t);
}
function changeModel(a, model) {
  if (!state.typing) { said("This page cannot type to your agents, so it cannot change a model. Nothing was sent."); return; }
  said("Asking " + a.name + " to switch to " + model + ".");
  fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ token: state.typing, run: state.run, agent: a.key, text: "/model " + model, agreed: false, enter: false }) })
    .then((r) => (r.ok ? r.json() : r.text().then((words) => ({ words }))))
    .then((heard) => said(heard.words || "Sent."))
    .catch(() => said("No answer from Lillignode, so it is not known whether this was sent."));
}
// Its own question, while it asks one: Claude Code asks before it switches a model.
// Its options are its own words, chosen here as a person would choose them there.
function questionPart(a) {
  const q = a.question, d = el("div", null, { "data-question": a.key });
  if (!a.needs_you || !q) return d;
  if (!q.certain || !q.choices.length) { d.append(el("p", a.name + " asks something Lillignode could not read with certainty. Answer it in its own screen.")); return d; }
  d.append(el("p", a.name + " asks: " + q.text));
  for (const c of q.choices) {
    const b = el("button", c.label, { type: "button", "data-choice": c.key });
    b.addEventListener("click", () => answer(a, q, c)); d.append(b);
  }
  return d;
}
function answer(a, q, c) {
  if (!state.typing) { said("This page cannot type to your agents, so it cannot answer. Nothing was sent."); return; }
  said("Choosing \"" + c.label + "\" for " + a.name + ".");
  fetch("send", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ token: state.typing, run: state.run, agent: a.key, text: "", agreed: false, answer: c.key, check: q.check }) })
    .then((r) => (r.ok ? r.json() : r.text().then((words) => ({ words }))))
    .then((heard) => said(heard.words || "Sent."))
    .catch(() => said("No answer from Lillignode, so it is not known whether this was chosen."));
}
function said(words) { $("said").textContent = words; }
function modelPart(a) {
  const p = el("p");
  p.append(el("span", "Model: " + (a.model_name || a.model || "not reported") + (a.model_from ? " (from " + a.model_from + ")" : "") + ". "));
  if (a.kind_name === "Claude Code" && a.running) {
    const pick = el("select", null, { "aria-label": "Model for " + a.name });
    for (const m of CLAUDE_MODELS) pick.append(el("option", m, { value: m }));
    if (picks.has(a.key)) pick.value = picks.get(a.key);
    pick.addEventListener("change", () => picks.set(a.key, pick.value));
    const go = el("button", "Change", { type: "button" }); go.addEventListener("click", () => changeModel(a, pick.value));
    p.append(pick, go, el("span", " Types /model in its own screen; its conversation carries on. If it asks to confirm, its question shows here."));
  } else if (a.kind_name === "Codex") {
    p.append(el("span", "Codex picks its model in its own screen (/model opens its list), or at its start (-m)."));
  } else if (a.kind_name === "Grok Build") {
    p.append(el("span", "Grok Build takes its model at its start (its model option or its config.toml)."));
  }
  return p;
}
function matches(i) { return !find || (i.name + " " + i.whose + " " + i.what).toLowerCase().includes(find); }
function drawAgents(hub) {
  const box = $("agents"); box.replaceChildren();
  for (const a of state.agents) {
    const d = el("div", null, { "data-agent": a.key }); d.append(el("h3", a.name + " · " + a.kind_name + " · " + (a.running ? "running" : "not running") + " · " + (a.folder_shown || "")), modelPart(a), questionPart(a));
    const inv = hub.inventories.find((x) => x.agent === a.key);
    for (const s of inv ? inv.sections : []) {
      const shown = s.items.filter(matches);
      const det = el("details", null, { "data-section": s.id });
      const id = a.key + "/" + s.id;
      det.open = find ? shown.length > 0 : !!openState.get(id);
      det.addEventListener("toggle", () => { if (!find) openState.set(id, det.open); });
      const count = s.count == null ? "unknown" : find ? shown.length + " of " + s.count : String(s.count);
      det.append(el("summary", s.title + " (" + count + ")"));
      if (s.problem) det.append(el("p", "Unknown: " + s.problem));
      else if (!s.items.length) det.append(el("p", "None found in " + s.read_from + "."));
      else if (!shown.length) det.append(el("p", "None match."));
      const ul = el("ul"); for (const i of shown) ul.append(el("li", i.name + " (" + i.whose + (i.what ? ", " + i.what : "") + ")")); det.append(ul);
      d.append(det);
    }
    box.append(d);
  }
  if (!state.agents.length) box.append(el("p", "No agents yet."));
}
function draw() {
  if (!state) return;
  if (!state.hub) { $("read").textContent = "The hub has no readings yet."; return; }
  $("read").textContent = "Read " + ago(state.hub.read_at) + ".";
  drawPlans(state.hub); drawProjects(state.hub); drawAgents(state.hub);
}
$("find").addEventListener("input", (e) => { find = e.target.value.trim().toLowerCase(); draw(); });
for (const [b, open] of [["closeall", false], ["openall", true]]) $(b).addEventListener("click", () => { for (const d of document.querySelectorAll("details")) { d.open = open; openState.set(d.parentElement.dataset.agent + "/" + d.dataset.section, open); } });
function read() {
  fetch("state", { cache: "no-store" }).then((r) => r.json()).then((got) => { state = got.state; draw(); })
    .catch(() => { $("read").textContent = "No answer from Lillignode. It may have stopped."; })
    .finally(() => setTimeout(read, 3000));
}
read();
