import { memo, useState } from "react";
import { Alerts } from "./Alerts.jsx";
import { ModSettings, Reading } from "./ModSettings.jsx";
import { ON_A_PHONE } from "./Phone.jsx";
import { canNotify, notifying, setNotify } from "./notify.js";
import { Drawn, SIGN, stateOf, WORD } from "./signs.jsx";
import { Toggle } from "./Skill.jsx";
import { useTeams } from "./useTeams.js";
import { setWorkshop, workshopOn } from "./Workshop.jsx";

const ORDER = ["need", "work", "done", "idle", "stop", "unknown", "start", "exit"];

// What holds for the whole of Lillignode: where things stand, what the browser and the page may do, what the signs
// mean, and turning it off.
export const Settings = memo(({ source, state, lost, close, off, sides, mods, at, guide, connect }) => {
  const [reads, setReads] = useState(guide ? at : null), [came, setCame] = useState(at);
  const [teams, read] = useTeams(source);
  const [tells, setTells] = useState(notifying), [trusts, setTrusts] = useState(""), [scene, setScene] = useState(workshopOn);
  const trust = async () => {
    const heard = await source.start(teams.starting, { trust_new_folders: !teams.trust_new_folders });
    await read();
    setTrusts(heard.words);
  };
  const may = [state.typing ? "type to your agents" : "", state.handoffs && state.handoffs.token ? "send what they hand to each other" : "", teams && teams.starting ? "start agents" : ""].filter(Boolean);
  const read1 = reads && mods.list.find((m) => m.id === reads);
  if (read1) return <Reading mod={read1} source={source} back={() => { setCame(reads); setReads(null); }} />;
  return (
    <div className="home whole">
      <div className="mid">
        <header className="top-line"><h1>Settings</h1><button type="button" className="btn qui" onClick={close}>Done</button></header>
        {lost && <p className="note">Lillignode does not answer, so nothing here can be changed.</p>}
        <section>
          <h2>Layout</h2>
          {sides && <><div className="choice"><b>Agents along the top</b><Toggle name="Agents along the top" on={!!sides.top} press={sides.lift} /></div>
            <div className="choice"><b>Lock the layout</b><Toggle name="Lock the layout" on={!!sides.locked} press={sides.lock} /></div></>}
          <div className="choice"><b>The workshop on Home</b><Toggle name="The workshop on Home" on={scene} press={() => { setWorkshop(!scene); setScene(!scene); }} /></div>
        </section>
        <ModSettings mods={mods} at={came} read={setReads} connect={connect} />
        <section>
          <h2>What it may do</h2>
          {ON_A_PHONE ? teams && <Alerts source={source} token={teams.phone} /> : canNotify && <div className="choice"><div><b>Notify me when I'm needed</b>{tells && Notification.permission === "denied" && <p className="quiet">Your browser blocks this page's notifications. Its site settings allow them.</p>}</div>
            <Toggle name="Notify me when I'm needed" on={tells} press={() => setNotify(!tells).then(() => setTells(!tells))} /></div>}
          {teams && teams.starting && <div className="choice"><div><b>Trust new empty folders for Claude Code</b><p className="quiet" role="status">{trusts || "Only folders Lillignode makes itself."}</p></div>
            <Toggle name="Trust new empty folders for Claude Code" on={!!teams.trust_new_folders} press={trust} /></div>}
          <p className="note">{may.length ? "This page may " + may.join(", ").replace(/, ([^,]*)$/, " and $1") + "." : "This page may only show your agents."}</p>
        </section>
        <section><h2>What the signs mean</h2><ul className="legend">{ORDER.map((s) => <li key={s}><Drawn className="sign" svg={SIGN[s]} />{WORD[s]}</li>)}</ul></section>
        <Servers source={source} />
        <section aria-label="Turn off"><Off source={source} agents={state.agents.filter((a) => a.running)} token={!lost && teams && teams.turning_off} off={off} /></section>
      </div>
    </div>
  );
});

// Asked before it is done: it stops every agent, in every project.
function Off({ source, agents, token, off }) {
  const [asked, setAsked] = useState(false), [said, setSaid] = useState(""), n = agents.length;
  const busy = agents.filter((a) => ["work", "need"].includes(stateOf(a)));
  const turn = async () => { setAsked(false); setSaid(await off(token)); };
  return (
    <>
      <div className="choice"><div><b>Turn off Lillignode</b><p className="quiet">{ON_A_PHONE ? "This is done at the computer, not from a phone." : (n ? (n === 1 ? "Its 1 agent stops" : `All ${n} agents stop`) + ", in every project." : "No agent is running.") + " Your files stay as they are."}</p></div>
        {!asked && !ON_A_PHONE && <button type="button" className="btn sec" disabled={!token} onClick={() => setAsked(true)}>Turn off</button>}</div>
      {asked && <div role="alert">
        {busy.length > 0 && <p>Still at work or waiting for you: {busy.map((a) => a.name).join(", ")}.</p>}
        <p className="quiet">To start it again, run lillignode in a terminal. Your agents reopen then.</p>
        <div className="acts"><button type="button" className="btn pri" onClick={turn}>Turn it off</button><button type="button" autoFocus className="btn sec" onClick={() => setAsked(false)}>Keep it running</button></div>
      </div>}
      {said && <p role="status">{said}</p>}
    </>
  );
}

// The tool servers each program has of its own. Reading runs its own list command, so only when asked.
function Servers({ source }) {
  const [got, setGot] = useState(null), [busy, setBusy] = useState(false);
  const show = () => { if (busy) return; setBusy(true); source.servers().then((v) => { setGot(v); setBusy(false); }); };
  return (
    <section>
      <h2>Your agents' tool servers</h2>
      <p className="note"><button type="button" className="btn sec" aria-busy={busy} onClick={show}>{busy ? "Reading" : got ? "Read again" : "Show them"}</button></p>
      {got && got.problem && <p className="note" role="status">{got.problem}</p>}
      {got && got.agents && got.agents.map((a) => (
        <div key={a.agent} className="servers"><b>{a.agent}</b>
          {a.problem ? <p className="quiet">{a.problem}</p> : a.servers.length ? <ul>{a.servers.map((s) => <li key={s.scope + s.name}>{s.name}<span className="quiet">{[s.scope, s.state, s.program].join(", ")}</span></li>)}</ul> : <p className="quiet">None of its own.</p>}
          {a.clash && <p className="quiet">It already has a server named lillignode. Lillignode's own is added for its runs as well.</p>}
        </div>
      ))}
    </section>
  );
}
