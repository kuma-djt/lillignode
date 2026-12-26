import { memo, useEffect, useRef, useState } from "react";
import { kindNamed, kindOf, modelWord, Node, Shape, SignIn, signedOut, stateOf } from "./signs.jsx";
import { Flip, NewSkill, Skill } from "./Skill.jsx";
import { useTeams } from "./useTeams.js";

const OLD = 15 * 60 * 1000, FEW = 6;
const clock = (at) => new Date(at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
const when = (at) => (Math.abs(at - Date.now()) < 72e6 ? "" : new Date(at).toLocaleDateString([], { weekday: "short" }) + " ") + clock(at);

// A skill turned on or off can go by another id. The hub's lists say so a few seconds later: until then the
// change is laid over them.
let flips = [];
const flipped = (hub, i) => flips.reduce((x, f) => (hub.read_at <= f.at + 6000 && x.id === f.from ? { ...x, id: f.id, off: f.off } : x), i);

// Each program's page: whether it is here and signed in, its plan, its agents' models, and what they have.
export const Setup = memo(({ source, state, lost, kind: first, open, close }) => {
  const [teams, read] = useTeams(source);
  const [picked, setPicked] = useState(first), [find, setFind] = useState(""), [skill, setSkill] = useState(null), [all, setAll] = useState(false), [, again] = useState(0);
  const known = teams ? teams.agents : [], names = [...new Set([...known.map((k) => k.name), ...state.agents.map((a) => a.kind_name)])];
  const kind = picked || state.agents[0]?.kind_name || known.find((k) => k.found)?.name || names[0], row = known.find((k) => k.name === kind);
  // A tab for each program that is here or has an agent, and the one asked for. The rest wait behind a button.
  const here = names.filter((n) => n === kind || known.some((k) => k.name === n && k.found) || state.agents.some((a) => a.kind_name === n)), more = names.length - here.length;
  const tabs = useRef(null);
  useEffect(() => { const tab = tabs.current.querySelector("[aria-selected=true]"); if (tab) tab.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [kind, here.length, all]);
  const agents = state.agents.filter((a) => a.kind_name === kind), one = skill && agents.find((a) => a.key === skill.agent);
  const word = (k) => (!k ? "" : !k.found ? "Not on this computer" : signedOut(k) ? "Not signed in" : /^signed in/.test(k.sign_in || "") ? "Signed in" : "");
  const pick = (k) => { setPicked(k); setSkill(null); };
  const changed = (next, flip) => {
    if (flip) { flips = [...flips, { ...flip, at: state.hub ? state.hub.read_at : 0 }]; setSkill({ ...skill, id: flip.id, how: "read" }); }
    else if (next === false) setSkill(null);
    else if (next) setSkill({ ...next, how: "read" });
    again((n) => n + 1);
  };
  const shows = (agent, id, how) => setSkill({ agent, id, how });
  return (
    <div className="home setup">
      <header className="kind-tabs">
        <div role="tablist" aria-label="Programs" ref={tabs}>{(all ? names : here).map((n) => { const k = known.find((x) => x.name === n); return <button key={n} type="button" role="tab" aria-selected={n === kind} className="kind-tab" onClick={() => pick(n)}><Shape kind={n} /><span><b>{n === "program" ? "Other programs" : n}</b><span className="quiet">{word(k)}</span></span></button>; })}</div>
        {more > 0 && <button type="button" className="btn qui" aria-expanded={all} onClick={() => setAll(!all)}>{all ? "Show fewer" : more + " more to set up"}</button>}
        <button type="button" className="btn qui" onClick={close}>Done</button>
      </header>
      {lost && <p className="note">Lillignode does not answer, so nothing here can be changed.</p>}
      {teams === null && <p className="note" role="status">What is on this computer could not be read just now.</p>}
      <div className={"setup-body" + (skill ? " two" : "")}>
        <div className="things" key={kind}>
          {row && !row.found && <Install kind={row} token={teams.starting} source={source} found={() => read(true)} />}
          {row && row.found && <Account row={row} plan={state.hub && state.hub.plans.find((p) => p.kind_name === kind)}>{signedOut(row) && <SignIn kind={row} teams={teams} read={read} />}</Account>}
          {agents.length > 0 && <section><h2>Agents</h2>{agents.map((a) => <Model key={a.key} agent={a} can={!!state.typing && !lost} source={source} open={open} />)}</section>}
          {agents.length > 0 && (kind === "program" ? <p className="note">Lillignode does not know where other programs keep their skills, tools and hooks.</p> : state.hub
            ? <Lists hub={state.hub} kind={kind} agents={agents} find={find} setFind={setFind} opened={skill} shows={shows} />
            : <p className="note">Its skills, tools and hooks are listed here once "hub" is on in Lillignode's settings.</p>)}
          {agents.length > 0 && <Files key={agents[0].key} agent={agents[0]} source={source} />}
          {row && row.found && !agents.length && <p className="note">No {kind} agent is open. Start one from Home, and its model, skills and tools show here.</p>}
        </div>
        {skill && skill.id === "new" && <NewSkill agents={agents} kind={kind} source={source} close={() => setSkill(null)} changed={changed} />}
        {one && skill.id !== "new" && <Skill key={skill.agent + skill.id + skill.how} agent={one} id={skill.id} how={skill.how} source={source} close={() => setSkill(null)} changed={changed} />}
      </div>
    </div>
  );
});

// How it is signed in, and what is left on its plan, as the program itself last wrote it.
function Account({ row, plan, children }) {
  const tier = (plan && plan.known && plan.tier) || row.plan;
  return (
    <section className="account">
      <p>{signedOut(row) ? `${row.name} is not signed in.` : row.sign_in ? row.sign_in[0].toUpperCase() + row.sign_in.slice(1) + "." : `${row.name} did not say whether it is signed in.`}{tier && <span className="quiet"> {tier} plan</span>}</p>
      {children}
      {plan && (plan.known ? <>
        {plan.windows.map((w) => <div key={w.name} className="limit"><span>{w.name}</span><span className="bar-of" role="img" aria-label={Math.round(w.left_percent) + "% left"}><i style={{ width: w.used_percent + "%" }} /></span><span><b>{Math.round(w.left_percent)}%</b> left{w.resets_at ? <span className="quiet">{w.resets_at < Date.now() ? ", reset passed" : ", resets " + when(w.resets_at)}</span> : null}</span></div>)}
        <p className="quiet">As of {when(plan.as_of)}.{Date.now() - plan.as_of > OLD && " It writes a newer report as it works."}</p>
      </> : <p className="quiet">What is left on its plan is unknown. {plan.why.replace(/[^.]$/, "$&.")}</p>)}
    </section>
  );
}

// Installs a program with its maker's own line, in a window that shows all it prints. Nothing runs until asked.
const RUN = { idle: "Not started", running: "Running", finished: "Finished", failed: "Stopped with an error", stopped: "You stopped it" };
function Install({ kind: { name, install, docs, what }, token, source, found }) {
  const [now, setNow] = useState({ state: "idle", lines: [], command: install }), [no, setNo] = useState(""), [copied, setCopied] = useState("");
  const ask = (action) => { setNo(""); return source.setup(token, name, action).then((x) => { if (x.problem) setNo(x.problem); else setNow(x); return x; }); };
  useEffect(() => { if (token) ask(); }, [name, token]);
  useEffect(() => {
    if (now.state !== "running") return undefined;
    const timer = setInterval(ask, 700);
    return () => clearInterval(timer);
  }, [now.state]);
  const check = async () => {
    const x = token ? await ask("check") : null, is = x && x.checked && x.checked.installed;
    if (is && !is.found) setNo(`${is.why || name + " is still not found."} Let the install finish, then check again. It can need Lillignode started again from a new terminal.`);
    if (!x || !x.problem) await found();
  };
  const copy = () => navigator.clipboard.writeText(install).then(() => setCopied("Copied"), () => setCopied("Select the line to copy it"));
  if (!install) return <section><p>{name} is not on this computer.</p></section>;
  return (
    <section className="install">
      <p>{name} is not on this computer.{what && <span className="quiet"> {what}</span>}</p>
      <div className="window"><div className="top-line"><b>Install {name}</b><span className="quiet" role="status">{RUN[now.state]}</span></div>
        <pre aria-label="What the install prints" ref={(e) => { if (e) e.scrollTop = e.scrollHeight; }}><b>{now.command || install}</b>{now.lines.map((l) => "\n" + l)}</pre></div>
      <div className="acts">
        {token && (now.state === "running" ? <button type="button" className="btn sec" onClick={() => ask("stop")}>Stop</button>
          : now.state !== "finished" && <button type="button" className="btn pri" onClick={() => ask("run")}>{now.state === "idle" ? "Run it here" : "Try again"}</button>)}
        {now.state !== "running" && <button type="button" className={"btn " + (now.state === "finished" ? "pri" : "sec")} onClick={check}>{now.state === "finished" ? "Check it" : "I ran it myself: check"}</button>}
        <button type="button" className="btn qui" onClick={copy}>{copied || "Copy the line"}</button>
      </div>
      {no && <p className="problem" role="alert">{no}</p>}
      <p className="quiet">{token ? "Lillignode types nothing into it and never sees your sign-in." : "This page may not run it: \"page_can_start\" is off in Lillignode's settings. Run the line in a terminal, then check."}{docs && <> <a href={"https://" + docs} target="_blank" rel="noopener noreferrer">{name}'s own instructions</a></>}</p>
    </section>
  );
}

// An agent and its model: chosen from its program's own list, or typed where there is none.
function Model({ agent, can, source, open }) {
  const { model, name: kind } = kindOf(agent), names = model.names || [], [choosing, setChoosing] = useState(false), [want, setWant] = useState(""), [said, setSaid] = useState("");
  const send = async (what) => { const heard = await source.send(agent.key, what); setSaid(heard.words); if (heard.outcome === "sent") setChoosing(false); };
  // While it runs, a program that takes a command for this is given it; another is started again on the model.
  const live = agent.running && model.live;
  return (
    <div className="seat">
      <div className="top-line"><button type="button" className="pick" title={"Open " + agent.name} onClick={() => open(agent)}><Node state={stateOf(agent)} shape={kindOf(agent).shape} small lead={agent.lead} /><b>{agent.name}</b><span className="quiet">{agent.folder}</span></button>
        <span className="quiet who-is">{modelWord(agent, false) || "model not read"}{agent.next_model && `, ${agent.next_model} at its next start`}</span>
        {model.at_start && can && <button type="button" className="btn sec" aria-expanded={choosing} aria-label={"Change " + agent.name + "'s model"} onClick={() => { setChoosing(!choosing); setSaid(""); }}>Change model</button>}</div>
      {choosing && <div className="card">
        <label>Model for {agent.name}{names.length ? <select autoFocus value={want} onChange={(e) => setWant(e.target.value)}><option value="">Choose one</option>{names.map((m) => <option key={m} value={m}>{model.shown?.[m] || m}</option>)}</select>
          : <input autoFocus value={want} placeholder="Its name, as its own /model lists it" spellCheck={false} onChange={(e) => setWant(e.target.value.trim())} />}</label>
        <p className="quiet">{live ? `Now: types ${live} and the model into its screen, and its conversation carries on.${kind === "Claude Code" ? " Claude Code also keeps that model for new conversations." : ""}` : `Now: stops it and starts it again on the model${model.resumes ? ", continuing its conversation." : ". It begins a new conversation."}`} At its next start: nothing changes until then.</p>
        <div className="acts"><button type="button" className="btn pri" disabled={!want} onClick={() => send(live ? { text: live + " " + want } : { switch_model: want })}>Switch now</button><button type="button" className="btn sec" disabled={!want} onClick={() => send({ next_model: want })}>At its next start</button><button type="button" className="btn qui" onClick={() => setChoosing(false)}>Cancel</button></div>
      </div>}
      {said && <p className="quiet" role="status">{said}</p>}
    </div>
  );
}

// What these agents have, a list at a time. A thing two of them have is one row.
function listsOf(hub, agents) {
  const all = hub.inventories.filter((x) => agents.some((a) => a.key === x.agent)), lists = new Map();
  for (const { agent: key, sections } of all) for (const s of sections) {
    if (!lists.has(s.id)) lists.set(s.id, { id: s.id, title: s.title, things: new Map(), notes: new Set() });
    const list = lists.get(s.id), agent = agents.find((a) => a.key === key);
    for (const note of [s.problem && agent.name + ": " + s.problem, s.none_of_its_own, s.kept_unread]) if (note) list.notes.add(note);
    for (const item of s.items) {
      const i = flipped(hub, item), id = i.id || [i.name, i.whose, i.what, i.tag === "Everywhere" ? "" : agent.folder_shown].join("\n");
      if (list.things.has(id)) list.things.get(id).who.push(agent); else list.things.set(id, { i, who: [agent] });
    }
  }
  return [...lists.values()].map((l) => ({ ...l, things: [...l.things.values()], notes: [...l.notes], of: all.length }));
}
function Lists({ hub, kind, agents, find, setFind, opened, shows }) {
  const [whole, setWhole] = useState([]), words = find.trim().toLowerCase();
  const lists = listsOf(hub, agents), has = ({ i }) => (i.name + " " + i.whose + " " + i.what + " " + (i.tag || "")).toLowerCase().includes(words);
  const found = lists.map((l) => ({ ...l, shown: l.things.filter(has) })).filter((l) => !words || l.shown.length);
  if (!lists.length) return <p className="note">Nothing was read for these agents yet.</p>;
  return (
    <>
      <input className="find" type="search" value={find} placeholder="Find a skill, tool or hook" aria-label="Find a skill, tool or hook" onChange={(e) => setFind(e.target.value)} />
      {!found.length && <p className="note">Nothing of {kind}'s matches "{find.trim()}".</p>}
      {found.map(({ id, title, things, shown, notes, of }) => (
        <section key={id} aria-label={title}>
          <h2>{title} <span>{words ? shown.length + " of " + things.length : things.length || ""}</span>{id === "skills" && kindNamed(kind).makes_skills && <button type="button" className="btn sec" onClick={() => shows(agents[0].key, "new")}>New skill</button>}</h2>
          <ul>{(words || whole.includes(id) ? shown : shown.slice(0, FEW)).map(({ i, who }) => {
            const said = <><span className="top-line"><b>{i.name}</b>{who.length < of && <span className="quiet">{who.map((a) => a.name).join(", ")}</span>}{i.tag && <span className="tag">{i.tag}</span>}{i.waits_for_trust && <span className="tag" title="It is on disk, and its program runs it only once you say so there">Waits for your trust</span>}{i.off && <span className="tag">Off</span>}</span>{i.what && <span className="quiet path" title={i.what}>{i.waits_for_trust ? i.what.replace(/^waits for your approval \u00b7 /, "") : i.what}</span>}</>;
            return i.id ? <li key={i.id} className={"thing" + (opened && opened.id === i.id ? " on" : "")}><button type="button" className="thing-of" aria-label={"Open " + i.name} onClick={() => shows(who[0].key, i.id, "read")}>{said}</button><Flip name={i.name} off={i.off} press={() => shows(who[0].key, i.id, "switch")} /></li>
              : <li key={i.name + i.whose + i.what} className="thing"><span className="thing-of">{said}</span></li>;
          })}</ul>
          {!words && !whole.includes(id) && shown.length > FEW && <button type="button" className="btn qui" onClick={() => setWhole([...whole, id])}>{shown.length - FEW} more</button>}
          {!things.length && !notes.length && <p className="quiet">None found.</p>}
          {notes.map((n) => <p key={n} className="quiet">{n}</p>)}
        </section>))}
    </>
  );
}

// The files an agent reads when it starts, each readable here. Nothing is asked for until this is opened.
function Files({ agent, source }) {
  const [list, setList] = useState(null), [text, setText] = useState({});
  const read = async (f, i) => {
    if (text.at === i) return setText({});
    const x = await source.file(agent.key, i, f.check);
    return setText({ at: i, words: x.problem || x.text + (x.cut ? "\n\n[Only the first 256 KB is shown.]" : "") });
  };
  return (
    <details onToggle={(e) => { if (e.target.open && !list) source.about(agent.key).then(setList); }}>
      <summary>Files {agent.name} reads</summary>
      {!list ? <p className="quiet">Reading.</p> : <ul>{(list.files || []).map((f, i) => <li key={f.path} className="file"><button type="button" className="thing-of" aria-expanded={text.at === i} onClick={() => read(f, i)}><span className="path">{f.path}</span><span className="quiet">{f.group}, {f.whose}</span></button>{text.at === i && <pre className="text">{text.words}</pre>}</li>)}</ul>}
      {list && !(list.files || []).length && <p className="quiet">{list.problem || "None found."}</p>}
    </details>
  );
}
