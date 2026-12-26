import { useState } from "react";

// Standing instructions typed and not saved, by agent, kept while this is closed.
const unsaved = new Map();

// What the user can change about one agent: its name, its standing instructions, and taking it out,
// which is asked first.
export function Edit({ agent, source, close, model, say }) {
  const [name, setName] = useState(agent.name), [words, setWords] = useState(unsaved.get(agent.key) ?? (agent.instructions || ""));
  const [said, setSaid] = useState(""), [busy, setBusy] = useState(false), [asked, setAsked] = useState(null);
  const saved = agent.instructions || "";
  const write = (text) => { if (text === saved) unsaved.delete(agent.key); else unsaved.set(agent.key, text); setWords(text); };
  const save = async () => { if ((await change("instructions", words)).outcome === "sent") unsaved.delete(agent.key); };
  // Closed with words not saved, that is said: they are here when this is opened again.
  const done = () => { if (unsaved.has(agent.key)) say(`${agent.name}'s new instructions are not saved yet. They wait under Edit.`); close(); };
  const change = async (action, text) => {
    setBusy(true);
    const heard = await source.seat(action, agent, text);
    setBusy(false);
    if (heard.outcome === "ask") setAsked(heard.words);
    else setSaid(heard.words);
    return heard;
  };
  return (
    <section className="ask edit" aria-label={"Edit " + agent.name} onKeyDown={(e) => { if (e.key === "Escape") done(); }}>
      <form onSubmit={(e) => { e.preventDefault(); change("rename", name.trim()); }}>
        <label>Name<span className="line-of"><input autoFocus value={name} maxLength={40} spellCheck={false} onChange={(e) => setName(e.target.value)} /><button type="submit" className="btn sec" disabled={busy || !name.trim() || name.trim() === agent.name}>Rename</button></span></label>
      </form>
      <label>Standing instructions, sent as its first message each time it starts a new conversation
        <textarea rows={3} value={words} maxLength={4000} placeholder="For example: Run the tests before you say a change is done." onChange={(e) => write(e.target.value)} /></label>
      <div className="acts">
        <button type="button" className="btn sec" disabled={busy || words === saved} onClick={save}>Save instructions</button>
        {agent.vendor && <button type="button" className="btn sec" onClick={() => model(agent.kind_name)}>Its model and skills</button>}
        {!asked && <button type="button" className="btn qui" disabled={busy} onClick={() => change("remove-ask")}>Remove {agent.name}</button>}
        <button type="button" className="btn qui end" onClick={done}>Done</button>
      </div>
      {asked && <div role="alert"><p>{asked}</p><div className="acts"><button type="button" className="btn pri" disabled={busy} onClick={() => change("remove")}>Remove it</button><button type="button" className="btn sec" onClick={() => setAsked(null)}>Keep it</button></div></div>}
      {said && <p className="quiet" role="status">{said}</p>}
    </section>
  );
}
