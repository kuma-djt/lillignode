import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Adder } from "./Adder.jsx";
import { shapeOf, signOf } from "./bots.js";
import { Save } from "./Crew.jsx";
import { Tool } from "./Pane.jsx";
import { ON_A_PHONE } from "./Phone.jsx";
import { Node, progOf, stateOf, WORD } from "./signs.jsx";

const MOST_BYTES = 10 * 1024 * 1024, MOST_WORDS = 4000, MOST_GOAL = 600;
// How thorough a project's jobs are done, as the choice says it.
const CARE = [["light", "Light: lighter models, a second look only if you ask"], ["normal", "Normal: a second look at big jobs"], ["thorough", "Thorough: the strongest models, a second look at every job"]];
// A goal and instructions typed and not saved, by project, kept while its page is closed.
const unsaved = new Map();
const hasFiles = (e) => [...e.dataTransfer.types].includes("Files");

// A box as high as its words, so that none are out of sight. The page is kept from moving while it is measured.
function Words({ value, ...rest }) {
  const box = useRef(null);
  const fit = () => { const b = box.current, page = b.closest(".home"), at = page.scrollTop; b.style.height = "0"; b.style.height = b.scrollHeight + "px"; page.scrollTop = at; };
  useLayoutEffect(fit, [value]);
  useEffect(() => { addEventListener("resize", fit); return () => removeEventListener("resize", fit); }, []);
  return <textarea ref={box} value={value} {...rest} />;
}

// One project: its name, its goal, its agents, what each of them is told first, and the files in its folder. The goal
// is told to them only where agents may talk to each other (`talk`), so without that it is not shown.
export const Project = memo(({ path, agents, bots, openBot, newBot, talk, source, lost, open, add, setUp, named, close }) => {
  const [now, setNow] = useState(null), [name, setName] = useState(""), [typed, setTyped] = useState(unsaved.get(path) || null);
  const [saving, setSaving] = useState(false), [said, setSaid] = useState("");
  const folder = agents.length ? agents[0].folder_shown : path, plain = folder.split(/[\\/]/).filter(Boolean).pop() || folder;
  const read = useCallback(() => source.projectPage(path).then((got) => { setNow(got); return got; }), [source, path]);
  useEffect(() => {
    read().then((got) => { setName(got.name || plain); });
  }, [read]);
  const can = !!now && !now.problem && !lost, was = { goal: (now && now.goal) || "", words: (now && now.instructions) || "" }, { goal, words } = typed || was, title = (now && now.name) || plain;
  const write = (part) => {
    const next = { goal, words, ...part }, same = next.goal === was.goal && next.words === was.words;
    if (same) unsaved.delete(path); else unsaved.set(path, next);
    setTyped(same ? null : next); setSaid("");
  };
  // A save writes the name and the instructions both, so each waits for the one before it and starts from what that left.
  const last = useRef(null);
  const keep = (part) => (last.current = Promise.resolve(last.current).then(async () => {
    const kept = await source.projectPage(path);
    if (kept.problem) return { outcome: "refused", words: kept.problem };
    const next = { name: kept.name || "", words: kept.instructions || "", ...part }, heard = await source.describe(path, next.name, next.words, next.goal);
    if (heard.outcome === "sent") { await read(); named(); }
    return heard;
  }));
  const rename = async () => {
    const wanted = name.trim();
    if (!wanted || wanted === title) return setName(title);
    const heard = await keep({ name: wanted === plain ? "" : wanted });
    return setSaid(heard.outcome === "sent" ? "" : heard.words);
  };
  const tell = async () => { const heard = await keep({ words, ...(goal !== was.goal && { goal }) }); if (heard.outcome === "sent") { unsaved.delete(path); setTyped(null); } setSaid(heard.words); };
  const setup = (what, beside) => source.teams().then((t) => (t && t.starting ? source.start(t.starting, { setup: what, ...(beside && { beside }) }) : { outcome: "refused", words: "This page may not save setups just now." }));
  return (
    <div className="home whole project">
      <div className="mid">
        <header className="top-line">
          <h1><input className="title" value={name} data-saved={title} maxLength={64} spellCheck={false} disabled={!can} aria-label="Project name" onChange={(e) => setName(e.target.value)} onBlur={rename} onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} /></h1>
          <button type="button" className="btn qui" onClick={close}>Done</button>
        </header>
        <p className="path quiet">{folder}</p>
        {lost && <p className="note">Lillignode does not answer, so nothing here can be changed.</p>}
        {now && now.problem && <p className="note" role="status">{now.problem}</p>}
        <section aria-label="Agents">
          <h2>Agents</h2>
          <ul>{agents.map((a) => <li key={a.key}><button type="button" className="pick" onClick={() => open(a)}><Node state={stateOf(a)} shape={progOf(a)} small lead={a.lead} /><b>{a.name}</b><span className={"doing " + stateOf(a)}>{WORD[stateOf(a)]}</span></button></li>)}
            {bots.map((b) => <li key={b.id} className={b.under ? "under" : ""}><button type="button" className="pick" onClick={() => openBot(b.id)}><Node state={signOf(b)} shape={shapeOf(b.kind)} small /><b>{b.name}</b><span className={"doing " + signOf(b)}>{b.words}</span></button></li>)}</ul>
          <div className="acts"><Adder project={title} agents={agents} add={(...what) => add(path, ...what)} source={source} setUp={setUp} word="+ Agent" />
            {newBot && agents.length > 0 && <button type="button" className="btn sec" onClick={newBot}>+ Bot</button>}
            {agents.some((a) => a.running) && !saving && <button type="button" className="btn qui" title="To start the same agents again later" onClick={() => setSaving(true)}>Save as a setup</button>}</div>
          {now && now.team_sizes && agents.length > 0 && <label className="team">The lead may start agents
            <select value={now.team_size || ""} disabled={!can} onChange={(e) => source.team(path, Number(e.target.value) || null).then((heard) => { setSaid(heard.outcome === "sent" ? "" : heard.words); return read(); })}>
              <option value="">Ask me each time</option>{now.team_sizes.map((n) => <option key={n} value={n}>Until {n} are running</option>)}
            </select></label>}
          {saving && <Save project={{ name: title, agents }} act={setup} close={() => setSaving(false)} />}
        </section>
        <section>
          {talk && <><h2>Goal</h2>
            <Words value={goal} data-saved={was.goal} maxLength={MOST_GOAL} disabled={!can} aria-label="Goal" placeholder="What this project is for. Left empty, your next message says it" onChange={(e) => write({ goal: e.target.value })} /></>}
          {talk && now && now.care && <label className="team">How thorough
            <select value={now.care} disabled={!can} onChange={(e) => source.care(path, e.target.value).then((heard) => { setSaid(heard.outcome === "sent" ? "" : heard.words); return read(); })}>
              {CARE.map(([care, says]) => <option key={care} value={care}>{says}</option>)}
            </select></label>}
          <h2>Instructions</h2>
          <Words value={words} data-saved={was.words} maxLength={MOST_WORDS} disabled={!can} aria-label="Instructions" placeholder="What every agent here should know" onChange={(e) => write({ words: e.target.value })} />
          <div className="acts">{typed && can && <button type="button" className="btn pri" onClick={tell}>Save</button>}<span className="quiet" role="status">{said || (talk ? "New agents start with this. Those here get it with their next message." : "Each agent gets this at the start of a new conversation.")}</span></div>
        </section>
        {now && (now.rules || []).length > 0 && <Rules path={path} now={now} read={read} source={source} can={can} />}
        {now && (now.notes || []).length + (now.notes_problem ? 1 : 0) > 0 && <Notes path={path} now={now} read={read} source={source} can={can} />}
        {now && !now.problem && <Files path={path} now={now} read={read} source={source} can={can} />}
      </div>
    </div>
  );
});

const PEN = "M11 2.500l2.500 2.500L6 12.500l-3 .5.5-3z", BIN = "M3 4.500h10M6.500 4.500v-2h3v2M4.500 4.500l.5 9h6l.5-9";
const day = (at) => new Date(at).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
// The answers the user kept: each question, its answer, and where agents went by it.
function Rules({ path, now, read, source, can }) {
  const [said, setSaid] = useState("");
  const remove = async (rule) => { const heard = await source.dropRule(path, rule); setSaid(heard.outcome === "sent" ? "" : heard.words); await read(); };
  return (
    <section aria-label="Rules">
      <h2>Rules</h2>
      <p className="quiet">Questions you answered once for every agent here. What spends, sends, publishes or deletes still asks you.</p>
      <ul className="notes">{now.rules.map((r) => (
        <li key={r.rule}><div><p>{r.question} <b>{r.answer}</b></p>{r.about && <p className="quiet">{r.about}</p>}
          {r.used ? <details className="quiet"><summary>Used {r.used === 1 ? "once" : r.used + " times"}</summary>{r.uses.map((u) => <p key={u.at + u.by}>{[u.by.replace(/ \(.*\)$/, ""), u.on, day(u.at)].filter(Boolean).join(", ")}</p>)}</details>
            : !r.idle && <p className="quiet">Not used yet</p>}{r.idle && <p className="quiet">Not used for a month. You may not need it.</p>}</div>
          {can && (r.idle ? <button type="button" className="btn sec" onClick={() => remove(r.rule)}>Remove it</button> : <span className="tools"><Tool label="Remove this rule" d={BIN} onClick={() => remove(r.rule)} /></span>)}
        </li>))}</ul>
      {said && <p role="alert">{said}</p>}
    </section>
  );
}
// What agents left for whoever works here next, each with who wrote it. The user can change or remove any.
function Notes({ path, now, read, source, can }) {
  const [edit, setEdit] = useState(null), [said, setSaid] = useState("");
  const keep = async (was, words) => {
    const heard = await source.note(path, was, words);
    if (heard.outcome === "sent") { setEdit(null); setSaid(""); await read(); } else setSaid(heard.words);
  };
  return (
    <section aria-label="Notes">
      <h2>Notes</h2>
      <ul className="notes">{now.notes.map((n) => (
        <li key={n.words}>
          {edit && edit.was === n.words
            ? <form onSubmit={(e) => { e.preventDefault(); if (edit.words.trim()) keep(n.words, edit.words); }}>
                <Words value={edit.words} maxLength={300} autoFocus aria-label="Note" onChange={(e) => setEdit({ ...edit, words: e.target.value.replace(/\n/g, " ") })} onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); setEdit(null); } }} />
                <div className="acts"><button type="submit" className="btn pri" disabled={!edit.words.trim()}>Save</button><button type="button" className="btn qui" onClick={() => setEdit(null)}>Cancel</button></div>
              </form>
            : <><div><p>{n.words}</p><p className="quiet">{[n.from === "you" ? "You" : (n.from || "").replace(/ \(.*\)$/, "") || "Written in the file", n.job && "job " + n.job, n.at && new Date(n.at.replace(" UTC", "Z").replace(" ", "T")).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })].filter(Boolean).join(", ")}</p></div>
                {can && <span className="tools"><Tool label="Change this note" d={PEN} onClick={() => setEdit({ was: n.words, words: n.words })} /><Tool label="Remove this note" d={BIN} onClick={() => keep(n.words, "")} /></span>}</>}
        </li>))}</ul>
      {(said || now.notes_problem) && <p role="alert">{said || now.notes_problem}</p>}
    </section>
  );
}

const SHEET = <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.25" strokeLinejoin="round" aria-hidden="true"><path d="M4 1.750h5L12.500 5.250v9H4zM9 1.750v3.500h3.500" /></svg>;
const FOLDER = <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.25" strokeLinejoin="round" aria-hidden="true"><path d="M1.750 13V3.500h4.500l1.500 2h6.500V13z" /></svg>;

// The files in the project's folder. One let go here, or chosen, is copied in; none there is written over.
function Files({ path, now, read, source, can }) {
  const [over, setOver] = useState(false), [busy, setBusy] = useState(""), [came, setCame] = useState({ added: [], not: [] });
  const pick = useRef(null);
  const take = async (list) => {
    const added = [], not = [];
    for (const file of list) {
      setBusy(file.name);
      const heard = file.size > MOST_BYTES ? { words: file.name + " is over 10 MB. Copy it into the folder yourself." } : await source.addFile(path, file);
      if (heard.outcome === "sent") added.push(file.name); else not.push(heard.words);
    }
    await read();
    setBusy(""); setCame({ added, not });
  };
  // A folder has no bytes of its own to send.
  const drop = (e) => {
    const items = [...e.dataTransfer.items].filter((i) => i.kind === "file"), files = [...e.dataTransfer.files], dirs = items.map((i) => i.webkitGetAsEntry?.()).filter((x) => x && x.isDirectory).map((x) => x.name);
    take(files.filter((f) => !dirs.includes(f.name))).then(() => { if (dirs.length) setCame((c) => ({ ...c, not: [...c.not, dirs.join(", ") + (dirs.length === 1 ? " is a folder" : " are folders") + ". Copy it into the project's folder yourself."] })); });
  };
  return (
    <section aria-label="Files" className={"files-of" + (over ? " over" : "")}
      onDragOver={(e) => { if (can && hasFiles(e)) { e.preventDefault(); e.stopPropagation(); e.dataTransfer.dropEffect = "copy"; setOver(true); } }}
      onDragLeave={(e) => { if (!e.currentTarget.contains(e.relatedTarget)) setOver(false); }}
      onDrop={(e) => { setOver(false); if (can && hasFiles(e) && !busy) { e.preventDefault(); e.stopPropagation(); drop(e); } }}>
      <h2>Files</h2>
      <ul>{now.files.map((f) => <li key={f.name} className={came.added.includes(f.name) ? "came" : ""}>{f.is_folder ? FOLDER : SHEET}<span>{f.name}</span></li>)}</ul>
      {now.more > 0 && <p className="quiet">And {now.more} more.</p>}
      {came.not.map((words) => <p key={words} role="alert">{words}</p>)}
      <div className="acts"><button type="button" className="btn sec" disabled={!can || !!busy} onClick={() => pick.current.click()}>Add files</button><span className="quiet" role="status">{busy ? "Copying " + busy : (ON_A_PHONE ? "They" : "Or drop them here. They") + " are copied into its folder."}</span></div>
      <input ref={pick} type="file" multiple hidden onChange={(e) => { take([...e.target.files]); e.target.value = ""; }} />
    </section>
  );
}
