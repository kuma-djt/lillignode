import { useDraggable } from "@dnd-kit/core";
import { memo, useCallback, useMemo, useState } from "react";
import { idOf } from "./layout.js";
import { crews, Drawn, isHelper, MARK, Node, progOf, stateOf, WORD } from "./signs.jsx";

const Icon = ({ d }) => <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="1.75" y="2.5" width="12.5" height="11" rx="2" /><path d={d} /></svg>;

const Row = memo(({ agent, waits, helper, on, seen, choose, tip }) => {
  // Dragged by the pointer only: Enter and Space choose it.
  const { setNodeRef, listeners, isDragging } = useDraggable({ id: idOf(agent) });
  const state = stateOf(agent);
  const words = state === "need" && agent.needs ? "Needs you: " + agent.needs : waits ? (waits === 1 ? "A card for you" : waits + " cards for you") : WORD[state];
  return (
    <button type="button" ref={setNodeRef} className={"row" + (on ? " on" : seen ? " seen" : "") + (isDragging ? " taken" : "") + (helper ? " helper" : "")} aria-current={on || undefined} data-agent={agent.name} data-key={agent.key}
      aria-label={agent.name + (helper ? ", helper of " + agent.helper_of : "") + (agent.lead ? ", the lead" : "") + ", " + agent.folder + ": " + words} onClick={() => choose(idOf(agent))} onPointerDown={(e) => { tip(null); listeners.onPointerDown(e); }}
      onPointerEnter={(e) => tip(e.currentTarget, agent.name, words)} onPointerLeave={() => tip(null)}
      onFocus={(e) => tip(e.currentTarget, agent.name, words)} onBlur={() => tip(null)}>
      <span className="pinged"><Node state={state} shape={progOf(agent)} small={helper} lead={agent.lead} />{waits > 0 && <i>{waits}</i>}</span>
      <span className="names">
        <span className="name">{agent.name}</span>
        <span className={"doing " + (waits ? "need" : state)}>{words}</span>
      </span>
    </button>
  );
});

// The agents, on the left side or as tabs along the top. Folded or not, on the side each node stands in the
// same place: only the names come and go.
export const Rail = memo(({ agents, cards, layer, goHome, setUp, about, openMods, locked, lock, front, shown, choose, folded, fold, top, lift, plan, planned, waits }) => {
  const projects = useMemo(() => crews(agents), [agents]);
  const [said, setSaid] = useState(null);
  const tip = useCallback((el, name, words) => {
    if (!el) return setSaid(null);
    const at = el.getBoundingClientRect();
    setSaid({ name, words, style: top ? { top: at.bottom + 6, left: at.left } : { top: at.top + at.height / 2, left: at.right + 8 } });
  }, [top]);
  const seen = shown.split(",");
  const asking = agents.filter((a) => stateOf(a) === "need" || cards[a.key]).length;
  return (
    <nav className={"rail" + (folded ? " folded" : "")} aria-label="Agents">
      <button type="button" className={"mark" + (layer && layer.home ? " on" : "")} aria-current={!!(layer && layer.home) || undefined} aria-label="Home" title="Home: your projects, and new agents" onClick={() => { setSaid(null); goHome(); }}><Drawn className="logo" svg={MARK} /><span className="names">Lillignode</span></button>
      <div className="list" onScroll={() => setSaid(null)} onWheel={(e) => { if (top) e.currentTarget.scrollLeft += e.deltaY; }}>
        {projects.map((p) => (
          <section key={p.path} aria-label={p.name}>
            <h2 title={p.path}><span className="names">{p.name}</span></h2>
            {p.rows.map((a) => <Row key={a.key} agent={a} waits={cards[a.key] ? cards[a.key].length : 0} helper={isHelper(a, p.all)} on={idOf(a) === front} seen={seen.includes(String(a.key))} choose={choose} tip={tip} />)}
          </section>
        ))}
      </div>
      <div className="foot">
        <button type="button" className={"fold" + (layer && layer.setup ? " on" : "")} aria-current={!!(layer && layer.setup) || undefined} aria-label="Set up" title="Set up: sign-ins, plans, models, skills and tools" onClick={() => { setSaid(null); setUp(); }}>
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M2 5h6.5M12.5 5H14M2 11h1.5M7.5 11H14" /><circle cx="10.5" cy="5" r="2" /><circle cx="5.5" cy="11" r="2" /></svg><span className="names">Set up</span>
        </button>
        <button type="button" className={"fold" + (planned ? " on" : "")} onClick={() => { setSaid(null); plan(); }} aria-pressed={planned} aria-label={(planned ? "Close the plan" : "Show the plan") + (waits ? ", " + waits + " waiting for you" : "")} title={planned ? "Close the plan" : "Show the plan"}>
          <span className="pinged"><Icon d="M10.5 2.5v11" />{waits > 0 && <i>{waits}</i>}</span><span className="names">Plan</span>
        </button>
        <button type="button" className={"fold" + (layer && layer.about ? " on" : "")} aria-current={!!(layer && layer.about) || undefined} aria-label="About and turn off" title="The signs, notifications, and turning Lillignode off" onClick={() => { setSaid(null); about(); }}>
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M8 2v5M4.6 4.2a5 5 0 1 0 6.8 0" /></svg><span className="names">About, turn off</span>
        </button>
        <button type="button" className={"fold" + (layer && layer.mods ? " on" : "")} aria-current={!!(layer && layer.mods) || undefined} aria-label="Mods" title="Mods: change how this page looks and works" onClick={() => { setSaid(null); openMods(); }}>
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="2" y="2" width="5" height="5" rx="1" /><rect x="2" y="9" width="5" height="5" rx="1" /><rect x="9" y="9" width="5" height="5" rx="1" /><path d="M11.5 2v5M9 4.500h5" /></svg><span className="names">Mods</span>
        </button>
        <button type="button" className={"fold" + (locked ? " on" : "")} onClick={() => { setSaid(null); lock(); }} aria-pressed={locked} aria-label="Lock the layout" title={locked ? "Unlock the layout" : "Lock the layout: the panes stay where they are"}>
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d={locked ? "M5.500 7V5a2.500 2.500 0 0 1 5 0v2" : "M5.500 7V4.500a2.500 2.500 0 0 1 4.800-1"} /></svg><span className="names">{locked ? "Unlock" : "Lock layout"}</span>
        </button>
        <button type="button" className="fold" onClick={() => { setSaid(null); lift(); }} aria-label={top ? "Move the agents to the side" : "Move the agents to the top"} title={top ? "Move the agents to the side" : "Move the agents to the top"}>
          <Icon d={top ? "M6 2.5v11" : "M1.75 6h12.5"} /><span className="names">{top ? "To the side" : "To the top"}</span>
        </button>
        <button type="button" className="fold" onClick={() => { setSaid(null); fold(); }} aria-expanded={!folded} aria-label={folded ? "Show the names" : "Fold to the signs"} title={folded ? "Show the names" : "Fold to the signs"}>
          <Icon d={folded ? "M6 5.5 8.5 8 6 10.5" : "M9.5 5.5 7 8l2.5 2.5"} /><span className="names">Fold</span>
        </button>
      </div>
      {(folded || top) && said && <div className="tip" style={said.style} role="presentation"><b>{said.name}</b>{said.words}</div>}
      <div className="sr" role="status">{asking ? asking + (asking === 1 ? " agent needs you" : " agents need you") : ""}</div>
    </nav>
  );
});
