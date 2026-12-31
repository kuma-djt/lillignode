import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Adder } from "./Adder.jsx";
import { botsIn, shapeOf, signOf } from "./bots.js";
import { asks, Card, MayStart, useHand } from "./Card.jsx";
import { withNames } from "./home.js";
import { inOrder, keepLayout, readLayout } from "./layout.js";
import { lookBy } from "./looks.js";
import { Bars, botOf, freshHome, HOME, ModPane, MODS, newBotIn, Over, projectOf, SETTINGS, settingsOf, setupOf, useCards, useLook, useModWork, useNames, useOff, useStarts, useUnsent } from "./Over.jsx";
import { Pane, Question } from "./Pane.jsx";
import { called, Draft, line, Look, Own, Plan } from "./Plan.jsx";
import { allWaiting, checkLine, forYou, progress } from "./progress.js";
import { crews, Drawn, isHelper, MARK, Node, progOf, stateOf, useKinds, wordsOf } from "./signs.jsx";
import { useMods } from "./useMods.js";

const NONE = new Map(), NOWHERE = [];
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
  // What is being typed in may have been where the keyboard now is.
  useEffect(() => { if (room) document.activeElement?.scrollIntoView({ block: "nearest" }); }, [room]);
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
  const send = (what) => (what.answer ? source.send(what.to, what.answer) : source.hand(what));
  const { act, busy, said } = useHand(send, list.map((w) => w.id).join());
  const can = !!(state.handoffs && state.handoffs.token) && !lost, working = state.agents.filter((a) => stateOf(a) === "work").length;
  return (
    <section className="page" aria-label="Waiting on you">
      <h1>Waiting on you</h1>
      {said && <p className="quiet" role="status">{said}</p>}
      {!list.length && <p className="quiet">Nothing waits for you.{working ? ` ${working} ${working === 1 ? "agent is" : "agents are"} working.` : ""}</p>}
      <ul>{list.map(({ id, agent, card, due, own }) => (
        <li key={id} data-waits={id}>
          {agent && <Who agent={agent} folder={card && !forYou(card) ? "Will get this" : agent.folder} onClick={() => show(agent)} />}
          {card
            ? <div className="need-card"><p className="asked">{asks(card)}</p><Card card={card} act={act} busy={busy} can={can} titled={forYou(card)} /></div>
            : own ? <div className="need-card"><p className="asked">{line(own.words)}</p><Own step={own} act={act} busy={busy} can={can} /></div>
            : due && due.look ? <div className="need-card"><p className="asked">{called(due.job)}</p><Look job={due.job} act={act} busy={busy} can={can} folder={due.folder} /></div>
            : due && due.draft ? <div className="need-card"><p className="asked">{called(due.job)}</p><Draft job={due.job} draft={due.draft} done act={act} busy={busy} can={can} folder={due.folder} /></div>
            : due ? <div className="need-card"><p className="asked">{due.words}</p><p className="quiet">Only you can check this. It is what is left of {called(due.job)}.</p>{can && <div className="acts"><button type="button" className="btn pri" disabled={busy} onClick={() => act(checkLine(due, true))}>Yes, it is so</button></div>}</div>
            : <Question agent={agent} answer={(answer) => act({ to: agent.key, answer })} busy={busy || !state.typing || lost} />}
        </li>
      ))}</ul>
    </section>
  );
}

// A project's name opens it, and the plus adds an agent to it.
function Agents({ agents, state, cards, show, setOver, source, add, setUp }) {
  const projects = useMemo(() => crews(agents), [agents]);
  return (
    <section className="page" aria-label="Agents">
      <h1>Agents</h1>
      {projects.map((p) => <section key={p.path} aria-label={p.name}><div className="whose"><h2><button type="button" onClick={() => setOver(projectOf(p.path))}>{p.name}<span aria-hidden="true">›</span></button></h2><Adder project={p.name} agents={p.all} add={(...what) => add(p.path, ...what)} source={source} setUp={setUp} newBot={state.bots ? () => setOver(newBotIn(p.path)) : null} /></div><ul>{p.rows.map((a) => (
        <li key={a.key} data-agent={a.name} className={isHelper(a, p.all) ? "helper" : ""}><Who agent={a} folder={wordsOf(a, cards[a.key] ? cards[a.key].length : 0)} onClick={() => show(a)} /></li>
      ))}{botsIn(state, p.path).map((b) => <li key={b.id} data-bot={b.name} className={b.under ? "helper" : ""}><button type="button" className="from" onClick={() => setOver(botOf(b.id))}><Node state={signOf(b)} shape={shapeOf(b.kind)} small={false} /><span className="names"><b>{b.name}</b><span className="quiet">{b.words}</span></span><span className="quiet" aria-hidden="true">›</span></button></li>)}</ul></section>)}
      <div className="acts"><button type="button" className="btn sec" onClick={() => setOver(setupOf())}>Set up</button><button type="button" className="btn sec" onClick={() => setOver(MODS)}>Mods</button><button type="button" className="btn sec" onClick={() => setOver(SETTINGS)}>Settings</button></div>
    </section>
  );
}

// The page on a screen with room for one thing at a time: what waits for the user, the agents, and the plan.
export function Small({ source }) {
  const { state, screens, lostAt, told } = useSyncExternalStore(source.subscribe, source.get);
  const [tab, setTab] = useState("waiting"), [chosen, choose] = useState(null), [over, setOver] = useState(null);
  const room = useRoom(), lost = lostAt !== null;
  if (state) useKinds(state.kinds);
  const [order] = useState(() => readLayout().layout.order), [names, readTeams, teams, mayStart] = useNames(source);
  const agents = useMemo(() => (state ? inOrder(withNames(state.agents, names), order) : []), [state, order, names]), layer = state && (over || (agents.length ? null : HOME));
  const steps = useMemo(() => (state ? progress({ ...state, agents }) : []), [state, agents]), list = useMemo(() => allWaiting(agents, steps), [agents, steps]);
  // Keys are given anew each time Lillignode starts.
  const agent = tab === "agents" && chosen && chosen.run === state.run && agents.find((a) => a.key === chosen.key), key = agent ? agent.key : null;
  useEffect(() => source.show(key === null ? [] : [key]), [source, key]);
  const show = useCallback((a) => { setOver(null); choose({ run: source.get().state.run, key: a.key }); setTab("agents"); }, [source]);
  const leave = useCallback(() => setOver(null), []), unsent = useUnsent(agents, told), starts = useStarts(source, show, unsent.sent);
  const setUp = useCallback((kind) => setOver(setupOf(kind)), []), openProject = useCallback((path) => setOver(projectOf(path)), []), openBot = useCallback((id) => setOver(botOf(id)), []);
  const [off, turnOff] = useOff(source), cards = useCards(state, show), hears = !!(state && state.handoffs && state.handoffs.token) && !lost;
  // The look is kept with the panes, which a wider window shows. A mod's pane is opened from Mods, one at a time too.
  const [worn, setWorn] = useState(() => readLayout().layout.look || ""), own = lookBy(worn), mods = useMods(source, !!state);
  const wear = useCallback((look) => { keepLayout({ ...readLayout().layout, look }); setWorn(look); }, []);
  const modsOn = useMemo(() => mods.list.filter((m) => m.on), [mods.list]), look = useLook(own, modsOn);
  const mod = tab === "agents" && chosen && modsOn.find((m) => m.pane && m.id === chosen.mod);
  // A small pane of a mod (`part`) is a screen of its own here, and Back leads to the mod.
  const showMod = useCallback((id, part) => { setOver(null); choose({ mod: id, part }); setTab("agents"); }, []), showPart = useCallback((id, part) => { showMod(id, part); return ""; }, [showMod]);
  const work = useModWork({ source, modsOn, show, showPart, setOver, add: starts.add, setUp });
  // The project a mod works for: the one of the agent that was open last.
  const lastIn = useRef(null); if (agent) lastIn.current = agent.folder_path;
  const worked = agents.find((a) => a.folder_path === lastIn.current) || agents[0], front = worked ? { folder: worked.folder_path, name: worked.folder } : null;
  // Which projects are folded in the plan is kept with the panes too.
  const [shut, setShut] = useState(() => readLayout().layout.planShut || {});
  const close = useCallback((path, off) => { const { layout } = readLayout(), planShut = { ...layout.planShut, [path]: off }; keepLayout({ ...layout, planShut }); setShut(planShut); }, []);
  const go = (to) => { setOver(null); setTab(to); choose(null); };
  return (
    <MayStart value={mayStart}>
    <div className={"app small touch" + (own.id && " look-" + own.id)} style={room ? { height: room, "--room": room + "px" } : undefined}>
      <main>
        <Bars state={state} agents={agents} lost={lost} off={off} layer={layer} show={show} setOver={setOver} mods={mods}
          draftActs={(m) => m.pane && m.on && <button type="button" className="btn sec" onClick={() => showMod(m.id)}>Show it</button>} />
        <Over layer={layer} source={source} state={state} agents={agents} lost={lost} show={show} setOver={setOver} leave={leave} starts={starts} readNames={readTeams} turnOff={turnOff} mods={mods} showMod={showMod} worn={own.id} wear={wear} />
        <div className="at-hand" inert={!!layer}>
          {state && !agent && !mod && <header className="top-bar"><button type="button" className="mark" aria-label="Home" onClick={() => setOver(HOME)}><Drawn className="logo" svg={MARK} />Lillignode</button><button type="button" className="btn sec" onClick={() => setOver(freshHome())}>New project</button></header>}
          {!state ? <p className="quiet page">Reading your workspace.</p>
            : agent ? <article className="pane"><Pane key={key} agent={agent} cards={cards[key]} canHand={hears} told={told[key]} wordsBack={unsent.back === key} setUp={setUp} screen={screens[key]} canType={!!state.typing && !lost} source={source} teams={teams} readTeams={readTeams} back={() => choose(null)} /></article>
              : mod ? <article className="pane"><ModPane key={mod.id + ":" + (chosen.part || "")} mod={mod} part={chosen.part} front={front} mods={mods} work={work} state={state} cards={cards} plan={steps} look={look} settings={(id) => setOver(settingsOf(id))} back={() => choose(chosen.part ? { mod: mod.id } : null)} /></article>
                : tab === "agents" ? <Agents agents={agents} state={state} cards={cards} show={show} setOver={setOver} source={source} add={starts.add} setUp={setUp} />
                : tab === "plan" ? <article className="pane"><Plan state={state} agents={agents} plan={steps} hidden={NOWHERE} shut={shut} close={close} beside={NONE} choose={show} openBot={openBot} openProject={openProject} hand={source.hand} lost={lost} /></article>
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
    </MayStart>
  );
}
