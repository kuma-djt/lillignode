import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Away } from "./Away.jsx";
import { MayStart } from "./Card.jsx";
import { fresh, Home } from "./Home.jsx";
import { member } from "./home.js";
import { draftFor } from "./Message.jsx";
import { Mod } from "./Mod.jsx";
import { Mods, Notice } from "./Mods.jsx";
import { lookOf, wantsFeeds } from "./mods.js";
import { tell } from "./notify.js";
import { Tool } from "./Pane.jsx";
import { ON_A_PHONE, Phone } from "./Phone.jsx";
import { waiting } from "./progress.js";
import { Project } from "./Project.jsx";
import { Settings } from "./Settings.jsx";
import { Setup } from "./Setup.jsx";
import { kept } from "./source.js";
import { useFeeds } from "./useMods.js";

// What stands over the agents, on any screen: Home, a project, Settings, Mods, setting up a program (`kind`) or a phone, and the bars above.
export const HOME = { home: true }, BY_PHONE = { phone: true }, SETTINGS = { settings: true }, MODS = { mods: true };
// Settings, open at one mod's own, or at its guide.
export const settingsOf = (mod, guide) => ({ settings: true, mod, guide });
export const setupOf = (kind) => ({ setup: true, kind }), projectOf = (path) => ({ project: path });
// Home with its box ready for a new project, whatever it was set to before.
export const freshHome = () => { fresh(); return { home: true, n: Date.now() }; };

// The cards that wait for the user, by the key of the agent that raised them. Each new one is told of once.
export function useCards(state, show) {
  const was = useRef({});
  was.current = useMemo(() => (state ? kept(was.current, waiting(state)) : {}), [state]);
  useEffect(() => { if (state) tell(state, was.current, show); }, [state, show]);
  return was.current;
}

// Whether the user turned Lillignode off from here, and what does it. Contact can be lost before the answer is heard,
// so it counts as off from the press until it is refused.
export function useOff(source) {
  const [off, setOff] = useState(false);
  return [off, useCallback(async (token) => {
    setOff(true);
    const heard = await source.off(token);
    if (heard.outcome === "refused" && source.get().lostAt === null) { setOff(false); return heard.words; }
    return "";
  }, [source])];
}

// The words a new project was started with, by its folder. Those that were not sent go in its agent's box: `back` is
// that agent. `sent` keeps words until it is known.
export function useUnsent(agents, told) {
  const words = useRef(new Map()), [back, setBack] = useState(null);
  useEffect(() => {
    for (const a of agents) {
      const was = told[a.key] === "first-message-not-sent" && words.current.get(a.folder_path);
      if (was) { words.current.delete(a.folder_path); draftFor(a.key, was); setBack(a.key); }
    }
  }, [agents, told]);
  return { back, sent: useCallback((folder, first) => { words.current.set(folder, first); }, []) };
}

// What starts agents from here and shows the first that comes: `started` waits for one, `startIn` starts it first, and
// `add` starts it in a project.
export function useStarts(source, show, sent) {
  // Shows the first agent that was not there before, with `draft` in its message box. False if none comes. `first`
  // is what Lillignode sends it once it is ready.
  const started = useCallback((before, draft, first) => new Promise((done) => {
    const look = () => {
      const fresh = source.get().state.agents.find((a) => !before.has(a.key));
      if (!fresh) return;
      if (first) sent(fresh.folder_path, first);
      if (draft) draftFor(fresh.key, draft);
      show(fresh, true);
      end(true);
    };
    const stop = source.subscribe(look), timer = setTimeout(() => end(false), 15000);
    const end = (came) => { stop(); clearTimeout(timer); done(came); };
    look();
  }), [source, show, sent]);
  // A program started in a mod's folder by Mods, shown once it is there. Answers with why it did not start, or "".
  const startIn = useCallback(async (token, what) => {
    const before = new Set(source.get().state.agents.map((a) => a.key)), answer = await source.start(token, what);
    return answer.outcome !== "sent" ? answer.words : (await started(before)) ? "" : answer.words;
  }, [source, started]);
  // One more agent of a kind, in a project that has agents or had them, at that project's `path`: as a `helper`,
  // where Adder gives one.
  const add = useCallback((path, token, kind, helper) => {
    const { state: s } = source.get(), beside = helper ? { key: helper.of } : s.agents.filter((a) => a.folder_path === path && a.running).sort((a, b) => b.lead - a.lead)[0];
    const { name } = member(kind, [], s, helper && helper.name), model = helper ? helper.model : "";
    return startIn(token, { ...(beside ? { beside: beside.key, helper: !!helper, ...(helper && { instructions: helper.instructions }) } : { folder: path, join: true }), members: [{ kind, name, model }] });
  }, [source, startIn]);
  return useMemo(() => ({ started, startIn, add }), [started, startIn, add]);
}

// What the user calls each project, by its folder as shown, and what reads it again.
export function useNames(source) {
  const [names, setNames] = useState({});
  const read = useCallback(() => source.teams().then((t) => { if (t && t.projects) setNames(Object.fromEntries((t.projects.known || []).filter((k) => k.name).map((k) => [k.folder, k.name]))); }), [source]);
  useEffect(() => { read(); }, [read]);
  return [names, read];
}

// Tells every card inside whether this page may start agents. Asked once a card wants to: only then does it matter.
export function Starting({ source, children }) {
  const { state } = useSyncExternalStore(source.subscribe, source.get);
  const [may, setMay] = useState(true), wanted = !!(state && state.handoffs) && state.handoffs.cards.some((c) => c.extra && c.extra.start);
  useEffect(() => { if (wanted) source.teams().then((t) => { if (t) setMay(!!t.starting); }); }, [source, wanted]);
  return <MayStart value={may}>{children}</MayStart>;
}

// Puts on the look the person picked (`own`) and what the mods that are on change in it.
export function useLook(own, modsOn) {
  const look = useMemo(() => Object.assign({}, lookOf(own.look).values, ...modsOn.map((m) => m.tokens)), [own, modsOn]);
  useLayoutEffect(() => {
    const on = document.documentElement.style;
    for (const [name, value] of Object.entries(look)) on.setProperty(name, value);
    return () => { for (const name of Object.keys(look)) on.removeProperty(name); };
  }, [look]);
  return look;
}

// A mod's pane, with what a press in it does.
// `popUp` gives an agent a pane of its own, on a screen that has room for more than one.
export function ModPane({ mod, mods, show, popUp = show, settings, source, tools, ...rest }) {
  const feeds = useFeeds(source, wantsFeeds(mod));
  const does = useMemo(() => ({ open: (a, own) => (own ? popUp(a) : show(a)), draft: (a, words) => { draftFor(a.key, words); show(a); }, answer: source.hand }), [show, popUp, source]);
  return <Mod {...rest} mod={mod} box={mods.box} feeds={feeds} does={does} heard={mods.heard}
    tools={<>{(mod.settings.length > 0 || mod.guide) && <Tool label={"Settings of " + mod.name} d="M2 5h7M13 5h1M9 5a2 2 0 1 0 4 0a2 2 0 1 0-4 0M2 11h1M7 11h7M3 11a2 2 0 1 0 4 0a2 2 0 1 0-4 0" onClick={() => settings(mod.id)} />}{tools}</>}
    allow={mod.waits && <Notice news mod={mod} yes={() => mods.act({ action: "on", id: mod.id, check: mod.saved })} no={() => mods.act({ action: "off", id: mod.id })} />} />;
}

// `leave` closes what stands here. `sides` has the switches for where the panes stand, on a screen that has panes.
export function Over({ layer, source, state, agents, lost, show, setOver, leave, starts, readNames, turnOff, mods, showMod, worn, wear, sides }) {
  // Escape does too, unless words typed there would be lost. Home keeps its own.
  const closes = !!layer && state.agents.length > 0;
  useEffect(() => {
    if (!closes) return undefined;
    const key = (e) => {
      if (e.key === "Escape" && ![...document.querySelectorAll(".home :is(textarea,input:not([type=checkbox],[type=search]))")].some((x) => x.value !== (x.dataset.saved ?? "") && !(layer.home && x.closest(".maker")))) leave();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [layer, closes, leave]);
  const setUp = useCallback((kind) => setOver(setupOf(kind)), [setOver]);
  const openProject = useCallback((path) => setOver(projectOf(path)), [setOver]);
  const byPhone = useCallback(() => setOver(BY_PHONE), [setOver]);
  if (!layer) return null;
  if (layer.mods) return <Mods source={source} state={state} lost={lost} mods={mods} go={starts.startIn} close={leave} show={showMod} settings={(mod, guide) => setOver(settingsOf(mod, guide))} look={worn} wear={wear} />;
  if (layer.home) return <Home key={layer.n} source={source} state={state} lost={lost} open={openProject} add={starts.add} started={starts.started} back={state.agents.length ? leave : null} setUp={setUp} byPhone={state.phone && !ON_A_PHONE ? byPhone : null} />;
  if (layer.settings) return <Settings source={source} state={state} lost={lost} close={leave} off={turnOff} sides={sides} mods={mods} at={layer.mod} guide={layer.guide} />;
  if (layer.project) return <Project key={layer.project} path={layer.project} talk={!!state.crew_talk} agents={agents.filter((a) => a.folder_path === layer.project)} source={source} lost={lost} open={show} add={starts.add} setUp={setUp} named={readNames} close={leave} />;
  if (layer.phone) return <Phone source={source} close={leave} />;
  return <Setup key={layer.kind} source={source} state={state} lost={lost} kind={layer.kind} open={show} close={leave} />;
}

// `draftActs` gives what else can be done about a mod that is still a draft.
export const Bars = ({ state, agents, lost, off, layer, show, setOver, mods, draftActs }) => <>
  {lost && off && <p className="bar" role="status">Lillignode is off. To start it again, run lillignode in a terminal.</p>}
  {lost && !off && <p className="bar" role="alert">Lost contact with Lillignode. This is what it last showed. Trying again every two seconds.</p>}
  {state && state.phone && state.phone.visits > 0 && !ON_A_PHONE && !(layer && layer.phone) && <p className="bar" role="status">A phone is using this page.<button type="button" className="btn qui" onClick={() => setOver(BY_PHONE)}>See or end it</button></p>}
  {state && state.settings_problem && <p className="bar" role="status">Every setting is at its default, because the settings file was not used. {state.settings_problem}</p>}
  <Away agents={agents} open={show} />
  {mods.list.filter((m) => m.draft && (m.on || m.waits)).map((m) => (
    <p key={m.id} className="bar" role="status"><span><b>{m.name}</b> is a draft. The page changes each time it is saved.{(m.problem || (mods.broken[m.id] && mods.broken[m.id].check === m.saved && mods.broken[m.id].words)) && <span className="quiet"> The newest save does not work yet, so you see the one before.</span>}</span>
      <span className="acts">{draftActs(m)}<button type="button" className="btn qui" disabled={!!m.problem} onClick={() => mods.act({ action: "keep", id: m.id })}>Keep it</button><button type="button" className="btn qui" onClick={() => mods.act({ action: "off", id: m.id })}>Turn it off</button></span></p>
  ))}
</>;
