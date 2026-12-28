import { memo, useEffect, useRef, useState } from "react";
import { answerTo, buttonOf, shownTo, wantsFeeds } from "./mods.js";
import { Grip } from "./Pane.jsx";
import { line } from "./Plan.jsx";

// A press gives a mod one thing to ask for, not several.
const ONE_PRESS = 1000;
// How long a browser counts a press as the person's, wherever on the page it was.
const PRESS_LASTS = 5000;
// How often, 20 ms apart, an ask is looked at again: it can get here before the browser says it was pressed.
const LOOKS = 5;
const TOUCH = matchMedia("(hover: none)");
let typedAt = 0, tabAt = 0, at = null; // the page's own last press, last Tab, and what the keyboard was in last
for (const kind of ["pointerdown", "keydown"]) addEventListener(kind, (e) => { typedAt = Date.now(); if (e.key === "Tab") tabAt = typedAt; }, true);
addEventListener("focusin", (e) => { if (e.target.tagName !== "IFRAME") at = e.target; });

// One version of a mod, in a frame that can reach nothing: not this page, not the network. All it knows comes
// through the port it is handed once, and all it asks for comes back through it. `ask` decides what is done.
function Frame({ src, shown, tell, hidden, name }) {
  const frame = useRef(null), port = useRef(null), latest = useRef(shown), entered = useRef(false);
  const cover = useRef(null), over = useRef(false);
  const [left, setLeft] = useState(false);
  latest.current = shown;
  const say = useRef(tell);
  say.current = tell;
  useEffect(() => { if (port.current) port.current.postMessage(shown); }, [shown]);
  useEffect(() => () => { if (port.current) port.current.close(); }, []);

  // Whether the pointer is over the frame. Chrome keeps that to the frame, so a cover over it hears the pointer
  // arrive, and lets it through from then on, until it is somewhere else on the page.
  const enter = (is) => { over.current = is; if (cover.current) cover.current.style.pointerEvents = is ? "none" : ""; };

  // The keyboard goes into a frame only when the person goes there. One that takes it gives it back.
  useEffect(() => {
    const was = (e) => { if (e.target !== frame.current) entered.current = false; };
    // Once the browser is done moving it: until then it would only be moved on again.
    const blur = () => setTimeout(() => {
      if (!frame.current || document.activeElement !== frame.current) return;
      if (over.current || Date.now() - tabAt < 500 || (TOUCH.matches && navigator.userActivation.isActive)) entered.current = true;
      else if (at && at.isConnected) at.focus();
      else frame.current.blur();
    });
    const out = (e) => { if (e.target !== cover.current && e.target !== frame.current) enter(false); };
    addEventListener("pointerover", out);
    addEventListener("focusin", was); addEventListener("blur", blur);
    return () => { removeEventListener("pointerover", out); removeEventListener("focusin", was); removeEventListener("blur", blur); };
  }, []);

  const load = () => {
    // It is handed the port once. A second load is not the mod that was allowed, and gets nothing.
    if (port.current) { port.current.close(); setLeft(true); say.current({ problem: "It tried to go to another address." }, false); return; }
    const { port1, port2 } = new MessageChannel();
    port.current = port1;
    // One after the other, so that the first thing a press asks for is the one it gets.
    const pressed = () => entered.current && document.activeElement === frame.current && navigator.userActivation.isActive;
    const hear = async (what) => {
      for (let i = 0; what.ask && i < LOOKS && !pressed(); i++) await new Promise((done) => { setTimeout(done, 20); });
      say.current(what, pressed());
    };
    let heard = Promise.resolve();
    port1.onmessage = ({ data }) => { heard = heard.then(() => hear(data && typeof data === "object" ? data : {})); };
    frame.current.contentWindow.postMessage("lillignode", "*", [port2]);
    port1.postMessage(latest.current);
  };
  if (left) return <p className="quiet stopped">It tried to go to another address, so it was stopped.</p>;
  return <><iframe ref={frame} title={name} src={src} sandbox="allow-scripts" referrerPolicy="no-referrer" className={hidden ? "coming" : undefined} inert={hidden} onLoad={load} />{!hidden && <div className="cover" ref={cover} onPointerEnter={() => enter(true)} />}</>;
}

// A mod's pane. A draft's next version comes in behind the one shown and takes its place once it works.
export const Mod = memo(({ mod, box, state, cards, plan, feeds, look, handle, back, tools, does, heard, allow }) => {
  const [shows, setShows] = useState(mod.check), [asks, setAsks] = useState(null), [said, setSaid] = useState("");
  const took = useRef(0);
  const shown = { state: shownTo(mod, state, cards, plan, feeds), look };
  // The same object until something in it changes, so a mod draws only then.
  const kept = useRef(null), text = JSON.stringify(shown);
  if (!kept.current || kept.current.text !== text) kept.current = { text, shown };

  const answer = async (what) => { setAsks(null); const done = await does.answer(what); setSaid(done.outcome === "sent" ? "" : done.words); };
  const tell = (check) => (what, pressed) => {
    if (what.ready) { setShows(check); heard(mod.id, check, ""); return; }
    if (typeof what.problem === "string") { heard(mod.id, check, "mod.js: " + what.problem.slice(0, 500)); return; }
    if (!pressed || !mod.wants.includes("ask " + what.ask) || Date.now() - took.current < ONE_PRESS) return;
    took.current = Date.now();
    setSaid("");
    const agent = state.agents.find((a) => a.key === what.agent);
    if (what.ask === "open" && agent) does.open(agent, what.beside === true);
    if (what.ask === "draft" && agent && typeof what.words === "string") does.draft(agent, what.words.slice(0, 20000));
    if (what.ask === "answer") {
      const sends = answerTo(cards, what.card, what.answer);
      if (!sends) return;
      // A press elsewhere on the page a moment ago may be the one the browser counts, so then it is asked.
      if (Date.now() - typedAt > PRESS_LASTS) answer(sends);
      else { const card = Object.values(cards).flat().find((c) => c.id === what.card); setAsks({ sends, answer: buttonOf(card, what.answer), words: line(card.words) }); }
    }
  };
  const frames = [...new Set([shows, mod.check])];
  return (
    <>
      <header>
        <Grip handle={handle} label={"Move " + mod.name} back={back} />
        <h1>{mod.name}</h1>
        <span className="quiet where">{mod.draft ? "Draft" : "Mod"}</span>
        <span className="tools">{tools}</span>
      </header>
      {allow}
      {feeds && feeds.problem && wantsFeeds(mod) && <p className="quiet said" role="status">{feeds.problem}</p>}
      {asks && <div className="ask" role="alert"><p className="asked">Answer "{asks.words}" with "{asks.answer}"?</p><div className="acts"><button type="button" className="btn pri" onClick={() => answer(asks.sends)}>Yes</button><button type="button" className="btn sec" onClick={() => setAsks(null)}>No</button></div></div>}
      {said && <p className="quiet said" role="status">{said}</p>}
      <div className="mod">{frames.map((check) => <Frame key={check} name={mod.name} src={"../" + box + "/" + mod.id + "?" + check} shown={kept.current.shown} tell={tell(check)} hidden={check !== shows} />)}</div>
    </>
  );
});
