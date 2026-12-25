import { useEffect, useRef, useState } from "react";
import { lineDiff } from "./diff.js";

// What is typed in a skill and not saved yet, kept through a reload of the page.
const typed = new Map(JSON.parse(sessionStorage.getItem("skill-drafts") || "[]"));
const keepTyped = (key, text) => { if (text === null) typed.delete(key); else typed.set(key, text); sessionStorage.setItem("skill-drafts", JSON.stringify([...typed])); };
// What was done to skills here, newest first, each with its Undo.
const done = [];

const Tag = ({ tag }) => <span className="tag" title={tag === "This project" ? "In this project's folder" : "In a folder every project uses"}>{tag}</span>;
const Facts = ({ list }) => <ul className="facts">{list.map((f) => <li key={f}>{f}</li>)}</ul>;
const Diff = ({ lines }) => <pre className="diff">{lines.map(([sign, words, n], i) => <span key={i} className={sign === "+" ? "add" : sign === "-" ? "del" : ""}><i>{n || ""}</i><b>{sign}</b>{words}{"\n"}</span>)}</pre>;
const Problem = ({ children }) => <p className="problem" role="alert">{children}</p>;

// Asks Lillignode for something once, when it is first drawn or `about` changes: undefined until it answers.
function useAnswer(ask, about) {
  const [got, setGot] = useState(undefined);
  useEffect(() => { let mine = true; setGot(undefined); ask().then((x) => mine && setGot(x)); return () => { mine = false; }; }, [about]);
  return got;
}

// Turning it off or on: the change is shown first, and made only by the button under it.
function Switch({ skill, id, act, finish, leave }) {
  const on = skill.off, plan = useAnswer(() => act({ do: "switch_plan", id, on }), id), [no, setNo] = useState("");
  const word = "Turn " + (on ? "on " : "off ") + skill.name;
  const go = async () => {
    const x = await act({ do: "switch", id, on, was: plan.was || "" });
    if (x.problem) setNo(x.problem); else finish({ receipt: x.receipt, words: word.replace("Turn", "Turned") + ". When: " + x.when, flip: { from: id, id: x.id, off: !on } });
  };
  if (!plan) return <p className="quiet">Reading.</p>;
  return (
    <div className="card" role="group" aria-label={word}>
      <h3>{word}{plan.tag && <Tag tag={plan.tag} />}</h3>
      {plan.problem ? <Problem>{plan.problem}</Problem> : <>
        {plan.lines ? <><p className="path">{plan.path}</p><Diff lines={plan.lines} /></> : <><p>Its folder is moved. Nothing in it changes.</p><p className="path">From {plan.from}</p><p className="path">To {plan.to}</p></>}
        <Facts list={["When: " + plan.when, ...plan.notes, plan.lines ? "Undo takes this one change back, while no one has changed the file since. The file itself is not kept, since it can hold keys." : "Undo moves the folder back."]} />
      </>}
      {no && <Problem>{no}</Problem>}
      <div className="acts">{!plan.problem && <button type="button" className="btn pri" onClick={go}>{on ? "Turn on" : "Turn off"}</button>}<button type="button" className="btn qui" onClick={leave}>{plan.problem ? "Close" : "Cancel"}</button></div>
    </div>
  );
}

// Copying it to another program. One press where nothing needs asking; otherwise what it means comes first.
function Copy({ skill, id, act, finish, leave }) {
  const to = useAnswer(() => act({ do: "targets", id }), id), [asks, setAsks] = useState(null), [no, setNo] = useState("");
  const go = async (kind, more) => {
    const x = await act({ do: "copy", id, to: kind, ...more });
    if (x.problem) return setNo(x.problem);
    if (x.asks) return setAsks({ kind, plan: x.asks });
    return finish({ receipt: x.receipt, words: `Copied ${x.name} to ${kind}: ${x.path}. ${kind} reads it from its ${x.copied.takes_effect}.` });
  };
  if (!to) return <p className="quiet">Reading.</p>;
  const other = asks && skill.name + "-" + asks.kind.split(" ")[0].toLowerCase(), everywhere = !!asks && asks.plan.tag === "Everywhere";
  return (
    <div className="card" role="group" aria-label={"Copy " + skill.name}>
      <h3>{asks ? `Copy ${skill.name} to ${asks.kind}?` : `Copy ${skill.name} to`}</h3>
      {to.problem && <Problem>{to.problem}</Problem>}
      {!asks && (to.targets || []).map(({ kind, problem, plan, everywhere: all }) => (
        <div key={kind} className="target"><b>{kind}</b>
          {problem ? <span className="quiet">{problem}</span> : <><span className="path">{plan.path}</span><Tag tag={plan.tag} />
            {plan.taken ? <span className="quiet">{kind} has a skill of this name there already, and it is not written over.</span>
              : <button type="button" className="btn sec" aria-label={"Copy to " + kind} onClick={() => (plan.asks.length ? setAsks({ kind, plan }) : go(kind, {}))}>Copy</button>}</>}
          {all && <button type="button" className="btn qui" title={"Into " + all + ", which every project uses: it asks first"} onClick={() => go(kind, { everywhere: true })}>Everywhere</button>}
        </div>))}
      {asks && <><p className="path">{asks.plan.path}</p><Facts list={[...asks.plan.asks, `${asks.kind} reads it from its ${asks.plan.takes_effect}. Undo takes the copy away.`]} /></>}
      {no && <Problem>{no}</Problem>}
      <div className="acts">
        {asks && (asks.plan.reads_it ? <button type="button" className="btn sec" onClick={() => go(asks.kind, { name_as: other, everywhere, agreed: true })}>Copy as {other}</button> : <button type="button" className="btn pri" onClick={() => go(asks.kind, { everywhere, agreed: true })}>Copy it</button>)}
        <button type="button" className="btn qui" onClick={() => { setNo(""); if (asks) setAsks(null); else leave(); }}>{asks && asks.plan.reads_it ? "Leave it as it is" : "Cancel"}</button>
      </div>
    </div>
  );
}

// A new skill: its name, what it says and where it goes, then the whole file before it is made.
export function NewSkill({ agents, kind, source, close, changed }) {
  const key = "new:" + kind, [form, setForm] = useState(() => JSON.parse(typed.get(key) || "{}")), [plan, setPlan] = useState(null), [no, setNo] = useState("");
  const set = (part) => { const next = { ...form, ...part }; setForm(next); keepTyped(key, JSON.stringify(next)); setNo(""); };
  const folders = [...new Map(agents.map((a) => [a.folder_shown, a])).values()];
  const places = [...folders.map((a) => ({ id: a.folder_shown, words: folders.length > 1 ? a.folder_shown : "This project", agent: a.key, everywhere: false })), { id: "everywhere", words: "Everywhere", agent: agents[0].key, everywhere: true }];
  const place = places.find((p) => p.id === form.where) || places[0];
  const ask = (what) => source.skillDo({ do: what, agent: place.agent, name: (form.name || "").trim(), says: form.says || "", everywhere: place.everywhere });
  const review = async () => { const x = await ask("make_plan"); if (x.problem) setNo(x.problem); else setPlan(x); };
  const make = async () => {
    const x = await ask("make");
    if (x.problem) return setNo(x.problem);
    keepTyped(key, null);
    done.unshift({ agent: place.agent, receipt: x.receipt, made: x.id, words: `Made ${x.name}. ${kind} reads it from its ${x.takes_effect}.` });
    return changed({ agent: place.agent, id: x.id });
  };
  return (
    <aside className="skill" aria-label="A new skill">
      <header><h2>New skill for {kind}</h2><Close close={close} /></header>
      {plan ? (
        <div className="card" role="group" aria-label="The new skill"><h3>Make {plan.name}<Tag tag={plan.tag} /></h3><p className="path">{plan.path}</p>
          <Diff lines={plan.text.replace(/\n$/, "").split("\n").map((l) => ["+", l])} />
          <Facts list={[`When: ${kind} reads it from its ${plan.takes_effect}.`, ...plan.notes, "Undo takes it away, while no one has changed it since."]} />
          {no && <Problem>{no}</Problem>}
          <div className="acts"><button type="button" className="btn pri" onClick={make}>Make it</button><button type="button" className="btn qui" onClick={() => setPlan(null)}>Back to editing</button></div>
        </div>
      ) : (
        <form onSubmit={(e) => { e.preventDefault(); review(); }}>
          <label>Name<input autoFocus value={form.name || ""} maxLength={64} placeholder="check-links" spellCheck={false} onChange={(e) => set({ name: e.target.value })} /></label>
          <label>What it says<textarea value={form.says || ""} rows={9} placeholder="When to use it, on the first line. Then the steps." onChange={(e) => set({ says: e.target.value })} /></label>
          <label>Where<select value={place.id} onChange={(e) => set({ where: e.target.value })}>{places.map((p) => <option key={p.id} value={p.id}>{p.words}</option>)}</select></label>
          {no && <Problem>{no}</Problem>}
          <div className="acts"><button type="submit" className="btn pri">Review it</button><button type="button" className="btn qui" onClick={() => { keepTyped(key, null); close(); }}>Cancel</button></div>
        </form>
      )}
    </aside>
  );
}

const Close = ({ close }) => <button type="button" className="btn qui tool" aria-label="Close the skill" title="Close" onClick={close}><svg width="16" height="16" viewBox="0 0 16 16" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" /></svg></button>;

// One skill, open: its text, and what can be done with it. `how` is what it opens on: "read" or "switch".
export function Skill({ agent, id, how, source, close, changed }) {
  const key = agent.key + "." + id, [seen, setSeen] = useState(0), box = useRef(null);
  const got = useAnswer(() => source.skill(agent.key, id), key + "." + seen);
  const [mode, setMode] = useState(how), [draft, setDraft] = useState(() => typed.get(key) ?? null), [no, setNo] = useState("");
  useEffect(() => { box.current.focus({ preventScroll: true }); }, []);
  const act = (ask) => source.skillDo({ agent: agent.key, ...ask });
  const go = (to) => { setMode(to); setNo(""); };
  // Something was done: it is kept with its Undo, and the skill and the lists are read again.
  const finish = (what) => { done.unshift({ agent: agent.key, ...what }); go("read");
    if (what.flip && draft !== null) { keepTyped(key, null); keepTyped(agent.key + "." + what.flip.id, draft); }
    setSeen((n) => n + 1); changed(null, what.flip); };
  const type = (text) => { setDraft(text); keepTyped(key, text); };
  const save = async () => {
    const x = await act({ do: "save", id, was: got.sum, text: draft });
    if (x.problem) return setNo(x.problem);
    type(null);
    return finish({ receipt: x.receipt, words: `Saved ${x.name}. ${agent.name} reads the new text from its ${got.takes_effect}.` });
  };
  const undo = async (r) => {
    const x = await act({ do: "undo", receipt: r.receipt });
    if (x.problem) r.problem = x.problem; else { r.undone = true; r.words = "Undone: " + r.words; }
    if (!x.problem && r.made === id) return changed(false);
    setSeen((n) => n + 1);
    return changed(null, !x.problem && r.flip ? { from: r.flip.id, id: x.id || r.flip.id, off: !r.flip.off } : null);
  };
  const lines = got && got.text ? got.text.replace(/\n$/, "").split("\n") : [], edits = draft !== null && got && draft !== got.text;
  return (
    <aside className="skill" aria-label={got && got.name ? "The skill " + got.name : "A skill"} tabIndex={-1} ref={box} onKeyDown={(e) => { if (e.key === "Escape" && e.target.tagName !== "TEXTAREA") { e.stopPropagation(); if (mode === "read") close(); else go("read"); } }}>
      <header><h2>{got && got.name}</h2>{got && got.tag && <Tag tag={got.tag} />}{got && got.name && <Flip name={got.name} off={got.off} press={() => go(mode === "switch" ? "read" : "switch")} />}<Close close={close} /></header>
      {!got ? <p className="quiet">Reading.</p> : got.problem ? <Problem>{got.problem}</Problem> : <>
        <p className="path">{got.path}</p>
        {got.off && <p className="quiet">Turned off: {agent.kind_name} does not read it.</p>}
        {mode === "read" && <>
          <div className="acts">{got.editable && <button type="button" className="btn sec" onClick={() => go("edit")}>{edits ? "Go on editing" : "Edit"}</button>}<button type="button" className="btn sec" onClick={() => go("copy")}>Copy to…</button></div>
          {!got.editable && <p className="quiet">{got.kept_by ? `It is ${got.kept_by}: ${agent.kind_name} puts it back as it was when it updates, so it is not edited here.` : `It is over ${got.most_edit_kb} KB, more than is edited here.`} It can be read and copied.</p>}
          <pre className="text">{lines.map((l, i) => <span key={i}><i>{i + 1}</i>{l}{"\n"}</span>)}</pre>
        </>}
        {mode === "edit" && <>
          <textarea autoFocus aria-label={"The text of " + got.name} rows={18} spellCheck={false} value={draft ?? got.text} onChange={(e) => type(e.target.value)} />
          <div className="acts"><button type="button" className="btn pri" disabled={!edits} onClick={() => go("review")}>Review the change</button><button type="button" className="btn qui" onClick={() => { type(null); go("read"); }}>Cancel</button></div>
        </>}
        {mode === "review" && <div className="card" role="group" aria-label="The change"><h3>Save this change to {got.name}?</h3><Diff lines={lineDiff(got.text, draft)} />
          <Facts list={[`When: ${agent.name} reads the new text from its ${got.takes_effect}.`, "The file as it is now is kept in Lillignode's folder before anything is written.", "Undo puts that back, while no one has changed the file since."]} />
          {no && <Problem>{no}</Problem>}
          <div className="acts"><button type="button" className="btn pri" onClick={save}>Save it</button><button type="button" className="btn qui" onClick={() => go("edit")}>Back to editing</button></div></div>}
        {mode === "copy" && <Copy skill={got} id={id} act={act} finish={finish} leave={() => go("read")} />}
        {mode === "switch" && <Switch skill={got} id={id} act={act} finish={finish} leave={() => go("read")} />}
      </>}
      <div role="status">{done.filter((r) => r.agent === agent.key).slice(0, 5).map((r) => <p key={r.receipt} className="receipt"><span>{r.words}{r.problem && <> <span className="problem">{r.problem}</span></>}</span>{!r.undone && !r.problem && <button type="button" className="btn qui" onClick={() => undo(r)}>Undo</button>}</p>)}</div>
    </aside>
  );
}

// A skill's switch. It opens the card that says what would change; pressing it changes nothing.
export const Toggle = ({ name, on, title, press }) => <button type="button" className="switch" role="switch" aria-checked={on} aria-label={name} title={title} onClick={press}><i /></button>;
export const Flip = ({ name, off, press }) => <Toggle name={name} on={!off} title={`Turn ${name} ${off ? "on" : "off"}: shows the change first`} press={press} />;
