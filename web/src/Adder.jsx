import { useEffect, useId, useRef, useState } from "react";
import { Shape, signedOut } from "./signs.jsx";

const WIDE = 260, HIGH = 400;

// A plus beside a project's name: it opens the programs that are here, and one press starts one in that project.
// With a `word` it is a button that says it.
// `add(token, kind)` starts it and answers with why it did not, or "". One that is not signed in opens in Set up.
export function Adder({ project, add, source, setUp, word }) {
  const id = useId(), sheet = useRef(null), [open, setOpen] = useState(false), [place, setPlace] = useState({});
  const [teams, setTeams] = useState(undefined), [busy, setBusy] = useState(""), [said, setSaid] = useState("");
  useEffect(() => {
    if (!open) return undefined;
    let mine = true;
    setSaid("");
    source.teams().then((t) => { if (mine) setTeams(t); });
    return () => { mine = false; };
  }, [open, source]);
  useEffect(() => { if (open && teams) sheet.current.querySelector(".pick")?.focus(); }, [open, teams]);
  const beside = (e) => {
    if (e.newState !== "open") return;
    const r = (word ? e.currentTarget.previousSibling : e.currentTarget.parentElement).getBoundingClientRect();
    setPlace({ left: Math.max(8, Math.min(r.left, innerWidth - WIDE - 8)), top: Math.max(8, Math.min(r.bottom + 6, innerHeight - HIGH)) });
  };
  const pick = async (k) => {
    if (signedOut(k)) return away(k.name);
    setBusy(k.name); setSaid("");
    const why = await add(teams.starting, k.name);
    setBusy("");
    if (why) return setSaid(why);
    return sheet.current?.hidePopover();
  };
  const name = "Add an agent to " + project, here = teams ? teams.agents.filter((k) => k.found) : [];
  const away = (kind) => { sheet.current.hidePopover(); setUp(kind); };
  return (
    <>
      <button type="button" className={word ? "btn sec" : "plus"} popoverTarget={id} aria-expanded={open} aria-label={name} title={name}>{word || <svg width="16" height="16" viewBox="0 0 16 16" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M8 3.500v9M3.500 8h9" /></svg>}</button>
      <div ref={sheet} id={id} popover="auto" className="sheet adder" role="group" aria-label={name} style={place} onBeforeToggle={beside} onToggle={(e) => setOpen(e.newState === "open")} onKeyDown={(e) => { if (e.key === "Escape") e.stopPropagation(); }}>
        {open && <>
          <b>Add to {project}</b>
          {teams === null ? <p role="status">Lillignode did not answer. Close this and try again.</p> : teams && !teams.starting ? <p>This page may not start agents: "page_can_start" is off in Lillignode's settings.</p>
            : <ul>{here.map((k) => <li key={k.name}><button type="button" className="pick" disabled={!!busy} onClick={() => pick(k)}><Shape kind={k.name} /><b>{k.name}</b><span className="quiet">{busy === k.name ? "Starting" : signedOut(k) ? "Sign in" : ""}</span></button></li>)}
              <li><button type="button" className="pick quiet" onClick={() => away((teams?.agents.find((k) => !k.found) || {}).name)}>Set up another</button></li></ul>}
          {said && <p role="alert">{said}</p>}
        </>}
      </div>
    </>
  );
}
