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
  return { C, SIGN, WORD, PROG, HAT, MARK, progOf, progOfRuns, progOfName, stateOf, useKinds, kindOf, kindNamed, kindList, runsOf, modelWord };
})();
