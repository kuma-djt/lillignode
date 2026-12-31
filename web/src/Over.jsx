import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Away } from "./Away.jsx";
import { Bot, NewBot } from "./Bot.jsx";
import { Connect } from "./Connect.jsx";
import { fresh, Home } from "./Home.jsx";
import { member } from "./home.js";
import { draftFor } from "./Message.jsx";
import { Mod } from "./Mod.jsx";
import { Mods, Notice } from "./Mods.jsx";
import { lookOf, showsPages, wantsFeeds, wantsKept, wantsNotes } from "./mods.js";
import { botsIn } from "./bots.js";
import { tell } from "./notify.js";
import { Tool } from "./Pane.jsx";
import { ON_A_PHONE, Phone } from "./Phone.jsx";
import { waiting } from "./progress.js";
import { Project } from "./Project.jsx";
import { Settings } from "./Settings.jsx";
import { Setup } from "./Setup.jsx";
import { kept } from "./source.js";
import { useFeeds } from "./useMods.js";
import { useTeams } from "./useTeams.js";

// What stands over the agents, on any screen: Home, a project, Settings, Mods, setting up a program (`kind`) or a phone, and the bars above.
export const HOME = { home: true }, BY_PHONE = { phone: true }, SETTINGS = { settings: true }, MODS = { mods: true };
// The steps to connect a mod to a service. Settings, open at one mod's own, or at its guide.
export const connectOf = (mod) => ({ connect: mod.id });
export const settingsOf = (mod, guide) => ({ settings: true, mod, guide });
export const setupOf = (kind) => ({ setup: true, kind }), projectOf = (path) => ({ project: path });
// One bot, by its id, and adding one to the project at `path`.
export const botOf = (id) => ({ bot: id }), newBotIn = (path) => ({ newBot: path });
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
  // With `duet`, a name, it is started for the user's Duet to reach by that name.
  const add = useCallback((path, token, kind, helper, duet) => {
    const { state: s } = source.get(), beside = helper ? { key: helper.of } : s.agents.filter((a) => a.folder_path === path && a.running).sort((a, b) => b.lead - a.lead)[0];
    const name = duet || member(kind, [], s, helper && helper.name).name, model = helper ? helper.model : "";
    return startIn(token, { ...(beside ? { beside: beside.key, helper: !!helper, ...(helper && { instructions: helper.instructions }) } : { folder: path, join: true }), members: [{ kind, name, model, ...(duet && { duet: true }) }] });
  }, [source, startIn]);
  return useMemo(() => ({ started, startIn, add }), [started, startIn, add]);
}

// What Lillignode says of projects and programs, read once for the page: what the user calls each project, by its folder
// as shown, what reads it again, all of it, and whether this page may start agents.
export function useNames(source) {
  const [teams, read] = useTeams(source), projects = teams && teams.projects && teams.projects.known;
  const names = useMemo(() => Object.fromEntries((projects || []).filter((k) => k.name).map((k) => [k.folder, k.name])), [projects]);
  return [names, read, teams, !teams || !!teams.starting];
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

// What the mods that are on read, and what a press in one does: the same for every pane, so that what one keeps is there
// for the others at once. `popUp` gives an agent a pane of its own, on a screen that has room for more than one, and
// `showPart` opens a small pane of a mod, or says why not.
export function useModWork({ source, modsOn, show, popUp = show, showPart, setOver, add, setUp }) {
  const [feeds, store] = useFeeds(source, useMemo(() => modsOn.some((m) => wantsFeeds(m) || wantsKept(m) || wantsNotes(m) || showsPages(m)), [modsOn]), modsOn.some(showsPages));
  const does = useMemo(() => ({
    open: (a, own) => (own ? popUp(a) : show(a)), draft: (a, words) => { draftFor(a.key, words); show(a); }, answer: source.hand,
    send: (a, text, agreed) => source.send(a.key, { text, agreed, by_mod: true }), bring: (what) => source.mod({ action: "bring", ...what }), obsidian: (what) => source.mod({ action: "obsidian", ...what }), store, pane: showPart, connect: (mod) => setOver(connectOf(mod)), add, source, setUp,
  }), [show, popUp, source, store, showPart, setOver, add, setUp]);
  return { feeds, does };
}

// A mod's pane.
export function ModPane({ mod, mods, work, settings, tools, ...rest }) {
  return <Mod {...rest} {...work} mod={mod} box={mods.box} heard={mods.heard}
    tools={<>{!rest.part && (mod.settings.length > 0 || mod.guide) && <Tool label={"Settings of " + mod.name} d="M2 5h7M13 5h1M9 5a2 2 0 1 0 4 0a2 2 0 1 0-4 0M2 11h1M7 11h7M3 11a2 2 0 1 0 4 0a2 2 0 1 0-4 0" onClick={() => settings(mod.id)} />}{tools}</>}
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
  const connect = useCallback((mod) => setOver(connectOf(mod)), [setOver]);
  const openBot = useCallback((id) => setOver(botOf(id)), [setOver]);
  const byPhone = useCallback(() => setOver(BY_PHONE), [setOver]);
  if (!layer) return null;
  if (layer.mods) return <Mods source={source} state={state} lost={lost} mods={mods} go={starts.startIn} close={leave} show={showMod} settings={(mod, guide) => setOver(settingsOf(mod, guide))} connect={connect} look={worn} wear={wear} />;
  if (layer.home) return <Home key={layer.n} source={source} state={state} lost={lost} open={openProject} add={starts.add} started={starts.started} back={state.agents.length ? leave : null} setUp={setUp} byPhone={state.phone && !ON_A_PHONE ? byPhone : null} />;
  if (layer.settings) return <Settings source={source} state={state} lost={lost} close={leave} off={turnOff} sides={sides} mods={mods} at={layer.mod} guide={layer.guide} connect={connect} />;
  if (layer.newBot) {
    const here = agents.find((a) => a.folder_path === layer.newBot);
    return here ? <NewBot key={layer.newBot} path={layer.newBot} folder={here.folder_shown} name={here.folder} source={source} state={state} lost={lost} add={starts.add} made={openBot} close={leave} /> : null;
  }
  if (layer.bot) {
    const bot = state.bots && state.bots.all.find((b) => b.id === layer.bot);
    return bot ? <Bot key={bot.id} bot={bot} source={source} lost={lost} close={leave} openProject={openProject} /> : <div className="home"><div className="mid"><p>That bot is not here any more.</p><button type="button" className="btn sec" onClick={leave}>Close</button></div></div>;
  }
  if (layer.project) return <Project key={layer.project} path={layer.project} bots={botsIn(state, layer.project)} openBot={openBot} newBot={state.bots ? () => setOver(newBotIn(layer.project)) : null} talk={!!state.crew_talk} agents={agents.filter((a) => a.folder_path === layer.project)} source={source} lost={lost} open={show} add={starts.add} setUp={setUp} named={readNames} close={leave} />;
  if (layer.phone) return <Phone source={source} close={leave} />;
  const joins = layer.connect && mods.list.find((m) => m.id === layer.connect);
  if (layer.connect) return joins ? <Connect mod={joins} state={{ ...state, agents }} source={source} folder={mods.folder || ""} windows={mods.windows} draft={(a, words) => { draftFor(a.key, words); show(a); }} close={leave} /> : null;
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
