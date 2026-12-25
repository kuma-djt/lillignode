import { useCallback } from "react";
import { Home } from "./Home.jsx";
import { draftFor } from "./Message.jsx";
import { ON_A_PHONE, Phone } from "./Phone.jsx";
import { Setup } from "./Setup.jsx";

// What stands over the agents, on any screen: Home, setting up a program (`kind`) or a phone, and the bars above.
export const HOME = { home: true }, BY_PHONE = { phone: true };
export const setupOf = (kind) => ({ setup: true, kind });

export function Over({ layer, source, state, lost, show, setOver }) {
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
  if (layer === BY_PHONE) return <Phone source={source} close={leave} />;
  return layer && <Setup key={layer.kind} source={source} state={state} lost={lost} kind={layer.kind} open={show} close={leave} />;
}

export const Bars = ({ state, lost, layer, setOver }) => <>
  {lost && <p className="bar" role="alert">Lost contact with Lillignode. This is what it last showed. Trying again every two seconds.</p>}
  {state && state.phone && state.phone.visits > 0 && !ON_A_PHONE && layer !== BY_PHONE && <p className="bar" role="status">A phone is using this page.<button type="button" className="btn qui" onClick={() => setOver(BY_PHONE)}>See or end it</button></p>}
</>;
