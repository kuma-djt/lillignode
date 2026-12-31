import { useState } from "react";
import { stateOf } from "./signs.jsx";

const hostOf = (link) => { try { return new URL(link).host.replace(/^www\./, ""); } catch { return ""; } };
// A step's words for one program, or for any other.
const lineFor = (step, kind, windows) => (windows && (step.line_windows[kind] || step.line_windows["*"])) || step.line[kind] || step.line["*"] || "";

// How to connect a mod to a service: the steps of its "connect", with a button for each thing to do. The person signs
// in at the service, or gives a key to the agent's own program. Neither passes through this page.
export function Connect({ mod, state, source, folder, windows, draft, close }) {
  const [chosen, setChosen] = useState(mod.connect.length === 1 ? mod.connect[0].id : null), one = mod.connect.find((s) => s.id === chosen);
  const agents = state.agents.filter((a) => a.running), [who, setWho] = useState(null);
  const lines = one ? one.steps.flatMap((s) => Object.keys({ ...s.line, ...(windows && s.line_windows) })) : [], fit = (kind) => !lines.length || lines.includes(kind) || lines.includes("*");
  // The lead first, unless the steps are for another program that runs here too.
  const lead = agents.find((a) => a.lead) || agents[0], agent = agents.find((a) => a.key === who) || (lead && !fit(lead.kind_name) && agents.find((a) => fit(a.kind_name))) || lead;
  const kind = agent ? agent.kind_name : "Claude Code", fits = fit(kind);
  const words = (ask) => ask.replaceAll("{mods}", folder).replaceAll("{feeds}", folder.replace(/mods$/, "feeds"));
  return (
    <div className="home whole">
      <div className="mid">
        <header className="top-line"><h1>Connect {mod.name}</h1><button type="button" className="btn qui" onClick={close}>Done</button></header>
        <section>
          <div className="radios services" role="radiogroup" aria-label="What to connect">
            {mod.connect.map((s) => (
              <label key={s.id}><input type="radio" name="service" checked={chosen === s.id} onChange={() => setChosen(s.id)} />
                <span><b>{s.name}</b>{s.note && <span className="quiet">{s.note}</span>}</span></label>
            ))}
          </div>
        </section>
        {one && <section>
          <h2>{one.name}</h2>
          {agents.length > 1 ? <p className="note"><label className="by">Agent <select value={agent.key} onChange={(e) => setWho(Number(e.target.value))}>{agents.map((a) => <option key={a.key} value={a.key}>{a.name}, {a.kind_name}</option>)}</select></label></p>
            : <p className="note">{agent ? "For " + agent.name + ", which runs " + kind + "." : "No agent is running yet. These steps are for Claude Code."}</p>}
          {!fits && <p className="note" role="alert">These steps are written for {[...new Set(lines)].join(" and ")}. Choose an agent that runs one of them, or start one. For {kind}, its maker says how to add a tool server.</p>}
          {fits && <ol className="steps">
            {one.steps.map((s, i) => {
              const line = lineFor(s, kind, windows);
              return (
                <li key={i}>
                  <p>{s.words}</p>
                  {line && <Line text={line} />}
                  {(s.link || (s.ask && agent)) && <div className="acts">
                    {s.link && <a className="btn sec" href={s.link} target="_blank" rel="noopener noreferrer">Open {hostOf(s.link)}</a>}
                    {s.ask && agent && <button type="button" className="btn sec" disabled={stateOf(agent) === "exit"} onClick={() => draft(agent, words(s.ask))}>Write it to {agent.name}</button>}
                  </div>}
                </li>
              );
            })}
          </ol>}
          {fits && one.server && <Check key={one.id + kind} server={one.server} name={one.name} kind={kind} source={source} />}
          <p className="note">Lillignode never asks for a key or a password, and keeps none.</p>
        </section>}
      </div>
    </div>
  );
}

// A line to run in a terminal, or a folder, whole, with a button that copies it.
export function Line({ text }) {
  const [said, setSaid] = useState("");
  const copy = () => navigator.clipboard.writeText(text).then(() => setSaid("Copied"), () => setSaid("Select the line to copy it"));
  return <div className="run-line"><code>{text}</code><button type="button" className="btn sec" aria-live="polite" onClick={copy}>{said || "Copy"}</button></div>;
}

// Whether an agent's program has the service in its own list, which says nothing of whether the sign-in works. Asked
// only when pressed: it runs that program.
function Check({ server, name, kind, source }) {
  const [busy, setBusy] = useState(false), [said, setSaid] = useState("");
  const look = async () => {
    setBusy(true); setSaid("");
    const got = await source.servers(), mine = got.agents && got.agents.find((a) => a.agent === kind), has = mine && !mine.problem && mine.servers.find((s) => s.name === server);
    setBusy(false);
    setSaid(got.problem || (!mine ? `${kind} did not say what it is connected to.` : mine.problem || (!has ? `${kind} does not have ${name} yet.` : has.state === "on" ? `${name} was added to ${kind}. The first numbers show that the sign-in works.` : `${name} was added to ${kind}, but it is ${has.state}.`)));
  };
  return <p className="note check"><button type="button" className="btn sec" aria-busy={busy} disabled={busy} onClick={look}>{busy ? "Checking" : "Check that it was added"}</button> <span role="status">{said}</span></p>;
}
