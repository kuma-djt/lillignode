import { memo, useEffect, useState } from "react";
import { firstCrew, member, nameFrom, nextName } from "./home.js";
import { LOOKS } from "./looks.js";
import { WANTS } from "./mods.js";
import { ON_A_PHONE } from "./Phone.jsx";
import { Toggle } from "./Skill.jsx";
import { useTeams } from "./useTeams.js";

// What a mod wants, read before it is turned on. `news` is what it wants since it was last allowed.
export function Notice({ mod, yes, no, news }) {
  const list = news && mod.new.length ? mod.new : mod.wants;
  return (
    <div className="notice" role="alert">
      <p className="asked">{news ? (mod.new.length ? mod.name + " now also wants to:" : mod.name + " changed since you turned it on. It wants to:") : mod.name + " will be able to:"}</p>
      <ul>{list.length ? list.map((w) => <li key={w}>{WANTS[w]}</li>) : <li>Show its own pane</li>}</ul>
      <p className="quiet">It cannot reach the network, your files or your sign-ins, and it sends nothing by itself.</p>
      {ON_A_PHONE ? <p>Answer this at the computer. Until then it stays as it was.</p> : <div className="acts"><button type="button" className="btn pri" onClick={yes}>{news ? "Allow it" : "Turn it on"}</button><button type="button" className="btn sec" onClick={no}>{news && mod.draft ? "Turn it off" : "Not now"}</button></div>}
    </div>
  );
}

// Every mod here, a way to have an agent make one, and the ones to get.
export const Mods = memo(({ source, state, lost, mods, go, close, show, look: worn, wear }) => {
  const { list, act, read } = mods;
  const [asked, setAsked] = useState(null), [said, setSaid] = useState(""), [shelf, setShelf] = useState(null), [busy, setBusy] = useState("");
  useEffect(() => { read(); }, [read]);
  const does = async (what, doing) => {
    setBusy(doing || "yes"); setSaid("");
    const done = await act(what);
    setBusy(""); setSaid(done.words);
    return done;
  };
  const flip = (m) => {
    if (m.on || m.waits) return does({ action: "off", id: m.id });
    return m.pane ? setAsked(m.id) : does({ action: "on", id: m.id, check: m.saved });
  };
  const look = async () => { const done = await does({ action: "shelf" }, "shelf"); if (done.shelf) setShelf(done.shelf); };
  const get = async (id) => { const done = await does({ action: "get", id }, id); if (done.outcome === "sent") setShelf((was) => was.map((m) => (m.id === id ? { ...m, here: true } : m))); };
  return (
    <div className="home whole">
      <div className="mid">
        <header className="top-line"><h1>Mods</h1><button type="button" className="btn qui" onClick={close}>Done</button></header>
        <section>
          <h2>Look</h2>
          <div className="looks" role="radiogroup" aria-label="Look">
            {LOOKS.map((l) => (
              <button key={l.id} type="button" role="radio" aria-checked={worn === l.id} data-look={l.id || "standard"} onClick={() => wear(l.id)}>
                <span className="mini" aria-hidden="true"><i /><i /><i /></span><b>{l.name}</b><span className="quiet">{l.about}</span>
              </button>
            ))}
          </div>
          <p className="note">An agent's own screen stays as it draws it. The rest of the page changes around it.</p>
        </section>
        {lost ? <p className="note">Lillignode does not answer, so nothing here can be changed.</p> : mods.problem ? <p className="note">{mods.problem}</p> : (
          <>
            {ON_A_PHONE ? <p className="note">Mods are made, got and turned on at the computer, not from a phone.</p> : <Make source={source} state={state} list={list} act={act} go={go} />}
            {said && <p className="note" role="status">{said}</p>}
            <section>
              <h2>Your mods</h2>
              {!list.length && <p className="note">None yet.{!ON_A_PHONE && " Have an agent make one, or get one below."}</p>}
              {list.map((m) => (
                <div key={m.id} className="one-mod" data-mod={m.id}>
                  <div className="choice">
                    <div><b>{m.name || m.id}</b><p className="quiet">{[m.draft && "Draft", m.about].filter(Boolean).join(": ")}</p>{m.problem && <p>{m.problem}</p>}</div>
                    <div className="acts">
                      {m.on && m.pane && <button type="button" className="btn qui" onClick={() => show(m.id)}>Show</button>}
                      {ON_A_PHONE ? <span className="quiet">{m.on ? "On" : "Off"}</span> : <>
                      {m.draft && <button type="button" className="btn qui" disabled={!!busy || !!m.problem} onClick={() => does({ action: "keep", id: m.id })}>Keep it</button>}
                      <button type="button" className="btn qui" disabled={!!busy} onClick={() => does({ action: "remove", id: m.id })}>Take out</button>
                      <Toggle name={"Turn " + (m.name || m.id) + (m.on ? " off" : " on")} on={m.on} press={() => flip(m)} /></>}
                    </div>
                  </div>
                  {(asked === m.id || m.waits) && !m.problem && <Notice mod={m} news={m.waits} yes={() => { setAsked(null); does({ action: "on", id: m.id, check: m.saved }); }} no={() => { setAsked(null); if (m.waits) does({ action: "off", id: m.id }); }} />}
                </div>
              ))}
              {mods.folder && <p className="note">They are plain files in {mods.folder}. Taking one out moves it aside there.</p>}
            </section>
            {!ON_A_PHONE && <section>
              <h2>Get a mod</h2>
              <p className="note">From Lillignode's own list on GitHub, only when you ask. It arrives turned off. <button type="button" className="btn sec" disabled={!!busy} onClick={look}>{busy === "shelf" ? "Looking" : "Look for mods"}</button></p>
              {shelf && !shelf.length && <p className="note">There are none to get yet.</p>}
              {shelf && shelf.map((m) => <div key={m.id} className="choice" data-shelf={m.id}><div><b>{m.name}</b><p className="quiet">{m.about}</p></div><button type="button" className="btn sec" disabled={!!busy} onClick={() => get(m.id)}>{busy === m.id ? "Getting it" : m.here ? "Get it again" : "Get"}</button></div>)}
            </section>}
          </>
        )}
      </div>
    </div>
  );
});

// Starts a draft and an agent in its folder, which is told what is wanted. The draft shows beside it as it is saved.
function Make({ source, state, list, act, go }) {
  const [teams] = useTeams(source);
  const [words, setWords] = useState(""), [kind, setKind] = useState(null), [busy, setBusy] = useState(false), [said, setSaid] = useState("");
  const found = teams ? teams.agents.filter((k) => k.found) : [], first = teams && firstCrew(teams, state)[0];
  const by = kind || (first && first.kind) || "";
  const why = !teams ? "" : !teams.starting ? "This page may not start agents: \"page_can_start\" is off in Lillignode's settings." : !found.length ? "No agent is set up on this computer yet." : "";
  const make = async (e) => {
    e.preventDefault();
    setBusy(true); setSaid("");
    let name = nameFrom(words).replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "my-mod";
    while (list.some((m) => m.id === name || m.id === "drafts/" + name)) name = nextName(name);
    const made = await act({ action: "make", id: name });
    const failed = made.outcome !== "sent" ? made.words : await go(teams.starting, {
      folder: made.folder, create: false, members: [{ kind: by, name: member(by, [], state).name, model: "" }],
      first_message: "Make a mod for the Lillignode page, in this folder. Read AGENTS.md here first: it says how. I am watching the page change as you save, so save often. What I want: " + words.trim(),
    });
    setBusy(false); setSaid(failed);
  };
  return (
    <section aria-label="Make one">
      <form className="maker" onSubmit={make}>
        <textarea rows={2} value={words} aria-label="How should Lillignode look and work for you?" placeholder="How should Lillignode look and work for you?" onChange={(e) => setWords(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); e.currentTarget.form.requestSubmit(); } }} />
        <div className="parts">
          <select value={by} aria-label="Who makes it" onChange={(e) => setKind(e.target.value)}>{found.map((k) => <option key={k.name}>{k.name}</option>)}</select>
          <button type="submit" className="btn pri" disabled={busy || !words.trim() || !!why || !by}>{busy ? "Starting" : "Make it"}</button>
        </div>
      </form>
      <p className="note" role="status">{said || why || "An agent makes it while you watch the page change. Keep telling it what to change, then lock the layout and work in it."}</p>
    </section>
  );
}
