import { DndContext, KeyboardSensor, PointerSensor, useDraggable, useDroppable, useSensor, useSensors } from "@dnd-kit/core";
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { FIRST, insets, keepLayout, LEAST, MOST, placeAt, PLACES, readLayout } from "./layout.js";
import { Pane } from "./Pane.jsx";
import { Rail } from "./Rail.jsx";
import { useKinds } from "./signs.jsx";

const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const still = matchMedia("(prefers-reduced-motion: reduce)");
// Slides `el` from where it was drawn (`was`) to where it is now.
function glide(el, was) {
  if (still.matches) return;
  const now = el.getBoundingClientRect(), size = was.width / now.width;
  el.animate([{ transformOrigin: "0 0", transform: `translate(${was.left - now.left}px,${was.top - now.top}px) scale(${size})` }, { transformOrigin: "0 0", transform: "none" }],
    { duration: parseFloat(token("--d-move")), easing: token("--ease-move") });
}

const WORDS = { fill: "the whole window", left: "the left side", right: "the right side", top: "the top", bottom: "the bottom" };
const middle = (r) => [r.left + r.width / 2, r.top + r.height / 2];
// The place whose middle is nearest a point.
const nearest = (places, [x, y]) => {
  const off = (id) => { const [a, b] = middle(places.get(id)); return Math.hypot(a - x, b - y); };
  return PLACES.reduce((a, b) => (off(b) < off(a) ? b : a));
};
// Which place the pane is over: under the pointer, or nearest its own middle when the arrow keys move it.
function over({ pointerCoordinates: p, collisionRect, droppableRects }) {
  if (!droppableRects.get("fill")) return [];
  const place = p ? placeAt(droppableRects.get("fill"), p.x, p.y) : nearest(droppableRects, middle(collisionRect));
  return place ? [{ id: place }] : [];
}
// An arrow key moves the pane one place: to that side, or from the other side back to the whole window.
const BY = { ArrowLeft: ["left", "right"], ArrowRight: ["right", "left"], ArrowUp: ["top", "bottom"], ArrowDown: ["bottom", "top"] };
function step(event, { currentCoordinates, context: { droppableRects, collisionRect } }) {
  if (!BY[event.code] || !collisionRect) return undefined;
  event.preventDefault();
  const [side, other] = BY[event.code], at = middle(collisionRect);
  const to = middle(droppableRects.get(nearest(droppableRects, at) === other ? "fill" : side));
  return { x: currentCoordinates.x + to[0] - at[0], y: currentCoordinates.y + to[1] - at[1] };
}
const SAY = {
  screenReaderInstructions: { draggable: "Press Space to pick up the pane, the arrow keys to choose a side, Space to put it down, or Escape to leave it where it was." },
  announcements: {
    onDragStart: () => "Picked up the pane.",
    onDragOver: ({ over: o }) => (o ? "Over " + WORDS[o.id] + "." : "Outside the window's work area."),
    onDragEnd: ({ over: o }) => (o ? "Put down on " + WORDS[o.id] + "." : "Put back where it was."),
    onDragCancel: () => "Put back where it was.",
  },
};

const Place = ({ id, share }) => <div ref={useDroppable({ id }).setNodeRef} className="place" style={{ inset: insets(id, share) }} />;

// The pane's own box: it alone is drawn again as the pointer moves, never what is in it.
const Held = memo(({ children, box }) => {
  const { setNodeRef, setActivatorNodeRef, listeners, attributes, transform, isDragging } = useDraggable({ id: "pane" });
  const handle = useMemo(() => ({ ...attributes, ref: setActivatorNodeRef }), [attributes, setActivatorNodeRef]);
  const grab = (e) => {
    // The pane shrinks around the point it was taken by, and its middle comes under the pointer: taken by
    // either end, it does not hang out of the window.
    const r = box.current.getBoundingClientRect();
    box.current.style.transformOrigin = `${e.clientX - r.left}px ${e.clientY - r.top}px`;
    box.current.style.setProperty("--pull", e.clientX - r.left - r.width / 2 + "px");
    listeners.onPointerDown(e);
  };
  return (
    <article ref={(el) => { setNodeRef(el); box.current = el; }} className={"pane" + (isDragging ? " held" : "")}
      style={transform ? { translate: `${transform.x}px ${transform.y}px` } : undefined}
      onPointerDown={(e) => { if (e.target.closest("header") && !e.target.closest(".btn")) grab(e); }}
      onKeyDown={(e) => { if (e.target.closest(".grip")) { box.current.style.transformOrigin = ""; box.current.style.setProperty("--pull", "0px"); listeners.onKeyDown(e); } }}>
      {children(handle)}
    </article>
  );
});

function Divider({ place, share, area, set }) {
  const flat = place === "top" || place === "bottom", first = place === "left" || place === "top";
  const within = (s) => Math.min(MOST, Math.max(LEAST, s));
  const at = (e) => {
    const r = area.current.getBoundingClientRect();
    const part = flat ? (e.clientY - r.top) / r.height : (e.clientX - r.left) / r.width;
    return within(first ? part : 1 - part);
  };
  // While it is dragged only the one length changes; the layout is kept when it is let go.
  const move = (e) => { if (e.currentTarget.hasPointerCapture(e.pointerId)) area.current.style.setProperty("--share", at(e)); };
  const key = (e) => {
    const d = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key];
    if (d) { e.preventDefault(); set(within(share + (first ? d : -d) * 0.04)); }
  };
  return <div className="divider" role="separator" tabIndex={0} aria-label="Resize the pane" aria-orientation={flat ? "horizontal" : "vertical"}
    aria-valuenow={Math.round(share * 100)} aria-valuemin={LEAST * 100} aria-valuemax={MOST * 100}
    onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)} onPointerMove={move}
    onPointerUp={(e) => set(at(e))} onKeyDown={key} onDoubleClick={() => set(FIRST.share)} />;
}

export function App({ source }) {
  const { state, screens, lostAt } = useSyncExternalStore(source.subscribe, source.get);
  const [first] = useState(readLayout);
  const [layout, setLayout] = useState(first.layout);
  const [note, setNote] = useState(first.dropped ? "Your saved layout could not be read, so the pane is back in its first place. Your agents were not changed." : "");
  const [chosen, setChosen] = useState(null);
  const [to, setTo] = useState(null);
  const area = useRef(null), box = useRef(null), from = useRef(null);

  const change = useCallback((part) => {
    from.current = box.current && box.current.getBoundingClientRect();
    setLayout((l) => { const next = { ...l, ...part }; keepLayout(next); return next; });
  }, []);
  // Whatever moved the pane (a drop, the rail, a button), it slides there from where it was.
  useLayoutEffect(() => {
    if (from.current && box.current) glide(box.current, from.current);
    from.current = null;
  });

  if (state) useKinds(state.kinds);
  const agents = state ? state.agents : [];
  const agent = agents.find((a) => a.key === chosen) || agents.find((a) => a.front) || agents[0];
  const shown = agent ? agent.key : null;
  useEffect(() => { if (shown !== null) source.show(shown); }, [source, shown]);
  const fold = useCallback(() => change({ folded: !layout.folded }), [change, layout.folded]);
  const fill = useCallback(() => change({ place: "fill" }), [change]);
  const share = useCallback((s) => { setLayout((l) => { const next = { ...l, share: s }; keepLayout(next); return next; }); }, []);

  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }), useSensor(KeyboardSensor, { coordinateGetter: step }));
  // Let go nowhere, or Escape: `place` is null, and the pane slides back to where it was.
  const drop = (place) => { setTo(null); change(place ? { place } : {}); };

  return (
    <div className={"app" + (layout.folded ? " folded" : "")}>
      <Rail agents={agents} shown={shown} choose={setChosen} folded={layout.folded} fold={fold} />
      <main>
        {lostAt !== null && <p className="bar" role="alert">Lost contact with Lillignode. This is what it last showed. Trying again every two seconds.</p>}
        {note && <p className="bar" role="status">{note}<button type="button" className="btn qui" onClick={() => setNote("")}>OK</button></p>}
        <DndContext sensors={sensors} collisionDetection={over} autoScroll={false} accessibility={SAY}
          onDragStart={() => setTo(layout.place)} onDragOver={(e) => setTo(e.over ? e.over.id : null)}
          onDragEnd={(e) => drop(e.over && e.over.id)} onDragCancel={() => drop(null)}>
          <div className={"area at-" + layout.place} ref={area} style={{ "--share": layout.share }}>
            {PLACES.map((p) => <Place key={p} id={p} share={layout.share} />)}
            <div className={"zone" + (to ? " on" : "")} style={to ? { clipPath: `inset(${insets(to, layout.share)} round var(--r-lg))` } : undefined} />
            {agent
              ? <Held box={box}>{(handle) => <Pane agent={agent} screen={screens[agent.key]} canType={!!state.typing && lostAt === null} send={source.send} handle={handle} docked={layout.place !== "fill"} fill={fill} />}</Held>
              : <p className="empty">{state ? "No agents yet. Start one in Lillignode's window, and it shows here." : "Reading your workspace."}</p>}
            {agent && layout.place !== "fill" && <>
              <Divider place={layout.place} share={layout.share} area={area} set={share} />
              <div className="room">Free room. In this try-out nothing goes here yet.</div>
            </>}
          </div>
        </DndContext>
      </main>
    </div>
  );
}
