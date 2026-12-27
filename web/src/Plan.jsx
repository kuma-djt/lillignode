import { memo, useEffect, useRef, useState } from "react";
import { Card, plain, useHand } from "./Card.jsx";
import { land } from "./feel.js";
import { Grip } from "./Pane.jsx";
import { forYou, needing } from "./progress.js";
import { Node, progOf } from "./signs.jsx";

export const line = (words) => plain(words).split("\n")[0].replace(/^(Do|Result): /, "");
const passed = (s) => s.state === "done" || s.state === "dropped";
// A step's sign. It lands anew when the step comes to stand otherwise: an answer given, or work finished.
function Sign({ step: s }) {
  const at = useRef(null), was = useRef(s.state);
  useEffect(() => { if (was.current !== s.state) { was.current = s.state; land(at.current); } }, [s.state]);
  return <span className="lands" ref={at}><Node state={s.state} shape={s.agent ? progOf(s.agent) : null} small lead={false} /></span>;
}
// Where a project's steps lead: a flag, filled once none is left.
const Flag = ({ left }) => <span className={"flag" + (left ? "" : " there")}><svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 11V1.500M3 2h6.500L7.800 4.300 9.500 6.600H3" /></svg></span>;

// What the agents of one project said to each other, whether their hand-offs go at once or wait for the user, and
// Pause, which holds every message there until Resume.
function Talk({ talk: t, bounds, act, busy, can }) {
  const [open, setOpen] = useState(false); // it opens by itself when held, and stays open after
  const near = [t.in_a_row && t.in_a_row.n > 1 && `${t.in_a_row.a} and ${t.in_a_row.z}, ${t.in_a_row.n} of ${bounds.turns} in a row`, t.quiet > 1 && `${t.quiet} of ${bounds.no_progress} with no file changed`].filter(Boolean);
  return (
    <details className="between" open={open || !!t.held} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>Between agents in {t.folder.split(/[\\/]/).pop()}: {t.count} of {t.limit}</summary>
      {t.held && <p>Held: {t.held}</p>}
      {near.length > 0 && <p className="quiet">{near.join(". ")}</p>}
      <p className="quiet">{t.auto ? "Hand-offs here go at once. Money, publishing and common delete words still ask, but not every case is caught." : "You approve each hand-off here."}</p>
      {can && (
        <div className="acts">
          <button type="button" className="btn sec" disabled={busy} onClick={() => act({ action: t.auto ? "crew-ask" : "crew-pass", to: t.folder })}>{t.auto ? "Ask me first" : "Send at once"}</button>
          <button type="button" className="btn sec" disabled={busy} onClick={() => act({ action: t.held ? "crew-resume" : "crew-pause", to: t.folder })}>{t.held ? "Resume" : "Pause"}</button>
        </div>
      )}
      {t.lines.slice(-6).map((l, i) => <p className="talk" key={l.card + i}><b>{l.from.split(" (")[0]}</b> to <b>{l.to.split(" (")[0]}</b>{l.held ? " (held)" : l.dropped ? " (not sent)" : ""}<span>{line(l.words)}</span></p>)}
    </details>
  );
}

// The plan, read from top to bottom: a line runs from step to step, solid as far as they are finished, and ends at
// what was asked, which stays in view at the foot. Folded, it is the steps' signs alone. `beside` has the agent of each card that an open pane shows: here such a card has only the
// way to that pane, so nothing is asked twice.
export const Plan = memo(({ state, plan, beside, choose, hand, handle, folded, fold, tools, lost }) => {
  const [shown, setShown] = useState(null); // the finished step whose record is open
  const body = useRef(null);
  const steps = plan.flatMap((p) => p.steps), needs = needing(plan), done = steps.filter((s) => s.state === "done").length, of = steps.filter((s) => s.state !== "dropped").length;

  const { act, busy, said } = useHand(hand, steps.filter((s) => s.state === "need").map((s) => s.id).join());
  const can = !!(state.handoffs && state.handoffs.token) && !lost;
  const next = () => body.current.querySelector(".step.need").scrollIntoView({ block: "center", behavior: "smooth" });

  const grip = <Grip handle={handle} label="Move the plan" />;
  const far = `${done} of ${of} done` + (needs ? `, ${needs} need${needs === 1 ? "s" : ""} you` : "");
  if (folded) {
    return (
      <header className="strip">
        {grip}
        <h1 className="gone">Plan</h1>
        <button type="button" className="signs" onClick={fold} aria-label={"Open the plan: " + far} title={"Open the plan: " + far}>
          <b>{done}/{of}</b>
          {needs > 0 && <b className="count">{needs}</b>}
          {plan.map((p) => <span key={p.key}>{p.steps.filter((s) => s.state !== "dropped").map((s) => <span key={s.id} className={"stop" + (passed(s) ? " passed" : "")}><Sign step={s} /></span>)}<Flag left={p.of - p.done} /></span>)}
        </button>
      </header>
    );
  }
  // Every project where one agent can write to another. The program lists only those where something was said or
  // chosen, each by its folder as shown, with ~ for the home folder.
  const folders = state.agents.map((a) => a.folder_shown), crew = state.crew_talk;
  const talks = crew ? [...new Set(folders.filter((f, i) => folders.indexOf(f) !== i))].map((folder) => crew.talks.find((t) => t.folder === folder) || { folder, count: 0, limit: crew.bounds.messages, quiet: 0, auto: true, lines: [] }) : [];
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
        {plan.map((p) => {
          const next = p.steps.find((s) => s.state === "idle" && !s.agent), left = p.of - p.done;
          return (
          <section key={p.key} aria-label={p.name}>
            <h2><span>{p.name}</span><span className="far">{p.done} of {p.of}</span></h2>
            {p.by && <p className="quiet">Listed by {p.by}</p>}
            <ol>
              {p.steps.map((s) => (
                <li key={s.id} className={"step " + s.state + (passed(s) ? " passed" : "")} data-step={s.state} title={s.word}>
                  <Sign step={s} />
                  <div>
                    <p className="what"><span>{s.card && s.card.id === s.id && !forYou(s.card) && !beside.has(s.card.id) ? `Send this to ${s.card.to_label || s.card.to}?` : line(s.words)}</span>{s.agent && <button type="button" className="who" onClick={() => choose(s.agent)} title={`${s.agent.name}: ${s.word}`}>{s.agent.name}</button>}</p>
                    <span className={s.state === "dropped" ? "quiet" : s.state === "work" || s === next ? "doing " + s.state : "gone"}>{s === next ? "Next" : s.word}</span>
                    {s.state === "need" && (s.card && !beside.has(s.card.id) ? <Card card={s.card} act={act} busy={busy} can={can} titled={s.card.id === s.id && forYou(s.card)} />
                      : <div className="acts"><button type="button" className="btn sec" onClick={() => choose(s.card ? beside.get(s.card.id) : s.asks)}>Show {(s.card ? beside.get(s.card.id) : s.asks).name}</button></div>)}
                    {s.record && <button type="button" className="btn qui more" aria-expanded={shown === s.id} onClick={() => setShown(shown === s.id ? null : s.id)}>{shown === s.id ? "Close its result" : "Show its result"}</button>}
                    {s.record && shown === s.id && <Card card={s.record} act={act} busy={busy} can={can} titled />}
                  </div>
                </li>
              ))}
              <li className="end"><Flag left={left} /><div>{p.goal && <p className="goal">{line(p.goal)}</p>}<p className="quiet">{left ? `${left} ${left === 1 ? "step" : "steps"} to go` : "Every step is done"}</p></div></li>
            </ol>
          </section>
          );
        })}
        {!steps.length && <p className="quiet">{state.handoffs ? "No plan yet. When an agent hands work to another, it shows here." : "Hand-offs are off in Lillignode's settings, so there is no plan to show."}</p>}
        {talks.map((t) => <Talk key={t.folder} talk={t} bounds={state.crew_talk.bounds} act={act} busy={busy} can={can} />)}
      </div>
    </>
  );
});
