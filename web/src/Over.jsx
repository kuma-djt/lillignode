import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { About } from "./About.jsx";
import { Away } from "./Away.jsx";
import { MayStart } from "./Card.jsx";
import { Home } from "./Home.jsx";
import { draftFor } from "./Message.jsx";
import { Mod } from "./Mod.jsx";
import { Mods, Notice } from "./Mods.jsx";
import { lookOf } from "./mods.js";
import { tell } from "./notify.js";
import { ON_A_PHONE, Phone } from "./Phone.jsx";
import { waiting } from "./progress.js";
import { Setup } from "./Setup.jsx";
import { kept } from "./source.js";

// What stands over the agents, on any screen: Home, About, Mods, setting up a program (`kind`) or a phone, and the bars above.
export const HOME = { home: true }, BY_PHONE = { phone: true }, ABOUT = { about: true }, MODS = { mods: true };
export const setupOf = (kind) => ({ setup: true, kind });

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
export function ModPane({ mod, mods, show, source, ...rest }) {
  const does = useMemo(() => ({ open: show, draft: (a, words) => { draftFor(a.key, words); show(a); }, answer: source.hand }), [show, source]);
  return <Mod {...rest} mod={mod} box={mods.box} does={does} heard={mods.heard}
    allow={mod.waits && <Notice news mod={mod} yes={() => mods.act({ action: "on", id: mod.id, check: mod.saved })} no={() => mods.act({ action: "off", id: mod.id })} />} />;
}

// `leave` closes what stands here.
export function Over({ layer, source, state, lost, show, setOver, leave, sent, turnOff, mods, showMod, worn, wear }) {
  // Escape does too, unless words typed there would be lost. Home keeps its own.
  const closes = !!layer && state.agents.length > 0;
  useEffect(() => {
    if (!closes) return undefined;
    const key = (e) => {
      if (e.key === "Escape" && ![...document.querySelectorAll(".home :is(textarea,input:not([type=checkbox],[type=search]))")].some((x) => x.value && !(layer === HOME && x.closest(".maker")))) leave();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [layer, closes, leave]);
  const setUp = useCallback((kind) => setOver(setupOf(kind)), [setOver]);
  const byPhone = useCallback(() => setOver(BY_PHONE), [setOver]);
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
  if (layer === MODS) return <Mods source={source} state={state} lost={lost} mods={mods} go={startIn} close={leave} show={showMod} look={worn} wear={wear} />;
  if (layer === HOME) return <Home source={source} state={state} lost={lost} open={show} started={started} back={state.agents.length ? leave : null} setUp={setUp} byPhone={state.phone && !ON_A_PHONE ? byPhone : null} />;
  if (layer === ABOUT) return <About source={source} state={state} lost={lost} close={leave} off={turnOff} />;
  if (layer === BY_PHONE) return <Phone source={source} close={leave} />;
  return layer && <Setup key={layer.kind} source={source} state={state} lost={lost} kind={layer.kind} open={show} close={leave} />;
}

// `draftActs` gives what else can be done about a mod that is still a draft.
export const Bars = ({ state, lost, off, layer, show, setOver, mods, draftActs }) => <>
  {lost && off && <p className="bar" role="status">Lillignode is off. To start it again, run lillignode in a terminal.</p>}
  {lost && !off && <p className="bar" role="alert">Lost contact with Lillignode. This is what it last showed. Trying again every two seconds.</p>}
  {state && state.phone && state.phone.visits > 0 && !ON_A_PHONE && layer !== BY_PHONE && <p className="bar" role="status">A phone is using this page.<button type="button" className="btn qui" onClick={() => setOver(BY_PHONE)}>See or end it</button></p>}
  {state && state.settings_problem && <p className="bar" role="status">Every setting is at its default, because the settings file was not used. {state.settings_problem}</p>}
  <Away agents={state ? state.agents : []} open={show} />
  {mods.list.filter((m) => m.draft && (m.on || m.waits)).map((m) => (
    <p key={m.id} className="bar" role="status"><span><b>{m.name}</b> is a draft. The page changes each time it is saved.{(m.problem || (mods.broken[m.id] && mods.broken[m.id].check === m.saved && mods.broken[m.id].words)) && <span className="quiet"> The newest save does not work yet, so you see the one before.</span>}</span>
      <span className="acts">{draftActs(m)}{!ON_A_PHONE && <><button type="button" className="btn qui" disabled={!!m.problem} onClick={() => mods.act({ action: "keep", id: m.id })}>Keep it</button><button type="button" className="btn qui" onClick={() => mods.act({ action: "off", id: m.id })}>Turn it off</button></>}</span></p>
  ))}
</>;
