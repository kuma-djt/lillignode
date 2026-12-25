import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { About } from "./About.jsx";
import { Away } from "./Away.jsx";
import { Home } from "./Home.jsx";
import { draftFor } from "./Message.jsx";
import { tell } from "./notify.js";
import { ON_A_PHONE, Phone } from "./Phone.jsx";
import { waiting } from "./progress.js";
import { Setup } from "./Setup.jsx";
import { kept } from "./source.js";

// What stands over the agents, on any screen: Home, About, setting up a program (`kind`) or a phone, and the bars above.
export const HOME = { home: true }, BY_PHONE = { phone: true }, ABOUT = { about: true };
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

export function Over({ layer, source, state, lost, show, setOver, turnOff }) {
  const leave = useCallback(() => setOver(null), [setOver]);
  const setUp = useCallback((kind) => setOver(setupOf(kind)), [setOver]);
  const byPhone = useCallback(() => setOver(BY_PHONE), [setOver]);
  // Shows the first agent that was not there before, with `draft` in its message box. False if none comes.
  const started = useCallback((before, draft) => new Promise((done) => {
    const look = () => {
      const fresh = source.get().state.agents.find((a) => !before.has(a.key));
      if (!fresh) return;
      if (draft) draftFor(fresh.key, draft);
      show(fresh);
      end(true);
    };
    const stop = source.subscribe(look), timer = setTimeout(() => end(false), 15000);
    const end = (came) => { stop(); clearTimeout(timer); done(came); };
    look();
  }), [source, show]);
  if (layer === HOME) return <Home source={source} state={state} lost={lost} open={show} started={started} back={state.agents.length ? leave : null} setUp={setUp} byPhone={state.phone && !ON_A_PHONE ? byPhone : null} />;
  if (layer === ABOUT) return <About source={source} state={state} lost={lost} close={leave} off={turnOff} />;
  if (layer === BY_PHONE) return <Phone source={source} close={leave} />;
  return layer && <Setup key={layer.kind} source={source} state={state} lost={lost} kind={layer.kind} open={show} close={leave} />;
}

export const Bars = ({ state, lost, off, layer, show, setOver }) => <>
  {lost && off && <p className="bar" role="status">Lillignode is off. To start it again, run lillignode in a terminal.</p>}
  {lost && !off && <p className="bar" role="alert">Lost contact with Lillignode. This is what it last showed. Trying again every two seconds.</p>}
  {state && state.phone && state.phone.visits > 0 && !ON_A_PHONE && layer !== BY_PHONE && <p className="bar" role="status">A phone is using this page.<button type="button" className="btn qui" onClick={() => setOver(BY_PHONE)}>See or end it</button></p>}
  {state && state.settings_problem && <p className="bar" role="status">Every setting is at its default, because the settings file was not used. {state.settings_problem}</p>}
  <Away agents={state ? state.agents : []} open={show} />
</>;
