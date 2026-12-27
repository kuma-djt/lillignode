import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { crewFrom, firstCrew, folderKey, isFull, keepCrew, member, nameFrom, nextName, pathIn, projects, savedCrew, trouble } from "./home.js";
import { kindNamed, Node, Shape, SIGN, Drawn, SignIn, signedOut, stateOf } from "./signs.jsx";
import { useTeams } from "./useTeams.js";
import { Workshop, workshopOn } from "./Workshop.jsx";

const DOWN = <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M2.5 4 5 6.5 7.5 4" /></svg>;
const TITLE = "Make it yours.";
// What was typed and not started yet, kept while Home is closed.
const EMPTY = { words: "", place: null, crew: null, helps: false };
let kept = EMPTY;

const since = (at) => {
  const minutes = Math.round((Date.now() - at) / 60000);
  return minutes < 1 ? "just now" : minutes < 60 ? minutes + "m ago" : minutes < 1440 ? Math.round(minutes / 60) + "h ago" : Math.round(minutes / 1440) + "d ago";
};

// A button that opens a small sheet under it. A press elsewhere or Escape closes it.
function Drop({ label, name, className = "", open, set, children }) {
  const at = useRef(null), latest = useRef(set);
  latest.current = set;
  useEffect(() => {
    if (!open) return undefined;
    const out = (e) => { if (!at.current.contains(e.target)) latest.current(false); };
    document.addEventListener("pointerdown", out);
    const first = at.current.querySelector(".sheet input,.sheet button");
    if (first) { first.focus(); if (first.select) first.select(); }
    return () => document.removeEventListener("pointerdown", out);
  }, [open]);
  // Kept inside Home, whatever it stands under.
  useLayoutEffect(() => {
    const sheet = open && at.current.querySelector(".sheet");
    if (!sheet) return;
    const home = sheet.closest(".home").getBoundingClientRect();
    sheet.style.translate = ""; sheet.style.maxWidth = `min(420px, ${home.width - 24}px)`;
    const over = sheet.getBoundingClientRect().right - (home.right - 12);
    if (over > 0) sheet.style.translate = -over + "px";
  });
  return (
    <span className="drop-at" ref={at} onKeyDown={(e) => { if (e.key === "Escape" && open) { e.stopPropagation(); set(false); at.current.firstChild.focus(); } }}>
      <button type="button" className={"part " + className} aria-expanded={open} aria-label={name} onClick={() => set(!open)}>{label}</button>
      {open && <div className="sheet" role="group" aria-label={name}>{children}</div>}
    </span>
  );
}

// Where the work goes: a new folder, one there already, or a project Lillignode knows.
function Where({ place, list, teams, source, choose, done }) {
  const [typed, setTyped] = useState(place.how === "folder" ? place.folder : ""), [said, setSaid] = useState("");
  const browse = () => {
    setSaid("Choose the folder in the window that opened.");
    source.folder(teams.starting, typed || teams.projects_folder || "").then((heard) => {
      if (heard.folder) { choose({ how: "folder", folder: heard.folder }); done(); } else setSaid(heard.words || "");
    });
  };
  const use = () => { if (isFull(typed.trim())) { choose({ how: "folder", folder: typed.trim() }); done(); } else setSaid("Give the folder's full path."); };
  return (
    <>
      <label>A new folder
        <input value={place.how === "new" ? place.name : ""} placeholder="Its name" maxLength={64} spellCheck={false} onChange={(e) => choose({ how: "new", name: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); done(); } }} />
      </label>
      <label>A folder you have
        <span className="line-of"><input value={typed} placeholder="Its full path" spellCheck={false} onChange={(e) => setTyped(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); use(); } }} />
          <button type="button" className="btn sec" onClick={use}>Use it</button>{teams.browse && <button type="button" className="btn sec" onClick={browse}>Browse</button>}</span>
      </label>
      {said && <p className="quiet" role="status">{said}</p>}
      {list.length > 0 && <><p className="quiet">A project here</p><ul>{list.map((p) => <li key={p.key}><button type="button" className="pick" onClick={() => { choose({ how: "project", key: p.key }); done(); }}><b>{p.name}</b><span className="quiet">{p.folder}</span></button></li>)}</ul></>}
    </>
  );
}

// One agent to be started: its name, its model for this start, whether it leads, and a way out.
function Member({ one, lead, canLead, change, first, drop }) {
  const { names = [], shown = {} } = kindNamed(one.kind).model || {};
  return (
    <>
      <label>Name<input value={one.name} maxLength={32} spellCheck={false} onChange={(e) => change({ name: e.target.value })} /></label>
      {names.length > 0 && <label>Model, for this start<select value={one.model} onChange={(e) => change({ model: e.target.value })}><option value="">its default</option>{names.map((m) => <option key={m} value={m}>{shown[m] || m}</option>)}</select></label>}
      <div className="acts">{canLead && !lead && <button type="button" className="btn sec" onClick={first}>Make it the lead</button>}<button type="button" className="btn qui" onClick={drop}>Take it out</button></div>
    </>
  );
}

// Home: one box that says what to build, where, and who does it; under it the projects and the saved setups.
export const Home = memo(({ source, state, lost, open, started, back, setUp, byPhone }) => {
  const [teams, read] = useTeams(source);
  const [{ words, place: chosen, crew: picked, helps }, setForm] = useState(kept);
  const [sheet, setSheet] = useState(null), [check, setCheck] = useState(null), [own, setOwn] = useState(() => new Set());
  const [busy, setBusy] = useState(false), [said, setSaid] = useState(""), [saving, setSaving] = useState(null);
  const box = useRef(null), lever = useRef(null);
  const form = useCallback((part) => { kept = { ...kept, ...part }; setForm(kept); setSaid(""); }, []);
  const shut = useCallback(() => setSheet(null), []);
  const sheetOf = (id) => ({ open: sheet === id, set: (on) => setSheet(on ? id : null) });

  const list = useMemo(() => projects(state, teams), [state, teams]);
  const crew = useMemo(() => picked || (teams ? firstCrew(teams, state) : []), [picked, teams]); // names are given once
  const setCrew = (next) => form({ crew: next });

  // Until a place is chosen, the words say it: a folder named in full, or a new one named after them.
  const path = pathIn(words);
  const place = chosen || (path ? { how: "folder", folder: path } : { how: "new", name: words.trim() ? nameFrom(words) : "", auto: true });
  const at = place.how === "project" ? place.key : place.how === "folder" ? folderKey(place.folder) : check && check.for === place.name && check.exists ? folderKey(check.folder) : null;
  const project = list.find((p) => p.key === at) || null;
  const lead = project && project.agents.find((a) => a.lead && a.running), running = project && project.agents.find((a) => a.running);

  // What the name would make, asked as it is typed. A name from the words that is taken gives way to the next free one.
  const wanted = place.how === "new" ? place.name.trim() : "", token = teams && teams.starting;
  useEffect(() => {
    if (!wanted || !token) return undefined;
    let mine = true;
    const ask = async () => {
      let name = wanted, c = await source.project(token, name);
      for (let i = 0; mine && place.auto && c.exists && i < 20; i++) { name = nextName(name); c = await source.project(token, name); }
      if (mine) setCheck({ ...c, for: wanted, name });
    };
    const timer = setTimeout(ask, 150);
    return () => { mine = false; clearTimeout(timer); };
  }, [wanted, token, place.auto, source]);
  const checked = check && check.for === wanted ? check : null;

  useLayoutEffect(() => { const b = box.current; b.style.height = "0"; b.style.height = Math.min(200, Math.max(48, b.scrollHeight)) + "px"; }, [words]);
  useEffect(() => { box.current.focus(); }, []);

  const why = lost ? "Lillignode does not answer, so nothing can be started." : teams === undefined ? "Reading what is on this computer." : !teams ? "Lillignode's projects and programs could not be read just now."
    : trouble(crew, teams, state, own) || (place.how === "new" && !project && (!wanted ? "Say what you are building, or choose where." : !checked ? "Checking the name." : checked.exists ? "There is a folder of that name already. Choose another name, or use that folder." : checked.problem || (checked.outcome === "refused" ? checked.words : ""))) || "";
  // Asked for by what was typed: until then nothing is wrong, and nothing is said.
  const quiet = !words.trim() && !chosen && teams && teams.starting && crew.length && !crew.some((m) => signedOut(teams.agents.find((k) => k.name === m.kind)));
  const signs = teams ? [...new Set(crew.map((m) => m.kind))].map((kind) => teams.agents.find((k) => k.name === kind)).filter((k) => signedOut(k) && !own.has(k.name)) : [];

  // Asks for a start and waits for the first new agent, which App shows. Answers with why none came, or "".
  const go = async (what, draft, first) => {
    if (lever.current) await lever.current();
    const before = new Set(state.agents.map((a) => a.key)), answer = await source.start(token, what);
    if (answer.outcome !== "sent") return answer.words;
    return (await started(before, draft, first)) ? "" : answer.words + " No new agent has shown up yet. Look in Lillignode's window.";
  };
  // Saves a setup, changes one or removes it, and reads them again, unless there is `more` to do to it first.
  const setup = async (what, beside, more) => {
    const heard = await source.start(token, { setup: what, ...(beside && { beside }) });
    if (!more) await read();
    return heard;
  };
  const start = async () => {
    if (why || busy) return;
    setBusy(true); setSaid(""); shut();
    const members = crew.map((m) => ({ kind: m.kind, name: m.name.trim(), model: m.model })), first = words.trim();
    const what = project ? (running ? { beside: (helps && lead ? lead : running).key, helper: !!(helps && lead) } : { folder: project.folder, join: true })
      : { ...(place.how === "folder" ? { folder: place.folder, create: false } : { project: checked.name }), ...(first && state.typing ? { first_message: first } : {}) };
    const failed = await go({ ...what, members }, project ? first : "", what.first_message);
    if (!failed) { if (!project) keepCrew(crew); kept = EMPTY; }
    setBusy(false); setSaid(failed);
  };

  const folder = place.how === "folder" ? place.folder : checked ? checked.folder : "";
  const put = (one) => (part) => setCrew(crew.map((m) => (m === one ? { ...m, ...part } : m)));
  const leads = !project && crew.length > 1;
  return (
    <div className="home">
      {workshopOn() && <Workshop source={source} agents={state.agents} lever={lever} />}
      <div className="mid">
        <h1>{TITLE}</h1>
        <form className="maker" onSubmit={(e) => { e.preventDefault(); start(); }}>
          <textarea ref={box} value={words} rows={2} aria-label="What are you building?" placeholder="What are you building?" onChange={(e) => form({ words: e.target.value })}
            onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); if (!e.repeat) start(); } }} />
          <div className="parts">
            {teams && <Drop {...sheetOf("where")} className="where-to" name="Where the work goes" label={<><span className="quiet">{project ? "Adds to" : place.how === "folder" ? "Works in" : "Makes"}</span><b title={folder || undefined}>{project ? project.name : folder || wanted || "a new folder"}</b>{DOWN}</>}>
              <Where place={place} list={list} teams={teams} source={source} choose={(p) => form({ place: p })} done={shut} />
            </Drop>}
            {crew.map((one, i) => (
              <Drop key={one.id} {...sheetOf(one.id)} name={one.name + ", " + one.kind + (leads && i === 0 ? ", the lead" : "")} label={<><Shape kind={one.kind} lead={leads && i === 0} /><b>{one.name}</b>{one.model && <span className="quiet">{(kindNamed(one.kind).model.shown || {})[one.model] || one.model}</span>}</>}>
                <Member one={one} lead={i === 0} canLead={leads} change={put(one)} first={() => { setCrew([one, ...crew.filter((m) => m !== one)]); shut(); }} drop={() => { setCrew(crew.filter((m) => m !== one)); shut(); }} />
              </Drop>
            ))}
            {teams && <Drop {...sheetOf("add")} className="quiet" name="Add an agent" label="+ Agent">
              <ul>{teams.agents.map((k) => <li key={k.name}><button type="button" className="pick" onClick={() => { shut(); if (k.found) setCrew([...crew, member(k.name, crew, state)]); else setUp(k.name); }}><Shape kind={k.name} /><b>{k.name}</b><span className="quiet">{k.found ? "" : "Set up"}</span></button></li>)}</ul>
            </Drop>}
            <button type="submit" className="btn pri" disabled={!!why || busy}>{busy ? "Starting" : project ? "Add to " + project.name : crew.length > 1 ? "Start " + crew.length + " agents" : "Start"}</button>
          </div>
          {lead && <label className="tick"><input type="checkbox" checked={helps} onChange={(e) => form({ helps: e.target.checked })} />Helps {lead.name}: it sits under {lead.name}, and its finished work goes there</label>}
        </form>
        <p className="note" role="status">{said || (quiet ? "Enter starts it. Your agents run on this computer, signed in as you." : why || (project ? "Your words wait in its message box until you press Send." : !state.typing && words.trim() ? "This page may not type to agents, so your words only name the folder." : "Enter starts it" + (words.trim() ? ", and sends your words to " + crew[0].name : "") + "." + (teams.trust_new_folders && place.how === "new" && crew.some((m) => m.kind === "Claude Code") ? " Claude Code is told to trust the new folder." : "")))}</p>
        {signs.map((k) => <SignIn key={k.name} kind={k} teams={teams} read={read} own={() => setOwn((was) => new Set([...was, k.name]))} />)}
        {teams && teams.starting && <Folder teams={teams} source={source} read={read} />}
        {list.length > 0 && <section aria-label="Projects"><h2>Projects</h2><div className="tiles">{list.map((p) => <Tile key={p.key} p={p} open={open} add={() => { form({ place: { how: "project", key: p.key } }); box.current.focus(); }} can={!!token} save={() => setSaving(p.key)} />)}</div>
          {saving && list.some((p) => p.key === saving) && <Save key={saving} project={list.find((p) => p.key === saving)} act={setup} close={() => setSaving(null)} />}</section>}
        {teams && teams.teams.length > 0 && <section aria-label="Saved setups"><h2>Saved setups</h2>{teams.teams.map((t) => <Saved key={t.name} team={t} token={token} state={state} go={go} act={setup} use={() => { setCrew(crewFrom(t, state)); box.current.focus(); }} />)}</section>}
        {teams && teams.problem && <p className="note">{teams.problem}</p>}
        {byPhone && <button type="button" className="btn sec" onClick={byPhone}>{state.phone.on ? "Phone access is on" : "Use Lillignode from your phone"}</button>}
        {back && <button type="button" className="btn qui" onClick={back}>Back to your agents</button>}
      </div>
    </div>
  );
});

// Where new projects are made. Changing it moves nothing that is there.
function Folder({ teams, source, read }) {
  const [typed, setTyped] = useState(null), [said, setSaid] = useState("");
  const save = async () => {
    const heard = await source.start(teams.starting, { projects_folder: typed.trim() });
    if (heard.outcome !== "sent") return setSaid(heard.words);
    await read();
    setTyped(null);
    return setSaid("Projects you already have stay where they are.");
  };
  const unsaid = teams.projects && teams.projects.chosen === false;
  return (
    <div className="lives">
      {typed === null
        ? <><span className="quiet">{unsaid ? "New projects will go in" : "New projects go in"}</span><span title={teams.projects_folder}>{teams.projects_folder || "no folder yet"}</span><button type="button" className="btn qui" onClick={() => { setTyped(teams.projects_folder || ""); setSaid(""); }}>Change</button></>
        : <><input autoFocus value={typed} aria-label="Where new projects go, in full" spellCheck={false} onChange={(e) => setTyped(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") save(); if (e.key === "Escape") { e.stopPropagation(); setTyped(null); } }} /><button type="button" className="btn sec" onClick={save}>Save</button><button type="button" className="btn qui" onClick={() => setTyped(null)}>Cancel</button></>}
      {(said || (teams.projects && teams.projects.problem)) && <p className="quiet" role="status">{said || teams.projects.problem}</p>}
    </div>
  );
}

const Tile = ({ p, open, add, can, save }) => (
  <article className="tile">
    <button type="button" className="into" title={p.folder} aria-label={"Open " + p.name + (p.need ? ", " + p.need + " waiting for you" : "")} disabled={!p.agents.length} onClick={() => open(p.lead || p.agents[0])}>
      <span className="top-line"><b>{p.name}</b>{p.need > 0 ? <span className="needs"><Drawn className="sign" svg={SIGN.need} />{p.need} {p.need === 1 ? "needs you" : "need you"}</span> : <span className="quiet">{p.busy ? "working" : p.used ? since(p.used) : ""}</span>}</span>
      <span className="quiet path">{p.folder}</span>
      <span className="nodes">{p.agents.length ? p.agents.slice(0, 8).map((a) => <Node key={a.key} state={stateOf(a)} shape={kindNamed(a.kind_name).shape} small lead={a.lead} />) : <span className="quiet">No agents open</span>}</span>
    </button>
    {can && p.agents.some((a) => a.running) && <button type="button" className="btn qui tool" aria-label={"Save " + p.name + "'s agents as a setup"} title="Save its agents as a setup, to start them again" onClick={save}><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" aria-hidden="true"><path d="M4 2.5h8v11L8 10.5l-4 3z" /></svg></button>}
    {can && <button type="button" className="btn qui tool" aria-label={"Add an agent to " + p.name} title={"Add an agent to " + p.name} onClick={add}><svg width="16" height="16" viewBox="0 0 16 16" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M8 3v10M3 8h10" /></svg></button>}
  </article>
);

// A setup's name, who is in it, which of them leads, and whether its first message is sent again.
function Crew({ first, names, done, close, word, children }) {
  const [form, setForm] = useState(first), [said, setSaid] = useState(""), [busy, setBusy] = useState(false);
  const put = (part) => setForm({ ...form, ...part });
  const save = async () => { setBusy(true); const heard = await done({ ...form, name: form.name.trim() }); if (heard.outcome === "sent") close(); else { setBusy(false); setSaid(heard.words); } };
  return (
    <form className="as-saved" onSubmit={(e) => { e.preventDefault(); save(); }}>
      <label>Its name<input autoFocus value={form.name} maxLength={60} spellCheck={false} onChange={(e) => put({ name: e.target.value })} /></label>
      <ul>{names.map((n) => { const on = form.keep.includes(n); return (
        <li key={n}><label className="tick"><input type="checkbox" checked={on} onChange={() => put({ keep: on ? form.keep.filter((k) => k !== n) : [...form.keep, n], lead: on && form.lead === n ? "" : form.lead })} />{n}</label>
          {on && (form.lead === n ? <span className="quiet">leads</span> : <button type="button" className="btn qui" onClick={() => put({ lead: n })}>Make it the lead</button>)}</li>); })}</ul>
      {first.first_message !== undefined && <label className="tick"><input type="checkbox" checked={form.first_message} onChange={(e) => put({ first_message: e.target.checked })} />Send its first message again when it starts</label>}
      {said && <p role="status">{said}</p>}
      <div className="acts"><button type="submit" className="btn pri" disabled={busy || !form.name.trim() || !form.keep.length}>{word}</button>{children}<button type="button" className="btn qui" onClick={close}>Cancel</button></div>
    </form>
  );
}

// The agents running in a project, saved as a setup: all of them first, then those left out are taken out.
function Save({ project, act, close }) {
  const running = project.agents.filter((a) => a.running), names = running.map((a) => a.name), lead = running.find((a) => a.lead);
  const first = { name: project.name + " crew", keep: names, lead: lead ? lead.name : "" };
  const done = async ({ name, keep, lead: leads }) => {
    const whole = keep.length === names.length && leads === first.lead;
    const heard = await act({ action: "save", name }, running[0].key, !whole);
    if (heard.outcome !== "sent" || whole) return heard;
    return act({ action: "update", name, new_name: name, keep, lead: leads, first_message: false });
  };
  return <section className="saved" aria-label={"Save " + project.name + "'s agents"}><Crew first={first} names={names} done={done} close={close} word="Save this setup" /></section>;
}

// A saved setup starts as it was saved, options and folders too, or lends its agents to a new project.
function Saved({ team, token, state, go, act, use }) {
  const [open, setOpen] = useState(null), [said, setSaid] = useState(""), [busy, setBusy] = useState(false);
  const [sure, setSure] = useState(false), names = team.agents.map((a) => a.label.replace(/ \([^)]*\)$/, ""));
  const crew = savedCrew(team), folders = [...new Set(team.agents.map((a) => a.folder_path))];
  const there = state.agents.some((a) => a.running && folders.some((f) => folderKey(f) === folderKey(a.folder_path)));
  const start = async () => { setBusy(true); setSaid(await go({ name: team.name, shown: team.shown, ...(there ? { join: true } : {}) })); setBusy(false); };
  return (
    <article className="saved">
      <div className="top-line">
        <span className="kinds">{crew.map((m, i) => <Shape key={m.name} kind={m.kind} lead={i === 0 && m.name === team.lead} />)}</span>
        <b>{team.name}</b><span className="quiet who-is">{crew.map((m) => m.name).join(", ")}</span>
        <button type="button" className="btn sec" onClick={use}>Use its agents</button>
        <button type="button" className="btn qui" aria-expanded={open === "start"} onClick={() => { setOpen(open === "start" ? null : "start"); setSaid(""); }}>Start as saved</button>
        {token && <button type="button" className="btn qui" aria-expanded={open === "change"} aria-label={"Change " + team.name} onClick={() => { setOpen(open === "change" ? null : "change"); setSaid(""); }}>Change</button>}
      </div>
      {open === "change" && <Crew first={{ name: team.name, keep: names, lead: team.lead || "", first_message: !!team.first_message }} names={names} close={() => setOpen(null)} word="Save the change"
        done={(f) => act({ action: "update", name: team.name, new_name: f.name, keep: f.keep, lead: f.lead, first_message: f.first_message })}>
        <button type="button" className="btn qui" onClick={() => (sure ? act({ action: "remove", name: team.name }) : setSure(true))}>{sure ? "Yes, remove it" : "Remove this setup"}</button></Crew>}
      {open === "start" && <div className="as-saved">
        <p className="quiet">Each starts in its folder with these words, on its own sign-in:</p>
        <ul>{team.agents.map((a) => <li key={a.label}><b>{a.label}</b><code>{a.runs}</code><span className="quiet">{a.folder_path}</span></li>)}</ul>
        {said && <p role="status">{said}</p>}
        <div className="acts"><button type="button" className="btn pri" disabled={!token || busy} onClick={start}>{there ? "Add them to the agents there" : crew.length > 1 ? "Start " + crew.length + " agents" : "Start"}</button><button type="button" className="btn qui" onClick={() => setOpen(null)}>Not now</button></div>
      </div>}
    </article>
  );
}
