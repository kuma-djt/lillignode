import { memo, useCallback, useEffect, useRef, useState } from "react";
import { Adder } from "./Adder.jsx";
import { Save } from "./Crew.jsx";
import { ON_A_PHONE } from "./Phone.jsx";
import { Node, progOf, stateOf, WORD } from "./signs.jsx";

const MOST_BYTES = 10 * 1024 * 1024, MOST_WORDS = 4000;
// Instructions typed and not saved, by project, kept while its page is closed.
const unsaved = new Map();
const hasFiles = (e) => [...e.dataTransfer.types].includes("Files");

// One project: its name, its agents, what each of them is told first, and the files in its folder.
export const Project = memo(({ path, agents, source, lost, open, add, setUp, named, close }) => {
  const [now, setNow] = useState(null), [name, setName] = useState(""), [words, setWords] = useState(unsaved.get(path) ?? "");
  const [saving, setSaving] = useState(false), [said, setSaid] = useState("");
  const folder = agents.length ? agents[0].folder_shown : path, plain = folder.split(/[\\/]/).filter(Boolean).pop() || folder;
  const read = useCallback(() => source.projectPage(path).then((got) => { setNow(got); return got; }), [source, path]);
  useEffect(() => {
    read().then((got) => { setName(got.name || plain); if (!unsaved.has(path)) setWords(got.instructions || ""); });
  }, [read]);
  const can = !!now && !now.problem && !lost, was = (now && now.instructions) || "", title = (now && now.name) || plain;
  const write = (text) => { if (text === was) unsaved.delete(path); else unsaved.set(path, text); setWords(text); setSaid(""); };
  const keep = async (called, told) => {
    const heard = await source.describe(path, called === plain ? "" : called, told);
    if (heard.outcome === "sent") { await read(); named(); }
    return heard;
  };
  const rename = async () => {
    const wanted = name.trim();
    if (!wanted || wanted === title) return setName(title);
    const heard = await keep(wanted, was);
    return setSaid(heard.outcome === "sent" ? "" : heard.words);
  };
  const tell = async () => { const heard = await keep(title, words); if (heard.outcome === "sent") unsaved.delete(path); setSaid(heard.words); };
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
          <ul>{agents.map((a) => <li key={a.key}><button type="button" className="pick" onClick={() => open(a)}><Node state={stateOf(a)} shape={progOf(a)} small lead={a.lead} /><b>{a.name}</b><span className={"doing " + stateOf(a)}>{WORD[stateOf(a)]}</span></button></li>)}</ul>
          <div className="acts"><Adder project={title} add={(token, kind) => add(path, token, kind)} source={source} setUp={setUp} word="+ Agent" />
            {agents.some((a) => a.running) && !saving && <button type="button" className="btn qui" title="To start the same agents again later" onClick={() => setSaving(true)}>Save as a setup</button>}</div>
          {saving && <Save project={{ name: title, agents }} act={setup} close={() => setSaving(false)} />}
        </section>
        <section>
          <h2>Instructions</h2>
          <textarea rows={4} value={words} data-saved={was} maxLength={MOST_WORDS} disabled={!can} aria-label="Instructions" placeholder="What every agent here should know" onChange={(e) => write(e.target.value)} />
          <div className="acts">{words !== was && can && <button type="button" className="btn pri" onClick={tell}>Save</button>}<span className="quiet" role="status">{said || "Each agent gets this at the start of a new conversation."}</span></div>
        </section>
        {now && !now.problem && <Files path={path} now={now} read={read} source={source} can={can && !ON_A_PHONE} />}
      </div>
    </div>
  );
});

const SHEET = <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.25" strokeLinejoin="round" aria-hidden="true"><path d="M4 1.750h5L12.500 5.250v9H4zM9 1.750v3.500h3.500" /></svg>;
const FOLDER = <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.25" strokeLinejoin="round" aria-hidden="true"><path d="M1.750 13V3.500h4.500l1.500 2h6.500V13z" /></svg>;

// The files in the project's folder. One let go here, or chosen, is copied in; none there is written over. A phone only
// sees them: a file put there could be run by an agent, and no agent asked about it first.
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
      <div className="acts">{!ON_A_PHONE && <button type="button" className="btn sec" disabled={!can || !!busy} onClick={() => pick.current.click()}>Add files</button>}<span className="quiet" role="status">{ON_A_PHONE ? "Files are added at the computer. From here you can send one to an agent." : busy ? "Copying " + busy : "Or drop them here. They are copied into its folder."}</span></div>
      <input ref={pick} type="file" multiple hidden onChange={(e) => { take([...e.target.files]); e.target.value = ""; }} />
    </section>
  );
}
