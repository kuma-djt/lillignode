import { useEffect, useId, useRef, useState } from "react";
import { member } from "./home.js";
import { Drawn, isHelper, kindNamed, PROG, Shape, signedOut } from "./signs.jsx";

// A thumb's buttons make it taller; .sheet.adder in page.css has the same two heights.
const WIDE = 320, HIGH = matchMedia("(pointer:coarse)").matches ? 560 : 480, NONE = [], MOST_WORDS = 4000;
// What a helper can start from: its name, and instructions the user can change. The agent it helps is told how they
// begin, so they open with when to ask it.
const STARTS = [
  ["Advisor", "Ask before a big change, when two fixes have failed, and before saying it is done. Read what you are given and what it touches, then say what you would do and the biggest risk, in a few sentences. Change no files."],
  ["Research", "Ask for facts to work from. Look them up, answer in a few lines, and say where you found each one. Change no files."],
  ["Small tasks", "Ask for small, clear jobs. Do exactly what is asked, check it, and say what you changed."],
];

// A plus beside a project's name: it opens the programs that are here, and one press starts one in that project.
// `newBot` opens the steps for a bot, where one can join. With a `word` it is a button that says it. Of the project's `agents`, any that runs and is no helper itself can be
// given a helper instead. Beside an agent the plus is that agent's (`of`), and starts on a helper for it.
// `add(token, kind, helper)` starts it, a `helper` being {of, name, model, instructions}, and answers with why it did
// not, or "". One that is not signed in opens in Set up. With `begin`, {name, words}, it has no button: it is open from
// the start, on a helper with those, and `ended` hears whether one was added.
export function Adder({ project, agents = NONE, of = null, add, source, setUp, newBot, word, begin = null, ended }) {
  const id = useId(), sheet = useRef(null), [open, setOpen] = useState(false), [place, setPlace] = useState({});
  const [teams, setTeams] = useState(undefined), [busy, setBusy] = useState(""), [said, setSaid] = useState("");
  const parents = agents.filter((a) => a.running && !isHelper(a, agents)), [helping, setHelping] = useState(!!of), [chosen, setChosen] = useState(null);
  const [form, setForm] = useState({ start: begin ? begin.name : "", words: begin ? begin.words : "", kind: "", model: "" }), change = (part) => { setForm({ ...form, ...part }); setSaid(""); };
  // One that has stopped since it was chosen gives way to the lead, or the first there is.
  const parent = of || parents.find((a) => a.key === chosen) || parents.find((a) => a.lead) || parents[0], helps = !!(helping && parent);
  useEffect(() => {
    if (!open) return undefined;
    let mine = true;
    setSaid("");
    source.teams().then((t) => { if (mine) setTeams(t); });
    return () => { mine = false; };
  }, [open, source]);
  useEffect(() => { if (open && teams) sheet.current.querySelector(".pick,.starts button")?.focus(); }, [open, teams]);
  useEffect(() => { if (begin) sheet.current.showPopover(); }, [begin]);
  const beside = (e) => {
    if (e.newState !== "open") return;
    const r = (word && !begin ? e.currentTarget.previousSibling : e.currentTarget.parentElement).getBoundingClientRect();
    setPlace({ left: Math.max(8, Math.min(r.left, innerWidth - WIDE - 8)), top: Math.max(8, Math.min(r.bottom + 6, innerHeight - HIGH)) });
  };
  const start = async (k, helper) => {
    if (signedOut(k)) return away(k.name);
    setBusy(k.name); setSaid("");
    const why = await add(teams.starting, k.name, helper);
    setBusy("");
    if (why) return setSaid(why);
    if (begin) return ended(true);
    setForm({ start: "", words: "", kind: "", model: "" });
    return sheet.current?.hidePopover();
  };
  const name = of ? "Add a helper to " + of.name : "Add an agent to " + project, here = teams ? teams.agents.filter((k) => k.found) : [];
  const away = (kind) => { sheet.current.hidePopover(); setUp(kind); };
  // A helper runs the same program as the agent it helps, until another is chosen.
  const kind = here.find((k) => k.name === form.kind) || here.find((k) => parent && k.name === parent.kind_name) || here[0];
  const { names: models = [], shown = {} } = (kind && kindNamed(kind.name).model) || {};
  return (
    <>
      {!begin && <button type="button" className={word ? "btn sec" : "plus"} popoverTarget={id} aria-expanded={open} aria-label={name} title={name}>{word || <svg width="16" height="16" viewBox="0 0 16 16" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M8 3.500v9M3.500 8h9" /></svg>}</button>}
      <div ref={sheet} id={id} popover="auto" className="sheet adder" role="group" aria-label={name} style={place} onBeforeToggle={beside} onToggle={(e) => { setOpen(e.newState === "open"); if (begin && e.newState === "closed" && !busy) ended(false); }} onKeyDown={(e) => { if (e.key === "Escape") e.stopPropagation(); }}>
        {open && <>
          <b>Add to {of ? of.name : project}</b>
          {parent && !of && <fieldset className="either" aria-label="Agent or helper">
            <label><input type="radio" name={id} checked={!helps} onChange={() => setHelping(false)} /><b>Agent</b><span className="quiet">Works for you</span></label>
            <label><input type="radio" name={id} checked={helps} onChange={() => setHelping(true)} /><b>Helper</b><span className="quiet">Works for {parents.length > 1 ? "one agent" : parent.name}</span></label>
          </fieldset>}
          {of && <p className="quiet">A helper: it works for {of.name}, not for you.</p>}
          {teams === null ? <p role="status">Lillignode did not answer. Close this and try again.</p> : teams && !teams.starting ? <p>This page may not start agents: "page_can_start" is off in Lillignode's settings.</p>
            : helps ? <>
              {!of && parents.length > 1 && <label>Helps<select value={parent.key} onChange={(e) => setChosen(Number(e.target.value))}>{parents.map((a) => <option key={a.key} value={a.key}>{a.name}</option>)}</select></label>}
              <div className="starts" role="group" aria-label="Start from">{STARTS.map(([called, words]) => <button key={called} type="button" className="btn sec" aria-pressed={form.start === called} onClick={() => change({ start: called, words })}>{called}</button>)}</div>
              <label>Instructions<textarea rows={4} maxLength={MOST_WORDS} value={form.words} placeholder={"What it does for " + parent.name + ", and when to ask it"} onChange={(e) => change({ words: e.target.value })} /></label>
              {kind && <div className="pair">
                <label>Runs<select value={kind.name} onChange={(e) => change({ kind: e.target.value, model: "" })}>{here.map((k) => <option key={k.name}>{k.name}</option>)}</select></label>
                {models.length > 0 && <label>Model<select value={form.model} onChange={(e) => change({ model: e.target.value })}><option value="">its default</option>{models.map((m) => <option key={m} value={m}>{shown[m] || m}</option>)}</select></label>}
              </div>}
              {kind ? <button type="button" className="btn pri" disabled={!!busy} onClick={() => start(kind, { of: parent.key, name: (form.start || "helper").toLowerCase().replace(" ", "-"), model: form.model, instructions: form.words.trim() })}>{busy ? "Starting" : signedOut(kind) ? "Sign in to " + kind.name : "Add helper"}</button>
                : teams && <button type="button" className="btn sec" onClick={() => away()}>Set up an agent</button>}
            </> : <ul>{here.map((k) => <li key={k.name}><button type="button" className="pick" disabled={!!busy} onClick={() => start(k)}><Shape kind={k.name} /><b>{k.name}</b><span className="quiet">{busy === k.name ? "Starting" : signedOut(k) ? "Sign in" : ""}</span></button></li>)}
              {newBot && <li><button type="button" className="pick" onClick={() => { sheet.current.hidePopover(); newBot(); }}><Drawn className="shape" svg={PROG.spark} /><b>A bot you have</b><span className="quiet">Grok Bot, Duet</span></button></li>}
              <li><button type="button" className="pick quiet" onClick={() => away((teams?.agents.find((k) => !k.found) || {}).name)}>Set up another</button></li></ul>}
          {said && <p role="alert">{said}</p>}
        </>}
      </div>
    </>
  );
}
