// How the panes share the work area, and where the agents' list stands. Kept in this browser.
//
// The work area is a tree. A leaf is a pane, {pane, agent}: `pane` is its own number and `agent` whose it is,
// or null for free room. A split is {dir, share, a, b}: `a` stands left of `b` ("row") or over it ("col"), and
// takes `share` of the two. A layout that is `locked` keeps its panes where they are. The plan is a pane too, with PLAN for its agent. Everything here takes a tree and gives a new one.
const KEY = "lillignode.panes";
export const SIDES = ["fill", "left", "right", "top", "bottom"];
export const LEAST = 0.15, MOST = 0.85;
// Each pane reads its agent on a stream of its own, and a browser opens six connections to one address.
export const MOST_PANES = 4;
// The plan is a pane like the others, but shows no agent. An agent's own name always has a "/" in it.
export const PLAN = "plan";
// A mod's pane has "mod:" and the mod's id for its agent; an agent's own name starts with its folder.
export const isMod = (id) => !!id && id.startsWith("mod:");
export const isAgent = (id) => id !== PLAN && !isMod(id);
export const agentPanes = (t) => leaves(t).filter((l) => isAgent(l.agent));
// The tree with one more pane along its right side.
export const withPane = (tree, agent) => ({ ...beside(tree, "right", { pane: unused(tree), agent }), share: 0.72 });
// The tree with the plan along the right side, or without it.
export function withPlan(tree) {
  const has = leaves(tree).find((l) => l.agent === PLAN);
  if (has) return close(tree, has.pane);
  return withPane(tree, PLAN);
}
// An upright iPad is too narrow for the words of the plan beside an agent.
export const FIRST = { v: 2, top: false, folded: false, planFolded: innerWidth < 1000, tree: { dir: "row", share: 0.72, a: { pane: 1, agent: null }, b: { pane: 2, agent: PLAN } } };

// An agent's own name for the layout: its number is new at each start of Lillignode, its folder and name are not.
export const idOf = (a) => a.folder_path + "/" + a.name;

// The projects in the list, each by its folder: `order` is the user's own, and one that is not in it comes last.
export const inOrder = (agents, order = []) => {
  const at = ({ folder_path: p }) => (order.includes(p) ? order.indexOf(p) : order.length);
  return order.length ? [...agents].sort((a, b) => at(a) - at(b)) : agents;
};
// That order with one project put where another is. Those with no agent now keep their place after the others.
export function movedTo(agents, order = [], path, to) {
  const all = [...new Set([...agents.map((a) => a.folder_path), ...order])], rest = all.filter((p) => p !== path);
  rest.splice(all.indexOf(to), 0, path);
  return rest;
}
// A project's own id while it is dragged. An agent's starts with its folder, so the two are never the same.
const PROJECT = "project:";
export const projectId = (path) => PROJECT + path;
export const isProject = (id) => typeof id === "string" && id.startsWith(PROJECT);
export const projectIn = (id) => id.slice(PROJECT.length);

export const leaves = (t) => (t.pane ? [t] : [...leaves(t.a), ...leaves(t.b)]);
const valid = (t) => (t.pane
  ? Number.isInteger(t.pane) && (t.agent === null || typeof t.agent === "string")
  : ["row", "col"].includes(t.dir) && t.share >= LEAST && t.share <= MOST && valid(t.a) && valid(t.b));

// A layout that cannot be read is dropped: the first one is used, and the page says so once.
export function readLayout() {
  let text = null;
  try { text = localStorage.getItem(KEY); } catch { /* this browser keeps nothing: the first layout */ }
  if (text === null) return { layout: FIRST, dropped: false };
  try {
    const l = JSON.parse(text);
    const panes = valid(l.tree) && leaves(l.tree).map((p) => p.pane);
    if (panes && agentPanes(l.tree).length <= MOST_PANES && new Set(panes).size === panes.length) {
      // Kept before there was a plan: it gets one, and nothing else in it changes.
      if (l.v === 1) return { layout: { ...l, v: 2, tree: withPlan(l.tree) }, dropped: false };
      if (l.v === 2) return { layout: l, dropped: false };
    }
  } catch { /* said below */ }
  keepLayout(FIRST);
  return { layout: FIRST, dropped: true };
}
export function keepLayout(layout) {
  try { localStorage.setItem(KEY, JSON.stringify(layout)); } catch { /* kept until the page closes */ }
}

// The tree with `f(leaf)` in place of one pane. Where that is null the pane goes, and its neighbour takes the room.
function edit(t, pane, f) {
  if (t.pane) return t.pane === pane ? f(t) : t;
  const a = edit(t.a, pane, f), b = edit(t.b, pane, f);
  return a && b ? { ...t, a, b } : a || b;
}
const beside = (t, side, added) => {
  const first = side === "left" || side === "top";
  return { dir: side === "left" || side === "right" ? "row" : "col", share: 0.5, a: first ? added : t, b: first ? t : added };
};
const unused = (tree) => Math.max(...leaves(tree).map((l) => l.pane)) + 1;

export const close = (tree, pane) => edit(tree, pane, () => null);
export const showIn = (tree, pane, agent) => edit(tree, pane, (l) => ({ ...l, agent }));
// The same panes, for agents whose id changed: `now` gives each new id by its old one.
export const renamed = (tree, now) => leaves(tree).reduce((t, l) => (now.has(l.agent) ? showIn(t, l.pane, now.get(l.agent)) : t), tree);
// Free room at a side of a pane, or the free room there already is.
export function makeRoom(tree, pane, side) {
  const free = leaves(tree).find((l) => l.agent === null), room = { pane: unused(tree), agent: null };
  return free ? { tree, pane: free.pane } : { tree: edit(tree, pane, (l) => beside(l, side, room)), pane: room.pane };
}

// The pane that `what` ({pane} or {agent}) already has.
export const held = (tree, what) => leaves(tree).find((l) => (what.pane ? l.pane === what.pane : l.agent === what.agent));

// Puts a pane, or an agent that has none yet, at a side of the pane `to`, or of the whole work area when `to`
// is 0. "fill" is the middle: two panes change places, an agent is shown there, and free room is taken up.
export function put(tree, what, to, side) {
  const here = held(tree, what), there = leaves(tree).find((l) => l.pane === to);
  const moved = here || { pane: unused(tree), agent: what.agent };
  let next;
  if (side === "fill") {
    if (here === there) next = tree;
    else if (!here) next = showIn(tree, to, what.agent);
    else if (there.agent === null) next = edit(close(tree, here.pane), to, () => here);
    else { const swap = (t) => (t.pane ? (t === here ? there : t === there ? here : t) : { ...t, a: swap(t.a), b: swap(t.b) }); next = swap(tree); }
    return { tree: next, pane: here ? here.pane : to };
  }
  // Beside itself: the pane goes to that side of its own room, and the rest is free.
  if (here && here === there) next = edit(tree, to, () => beside({ pane: unused(tree), agent: null }, side, here));
  else {
    const rest = here ? close(tree, here.pane) : tree;
    next = there ? edit(rest, to, (l) => beside(l, side, moved)) : beside(rest, side, moved);
  }
  return { tree: next, pane: moved.pane };
}

export function setShare(t, path, share) {
  return path ? { ...t, [path[0]]: setShare(t[path[0]], path.slice(1), share) } : { ...t, share };
}

// Every pane's and every divider's box, as parts of the work area, whose size is `area`. With the plan folded it is
// a strip along its side of the split, always as wide, and has no divider. Open, it is never too narrow to read.
const STRIP = 56, PLAN_WIDE = 264;
export function boxes(t, area, fold, box = { x: 0, y: 0, w: 1, h: 1 }, path = "") {
  if (t.pane) return { panes: [{ ...t, box }], dividers: [] };
  const row = t.dir === "row", plan = area && [t.a, t.b].find((l) => l.agent === PLAN), folded = plan && fold;
  const own = plan && (plan === t.a ? t.share : 1 - t.share), wide = plan && Math.min(0.5, (folded ? STRIP : PLAN_WIDE) / (row ? area.w * box.w : area.h * box.h));
  const part = folded ? wide : plan && row ? Math.max(own, wide) : own, share = !plan ? t.share : plan === t.a ? part : 1 - part;
  const w = row ? box.w * share : box.w, h = row ? box.h : box.h * share;
  const a = boxes(t.a, area, fold, { ...box, w, h }, path + "a");
  const b = boxes(t.b, area, fold, row ? { ...box, x: box.x + w, w: box.w - w } : { ...box, y: box.y + h, h: box.h - h }, path + "b");
  return { panes: [...a.panes, ...b.panes], dividers: [...(folded ? [] : [{ path, dir: t.dir, share, box }]), ...a.dividers, ...b.dividers] };
}
// The half of a box at one side, or all of it.
export const half = ({ x, y, w, h }, side) => ({
  fill: { x, y, w, h }, left: { x, y, w: w / 2, h }, right: { x: x + w / 2, y, w: w / 2, h }, top: { x, y, w, h: h / 2 }, bottom: { x, y: y + h / 2, w, h: h / 2 },
}[side]);

// Which side of a rectangle a point is near; its middle is "fill".
const EDGE = 0.24;
export function sideAt(r, x, y) {
  const across = (x - r.left) / r.width, down = (y - r.top) / r.height;
  const near = { left: across, right: 1 - across, top: down, bottom: 1 - down };
  const side = Object.keys(near).reduce((a, b) => (near[b] < near[a] ? b : a));
  return near[side] < EDGE ? side : "fill";
}
