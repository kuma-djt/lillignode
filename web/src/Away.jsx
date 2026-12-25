import { useEffect, useRef, useState } from "react";
import { stateOf, WORD } from "./signs.jsx";

const AWAY = 120000;

// What each agent came to while the page was hidden for two minutes or more, said once it is looked at again.
export function Away({ agents, open }) {
  const [back, setBack] = useState(false), left = useRef(null);
  useEffect(() => {
    const look = () => {
      if (document.hidden) { left.current = Date.now(); return; }
      if (left.current && Date.now() - left.current >= AWAY) setBack(true);
      left.current = null;
    };
    document.addEventListener("visibilitychange", look);
    return () => document.removeEventListener("visibilitychange", look);
  }, []);
  const news = agents.filter((a) => a.running && a.catch_up);
  if (!back || !news.length) return null;
  return (
    <section className="bar away" aria-label="While you were away">
      <div><b>While you were away</b><ul>{news.map((a) => (
        <li key={a.key}><button type="button" className="pick" onClick={() => { setBack(false); open(a); }}><b>{a.name}</b><span className="quiet">{a.catch_up.needs === "unsure" || !a.catch_up.line ? a.words || WORD[stateOf(a)] : a.catch_up.line}</span></button></li>
      ))}</ul></div>
      <button type="button" className="btn qui" onClick={() => setBack(false)}>Got it</button>
    </section>
  );
}
