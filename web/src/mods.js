// What a mod may show and change, worked out before anything is drawn: the look and the layout it asks for, what
// its pane is told, and what a press in it does. docs/mods.md says the same to whoever writes one.
import { agentPanes, isMod, leaves, LEAST, MOST, MOST_PANES, PLAN, put, withPane, without } from "./layout.js";
import { LOOK } from "./looks.js";
import { line } from "./Plan.jsx";
import { forYou } from "./progress.js";
import { helpedBy, stateOf } from "./signs.jsx";

// ---------- the look ----------
const SIZES = { "--t-sm": [10, 20], "--t-md": [10, 20], "--t-lg": [10, 20], "--r-sm": [0, 24], "--r-md": [0, 24], "--r-lg": [0, 24] };
const COLOURS = { "--ground": "#111214", "--deep": "#0C0D0E", "--text": "#ECECEE", "--copper": "#C17B3E" };
const ORANGE = [227, 154, 85], TEAL = [79, 179, 165]; // "needs you" and "working", in tokens.css
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const apart = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
const light = (c) => c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4)).reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
const contrast = (a, b) => { const [x, y] = [light(a), light(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };

// The tokens a look sets, as {values}, or why it is refused, as {wrong}.
export function lookOf(look) {
  const values = {};
  for (const [name, value] of Object.entries(look || {})) {
    const size = SIZES[name], px = size && /^(\d{1,2})px$/.exec(value);
    if (size ? !px || px[1] < size[0] || px[1] > size[1] : name in COLOURS ? !/^#[0-9a-f]{6}$/i.test(value) : name === "--ui" || name === "--mono" ? !/^[\w "',.-]{1,200}$/.test(value) : true) {
      return { wrong: size ? `"look": ${name} takes ${size[0]}px to ${size[1]}px.` : name in COLOURS ? `"look": ${name} takes a colour as #RRGGBB.` : name === "--ui" || name === "--mono" ? `"look": ${name} takes a list of font names.` : `"look" cannot set ${name}.` };
    }
    values[name] = value;
  }
  const c = Object.fromEntries(Object.entries(COLOURS).map(([name, first]) => [name, rgb(values[name] || first)]));
  for (const name of Object.keys(values)) {
    if (c[name] && apart(c[name], ORANGE) < 40) return { wrong: `"look": ${name} is too close to the orange that means "needs you".` };
    if (c[name] && apart(c[name], TEAL) < 40) return { wrong: `"look": ${name} is too close to the teal that means "working".` };
  }
  for (const under of ["--ground", "--deep"]) {
    if (contrast(c["--text"], c[under]) < 7) return { wrong: `"look": --text is hard to read on ${under}. They need a contrast of 7 to 1.` };
    if (contrast(ORANGE, c[under]) < 4.5) return { wrong: `"look": ${under} is too light. The orange of "needs you" has to stand out on it.` };
  }
  // Every quiet shade is the text's colour at an opacity, and what floats is the ground, a little lighter.
  if (values["--text"]) values["--rgb"] = c["--text"].join();
  if (values["--ground"]) values["--surface-float"] = "#" + c["--ground"].map((v, i) => Math.round(v + (c["--text"][i] - v) * 0.03).toString(16).padStart(2, "0")).join("");
  return { values };
}

// ---------- the layout ----------
const PLACES = ["agent", "plan", "pane"];
// A mod has one pane, and small ones beside it, each for a `part` that the mod names.
export const paneOf = (id, part) => "mod:" + id + (part ? ":" + part : "");
export const modIn = (agent) => { const [, id, part = ""] = agent.split(":"); return { id, part }; };
const PART = /^[a-z0-9]+(-[a-z0-9]+)*$/, MOST_PARTS = 12;
export const isPart = (part) => typeof part === "string" && part.length <= 40 && PART.test(part);

// The tree with a small pane of a mod for `part`, under the last one it has or else along the right side, and its
// number: {tree, pane}. Null where there are as many as there may be.
export function withPart(tree, id, part, fits) {
  const agent = paneOf(id, part), small = leaves(tree).filter((l) => isMod(l.agent) && modIn(l.agent).part), mine = small.filter((l) => modIn(l.agent).id === id);
  if (small.length >= MOST_PARTS) return null;
  const under = mine.length && put(tree, { agent }, mine.at(-1).pane, "bottom");
  if (under && fits(under.tree)) return under;
  const next = withPane(tree, agent);
  return { tree: next, pane: leaves(next).find((l) => l.agent === agent).pane };
}

// Why a mod's layout is refused, or "".
export function layoutWrong(spec, hasPane) {
  const count = { agent: 0, plan: 0, pane: 0 };
  const wrong = (t) => {
    if (typeof t === "string") { count[t]++; return PLACES.includes(t) ? "" : `"layout" does not know "${t.slice(0, 40)}". It takes "agent", "plan" and "pane".`; }
    const list = t && (t.row || t.col);
    if (!Array.isArray(list) || list.length < 2 || list.length > 6) return '"layout" needs a "row" or a "col" with 2 to 6 parts.';
    if (t.shares && !(Array.isArray(t.shares) && t.shares.length === list.length && t.shares.every((s) => s > 0) && Math.abs(t.shares.reduce((a, b) => a + b, 0) - 1) < 0.02)) return '"shares" needs one number for each part, adding up to 1.';
    return list.map(wrong).find(Boolean) || "";
  };
  if (!spec) return "";
  return wrong(spec) || (count.agent < 1 || count.agent > MOST_PANES ? `"layout" needs 1 to ${MOST_PANES} places for an "agent".` : count.plan > 1 || count.pane > 1 ? '"layout" takes "plan" and "pane" once each.'
    : count.pane && !hasPane ? '"layout" places a "pane", but there is no mod.js to draw it.' : spec.agents && !["side", "top"].includes(spec.agents) ? '"agents" takes "side" or "top".' : "");
}

// The panes a layout asks for: agents that have one now keep one, in order, and the rest is free room.
function treeOf(spec, id, tree) {
  const shown = agentPanes(tree).map((l) => l.agent).filter(Boolean), others = leaves(tree).filter((l) => isMod(l.agent) && l.agent !== paneOf(id));
  let pane = 0;
  const build = (t) => {
    if (typeof t === "string") return { pane: ++pane, agent: t === "agent" ? shown.shift() || null : t === "plan" ? PLAN : paneOf(id) };
    const list = t.row || t.col, dir = t.row ? "row" : "col", shares = t.shares || list.map(() => 1 / list.length);
    // Three parts are one beside two, so a share is of what is left.
    const from = (i, left) => (i === list.length - 1 ? build(list[i]) : { dir, share: Math.min(MOST, Math.max(LEAST, shares[i] / left)), a: build(list[i]), b: from(i + 1, left - shares[i]) });
    return from(0, 1);
  };
  return others.reduce((t, l) => withPane(t, l.agent), build(spec));
}

// The layout with every mod that is on in its place, and none that is off. A look the person chose counts as one. `layout.mods` holds the ones placed
// already, each with the layout it asked for then: a pane the person closed since stays closed, and one they
// moved stays there until the mod asks for something new. Locked, nothing moves. Until the mods here are `known`,
// none is taken for one that is off.
export function settle(layout, on, known = true) {
  const placed = layout.mods || {};
  let next = layout;
  for (const id of Object.keys(placed).filter((p) => (known || p === LOOK) && !on.some((m) => m.id === p))) {
    const { [id]: gone, ...mods } = next.mods, back = next.before && next.before.by === id ? next.before : null;
    const tree = (back || next).tree, panes = leaves(tree).filter((l) => isMod(l.agent) && modIn(l.agent).id === id);
    next = { ...next, mods, tree: panes.reduce((t, l) => without(t, l.pane), tree), ...(back && { top: back.top, before: null }) };
  }
  if (layout.locked) return next;
  for (const m of on) {
    const spec = m.layout ? JSON.stringify(m.layout) : "";
    if (placed[m.id] === spec) continue;
    const mods = { ...next.mods, [m.id]: spec };
    if (spec) next = { ...next, mods, before: { by: m.id, tree: (next.before || next).tree, top: (next.before || next).top }, tree: treeOf(m.layout, m.id, next.tree), ...(m.layout.agents && { top: m.layout.agents === "top" }) };
    // It asked for a layout before and no longer does: the one from before that comes back.
    else if (next.before && next.before.by === m.id) next = { ...next, mods, tree: next.before.tree, top: next.before.top, before: null };
    else next = { ...next, mods, tree: m.pane && !leaves(next.tree).some((l) => l.agent === paneOf(m.id)) ? withPane(next.tree, paneOf(m.id)) : next.tree };
  }
  return next;
}

// ---------- what a mod is told, and what it asks for ----------
// What it wants, in the words of the notice.
const WANTS = {
  "read agents": "See your agents: their names, what each is doing and what it asks",
  "read cards": "See the cards that wait for you",
  "read plan": "See each project's plan",
  "read documents": "See the names of the Markdown files in a project's folder, and when each was changed. Not what is in them",
  "ask open": "Show an agent, when you press something in it",
  "ask draft": "Put words in an agent's message box, when you press something in it. You send them",
  "ask send": "Send an agent a message at once, when you press something in it. The agent starts on it right away",
  "ask keep": "Keep how you set it out, for each project",
  "ask pane": "Open small panes of its own, when you press something in it",
  "ask helper": "Fill in the form for a new helper, when you press something in it. You add it",
  "ask download": "Save a file it made among your downloads, when you press something in it",
  "ask bring": "Ask to copy a public GitHub repository into a project. You are asked each time",
  "ask obsidian": "Open a project's folder, or a note in it, in your own Obsidian, when you press something in it. Lillignode reads Obsidian's list of vaults to see if the folder is there",
  "ask answer": "Answer a card, when you press something in it",
};
const FEED = "feed ", SHOW = "show ";
export const wantWords = (want) => WANTS[want] || (want.startsWith(SHOW) && `Read the files in a project's "${want.slice(SHOW.length)}" folder, and show the pages your agents save there. They run in a closed box that reaches nothing else`) || `See the numbers that an agent or a script saves for it, in feeds named ${want.slice(FEED.length)}`;
export const wantsFeeds = (mod) => mod.wants.some((w) => w.startsWith(FEED));
export const showsPages = (mod) => mod.wants.some((w) => w.startsWith(SHOW));
export const wantsKept = (mod) => mod.wants.includes("ask keep");
// Whether it is told of a project's notes, or of what the project is to Obsidian: both are read along with the feeds.
export const wantsNotes = (mod) => mod.wants.includes("read documents") || mod.wants.includes("ask obsidian");
// The feeds a mod was allowed, by name or by how their names start. src/feeds.rs reads the names the same way.
const feedsOf = (mod, feeds) => Object.fromEntries(Object.entries(feeds).filter(([name]) => mod.wants.some((w) => w === FEED + name || (w.startsWith(FEED) && w.endsWith("*") && name.startsWith(w.slice(FEED.length, -1))))));

// The answers a mod may give to a card, each with what it sends. Starting agents, opening a file and anything that
// needs words are left to the card itself.
function answersOf(c) {
  const x = c.extra || {};
  if (x.start) return {};
  if (x.crew_talk) return { "keep-going": {}, stop: {} };
  if (x.finished) return { accept: {}, ...(c.tied && { "send-back": {} }) };
  if (!forYou(c)) return { approve: {}, dismiss: {} };
  return x.options ? Object.fromEntries(x.options.map((o, i) => [o, { action: "choose", choice: i }])) : { dismiss: {} };
}
// An answer in the words of the card's own button.
const BUTTON = { approve: "Send it", accept: "Accept it", "send-back": "Send it back", "keep-going": "Keep going", stop: "Stop" };
export const buttonOf = (card, answer) => (answer === "dismiss" ? (forYou(card) ? "Got it" : "Do not send") : BUTTON[answer] || answer);
const cardIn = (cards, id) => Object.values(cards).flat().find((c) => c.id === id);
export function answerTo(cards, id, answer) {
  const c = cardIn(cards, id), all = c ? answersOf(c) : {};
  return Object.hasOwn(all, answer) ? { action: answer, id, check: c.check, ...all[answer] } : null;
}

// A mod hears of a project's folder by an id that this page made up, and never where on the computer it is.
const places = [];
const placeId = (folder) => { if (!places.includes(folder)) places.push(folder); return "p" + (places.indexOf(folder) + 1); };
export const placeOf = (id) => places[Number(String(id).slice(1)) - 1] || null;

// ---------- pages from a project ----------
// The pages a mod may show from the project in front: {at, files, problem}, with `at` the word they are read under,
// which the mod is never told. Null where it was allowed none, and until they were read once.
export function pagesFor(mod, feeds, front) {
  const want = mod.wants.find((w) => w.startsWith(SHOW)), of = front && feeds && feeds.shown && feeds.shown[front.folder];
  return (want && of && of[want.slice(SHOW.length)]) || null;
}
// The address of one of them, or null: only a file that is listed has one.
export const pageAt = (pages, file) => (pages && pages.files.some((f) => f.path === file) ? "../" + pages.at + "/" + file.split("/").map(encodeURIComponent).join("/") : null);

// One of them as {bytes}, or why it cannot be read, as {words}.
export async function fileAt(pages, file) {
  const at = pageAt(pages, file), no = (words) => ({ bytes: null, words });
  if (!at) return no("There is no such file in the list.");
  try {
    const got = await fetch(at, { cache: "no-store" });
    if (!got.ok) return no("It is gone, or it is over 32 MB.");
    // Lillignode puts a script of its own before a page.
    return /^text\/html/.test(got.headers.get("Content-Type")) ? no("A page is shown, not read.") : { bytes: await got.arrayBuffer(), words: "" };
  } catch { return no("Lillignode did not answer."); }
}

// What a mod may hand to the person to save: nothing that a computer would run. And the version of a repository it
// may ask for. Each null where it is not one.
const MOST_SAVED = 256 * 1024 * 1024;
export const downloadOf = ({ name, bytes }) => (typeof name === "string" && /^[a-z0-9][\w -]{0,80}\.(wav|mid|json|png|txt)$/i.test(name) && bytes instanceof ArrayBuffer && bytes.byteLength <= MOST_SAVED ? { name, bytes } : null);
export const broughtOf = ({ repo, commit }) => (/^[a-z0-9-]{1,39}\/[\w.-]{1,100}$/i.test(repo) && /^[0-9a-f]{40}$/.test(commit) ? { repo, commit } : null);

const MOST_STAGES = 4, FAR = 100000, HEX = /^#[0-9a-f]{6}$/;
const four = (list) => Array.isArray(list) && list.length === 4 && list.every((n) => Number.isFinite(n) && Math.abs(n) < FAR);
const text = (words, most) => (typeof words === "string" ? words.slice(0, most) : "");
// The boxes of a mod after it asked for something about one: where it is, which page it shows and how wide that
// is drawn. The same object where nothing came of it.
export function stagesAfter(stages, { stage: id, gone, file, width, turn, pointer, at, within }) {
  if (!Number.isInteger(id)) return stages;
  if (gone) return Object.fromEntries(Object.entries(stages).filter(([key]) => Number(key) !== id));
  if (typeof file !== "string" || !four(at) || !four(within) || !(id in stages || Object.keys(stages).length < MOST_STAGES)) return stages;
  return { ...stages, [id]: { file, width: width >= 200 && width <= 4000 ? width : 0, turn: Number.isInteger(turn) ? turn : 0, pointer: pointer === true, at, within } };
}
const MOST_PICTURE = 300000, PICTURE = /^data:image\/jpeg;base64,[A-Za-z0-9+/]+=*$/;
// What a page in a box says, in the only shapes there are. It is a stranger's word: the mod is told no more.
export function saidOnStage(what) {
  if (!what || typeof what !== "object") return null;
  if (what.ready === true) return { ready: true };
  if (what.let_go === true) return { let_go: true };
  if (typeof what.broke === "string") return { broke: text(what.broke, 500), file: text(what.file, 100), line: Number.isInteger(what.line) ? what.line : 0 };
  if (typeof what.missing === "string") return { missing: text(what.missing, 300) };
  if (typeof what.outside === "string") return { outside: text(what.outside, 300) };
  const m = what.moment;
  if (m && typeof m === "object") return { moment: { seconds: Number.isFinite(m.seconds) ? Math.max(0, m.seconds) : 0, words: text(m.words, 300), picture: typeof m.picture === "string" && m.picture.length < MOST_PICTURE && PICTURE.test(m.picture) ? m.picture : "" } };
  const p = what.part;
  if (!p || typeof p !== "object" || typeof p.path !== "string" || p.path.length > 1000) return null;
  const colour = (c) => (typeof c === "string" && HEX.test(c) ? c : "");
  return { part: { path: p.path, tag: text(p.tag, 40), text: text(p.text, 80), words: typeof p.words === "string" ? text(p.words, 2000) : null, fill: p.fill === true, colour: colour(p.colour), colours: Array.isArray(p.colours) ? p.colours.slice(0, 6).map(colour).filter(Boolean) : [] } };
}

// What one mod is shown: only what it was allowed, field by field, so nothing new in the state gets out by itself.
// `front` is the project in front, {folder, name}, and `part` what a small pane is for.
export function shownTo(mod, state, cards, plan, feeds, front, part) {
  const may = (what) => mod.wants.includes("read " + what), out = {};
  if (may("agents")) out.agents = state.agents.map((a) => ({ key: a.key, name: a.name, project: a.folder, in: placeId(a.folder_path), kind: a.kind_name, state: stateOf(a), words: a.words || "", lead: !!a.lead, helps: helpedBy(a, state.agents), question: (a.question && a.question.text) || "" }));
  if (may("cards")) out.cards = Object.entries(cards).flatMap(([key, list]) => list.map((c) => ({ id: c.id, agent: Number(key), title: line(c.words), words: c.words, answers: Object.keys(answersOf(c)) })));
  if (may("plan")) out.plan = plan.map((p) => ({ project: p.name, goal: p.goal || "", done: p.done, of: p.of, steps: p.steps.map((s) => ({ words: line(s.words), state: s.state, agent: s.agent ? s.agent.key : null })) }));
  // Null until they were read once, so that a mod can tell that from none.
  if (wantsFeeds(mod)) { out.feeds = feeds ? feedsOf(mod, feeds.feeds) : null; out.feeds_folder = feeds ? feeds.folder : ""; }
  // The pages it may show from the project in front, by name. Null until they were read.
  if (showsPages(mod)) {
    const pages = pagesFor(mod, feeds, front);
    out.front = front && { id: placeId(front.folder), name: front.name };
    out.pages = pages && { files: pages.files, problem: pages.problem || "" };
  }
  // The notes in the project in front, and whether Obsidian opens it. Each is null until it was read.
  if (wantsNotes(mod)) {
    const of = (what) => (front && feeds && feeds[what] && feeds[what][front.folder]) || null, notes = of("documents");
    out.front = front && { id: placeId(front.folder), name: front.name };
    if (may("documents")) out.documents = notes && { files: notes.files, problem: notes.problem || "" };
    if (mod.wants.includes("ask obsidian")) out.obsidian = of("obsidian");
  }
  // Each project's by its id, as {name, n, value}. Null until it was read, or while it cannot be.
  if (wantsKept(mod)) {
    const kept = feeds && feeds.kept && feeds.kept[mod.id];
    out.front = front && { id: placeId(front.folder), name: front.name };
    out.kept = kept && kept.of ? Object.fromEntries(Object.entries(kept.of).map(([folder, k]) => [placeId(folder), { name: folder.split(/[\\/]/).filter(Boolean).pop() || folder, ...k }])) : null;
    out.kept_problem = (kept && kept.problem) || "";
  }
  if (part) out.part = part;
  if (mod.settings.length) out.settings = Object.fromEntries(mod.settings.map((s) => [s.id, s.chosen]));
  return out;
}
