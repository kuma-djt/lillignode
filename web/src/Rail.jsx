import { useDraggable, useDroppable } from "@dnd-kit/core";
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Adder } from "./Adder.jsx";
import { shapeOf, signOf } from "./bots.js";
import { idOf, projectId } from "./layout.js";
import { crews, Drawn, isHelper, MARK, Node, progOf, stateOf, WORD, wordsOf } from "./signs.jsx";

const Icon = ({ children }) => <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>;
const Frame = ({ d }) => <Icon><rect x="1.75" y="2.5" width="12.5" height="11" rx="2" /><path d={d} /></Icon>;

// The row chooses the agent. The plus at its end, which a helper does not have, gives it a helper.
const Row = memo(({ agent, waits, helper, on, seen, choose, tip, add, source, setUp }) => {
  // Dragged by the pointer only: Enter and Space choose it.
  const { setNodeRef, listeners, isDragging } = useDraggable({ id: idOf(agent) });
  const state = stateOf(agent);
  const words = wordsOf(agent, waits);
  return (
    <div className="one">
    <button type="button" ref={setNodeRef} className={"row" + (on ? " on" : seen ? " seen" : "") + (isDragging ? " taken" : "") + (helper ? " helper" : "")} aria-current={on || undefined} data-agent={agent.name} data-key={agent.key}
      aria-label={agent.name + (helper ? ", helper of " + agent.helper_of : "") + (agent.lead ? ", the lead" : "") + ", " + agent.folder + ": " + words} onClick={() => choose(idOf(agent))} onPointerDown={(e) => { tip(null); listeners.onPointerDown(e); }}
      onPointerEnter={(e) => tip(e.currentTarget, agent.name, words)} onPointerLeave={() => tip(null)}
      onFocus={(e) => tip(e.currentTarget, agent.name, words)} onBlur={() => tip(null)}>
      <span className="pinged"><Node state={state} shape={progOf(agent)} small={helper} lead={agent.lead} />{waits > 0 && <i>{waits}</i>}</span>
      <span className="names">
        <span className="name">{agent.name}</span>
        <span className={"doing " + (waits ? "need" : state)}>{state === "need" ? WORD.need : waits ? (waits === 1 ? "A card" : waits + " cards") : words}</span>
      </span>
    </button>
    {agent.running && !helper && <Adder project={agent.folder} of={agent} add={(...what) => add(agent.folder_path, ...what)} source={source} setUp={setUp} />}
    </div>
  );
});

// A bot of the project, after its agents. It has a place of its own and no pane, so it is not dragged.
const BotRow = memo(({ bot, on, open, tip }) => {
  const state = signOf(bot), words = bot.words, show = (e) => tip(e.currentTarget, bot.name, words);
  return (
    <div className="one"><button type="button" className={"row" + (on ? " on" : "") + (bot.under ? " helper" : "")} aria-current={on || undefined} data-bot={bot.name} aria-label={bot.name + ", a bot: " + words} onClick={() => { tip(null); open(bot.id); }} onPointerEnter={show} onPointerLeave={() => tip(null)} onFocus={show} onBlur={() => tip(null)}>
      <Node state={state} shape={shapeOf(bot.kind)} small={!!bot.under} />
      <span className="names"><span className="name">{bot.name}</span><span className={"doing " + state}>{words}</span></span>
    </button></div>
  );
});

// A button under the agents: a sign and its word, and what it is for said beside it when pointed at.
function Press({ word, label = word, says, on = false, pressed, opened, press, tip, children }) {
  const show = (e) => tip(e.currentTarget, says);
  return (
    <button type="button" className={"fold" + (on || pressed ? " on" : "")} aria-current={on || undefined} aria-pressed={pressed} aria-expanded={opened} aria-label={label} onClick={() => { tip(null); press(); }} onPointerEnter={show} onPointerLeave={() => tip(null)} onFocus={show} onBlur={() => tip(null)}>
      {children}<span className="word">{word}</span>
    </button>
  );
}

// One project's agents, under its name. The name opens the project, and dragged it moves the whole project in the
// list. The plus adds an agent to it.
function Project({ project: p, still, taken, on, open, add, newBot, source, setUp, children }) {
  const id = projectId(p.path), at = useDroppable({ id }), { setNodeRef, listeners, attributes } = useDraggable({ id, disabled: still });
  // Enter opens it, so Space alone picks it up.
  const keys = still ? {} : { ...listeners, ...attributes, onKeyDown: (e) => { if (e.key !== "Enter" || taken) listeners.onKeyDown(e); } };
  return (
    <section ref={at.setNodeRef} data-path={p.path} aria-label={p.name} className={taken ? "taken" : ""}>
      <h2><button type="button" className={"hold" + (still ? " still" : "") + (on ? " on" : "")} ref={setNodeRef} {...keys} aria-label={"Open " + p.name} title={p.path + (still ? "" : "\nDrag to move it")} onClick={() => open(p.path)}><span className="names">{p.name}</span></button>
        <Adder project={p.name} agents={p.all} add={(...what) => add(p.path, ...what)} source={source} setUp={setUp} newBot={newBot && (() => newBot(p.path))} /></h2>
      {children}
    </section>
  );
}

// Beside Home, over the list: how many of the projects it shows, and which, and a new one. A project left out is still
// counted here while something in it waits for the user.
function Which({ projects, hidden, hide, needs, folded, fresh }) {
  const [place, setPlace] = useState(null), at = useRef(null);
  const shown = projects.filter((p) => !hidden.includes(p.path)).length, asks = projects.filter((p) => hidden.includes(p.path)).reduce((n, p) => n + needs(p), 0);
  useEffect(() => {
    if (!place) return undefined;
    const out = (e) => { if (!at.current.contains(e.target)) setPlace(null); };
    document.addEventListener("pointerdown", out);
    at.current.querySelector(".sheet input").focus();
    return () => document.removeEventListener("pointerdown", out);
  }, [place]);
  const open = (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    setPlace(place ? null : { top: r.bottom + 6, left: Math.max(8, Math.min(r.left, innerWidth - 308)) });
  };
  const words = shown === projects.length ? `${shown} projects` : `${shown} of ${projects.length} projects`, many = projects.length > 1;
  return (
    <div className={"which" + (shown === projects.length ? " all" : "")} ref={at} onKeyDown={(e) => { if (e.key === "Escape" && place) { e.stopPropagation(); setPlace(null); at.current.firstChild.focus(); } }}>
      {many ? <button type="button" className="count-of" aria-expanded={!!place} aria-label={words + (asks ? `, ${asks} waiting for you in one that is not shown` : "") + ". Choose which are shown"} title="Choose which are shown" onClick={open}>
        <span className="long">{words}</span><span className="short" hidden={!folded}>{shown}/{projects.length}</span>{asks > 0 && <i>{asks}</i>}
      </button> : <span className="count-of" />}
      <button type="button" className="plus" aria-label="New project" title="New project" onClick={fresh}><Icon><path d="M8 3.500v9M3.500 8h9" /></Icon></button>
      {place && (
        <div className="sheet" role="group" aria-label="Projects shown in the list" style={place}>
          {projects.map((p) => <label className="tick" key={p.path} title={p.path}><input type="checkbox" checked={!hidden.includes(p.path)} onChange={(e) => hide(p.path, !e.target.checked)} />{p.name}<span className="quiet">{needs(p) > 0 ? "needs you" : p.all.length === 1 ? "1 agent" : p.all.length + " agents"}</span></label>)}
        </div>
      )}
    </div>
  );
}

// The agents, on the left side or as tabs along the top. Folded or not, on the side each node stands in the
// same place: only the names come and go.
export const Rail = memo(({ source, agents, bots, openBot, newBot, hidden, hide, taken, cards, layer, goHome, fresh, setUp, settings, openMods, openProject, add, locked, lock, front, shown, choose, folded, fold, top, plan, planned, waits }) => {
  const projects = useMemo(() => crews(agents), [agents]);
  const [said, setSaid] = useState(null);
  const tip = useCallback((el, name, words) => {
    if (!el) return setSaid(null);
    const at = el.getBoundingClientRect(), foot = !words;
    // The names are there already, unless folded or along the top.
    if (!foot && !folded && !top) return undefined;
    return setSaid({ name, words, style: top ? { top: at.bottom + 6, ...(foot ? { right: innerWidth - at.right } : { left: at.left }) } : { top: at.top + at.height / 2, left: at.right + 8 } });
  }, [top, folded]);
  const seen = shown.split(","), listed = projects.filter((p) => !hidden.includes(p.path));
  const needy = (of) => of.filter((a) => stateOf(a) === "need" || cards[a.key]).length, asking = needy(agents);
  return (
    <nav className={"rail" + (folded ? " folded" : "")} aria-label="Agents">
      <div className="head">
      <button type="button" className={"mark" + (layer && layer.home ? " on" : "")} aria-current={!!(layer && layer.home) || undefined} aria-label="Home" title="Home" onClick={() => { setSaid(null); goHome(); }}><Drawn className="logo" svg={MARK} /><span className="names">Home</span></button>
      <Which projects={projects} hidden={hidden} hide={hide} needs={(p) => needy(p.all)} folded={folded} fresh={fresh} />
      </div>
      <div className="list" onScroll={() => setSaid(null)} onWheel={(e) => { if (top) e.currentTarget.scrollLeft += e.deltaY; }}>
        {listed.map((p) => (
          <Project key={p.path} project={p} still={locked || listed.length < 2} taken={p.path === taken} on={!!layer && layer.project === p.path} open={openProject} add={add} newBot={newBot} source={source} setUp={setUp}>
            {p.rows.map((a) => <Row key={a.key} agent={a} add={add} source={source} setUp={setUp} waits={cards[a.key] ? cards[a.key].length : 0} helper={isHelper(a, p.all)} on={idOf(a) === front} seen={seen.includes(String(a.key))} choose={choose} tip={tip} />)}
            {bots.filter((b) => b.folder_path === p.path).map((b) => <BotRow key={b.id} bot={b} on={!!layer && layer.bot === b.id} open={openBot} tip={tip} />)}
          </Project>
        ))}
        {!projects.length && <button type="button" className="unlock" aria-label="Start a project" onClick={fresh}><Icon><path d="M8 3.500v9M3.500 8h9" /></Icon><span className="names">New project</span></button>}
      </div>
      {locked && <button type="button" className="unlock" title="Unlock the layout" aria-label="Unlock the layout" onClick={lock}><Icon><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d="M5.500 7V5a2.500 2.500 0 0 1 5 0v2" /></Icon><span className="names">Unlock the layout</span></button>}
      <div className="foot">
        <Press word="Plan" label={(planned ? "Fold the plan" : "Show the plan") + (waits ? ", " + waits + " waiting for you" : "")} says={planned ? "Fold the plan" : "What each project is working through"} pressed={planned} press={plan} tip={tip}>
          <span className="pinged"><Icon><circle cx="3.500" cy="4" r="1.500" /><circle cx="3.500" cy="12" r="1.500" /><path d="M3.500 5.500v5M7.500 4H14M7.500 12H14" /></Icon>{waits > 0 && <i>{waits}</i>}</span>
        </Press>
        <Press word="Set up" says="Sign-ins, plans, models, skills and tools" on={!!(layer && layer.setup)} press={setUp} tip={tip}>
          <Icon><path d="M2 5h6.500M12.500 5H14M2 11h1.500M7.500 11H14" /><circle cx="10.500" cy="5" r="2" /><circle cx="5.500" cy="11" r="2" /></Icon>
        </Press>
        <Press word="Mods" says="Change how this page looks and works" on={!!(layer && layer.mods)} press={openMods} tip={tip}>
          <Icon><rect x="2" y="2" width="5" height="5" rx="1" /><rect x="2" y="9" width="5" height="5" rx="1" /><rect x="9" y="9" width="5" height="5" rx="1" /><path d="M11.500 2v5M9 4.500h5" /></Icon>
        </Press>
        <Press word="Settings" says="Layout, notifications, and turning Lillignode off" on={!!(layer && layer.settings)} press={settings} tip={tip}>
          <Icon><circle cx="8" cy="8" r="4.750" /><circle cx="8" cy="8" r="1.750" /><path d="M8 1.500v1.700M8 12.800v1.700M1.500 8h1.700M12.800 8h1.700M3.400 3.400l1.200 1.200M11.400 11.400l1.200 1.200M12.600 3.400l-1.200 1.200M4.600 11.400l-1.200 1.200" /></Icon>
        </Press>
        <Press word={folded ? "Show the names" : "Hide the names"} says={folded ? "Show the names" : "Make this list narrow"} opened={!folded} press={fold} tip={tip}><Frame d={folded ? "M6 5.500 8.500 8 6 10.500" : "M9.500 5.500 7 8l2.500 2.500"} /></Press>
      </div>
      {said && <div className="tip" style={said.style} role="presentation"><b>{said.name}</b>{said.words}</div>}
      <div className="sr" role="status">{asking ? asking + (asking === 1 ? " agent needs you" : " agents need you") : ""}</div>
    </nav>
  );
});
