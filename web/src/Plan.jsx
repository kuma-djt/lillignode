import { memo, useEffect, useRef, useState } from "react";
import { forYou, needing } from "./progress.js";
import { Node, progOf } from "./signs.jsx";

// Characters that do not show are named: what is approved is exactly what is read.
const plain = (words) => words.replace(/[\u00AD\u034F\u061C\u115F\u1160\u180B-\u180F\u200B-\u200F\u2028-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]|[\u{E0000}-\u{E0FFF}]/gu, (c) => "[U+" + c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0") + "]");
const line = (words) => plain(words).split("\n")[0].replace(/^(Do|Result): /, "");
const rest = (words) => plain(words).split("\n").slice(1).join("\n").trim();
const Sign = ({ step: s }) => <Node state={s.state} shape={s.agent ? progOf(s.agent) : null} small lead={false} />;

// A step's own line. A card that waits is quoted as it is; what was handed on is read without its first word.
export const headline = (s) => (s.card && s.card.id === s.id ? plain(s.words).split("\n")[0] : line(s.words));

// Whether what the buttons are for changed a moment ago: another may have come under the pointer.
export const JUST_CHANGED = "The list had only just changed, so that press was not taken. Read it, then press again.";
export function useJustChanged(sign) {
  const since = useRef({ sign, at: 0 });
  useEffect(() => { if (since.current.sign !== sign) since.current = { sign, at: Date.now() }; }, [sign]);
  return () => Date.now() - since.current.at < 700;
}

// What a step needs from the user, under its line: the exact words, who they are from, and the buttons.
export function Needed({ step: s, act, busy, can, choose }) {
  const c = s.card;
  if (!c) return <div className="acts"><button type="button" className="btn sec" onClick={() => choose(s.asks)}>Show {s.asks.name}</button></div>;
  const x = c.extra || {}, mine = forYou(c), words = c.id === s.id ? rest(c.words) : plain(c.words);
  const button = (label, kind, action, more) => <button key={label} type="button" className={"btn " + kind} disabled={busy} onClick={() => act({ action, id: c.id, check: c.check, ...more })}>{label}</button>;
  return (
    <>
      {words && <p className="words">{words}</p>}
      <p className="quiet">{c.from ? "Says it is from " + c.from : "Sender not said"}{c.state === "not-sent" && ". Not sent: " + c.why}</p>
      {can && (
        <div className="acts">
          {x.finished && button("Accept it", "pri", "accept")}
          {x.start || x.finished || x.crew_talk ? <a className="btn sec" href="next">Open it on the Board</a>
            : !mine ? [button(`Send it to ${s.agent ? s.agent.name : c.to}`, "pri", "approve"), button("Do not send", "sec", "dismiss")]
              : x.options ? x.options.map((o, i) => button(o, x.recommended === i ? "pri" : "sec", "choose", { choice: i }))
                : button("Got it", "sec", "dismiss")}
        </div>
      )}
    </>
  );
}

// The plan, read from top to bottom: each step under what was asked, crossed off as it is finished. Folded, it is
// the steps' signs alone.
export const Plan = memo(({ state, plan, choose, hand, handle, folded, fold, tools, lost }) => {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState("");
  const body = useRef(null);
  const steps = plan.flatMap((p) => p.steps), needs = needing(plan), done = steps.filter((s) => s.state === "done").length, of = steps.filter((s) => s.state !== "dropped").length;

  const early = useJustChanged(steps.filter((s) => s.state === "need").map((s) => s.id).join());
  const act = async (what) => {
    if (early()) return setSaid(JUST_CHANGED);
    setBusy(true);
    const heard = await hand(what);
    setBusy(false);
    setSaid(heard.outcome === "sent" ? "" : heard.words);
  };
  const next = () => body.current.querySelector(".step.need").scrollIntoView({ block: "center", behavior: "smooth" });

  const grip = handle && (
    <button type="button" className="grip" {...handle} aria-label="Move the plan" title="Drag to move the plan">
      <svg width="10" height="16" viewBox="0 0 10 16" fill="currentColor" aria-hidden="true">{[3, 8, 13].flatMap((y) => [2, 8].map((x) => <circle key={x + "," + y} cx={x} cy={y} r="1.25" />))}</svg>
    </button>
  );
  const far = `${done} of ${of} done` + (needs ? `, ${needs} need${needs === 1 ? "s" : ""} you` : "");
  if (folded) {
    return (
      <header className="strip">
        {grip}
        <h1 className="gone">Plan</h1>
        <button type="button" className="signs" onClick={fold} aria-label={"Open the plan: " + far} title={"Open the plan: " + far}>
          <b>{done}/{of}</b>
          {needs > 0 && <b className="count">{needs}</b>}
          {plan.map((p) => <span key={p.key}>{p.steps.filter((s) => s.state !== "dropped").map((s) => <Sign key={s.id} step={s} />)}</span>)}
        </button>
      </header>
    );
  }
  const talks = state.crew_talk ? state.crew_talk.talks : [], lines = talks.flatMap((t) => t.lines).sort((a, b) => a.at - b.at).slice(-6);
  return (
    <>
      <header>
        {grip}
        <h1>Plan</h1>
        {needs > 0 && <button type="button" className="btn qui needs" onClick={next}>{needs} need{needs === 1 ? "s" : ""} you</button>}
        <span className="tools">{tools}</span>
      </header>
      <div className="plan" ref={body}>
        {said && <p className="quiet" role="status">{said}</p>}
        {plan.map((p) => (
          <section key={p.key} aria-label={p.name}>
            <h2><span>{p.goal ? line(p.goal) : p.name}</span><span className="far">{p.done} of {p.of}</span></h2>
            {p.by && <p className="quiet">Listed by {p.by}</p>}
            <ol>
              {p.steps.map((s) => (
                <li key={s.id} className={"step " + s.state} data-step={s.state} title={s.word}>
                  <Sign step={s} />
                  <div>
                    <p className="what"><span>{headline(s)}</span>{s.agent && <button type="button" className="who" onClick={() => choose(s.agent)} title={`${s.agent.name}: ${s.word}`}>{s.agent.name}</button>}</p>
                    <span className={s.state === "dropped" ? "quiet" : "gone"}>{s.word}</span>
                    {s.state === "need" && <Needed step={s} act={act} busy={busy} can={!!(state.handoffs && state.handoffs.token) && !lost} choose={choose} />}
                  </div>
                </li>
              ))}
            </ol>
          </section>
        ))}
        {!steps.length && <p className="quiet">{state.handoffs ? "No plan yet. When an agent hands work to another, it shows here." : "Hand-offs are off in Lillignode's settings, so there is no plan to show."}</p>}
        {lines.length > 0 && (
          <details>
            <summary>Between agents</summary>
            {talks.filter((t) => t.held).map((t) => <p className="quiet" key={t.folder}>Held in {t.folder}: {t.held}</p>)}
            {lines.map((l, i) => <p className="talk" key={l.card + i}><b>{l.from.split(" (")[0]}</b> to <b>{l.to.split(" (")[0]}</b>{l.held ? " (held)" : l.dropped ? " (not sent)" : ""}<span>{line(l.words)}</span></p>)}
          </details>
        )}
      </div>
    </>
  );
});
