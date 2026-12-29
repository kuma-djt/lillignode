import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { Add, callable } from "./Add.jsx";
import { lift, TICK } from "./feel.js";
import { Drawn, kindOf } from "./signs.jsx";

const MOST_BYTES = 10 * 1024 * 1024, MOST_FILES = 10;
const EMPTY = { text: "", files: [] };
let added = 0;
// What was typed or added and not sent, by agent, so that choosing another agent loses nothing. A box reads it from
// here: a file may still be on its way when another agent is chosen, and arrive once this one is chosen again.
const drafts = new Map(), boxes = new Set();
const onDraft = (read) => { boxes.add(read); return () => boxes.delete(read); };
const putDraft = (key, part) => {
  const d = drafts.get(key) || EMPTY;
  drafts.set(key, { ...d, ...part(d) });
  for (const read of boxes) read();
};
// Words for an agent's message box, for the user to send. They go under what is there already.
export const draftFor = (key, text) => putDraft(key, (d) => ({ text: d.text ? d.text + "\n" + text : text }));

const size = (n) => (n < 1024 ? n + " bytes" : n < 1048576 ? Math.round(n / 1024) + " KB" : (n / 1048576).toFixed(1) + " MB");
const hasFiles = (e) => [...e.dataTransfer.types].includes("Files");

// The message box: words, files added to them, and the agent's own skills and tools to call. What is sent is
// what the box shows, then the path of each file.
export function Message({ agent, source, canType, act, busy, said, agree, forget }) {
  const draft = useSyncExternalStore(onDraft, () => drafts.get(agent.key) || EMPTY);
  const [menu, setMenu] = useState(null); // "add" from the button, "typed" from the mark, "left" once Escape left what was typed
  const [has, setHas] = useState(null);
  const [over, setOver] = useState(false);
  const [went, setWent] = useState(0); // counts what was sent, and is 0 again a moment after
  const form = useRef(null), box = useRef(null), pick = useRef(null), rows = useRef(null);
  const { text, files } = draft;
  const mark = kindOf(agent).skill_mark;
  const why = !canType ? "This page cannot type to your agents: \"page_can_type\" is off in Lillignode's settings." : !agent.running ? agent.name + " has stopped, so nothing can be sent to it." : null;

  useLayoutEffect(() => { const b = box.current; b.style.height = "0"; b.style.height = Math.min(140, b.scrollHeight) + "px"; }, [text]);
  const change = (part) => putDraft(agent.key, part);
  const open = (how) => { if (!menu) source.about(agent.key).then(setHas); setMenu(how); };
  const write = (t) => {
    change(() => ({ text: t }));
    forget();
    if (mark && t.startsWith(mark) && !/\s/.test(t)) { if (menu !== "left") open("typed"); } else if (menu) setMenu(null);
  };

  const attach = (list) => {
    setMenu(null); forget();
    for (const file of [...list].slice(0, MOST_FILES - (drafts.get(agent.key) || EMPTY).files.length)) {
      const id = ++added, put = (part) => change((d) => ({ files: d.files.map((f) => (f.id === id ? { ...f, ...part } : f)) }));
      const large = file.size > MOST_BYTES;
      change((d) => ({ files: [...d.files, { id, name: file.name, size: file.size, problem: large ? "Over 10 MB." : null }] }));
      if (!large) source.attach(file).then((heard) => put(heard.outcome === "sent" ? { path: heard.path } : { problem: heard.words }));
    }
    box.current.focus();
  };
  const taken = useRef(attach);
  taken.current = why ? null : attach;
  // A file let go anywhere on the agent's pane goes to its message.
  useEffect(() => {
    const pane = form.current.closest(".pane");
    const on = {
      dragover: (e) => { if (hasFiles(e) && taken.current) { e.preventDefault(); e.stopPropagation(); setOver(true); } },
      dragleave: (e) => { if (!pane.contains(e.relatedTarget)) setOver(false); },
      drop: (e) => { setOver(false); if (hasFiles(e) && taken.current) { e.preventDefault(); e.stopPropagation(); taken.current(e.dataTransfer.files); } },
    };
    for (const n in on) pane.addEventListener(n, on[n]);
    return () => { for (const n in on) pane.removeEventListener(n, on[n]); };
  }, []);

  const late = files.some((f) => !f.path && !f.problem), bad = files.find((f) => f.problem);
  const ready = (text.trim() || files.length > 0) && !late && !bad && !busy && !why;
  const send = (agreed) => {
    if (!ready) return;
    const whole = [text.trim(), files.map((f) => `Attached file: "${f.path}"`).join("\n")].filter(Boolean).join("\n\n");
    setMenu(null);
    const go = lift(box.current.parentElement);
    // What was written or added while this was on its way stays in the box.
    const unsent = (d) => ({ text: d.text.startsWith(text) ? d.text.slice(text.length).trimStart() : d.text, files: d.files.filter((f) => !files.some((one) => one.id === f.id)) });
    act({ text: whole, agreed }).then((heard) => { if (heard.outcome === "sent") { go(); setWent((n) => n + 1); change(unsent); } });
  };
  useEffect(() => { if (!went) return undefined; const timer = setTimeout(() => setWent(0), 1200); return () => clearTimeout(timer); }, [went]);
  // A skill is called at the start of a message, so it takes the place of one called there already.
  const call = (one) => {
    const rest = menu === "typed" ? "" : text;
    const calls = one.skill ? mark + one.name + " " : "Use the tools of " + one.name + " to ";
    const first = rest.match(/^\S+/), other = one.skill && first && callable(has).some((s) => s.skill && mark + s.name === first[0]);
    change(() => ({ text: one.skill ? calls + (other ? rest.slice(first[0].length).trimStart() : rest) : rest ? rest.trimEnd() + " " + calls : calls }));
    setMenu(null);
    box.current.focus();
  };
  const close = () => { setMenu(menu === "typed" ? "left" : null); box.current.focus(); };

  return (
    <form ref={form} className="message" onSubmit={(e) => { e.preventDefault(); send(false); }}>
      {over && <div className="drop">Let go to add it to your message to {agent.name}</div>}
      <p className="said" role="status">{why || (bad ? bad.name + " was not added: " + bad.problem + " Remove it to send." : late ? "Adding the file." : said)}{agree && <><button type="button" className="btn sec" onClick={() => send(true)}>Send it anyway</button><button type="button" className="btn qui" onClick={forget}>Do not send</button></>}</p>
      {(menu === "add" || menu === "typed") && <Add ref={rows} agent={agent} has={has} mark={mark} typed={menu === "typed" ? text.slice(mark.length) : null} call={call} attach={() => pick.current.click()} full={files.length >= MOST_FILES} close={close} />}
      <div className="box">
        {files.length > 0 && <ul className="files" aria-label="Files added">{files.map((f) => (
          <li key={f.id} className={f.problem ? "bad" : f.path ? "" : "late"}><span>{f.name}</span><span className="quiet">{f.problem || size(f.size)}</span>
            <button type="button" aria-label={"Remove " + f.name} title="Remove" onClick={() => change((d) => ({ files: d.files.filter((x) => x.id !== f.id) }))}><svg width="10" height="10" viewBox="0 0 10 10" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M1 1l8 8M9 1 1 9" /></svg></button></li>
        ))}</ul>}
        <button type="button" className="btn qui tool add" disabled={!!why} aria-expanded={menu === "add"} aria-label="Add a file, a skill or a tool" title="Add a file, a skill or a tool" onClick={() => (menu === "add" ? close() : open("add"))}>
          <svg width="16" height="16" viewBox="0 0 16 16" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true"><path d="M8 3v10M3 8h10" /></svg>
        </button>
        <input ref={pick} type="file" multiple hidden onChange={(e) => { attach(e.target.files); e.target.value = ""; }} />
        <textarea ref={box} rows={1} value={text} disabled={!!why} placeholder={"Message " + agent.name} aria-label={"Message " + agent.name} onChange={(e) => write(e.target.value)}
          onPaste={(e) => { if (e.clipboardData.files.length && !e.clipboardData.types.includes("text/plain")) { e.preventDefault(); attach(e.clipboardData.files); } }}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing || (menu === "typed" && rows.current && rows.current.key(e))) return;
            if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(false); }
          }} />
        <button type="submit" className={"btn pri send" + (busy ? " going" : "")} disabled={!ready}>{went && !ready ? <><Drawn svg={TICK} />Sent</> : "Send"}</button>
      </div>
    </form>
  );
}
