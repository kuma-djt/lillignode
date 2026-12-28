// What Home works out before anything is made: the projects there are, the folder and the agents a start would
// use, and what stands in its way. Lillignode checks all of it again when Start is pressed.
import { needing, progress } from "./progress.js";
import { kindList, kindNamed, runsOf, signedOut, stateOf } from "./signs.jsx";

export const MOST_AGENTS = 12;
const NAME = /^[A-Za-z0-9][A-Za-z0-9 ._-]{0,31}$/;
const NAME_IS = "starts with a letter or digit, then those, spaces, - _ or . (32 at most).";
const LAST_CREW = "lillignode.last-crew";

// A folder's path in one way of writing it, so that two ways of writing one folder are the same.
export function folderKey(path) {
  const typed = String(path || "").trim(), windows = /^[a-zA-Z]:/.test(typed) || typed.includes("\\"), t = typed.replace(/\\/g, "/");
  const out = [];
  for (const part of t.split("/")) { if (part === "..") out.pop(); else if (part && part !== ".") out.push(part); }
  const key = (t.startsWith("//") ? "//" : t.startsWith("/") ? "/" : "") + out.join("/");
  return windows ? key.toLowerCase() : key;
}
const parts = (path) => path.split(/[\\/]+/).filter(Boolean);
export const isFull = (path) => /^([A-Za-z]:[\\/]|\\\\|\/|~([\\/]|$))/.test(path);

// Every project: those Lillignode remembers and those with agents open, whoever needs you first, then the latest.
export function projects(state, teams) {
  const by = new Map();
  const put = (folder, used) => {
    const key = folderKey(folder);
    if (!by.has(key)) by.set(key, { key, folder, agents: [], used: 0, need: 0 });
    const p = by.get(key);
    p.used = Math.max(p.used, used || 0);
    return p;
  };
  for (const k of teams?.projects?.known || []) Object.assign(put(k.folder, k.used_at), { called: k.name, path: k.folder_path });
  for (const a of state.agents) {
    const p = put(a.folder_shown || a.folder_path, a.reported_at ?? a.text_changed_at);
    p.agents.push(a);
    p.path = a.folder_path;
  }
  const list = [...by.values()], waits = progress(state);
  for (const p of list) {
    // The folder's last part, or more of it where two projects share one.
    let n = 1;
    const end = (q) => parts(q.folder).slice(-n).join("/").toLowerCase();
    while (n < parts(p.folder).length && list.some((o) => o !== p && end(o) === end(p))) n++;
    p.name = p.called || parts(p.folder).slice(-n).join(p.folder.includes("\\") ? "\\" : "/") || p.folder;
    p.lead = p.agents.find((a) => a.lead && a.running) || p.agents.find((a) => a.lead) || null;
    p.need = needing(waits.filter((w) => w.key === p.path));
    p.busy = p.agents.some((a) => stateOf(a) === "work");
  }
  return list.sort((a, b) => b.need - a.need || b.used - a.used);
}

// The agents with the name the user gave their project in place of its folder's: `names` has it by the folder as
// shown. One is made once, so what drew it is not drawn again.
const called = new WeakMap();
export function withNames(agents, names) {
  return agents.map((a) => {
    const name = names[a.folder_shown] || a.folder;
    if (name === a.folder) return a;
    if (called.get(a)?.folder !== name) called.set(a, { ...a, folder: name });
    return called.get(a);
  });
}

// A folder named in full in the words ("Fix the tests in /home/me/shop"), in quotes when it has spaces.
export function pathIn(words) {
  const m = words.match(/"((?:[a-zA-Z]:[\\/]|\\\\|~[\\/]|\/)[^"]*)"|(?:^|\s)((?:[a-zA-Z]:[\\/]|\\\\|~[\\/]|\/[^\s/]+\/)\S*)/);
  const path = m && (m[1] || m[2]).replace(/[.,;:!?]+$/, "");
  return path && !/^[a-zA-Z]:[\\/]?$/.test(path) ? path : null;
}
// A new folder's name, from the words.
export function nameFrom(words) {
  const all = words.toLowerCase().replace(/[^a-z0-9 _-]+/g, " ").split(/[\s_]+/).filter(Boolean);
  const kept = all.filter((w) => !["a", "an", "the", "my", "in", "on", "for", "of", "to", "and", "i", "want", "work", "folder", "computer"].includes(w));
  return (kept.length ? kept : all).slice(0, 4).join("-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "new-project";
}
// The next free name after a taken one: "shop", "shop-2", "shop-3".
export const nextName = (name) => { const [, base, n] = name.match(/^(.*?)(?:-(\d+))?$/); return base + "-" + ((Number(n) || 1) + 1); };

const openNames = (state) => state.agents.map((a) => a.name.toLowerCase());
let made = 0;
// One more agent of a kind, under a name no other has: its program's, or the one `called`.
export function member(kind, crew, state, called) {
  const base = (called || kindNamed(kind).command || kind).toLowerCase().replace(/[^a-z0-9]+/g, "-"), taken = [...openNames(state), ...crew.map((m) => m.name.toLowerCase())];
  let name = base;
  while (taken.includes(name)) name = nextName(name);
  return { id: ++made, kind, name, model: "" };
}
const crewOf = (kinds, state) => kinds.reduce((crew, kind) => [...crew, member(kind, crew, state)], []);
const isFound = (teams, kind) => (teams.agents || []).some((k) => k.name === kind && k.found);

// The agents a new project starts with: those the last one started with, or else one of the first kind found.
export function firstCrew(teams, state) {
  let last = [];
  try { last = JSON.parse(localStorage.getItem(LAST_CREW)) || []; } catch { /* none kept */ }
  last = Array.isArray(last) ? last.filter((kind) => isFound(teams, kind)) : [];
  const first = kindList().find((k) => isFound(teams, k.name));
  return crewOf(last.length ? last : first ? [first.name] : [], state);
}
export const keepCrew = (crew) => { try { localStorage.setItem(LAST_CREW, JSON.stringify(crew.map((m) => m.kind))); } catch { /* storage is off */ } };

const plain = (label) => label.replace(/ \([^)]*\)$/, "");
// A saved setup's agents, its lead first and its helpers last. A program Lillignode does not know goes by its file's name.
export const savedCrew = (team) => team.agents.map((a, i) => { const { row, file } = runsOf(a.runs); return { name: plain(a.label), kind: row ? row.name : file, model: a.model || "", saved: i }; })
  .sort((a, b) => (b.name === team.lead) - (a.name === team.lead) || !!team.agents[a.saved].helper_of - !!team.agents[b.saved].helper_of);
// Those agents for a new project, each with all that is saved of it (`from`, `saved`). A name in use gets the next free one.
export function crewFrom(team, state) {
  const taken = openNames(state);
  return savedCrew(team).reduce((crew, m) => [...crew, { ...member(m.kind, crew, state, m.name), ...(!taken.includes(m.name.toLowerCase()) && { name: m.name }), model: m.model, saved: m.saved, from: team }], []);
}
// What one of a crew brings from its saved setup: the agent it helps, as that one is called here, and what it is told first.
export function brings(one, crew) {
  const was = one.from && one.from.agents[one.saved], of = was && was.helper_of && crew[0] !== one && crew.find((m) => m.from === one.from && plain(one.from.agents[m.saved].label) === was.helper_of);
  return { helps: of ? of.name : "", told: (was && was.instructions) || "" };
}

// Why these agents cannot start, or "". `own` holds the kinds that sign in on their own screen once started.
export function trouble(crew, teams, state, own) {
  if (!teams.starting) return "This page may not start agents: \"page_can_start\" is off in Lillignode's settings.";
  if (!crew.length) return teams.agents.some((k) => k.found) ? "Add at least one agent." : "No agent was found on this computer. Press + Agent to set one up.";
  if (crew.length > MOST_AGENTS) return `At most ${MOST_AGENTS} agents start at once.`;
  const open = openNames(state), seen = [];
  for (const m of crew) {
    const kind = teams.agents.find((k) => k.name === m.kind), name = m.name.trim(), low = name.toLowerCase();
    if (!kind || !kind.found) return m.kind + " was not found on this computer. Take " + (name || "it") + " out, or set it up.";
    if (signedOut(kind) && !own.has(m.kind)) return m.kind + " is not signed in. Start turns on by itself once it is.";
    if (!NAME.test(name)) return `"${name}": an agent's name ${NAME_IS}`;
    if (seen.includes(low)) return `Two agents are named "${name}".`;
    if (open.includes(low)) return `An agent named "${name}" is open already.`;
    seen.push(low);
  }
  return "";
}
