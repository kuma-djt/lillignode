import { useState } from "react";

// A setup's name, who is in it, which of them leads, and whether its first message is sent again.
export function Crew({ first, names, done, close, word, children }) {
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
export function Save({ project, act, close }) {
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
