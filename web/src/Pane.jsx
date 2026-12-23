import { memo, useLayoutEffect, useRef, useState } from "react";
import { Drawn, modelWord, SIGN, stateOf, WORD } from "./signs.jsx";
import { Screen } from "./Screen.jsx";

// The question an agent asks, with its own options. Pressing one answers in its screen.
function Question({ agent, answer, busy }) {
  const q = agent.question;
  if (!agent.needs_you) return null;
  return (
    <section className="ask" aria-label={agent.name + " needs you"}>
      <Drawn className="sign" svg={SIGN.need} />
      <div>
        <p className="asked">{(q && q.text) || agent.words}</p>
        {q && q.context.length > 0 && <pre className="about">{q.context.join("\n")}</pre>}
        {q && q.certain
          ? <div className="acts">{q.choices.map((c) => <button key={c.key} type="button" disabled={busy} className={"btn " + (c.marked ? "pri" : "sec")} title={c.detail || undefined} onClick={() => answer({ answer: c.key, check: q.check })}>{c.label}</button>)}</div>
          : <p className="quiet">Lillignode could not read its options with certainty. Answer with a message below.</p>}
      </div>
    </section>
  );
}

// What was typed and not sent, by agent, so that choosing another agent loses nothing.
const drafts = new Map();

function Message({ agent, canType, act, busy, said, agree, forget }) {
  const [text, setText] = useState(() => drafts.get(agent.key) || "");
  const box = useRef(null);
  useLayoutEffect(() => { const b = box.current; b.style.height = "0"; b.style.height = Math.min(140, b.scrollHeight) + "px"; }, [text]);
  const keep = (t) => { drafts.set(agent.key, t); setText(t); };
  const write = (t) => { keep(t); forget(); };
  const why = !canType ? "This page cannot type to your agents: \"page_can_type\" is off in Lillignode's settings." : !agent.running ? agent.name + " has stopped, so nothing can be sent to it." : null;
  const send = (agreed) => { if (text.trim() && !busy && !why) act({ text, agreed }).then((heard) => { if (heard.outcome === "sent") keep(""); }); };
  return (
    <form className="message" onSubmit={(e) => { e.preventDefault(); send(false); }}>
      <p className="said" role="status">{why || said}{agree && <><button type="button" className="btn sec" onClick={() => send(true)}>Send it anyway</button><button type="button" className="btn qui" onClick={forget}>Do not send</button></>}</p>
      <div className="box">
        <textarea ref={box} rows={1} value={text} disabled={!!why} placeholder={"Message " + agent.name} aria-label={"Message " + agent.name} onChange={(e) => write(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); send(false); } }} />
        <button type="submit" className="btn pri" disabled={!text.trim() || busy || !!why}>Send</button>
      </div>
    </form>
  );
}

// A pane's own button: a sign, its words on hover and for a screen reader.
export const Tool = ({ label, d, onClick }) => (
  <button type="button" className="btn qui tool" aria-label={label} title={label} onClick={onClick}>
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={d} /></svg>
  </button>
);

// One agent: who it is and how it stands, its screen, its question, and a message to it.
export const Pane = memo(({ agent, screen, canType, send, handle, pane, many, canClose, canSplit, does }) => {
  const [busy, setBusy] = useState(false);
  const [heard, setHeard] = useState(null);
  const state = stateOf(agent);
  const act = async (what) => {
    setBusy(true);
    const answer = await send(agent.key, what);
    setBusy(false);
    setHeard(answer);
    return answer;
  };
  return (
    <>
      <header>
        <button type="button" className="grip" {...handle} aria-label={"Move " + agent.name + "'s pane"} title="Drag to move this pane">
          <svg width="10" height="16" viewBox="0 0 10 16" fill="currentColor" aria-hidden="true">{[3, 8, 13].flatMap((y) => [2, 8].map((x) => <circle key={x + "," + y} cx={x} cy={y} r="1.25" />))}</svg>
        </button>
        <h1>{agent.name}</h1>
        <span className="quiet where">{agent.folder}</span>
        <span className="state"><Drawn className="sign" svg={SIGN[state]} />{WORD[state]}</span>
        <span className="quiet model">{[agent.vendor && agent.kind_name, agent.model && modelWord(agent, false)].filter(Boolean).join(", ")}</span>
        <span className="tools">
          {canSplit && <Tool label="Make room beside it" d="M2 3h12v10H2zM8 3v10" onClick={() => does.room(pane)} />}
          {many && <Tool label="Fill the window" d="M9.5 2.5h4v4M6.5 13.5h-4v-4M13 3 9 7M3 13l4-4" onClick={() => does.fill(pane)} />}
          {canClose && <Tool label="Close this pane" d="M4 4l8 8M12 4l-8 8" onClick={() => does.close(pane)} />}
        </span>
      </header>
      <Screen screen={screen} name={agent.name} />
      <Question agent={agent} answer={act} busy={busy || !canType} />
      <Message agent={agent} canType={canType} act={act} busy={busy} said={busy ? "Sending." : heard ? heard.words : ""} agree={!busy && heard && heard.outcome === "ask"} forget={() => setHeard(null)} />
    </>
  );
});
