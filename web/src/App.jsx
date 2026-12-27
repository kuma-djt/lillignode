import { DndContext, DragOverlay, KeyboardSensor, PointerSensor, useDraggable, useDroppable, useSensor, useSensors } from "@dnd-kit/core";
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { About } from "./About.jsx";
import { Away } from "./Away.jsx";
import { MayStart } from "./Card.jsx";
import { still, time } from "./feel.js";
import { Home } from "./Home.jsx";
import { agentPanes, boxes, close, half, held, idOf, inOrder, isAgent, isMod, isProject, keepLayout, LEAST, leaves, makeRoom, MOST, MOST_PANES, movedTo, PLAN, projectIn, put, readLayout, renamed, setShare, showIn, sideAt, SIDES, withPane, withPlan } from "./layout.js";
import { LOOK, lookBy } from "./looks.js";
import { draftFor } from "./Message.jsx";
import { Mod } from "./Mod.jsx";
import { Mods, Notice } from "./Mods.jsx";
import { lookOf, paneOf, settle } from "./mods.js";
import { tell } from "./notify.js";
import { Pane, Tool } from "./Pane.jsx";
import { Plan } from "./Plan.jsx";
import { needing, progress, waiting } from "./progress.js";
import { Rail } from "./Rail.jsx";
import { Setup } from "./Setup.jsx";
import { kept } from "./source.js";
import { Node, progOf, stateOf, useKinds } from "./signs.jsx";
import { useMods } from "./useMods.js";

const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const PHONE = matchMedia("(max-width:767px)");
// Slides `el` from where it was drawn (`was`) to where it is now.
function glide(el, was) {
  const now = el.getBoundingClientRect();
  if (still.matches || !now.width || (Math.abs(was.left - now.left) < 1 && Math.abs(was.top - now.top) < 1 && Math.abs(was.width - now.width) < 1)) return;
  el.animate([{ transformOrigin: "0 0", transform: `translate(${was.left - now.left}px,${was.top - now.top}px) scale(${was.width / now.width})` }, { transformOrigin: "0 0", transform: "none" }],
    { duration: time("--d-move"), easing: token("--ease-move") });
}

const keyOf = (n) => (n.dataset.path || n.closest("[data-key]").dataset.key);

const WORDS = { left: "the left", right: "the right", top: "the top", bottom: "the bottom" };
const HOME = { home: true }, NONE = [];
const GAP = 8, LEAST_WIDE = 260, LEAST_HIGH = 170, WINDOW_EDGE = 40;
const middle = (r) => [r.left + r.width / 2, r.top + r.height / 2];
const css = ({ x, y, w, h }) => ({ left: `calc(${x * 100}% + ${GAP / 2}px)`, top: `calc(${y * 100}% + ${GAP / 2}px)`, width: `calc(${w * 100}% - ${GAP}px)`, height: `calc(${h * 100}% - ${GAP}px)` });

// What is dragged, from its id: a pane by its header, or an agent or a whole project out of the list.
const dragged = (id) => (typeof id === "number" ? { pane: id } : isProject(id) ? { project: projectIn(id) } : { agent: id });
const placeOf = (id) => { const [pane, side] = id.split(":"); return [Number(pane), side]; };

// The projects in the list as [id, from, to] along it, and the one at a point there, or else the nearest.
const along = (rects, way) => [...rects.keys()].filter(isProject).map((id) => { const r = rects.get(id); return way ? [id, r.top, r.bottom] : [id, r.left, r.right]; }).sort((a, b) => a[1] - b[1]);
const nearest = (all, at) => { const off = ([, from, to]) => Math.max(from - at, at - to, 0); return all.reduce((a, b) => (off(b) < off(a) ? b : a)); };

// Whether something may be put down at a place, so that no pane gets too small to read and the browser can
// keep a stream open for each.
function offered(tree, what, id, rect) {
  const [to, side] = placeOf(id), all = leaves(tree), here = held(tree, what), there = all.find((l) => l.pane === to);
  // An agent never takes the place of the plan or a mod: it goes beside it.
  if (side === "fill") return !!here || isAgent(there.agent);
  if (!here && agentPanes(tree).length >= MOST_PANES) return false;
  if (!to ? all.length < 2 : there.agent === null || (here === there && all.length > 1)) return false;
  return rect.width >= LEAST_WIDE && rect.height >= LEAST_HIGH;
}

const Place = ({ id, box }) => <div ref={useDroppable({ id }).setNodeRef} className="place" style={css(box)} />;

// A pane's own box: it alone is drawn again as the pointer moves, never what is in it.
const Held = memo(({ pane, box, front, keep, focus, locked, children }) => {
  const { setNodeRef, setActivatorNodeRef, listeners = {}, attributes, transform, isDragging } = useDraggable({ id: pane, disabled: locked });
  const el = useRef(null);
  const handle = useMemo(() => ({ ...attributes, ref: setActivatorNodeRef }), [attributes, setActivatorNodeRef]);
  const grab = (e) => {
    // The pane shrinks around the point it was taken by, and its middle comes under the pointer: taken by
    // either end, it does not hang out of the window.
    const r = el.current.getBoundingClientRect();
    el.current.style.transformOrigin = `${e.clientX - r.left}px ${e.clientY - r.top}px`;
    el.current.style.setProperty("--pull", e.clientX - r.left - r.width / 2 + "px");
    listeners.onPointerDown(e);
  };
  return (
    <article ref={(e) => { setNodeRef(e); el.current = e; keep(pane, e); }} data-pane={pane} className={"pane" + (isDragging ? " held" : "") + (front ? " front" : "")}
      style={{ ...css(box), translate: transform ? `${transform.x}px ${transform.y}px` : undefined }}
      onPointerDownCapture={() => focus(pane)} onFocus={() => focus(pane)}
      onPointerDown={(e) => { if (!locked && e.target.closest("header") && !e.target.closest(".btn")) grab(e); }}
      onKeyDown={(e) => { if (!locked && e.target.closest(".grip")) { el.current.style.transformOrigin = ""; el.current.style.setProperty("--pull", "0px"); listeners.onKeyDown(e); } }}>
      {children(handle)}
    </article>
  );
});

function Divider({ dir, share, box, area, set }) {
  const row = dir === "row", within = (s) => Math.min(MOST, Math.max(LEAST, s));
  const move = (e, done) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    const r = area.current.getBoundingClientRect();
    const part = row ? ((e.clientX - r.left) / r.width - box.x) / box.w : ((e.clientY - r.top) / r.height - box.y) / box.h;
    // Neither side gets too small to read, where the two together have the room for that.
    const least = Math.min(0.5, row ? LEAST_WIDE / (r.width * box.w) : LEAST_HIGH / (r.height * box.h));
    set(within(Math.min(1 - least, Math.max(least, part))), done);
  };
  const key = (e) => {
    const d = { ArrowLeft: row && -1, ArrowRight: row && 1, ArrowUp: !row && -1, ArrowDown: !row && 1 }[e.key];
    if (d) { e.preventDefault(); set(within(share + d * 0.04), true); }
  };
  const at = row ? { left: `calc(${(box.x + box.w * share) * 100}% - ${GAP / 2}px)`, top: box.y * 100 + "%", width: GAP, height: box.h * 100 + "%" }
    : { top: `calc(${(box.y + box.h * share) * 100}% - ${GAP / 2}px)`, left: box.x * 100 + "%", height: GAP, width: box.w * 100 + "%" };
  return <div className={"divider" + (row ? "" : " flat")} style={at} role="separator" tabIndex={0} aria-label="Resize the panes" aria-orientation={row ? "vertical" : "horizontal"}
    aria-valuenow={Math.round(share * 100)} aria-valuemin={LEAST * 100} aria-valuemax={MOST * 100}
    onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)} onPointerMove={(e) => move(e, false)}
    onPointerUp={(e) => move(e, true)} onKeyDown={key} onDoubleClick={() => set(0.5, true)} />;
}

export function App({ source }) {
  const { state, screens, lostAt, told } = useSyncExternalStore(source.subscribe, source.get);
  const [first] = useState(readLayout);
  const [layout, setLayout] = useState(first.layout);
  const [note, setNote] = useState(first.dropped ? "Your saved layout could not be read, so the panes are back in their first places. Your agents were not changed." : "");
  const [front, setFront] = useState(null);
  // What stands over the panes: home, about, or the set-up screen at a program.
  const [chosenLayer, setOver] = useState(null);
  const [off, setOff] = useState(false);
  const [drag, setDrag] = useState(null);
  const [to, setTo] = useState(null);
  const [size, setSize] = useState(null);
  const area = useRef(null), els = useRef(new Map()), from = useRef(null);
  const keep = useCallback((pane, el) => { if (el) els.current.set(pane, el); else els.current.delete(pane); }, []);

  if (state) useKinds(state.kinds);
  // A file let go where no message takes it is not opened by the browser in place of this page.
  useEffect(() => {
    const no = (e) => { if ([...e.dataTransfer.types].includes("Files")) { e.preventDefault(); e.dataTransfer.dropEffect = "none"; } };
    addEventListener("dragover", no); addEventListener("drop", no);
    return () => { removeEventListener("dragover", no); removeEventListener("drop", no); };
  }, []);
  // The agents in the order the user gave their projects: the list and the plan both follow it.
  const agents = useMemo(() => (state ? inOrder(state.agents, layout.order) : []), [state, layout.order]);
  const layer = state && (chosenLayer || (agents.length ? null : HOME));
  const byId = new Map(agents.map((a) => [idOf(a), a]));
  // An agent renamed keeps its pane, and what is open in it: seen here, before anything is drawn without it.
  const ids = useRef(new Map());
  const moved = new Map(agents.filter((a) => ids.current.has(a.key) && ids.current.get(a.key) !== idOf(a)).map((a) => [ids.current.get(a.key), idOf(a)]));
  ids.current = new Map(agents.map((a) => [a.key, idOf(a)]));
  if (moved.size) { const next = { ...layout, tree: renamed(layout.tree, moved) }; keepLayout(next); setLayout(next); }
  // One agent's pane alone is never empty: it shows the agent in front in Lillignode's window until another is chosen.
  const lone = agentPanes(layout.tree), inFront = agents.find((a) => a.front) || agents[0];
  const stand = lone.length === 1 && !byId.has(lone[0].agent) && inFront ? idOf(inFront) : null;
  const tree = useMemo(() => (stand ? showIn(layout.tree, lone[0].pane, stand) : layout.tree), [layout.tree, stand]);
  const strip = !!layout.planFolded && !PHONE.matches;
  const { panes, dividers } = useMemo(() => boxes(tree, size, strip), [tree, size, strip]);
  const steps = useMemo(() => (state ? progress({ ...state, agents }) : []), [state, agents]);
  const cards = useRef({});
  cards.current = useMemo(() => (state ? kept(cards.current, waiting(state)) : {}), [state]);
  useLayoutEffect(() => {
    const read = () => setSize({ w: area.current.clientWidth, h: area.current.clientHeight }), seen = new ResizeObserver(read);
    read(); seen.observe(area.current);
    return () => seen.disconnect();
  }, []);
  const at = panes.find((p) => p.pane === front) || panes.find((p) => isAgent(p.agent)) || panes[0];
  // What the handlers below read, so that they stay the same from one drawing to the next.
  const now = useRef(null);
  now.current = { tree, layout, at: at.pane };

  const shown = panes.map((p) => byId.get(p.agent)).filter(Boolean).map((a) => a.key).sort((a, b) => a - b).join();
  // The card each open pane asks about, with its agent. A phone shows one pane at a time, so there none is beside the plan.
  const beside = useMemo(() => new Map(PHONE.matches ? [] : panes.map((p) => byId.get(p.agent)).filter((a) => a && cards.current[a.key]).map((a) => [cards.current[a.key][0].id, a])), [panes, byId, cards.current]);
  // Asked once a card wants to start agents: only then does the answer matter here.
  const [mayStart, setMayStart] = useState(true), toStart = !!(state && state.handoffs) && state.handoffs.cards.some((c) => c.extra && c.extra.start);
  useEffect(() => { if (toStart) source.teams().then((t) => { if (t) setMayStart(!!t.starting); }); }, [source, toStart]);
  useEffect(() => { source.show(shown ? shown.split(",").map(Number) : []); }, [source, shown]);

  // Changes the layout. Whatever moved, panes, projects and agents' signs, slides there from where it was.
  const change = useCallback((part, start) => {
    const was = (el) => el.getBoundingClientRect();
    const list = "top" in part ? ".rail [data-key] .node" : "order" in part || "hidden" in part ? ".rail section" : null;
    from.current = { panes: new Map([...els.current].map(([p, el]) => [p, was(el)])), list, signs: list && new Map([...document.querySelectorAll(list)].map((n) => [keyOf(n), was(n)])) };
    if (start) from.current.panes.set(...start);
    const next = { ...now.current.layout, tree: now.current.tree, ...part };
    keepLayout(next);
    setLayout(next);
  }, []);
  useLayoutEffect(() => {
    if (!from.current) return;
    const { panes: was, list, signs } = from.current;
    from.current = null;
    for (const [pane, el] of els.current) if (was.has(pane)) glide(el, was.get(pane));
    if (signs) for (const n of document.querySelectorAll(list)) { const w = signs.get(keyOf(n)); if (w) glide(n, w); }
  });

  const focus = useCallback((pane) => setFront(pane), []);
  // From the list: an agent that has a pane comes to the front there; another is shown in the pane in front.
  const choose = useCallback((id, isNew) => {
    setOver(null);
    const { tree: t, at: pane } = now.current, has = held(t, { agent: id }), room = isNew && held(t, { agent: null });
    if (has) return setFront(has.pane);
    // With the plan or a mod in front, the first agent's pane is used. There always is one. A new agent takes free room.
    const into = room ? room.pane : isAgent(held(t, { pane }).agent) ? pane : agentPanes(t)[0].pane;
    setFront(into);
    // One just started is in the list, also where its project was left out of it.
    const { hidden = [] } = now.current.layout, own = id.slice(0, id.lastIndexOf("/"));
    change({ tree: showIn(t, into, id), ...(isNew && hidden.includes(own) && { hidden: hidden.filter((p) => p !== own) }) });
  }, [change]);
  const show = useCallback((a) => choose(idOf(a)), [choose]);
  const fold = useCallback(() => change({ folded: !now.current.layout.folded }), [change]);
  const hide = useCallback((path, off) => { const { hidden = [] } = now.current.layout; change({ hidden: off ? [...hidden, path] : hidden.filter((p) => p !== path) }); }, [change]);
  const lift = useCallback(() => change({ top: !now.current.layout.top }), [change]);
  // The words a new project was started with, by its folder. Those that were not sent go in its box.
  const firstWords = useRef(new Map()), [back, setBack] = useState(null);
  useEffect(() => {
    for (const a of agents) {
      const words = told[a.key] === "first-message-not-sent" && firstWords.current.get(a.folder_path);
      if (words) { firstWords.current.delete(a.folder_path); draftFor(a.key, words); setBack(a.key); }
    }
  }, [agents, told]);
  // Shows the first agent that was not there before, with `draft` in its message box. False if none comes. `first`
  // is what Lillignode sends it once it is ready.
  const started = useCallback((before, draft, first) => new Promise((done) => {
    const look = () => {
      const fresh = source.get().state.agents.find((a) => !before.has(a.key));
      if (!fresh) return;
      if (first) firstWords.current.set(fresh.folder_path, first);
      if (draft) draftFor(fresh.key, draft);
      choose(idOf(fresh), true);
      end(true);
    };
    const stop = source.subscribe(look), timer = setTimeout(() => end(false), 15000);
    const end = (came) => { stop(); clearTimeout(timer); done(came); };
    look();
  }), [source, choose]);
  const plan = useCallback(() => {
    setOver(null);
    const { tree: t, at: pane } = now.current, tree = held(t, { agent: PLAN }) ? t : withPlan(t);
    if (!PHONE.matches) return change({ tree: withPlan(t) });
    // A phone shows one pane, so there the button turns between the plan and the agent.
    const there = held(tree, { agent: PLAN }).pane;
    setFront(pane === there ? null : there);
    if (tree !== t) change({ tree });
  }, [change]);
  const foldPlan = useCallback(() => change({ planFolded: !now.current.layout.planFolded }), [change]);
  const opener = useRef(null);
  const lay = useCallback((it) => { if (!document.activeElement?.closest(".home")) opener.current = document.activeElement; setOver(it); }, []);
  const goHome = useCallback(() => lay(HOME), [lay]);
  const setUp = useCallback((kind) => lay({ setup: true, kind }), [lay]);
  const about = useCallback(() => lay({ about: true }), [lay]);
  const openMods = useCallback(() => lay({ mods: true }), [lay]);
  const lock = useCallback(() => change({ locked: !now.current.layout.locked }), [change]);

  // What the mods that are on ask for: their panes and layouts, as soon as they are saved, and their look.
  const mods = useMods(source, !!state), modsOn = useMemo(() => mods.list.filter((m) => m.on), [mods.list]);
  const own = lookBy(layout.look || "");
  // Locked, a look changes how the panes are drawn and leaves them where they are.
  const wear = useCallback((id) => { const { locked, mods: placed } = now.current.layout, { layout: spec } = lookBy(id); change({ look: id, ...(locked && { mods: { ...placed, [LOOK]: spec ? JSON.stringify(spec) : "" } }) }); }, [change]);
  const modsRead = mods.box !== undefined && mods.box !== null;
  useEffect(() => {
    if (!state) return;
    const has = { ...now.current.layout, tree: now.current.tree }, next = settle(has, [...(own.id ? [{ id: LOOK, layout: own.layout }] : []), ...modsOn], modsRead);
    if (next !== has) change(next);
  }, [own, modsOn, modsRead, !state, layout.locked, change]);
  const look = useMemo(() => Object.assign({}, lookOf(own.look).values, ...modsOn.map((m) => m.tokens)), [own, modsOn]);
  useLayoutEffect(() => {
    const on = document.documentElement.style;
    for (const [name, value] of Object.entries(look)) on.setProperty(name, value);
    return () => { for (const name of Object.keys(look)) on.removeProperty(name); };
  }, [look]);
  const modDoes = useMemo(() => ({ open: show, draft: (a, words) => { draftFor(a.key, words); show(a); }, answer: source.hand }), [show, source]);
  const showMod = useCallback((id) => {
    setOver(null);
    const has = held(now.current.tree, { agent: paneOf(id) });
    if (has) return setFront(has.pane);
    change({ tree: withPane(now.current.tree, paneOf(id)) });
  }, [change]);
  // A program started in a mod's folder by Mods, shown once it is there. Answers with why it did not start, or "".
  const startIn = useCallback(async (token, what) => {
    const before = new Set(source.get().state.agents.map((a) => a.key)), answer = await source.start(token, what);
    return answer.outcome !== "sent" ? answer.words : (await started(before)) ? "" : answer.words;
  }, [source, started]);
  // Agents started into a layout that was set out for them fill its free room, wherever they were started.
  const known = useRef(null);
  useEffect(() => {
    if (!state) return;
    const fresh = known.current ? agents.filter((a) => !known.current.has(a.key)) : [];
    known.current = new Set(agents.map((a) => a.key));
    const { tree: t, layout: l } = now.current;
    if (!fresh.length || !(l.locked || l.before)) return;
    const next = fresh.map(idOf).reduce((to, id) => { const room = held(to, { agent: null }); return room && !held(to, { agent: id }) ? showIn(to, room.pane, id) : to; }, t);
    if (next !== t) change({ tree: next });
  }, [agents, state, change]);
  const drafts = mods.list.filter((m) => m.draft && (m.on || m.waits));
  // Contact can be lost before the answer is heard, so it counts as off from the press until it is refused.
  const turnOff = useCallback(async (token) => {
    setOff(true);
    const heard = await source.off(token);
    if (heard.outcome === "refused" && source.get().lostAt === null) { setOff(false); return heard.words; }
    return "";
  }, [source]);
  useEffect(() => { if (state) tell(state, cards.current, show); }, [state, show]);
  // Closes what stands over the panes. The keyboard goes back to the button that opened it.
  const leave = useCallback(() => { setOver(null); requestAnimationFrame(() => opener.current && opener.current.focus()); }, []);
  // Escape does the same, unless words typed there would be lost. Home keeps its own.
  useEffect(() => {
    if (!layer || !agents.length) return undefined;
    const key = (e) => {
      if (e.key === "Escape" && ![...document.querySelectorAll(".home :is(textarea,input:not([type=checkbox],[type=search]))")].some((x) => x.value && !(layer === HOME && x.closest(".maker")))) leave();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [layer, !agents.length, leave]);
  const does = useMemo(() => ({
    // To its right, or under it where two beside each other would be too narrow.
    room: (pane) => { const made = makeRoom(now.current.tree, pane, els.current.get(pane).offsetWidth < 2 * LEAST_WIDE ? "bottom" : "right"); setFront(made.pane); change({ tree: made.tree }); },
    fill: (pane) => change({ tree: leaves(now.current.tree).find((l) => l.pane === pane) }),
    close: (pane) => change({ tree: close(now.current.tree, pane) }),
  }), [change]);
  const share = (path, s, done) => {
    const next = { ...layout, tree: setShare(tree, path, s) };
    setLayout(next);
    if (done) keepLayout(next);
  };

  // Which place something is over: the pane under the pointer, by its middle or the side it is near; close to the
  // window's own edge, that whole side. The arrow keys move it, so then the place nearest its own middle.
  const over = ({ active, pointerCoordinates: p, collisionRect, droppableRects: rects }) => {
    const what = dragged(active.id);
    // A project goes to the place of the one it is nearest to, while it is over the list.
    if (what.project) {
      const way = layout.top ? 0 : 1, list = document.querySelector(".rail").getBoundingClientRect();
      if (p && (p.x > list.right + WINDOW_EDGE || p.y > list.bottom + WINDOW_EDGE)) return [];
      return [{ id: nearest(along(rects, way), p ? [p.x, p.y][way] : middle(collisionRect)[way])[0] }];
    }
    // Locked, an agent out of the list still goes into a pane that is there.
    const can = (id) => rects.get(id) && (!layout.locked || id.endsWith(":fill")) && offered(tree, what, id, rects.get(id));
    if (!p) {
      const c = middle(collisionRect), off = (id) => { const [a, b] = middle(rects.get(id)); return Math.hypot(a - c[0], b - c[1]); };
      const all = places.map((x) => x.id).filter(can);
      return all.length ? [{ id: all.reduce((a, b) => (off(b) < off(a) - 0.5 ? b : a)) }] : [];
    }
    const r = area.current.getBoundingClientRect();
    if (p.x < r.left || p.x > r.right || p.y < r.top || p.y > r.bottom) return [];
    const near = { left: p.x - r.left, right: r.right - p.x, top: p.y - r.top, bottom: r.bottom - p.y };
    const edge = Object.keys(near).reduce((a, b) => (near[b] < near[a] ? b : a));
    if (near[edge] < WINDOW_EDGE && can("0:" + edge)) return [{ id: "0:" + edge }];
    const one = panes.find(({ box: b }) => p.x <= r.left + (b.x + b.w) * r.width && p.y <= r.top + (b.y + b.h) * r.height);
    const side = sideAt(rects.get(one.pane + ":fill") || r, p.x, p.y);
    const wanted = [one.pane + ":" + side, one.agent === null && "0:" + side, one.pane + ":fill", one.pane + (p.y < r.top + (one.box.y + one.box.h / 2) * r.height ? ":top" : ":bottom")];
    const found = wanted.find((id) => id && can(id));
    return found ? [{ id: found }] : [];
  };
  // An arrow key goes on to the next place that way.
  const step = (event, { active, currentCoordinates: c, context: { droppableRects: rects, collisionRect } }) => {
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.code];
    if (!way || !collisionRect) return undefined;
    event.preventDefault();
    const [x, y] = middle(collisionRect);
    if (dragged(active).project) {
      const down = layout.top ? 0 : 1, all = along(rects, down), to = way[down] && all[all.indexOf(nearest(all, [x, y][down])) + way[down]];
      if (!to) return c;
      const on = (to[1] + to[2]) / 2 - [x, y][down];
      return down ? { x: c.x, y: c.y + on } : { x: c.x + on, y: c.y };
    }
    const next = places.filter(({ id }) => rects.get(id) && offered(tree, dragged(active), id, rects.get(id))).map(({ id }) => {
      const [a, b] = middle(rects.get(id)), on = (a - x) * way[0] + (b - y) * way[1], off = Math.abs((a - x) * way[1]) + Math.abs((b - y) * way[0]);
      return { a, b, on, far: on + 2 * off };
    }).filter((q) => q.on > 8).sort((p, q) => p.far - q.far)[0];
    return next ? { x: c.x + next.a - x, y: c.y + next.b - y } : c;
  };
  const places = useMemo(() => [
    ...panes.flatMap(({ pane, box }) => SIDES.map((s) => ({ id: pane + ":" + s, box: half(box, s) }))),
    ...SIDES.slice(1).map((s) => ({ id: "0:" + s, box: half({ x: 0, y: 0, w: 1, h: 1 }, s) })),
  ], [panes]);

  const latest = useRef(step);
  latest.current = step;
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }), useSensor(KeyboardSensor, { coordinateGetter: useCallback((...a) => latest.current(...a), []) }));
  // Let go nowhere, or Escape: nothing changes, and it slides back to where it was.
  const drop = (event, place) => {
    setTo(null); setDrag(null);
    if (!place) return change({});
    const what = dragged(event.active.id);
    if (what.project) return change({ order: movedTo(agents, layout.order, what.project, projectIn(place)) });
    const was = event.active.rect.current.translated;
    const done = put(tree, what, ...placeOf(place));
    setFront(done.pane);
    // An agent out of the list: its pane opens from where it was let go.
    change({ tree: done.tree }, held(tree, what) ? undefined : [done.pane, was]);
  };
  // Where it would stand, shown while it is dragged: worked out by putting it there.
  const zone = useMemo(() => {
    if (!to || !drag || drag.project) return null;
    const done = put(tree, drag, ...placeOf(to));
    return boxes(done.tree, size, strip).panes.find((p) => p.pane === done.pane).box;
  }, [tree, drag, to, size, strip]);

  const nameOf = (id) => { const p = panes.find((x) => x.pane === id), a = p && byId.get(p.agent); return a ? a.name : p && p.agent === PLAN ? "the plan" : p && isMod(p.agent) ? "the mod" : "the free room"; };
  const say = (id) => { if (isProject(id)) return "the place of " + id.split(/[\\/]/).pop(); const [pane, side] = placeOf(id); return side === "fill" ? "the place of " + nameOf(pane) : WORDS[side] + (pane ? " of " + nameOf(pane) : " of the window"); };
  const SAY = {
    screenReaderInstructions: { draggable: "Press Space to pick it up, the arrow keys to choose a place, Space to put it down, or Escape to leave it where it was." },
    announcements: {
      onDragStart: () => "Picked up.",
      onDragOver: ({ over: o }) => (o ? "Over " + say(o.id) + "." : "Outside the work area."),
      onDragEnd: ({ over: o }) => (o ? "Put down at " + say(o.id) + "." : "Nothing was moved."),
      onDragCancel: () => "Nothing was moved.",
    },
  };
  const many = panes.length > 1, taken = drag && drag.agent && byId.get(drag.agent), project = drag && drag.project && agents.find((a) => a.folder_path === drag.project);

  return (
    <MayStart value={mayStart}>
    <DndContext sensors={sensors} collisionDetection={over} autoScroll={!!project} accessibility={SAY}
      onDragStart={(e) => setDrag(dragged(e.active.id))} onDragOver={(e) => setTo(e.over ? e.over.id : null)}
      onDragEnd={(e) => drop(e, e.over && e.over.id)} onDragCancel={(e) => drop(e, null)}>
      <div className={"app" + (layout.folded ? " folded" : "") + (layout.top ? " top" : "") + (layout.locked ? " locked" : "") + (own.id && " look-" + own.id)}>
        <Rail agents={agents} hidden={layout.hidden || NONE} hide={hide} taken={project ? drag.project : null} into={project && to ? projectIn(to) : null} cards={cards.current} layer={layer} goHome={goHome} setUp={setUp} about={about} openMods={openMods} locked={!!layout.locked} lock={lock} front={layer ? null : at.agent} shown={shown} choose={choose} folded={layout.folded} fold={fold} top={layout.top} lift={lift} plan={plan} planned={PHONE.matches ? at.agent === PLAN : panes.some((p) => p.agent === PLAN)} waits={needing(steps)} />
        <main>
          {lostAt !== null && off && <p className="bar" role="status">Lillignode is off. To start it again, run lillignode in a terminal.</p>}
          {lostAt !== null && !off && <p className="bar" role="alert">Lost contact with Lillignode. This is what it last showed. Trying again every two seconds.</p>}
          {note && <p className="bar" role="status">{note}<button type="button" className="btn qui" onClick={() => setNote("")}>OK</button></p>}
          {state && state.settings_problem && <p className="bar" role="status">Every setting is at its default, because the settings file was not used. {state.settings_problem}</p>}
          <Away agents={agents} open={show} />
          {drafts.map((m) => (
            <p key={m.id} className="bar" role="status"><span><b>{m.name}</b> is a draft. The page changes each time it is saved.{(m.problem || (mods.broken[m.id] && mods.broken[m.id].check === m.saved && mods.broken[m.id].words)) && <span className="quiet"> The newest save does not work yet, so you see the one before.</span>}</span>
              <span className="acts"><button type="button" className="btn sec" onClick={lock}>{layout.locked ? "Unlock the layout" : "Lock the layout"}</button><button type="button" className="btn qui" disabled={!!m.problem} onClick={() => mods.act({ action: "keep", id: m.id })}>Keep it</button><button type="button" className="btn qui" onClick={() => mods.act({ action: "off", id: m.id })}>Turn it off</button></span></p>
          ))}
          {layer && layer.mods && <Mods source={source} state={state} lost={lostAt !== null} mods={mods} go={startIn} close={leave} show={showMod} look={own.id} wear={wear} />}
          {layer && layer.about && <About source={source} state={state} lost={lostAt !== null} close={leave} off={turnOff} />}
          {layer === HOME && <Home source={source} state={state} lost={lostAt !== null} open={show} started={started} back={agents.length ? leave : null} setUp={setUp} />}
          {layer && layer.setup && <Setup key={layer.kind} source={source} state={state} lost={lostAt !== null} kind={layer.kind} open={show} close={leave} />}
          <div inert={!!layer} className={"area" + (many ? " many" : "")} ref={area}>
            {places.map((p) => <Place key={p.id} {...p} />)}
            <div className={"zone" + (zone ? " on" : "")} style={zone ? css(zone) : undefined} />
            {panes.map(({ pane, agent: id, box }) => {
              const agent = byId.get(id);
              if (id === PLAN) {
                return (
                  <Held key={pane} pane={pane} box={box} front={pane === at.pane} keep={keep} focus={focus} locked={layout.locked}>
                    {(handle) => state && <Plan state={state} plan={steps} beside={beside} choose={show} hand={source.hand} handle={handle} lost={lostAt !== null} folded={strip} fold={foldPlan}
                      tools={<><Tool label="Fold the plan" d="M4 8h8" onClick={foldPlan} /><Tool label="Close the plan" d="M4 4l8 8M12 4l-8 8" onClick={plan} /></>} />}
                  </Held>
                );
              }
              if (isMod(id)) {
                const mod = modsOn.find((m) => paneOf(m.id) === id);
                return mod && (
                  <Held key={pane} pane={pane} box={box} front={pane === at.pane} keep={keep} focus={focus} locked={layout.locked}>
                    {(handle) => <Mod key={mod.id} mod={mod} box={mods.box} state={state} cards={cards.current} plan={steps} look={look} handle={handle} does={modDoes} heard={mods.heard}
                      allow={mod.waits && <Notice news mod={mod} yes={() => mods.act({ action: "on", id: mod.id, check: mod.saved })} no={() => mods.act({ action: "off", id: mod.id })} />}
                      tools={!layout.locked && <Tool label={"Close " + mod.name} d="M4 4l8 8M12 4l-8 8" onClick={() => does.close(pane)} />} />}
                  </Held>
                );
              }
              if (!agent) {
                return (
                  <section key={"room" + pane} className={"room" + (pane === at.pane ? " front" : "")} style={css(box)} onPointerDown={() => focus(pane)}>
                    <p>{state ? "Free room. Drag an agent here, or choose one from the list." : "Reading your workspace."}</p>
                    {!layout.locked && agentPanes(tree).length > 1 && <button type="button" className="btn sec" onClick={() => does.close(pane)}>Close this room</button>}
                  </section>
                );
              }
              return (
                <Held key={pane} pane={pane} box={box} front={pane === at.pane} keep={keep} focus={focus} locked={layout.locked}>
                  {(handle) => <Pane key={agent.key} agent={agent} cards={cards.current[agent.key]} canHand={!!(state.handoffs && state.handoffs.token) && lostAt === null} told={told[agent.key]} back={back === agent.key} screen={screens[agent.key]} canType={!!state.typing && lostAt === null} source={source} setUp={setUp} handle={handle}
                    pane={pane} many={many && !layout.locked} canClose={!layout.locked && agentPanes(tree).length > 1} canSplit={!layout.locked && (agentPanes(tree).length < MOST_PANES || panes.some((p) => p.agent === null))} does={does} />}
                </Held>
              );
            })}
            {!layout.locked && dividers.map((d) => <Divider key={d.path + d.dir} {...d} area={area} set={(s, done) => share(d.path, s, done)} />)}
          </div>
        </main>
      </div>
      <DragOverlay dropAnimation={null}>
        {taken && <div className="chip"><Node state={stateOf(taken)} shape={progOf(taken)} small={false} lead={taken.lead} /><b>{taken.name}</b></div>}
        {project && <div className="chip whole-one"><b>{project.folder}</b></div>}
      </DragOverlay>
    </DndContext>
    </MayStart>
  );
}
