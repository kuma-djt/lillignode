import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { idOf } from "./layout.js";
import { Bars, HOME, Over, setupOf } from "./Over.jsx";
import { Pane, Question } from "./Pane.jsx";
import { headline, Needed, Plan, useJustChanged, JUST_CHANGED } from "./Plan.jsx";
import { forYou, progress, waiting } from "./progress.js";
import { crews, isHelper, Node, progOf, stateOf, useKinds, wordsOf } from "./signs.jsx";

const TABS = [["waiting", "Waiting on you", "M3 3.5h10v7H8l-3 2.5v-2.5H3z"], ["agents", "Agents", "M2 4.5h12M2 8h12M2 11.5h12"], ["plan", "Plan", "M2 4.5l1.2 1.2L5.5 3.4M2 10.5l1.2 1.2 2.3-2.3M8 5h6M8 11h6"]];

// An on-screen keyboard covers the page without making it shorter: the page is as tall as what is left in view.
function useRoom() {
  const [room, setRoom] = useState(null);
  useEffect(() => {
    const view = window.visualViewport;
    const read = () => {
      if (Math.abs(view.scale - 1) > 0.01) return; // zoomed by hand
      const covered = innerHeight - view.height > 120;
      setRoom(covered ? view.height : null);
      if (covered) scrollTo(0, 0);
    };
    read(); view.addEventListener("resize", read); view.addEventListener("scroll", read);
    return () => { view.removeEventListener("resize", read); view.removeEventListener("scroll", read); };
  }, []);
  return room;
}

const Who = ({ agent, folder, onClick }) => (
  <button type="button" className="from" onClick={onClick}>
    <Node state={stateOf(agent)} shape={progOf(agent)} small={false} lead={agent.lead} />
    <span className="names"><b>{agent.name}</b><span className="quiet">{folder}</span></span><span className="quiet" aria-hidden="true">›</span>
  </button>
);

// Everything that waits for the user, newest first, each answered where it stands.
function Waiting({ list, source, state, lost, show }) {
  const [busy, setBusy] = useState(false), [said, setSaid] = useState("");
  const early = useJustChanged(list.map((w) => w.id).join());
  const act = async (send) => {
    if (early()) return setSaid(JUST_CHANGED);
    setBusy(true);
    const heard = await send();
    setBusy(false);
    setSaid(heard.outcome === "sent" ? "" : heard.words);
  };
  const can = !!(state.handoffs && state.handoffs.token) && !lost, working = state.agents.filter((a) => stateOf(a) === "work").length;
  return (
    <section className="page" aria-label="Waiting on you">
      <h1>Waiting on you</h1>
      {said && <p className="quiet" role="status">{said}</p>}
      {!list.length && <p className="quiet">Nothing waits for you.{working ? ` ${working} ${working === 1 ? "agent is" : "agents are"} working.` : ""}</p>}
      <ul>{list.map(({ id, agent, step }) => (
        <li key={id} data-waits={id}>
          {agent && <Who agent={agent} folder={step && !forYou(step.card) ? "Will get this" : agent.folder} onClick={() => show(agent)} />}
          {step
            ? <div className="need-card"><p className="asked">{headline(step)}</p><Needed step={step} act={(what) => act(() => source.hand(what))} busy={busy} can={can} choose={show} /></div>
            : <Question agent={agent} answer={(what) => act(() => source.send(agent.key, what))} busy={busy || !state.typing || lost} />}
        </li>
      ))}</ul>
    </section>
  );
}

function Agents({ agents, show, setOver }) {
  const projects = useMemo(() => crews(agents), [agents]);
  return (
    <section className="page" aria-label="Agents">
      <h1>Agents</h1>
      {projects.map((p) => <section key={p.path} aria-label={p.name}><h2>{p.name}</h2><ul>{p.rows.map((a) => (
        <li key={a.key} data-agent={a.name} className={isHelper(a, p.all) ? "helper" : ""}><Who agent={a} folder={wordsOf(a)} onClick={() => show(a)} /></li>
      ))}</ul></section>)}
      <div className="acts"><button type="button" className="btn sec" onClick={() => setOver(HOME)}>Start an agent</button><button type="button" className="btn sec" onClick={() => setOver(setupOf())}>Set up</button></div>
    </section>
  );
}

// The page on a screen with room for one thing at a time: what waits for the user, the agents, and the plan.
export function Small({ source }) {
  const { state, screens, lostAt } = useSyncExternalStore(source.subscribe, source.get);
  const [tab, setTab] = useState("waiting"), [chosen, choose] = useState(null), [over, setOver] = useState(null);
  const room = useRoom(), lost = lostAt !== null;
  if (state) useKinds(state.kinds);
  const agents = state ? state.agents : [], layer = state && (over || (agents.length ? null : HOME));
  const steps = useMemo(() => (state ? progress(state) : []), [state]), list = useMemo(() => waiting(agents, steps), [agents, steps]);
  const agent = tab === "agents" && agents.find((a) => idOf(a) === chosen), key = agent ? agent.key : null;
  useEffect(() => source.show(key === null ? [] : [key]), [source, key]);
  const show = useCallback((a) => { setOver(null); choose(idOf(a)); setTab("agents"); }, []);
  const go = (to) => { setOver(null); setTab(to); choose(null); };
  return (
    <div className="app small touch" style={room ? { height: room } : undefined}>
      <main>
        <Bars state={state} lost={lost} layer={layer} setOver={setOver} />
        <Over layer={layer} source={source} state={state} lost={lost} show={show} setOver={setOver} />
        <div className="one" inert={!!layer}>
          {!state ? <p className="quiet page">Reading your workspace.</p>
            : agent ? <article className="pane"><Pane key={chosen} agent={agent} screen={screens[key]} canType={!!state.typing && !lost} source={source} back={() => choose(null)} /></article>
              : tab === "agents" ? <Agents agents={agents} show={show} setOver={setOver} />
                : tab === "plan" ? <article className="pane"><Plan state={state} plan={steps} choose={show} hand={source.hand} lost={lost} /></article>
                  : <Waiting list={list} source={source} state={state} lost={lost} show={show} />}
        </div>
      </main>
      {!room && <nav className="tabs" aria-label="Lillignode">{TABS.map(([id, name, d]) => (
        <button key={id} type="button" aria-current={(!layer && tab === id) || undefined} onClick={() => go(id)}>
          <span className="pinged"><svg width="20" height="20" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={d} /></svg>{id === "waiting" && list.length > 0 && <i>{list.length}</i>}</span>{name}
        </button>
      ))}</nav>}
      <div className="sr" role="status">{list.length ? list.length + (list.length === 1 ? " thing waits for you" : " things wait for you") : ""}</div>
    </div>
  );
}
