import { memo, useRef, useState } from "react";
import { Drawn, Node, progOf, SIGN, stateOf, WORD } from "./signs.jsx";

// Characters that do not show are named: what is approved is exactly what is read.
const plain = (words) => words.replace(/[\u00AD\u034F\u061C\u115F\u1160\u180B-\u180F\u200B-\u200F\u2028-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]|[\u{E0000}-\u{E0FFF}]/gu, (c) => "[U+" + c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0") + "]");
const line = (words) => plain(words).split("\n")[0].replace(/^(Do|Result): /, "");
const forYou = (c) => c.to.trim().toLowerCase() === "you";
const waits = (c) => (c.state === "waiting" || c.state === "not-sent") && (!forYou(c) || !(c.extra && c.extra.finished && !c.extra.finished.waits));
const wrote = (c, a) => !!c.from && (c.from === a.label || c.from === a.name || c.from.startsWith(a.name + " ("));

// What waits for the user: agents that ask, then the cards. The list's Plan button counts the same.
export const waiting = (state) => [...state.agents.filter((a) => stateOf(a) === "need"), ...(state.handoffs ? state.handoffs.cards.filter(waits) : [])];

function Card({ card: c, to, act, busy, can }) {
  const x = c.extra || {}, mine = forYou(c);
  const does = (action, more) => () => act({ action, id: c.id, check: c.check, ...more });
  const plainCard = !x.start && !x.finished && !x.crew_talk;
  return (
    <div className="ask" data-card={c.id}>
      <Drawn className="sign" svg={SIGN.need} />
      <div>
        <p className="asked">{mine ? plain(c.words).split("\n")[0] : `Send this to ${to ? to.name : c.to}?`}</p>
        <p className="words">{mine ? plain(c.words).split("\n").slice(1).join("\n").trim() : plain(c.words)}</p>
        <p className="quiet">{c.from ? "Says it is from " + c.from : "Sender not said"}{c.state === "not-sent" && ". Not sent: " + c.why}</p>
        {can && (
          <div className="acts">
            {!plainCard && <a className="btn sec" href="next">Answer it on the Board</a>}
            {plainCard && !mine && <><button type="button" className="btn pri" disabled={busy} onClick={does("approve")}>Send it</button><button type="button" className="btn sec" disabled={busy} onClick={does("dismiss")}>Do not send</button></>}
            {plainCard && mine && x.options && x.options.map((o, i) => <button key={i} type="button" className={"btn " + (x.recommended === i ? "pri" : "sec")} disabled={busy} onClick={does("choose", { choice: i })}>{o}</button>)}
            {plainCard && mine && !x.options && <button type="button" className="btn sec" disabled={busy} onClick={does("dismiss")}>Got it</button>}
          </div>
        )}
      </div>
    </div>
  );
}

// A hand-off's own state, until it is typed; from then on how its agent stands now, which is not proof that
// this one piece of work is finished.
const STEP = { waiting: "Waits for you", "not-sent": "Waits for you", held: "Going", sending: "Going" };
function Step({ card: c, to, choose }) {
  const state = c.state === "sent" ? (to ? stateOf(to) : null) : STEP[c.state] === "Going" ? null : "need";
  const words = c.state !== "sent" ? STEP[c.state] : to ? WORD[state] : "Sent";
  return (
    <button type="button" className="step" disabled={!to} onClick={() => choose(to)} title={to ? "Show " + to.name : undefined}>
      {to ? <Node state={state === "need" && c.state !== "sent" ? stateOf(to) : state || stateOf(to)} shape={progOf(to)} small lead={false} /> : <span />}
      <span className="what"><b>{to ? to.name : c.to}</b> {line(c.words)}</span>
      <span className={"doing " + state}>{words}</span>
    </button>
  );
}

// What waits for the user, what each lead was asked and handed on, and what the agents said to each other.
export const Plan = memo(({ state, choose, hand, handle, close, lost }) => {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState("");
  const { agents, handoffs, crew_talk: talk } = state;
  const cards = handoffs ? handoffs.cards : [];
  const agentOf = (c) => agents.find((a) => a.label === (c.sent_to || c.to_label)) || agents.find((a) => a.name === c.to || a.label === c.to);
  const asking = agents.filter((a) => stateOf(a) === "need"), mine = cards.filter(waits);

  // A press just after the cards changed is not taken: another card may have come under the pointer.
  const sign = mine.map((c) => c.id + c.state).join() + "|" + asking.map((a) => a.key).join(), since = useRef({ sign, at: 0 });
  if (since.current.sign !== sign) since.current = { sign, at: Date.now() };
  const act = async (what) => {
    if (Date.now() - since.current.at < 700) return setSaid("The list had only just changed, so that press was not taken. Read it, then press again.");
    setBusy(true);
    const heard = await hand(what);
    setBusy(false);
    setSaid(heard.outcome === "sent" ? "" : heard.words);
  };

  const steps = cards.filter((c) => !forYou(c) && c.state !== "dismissed");
  const from = agents.map((a) => ({ agent: a, asked: (a.asked || []).at(-1), steps: steps.filter((c) => wrote(c, a)) })).filter((g) => g.steps.length || (g.agent.lead && g.asked));
  const others = steps.filter((c) => !agents.some((a) => wrote(c, a)));
  const lines = talk ? talk.talks.flatMap((t) => t.lines).sort((a, b) => a.at - b.at).slice(-6) : [];
  const held = talk ? talk.talks.filter((t) => t.held) : [];

  return (
    <>
      <header>
        <button type="button" className="grip" {...handle} aria-label="Move the plan" title="Drag to move the plan">
          <svg width="10" height="16" viewBox="0 0 10 16" fill="currentColor" aria-hidden="true">{[3, 8, 13].flatMap((y) => [2, 8].map((x) => <circle key={x + "," + y} cx={x} cy={y} r="1.25" />))}</svg>
        </button>
        <h1>Plan</h1>
        <span className="tools">{close}</span>
      </header>
      <div className="plan">
        <section aria-label="Needs you">
          <h2>Needs you</h2>
          {asking.map((a) => (
            <div className="ask" key={a.key}>
              <Drawn className="sign" svg={SIGN.need} />
              <div><p className="asked">{a.name}</p><p className="words">{(a.question && a.question.text) || a.words}</p>
                <div className="acts"><button type="button" className="btn sec" onClick={() => choose(a)}>Show {a.name}</button></div></div>
            </div>
          ))}
          {mine.map((c) => <Card key={c.id} card={c} to={agentOf(c)} act={act} busy={busy} can={!!(handoffs && handoffs.token) && !lost} />)}
          {!asking.length && !mine.length && <p className="quiet">Nothing waits for you.</p>}
          <p className="quiet" role="status">{said}</p>
        </section>
        <section aria-label="Work handed out">
          <h2>Work handed out</h2>
          {from.map(({ agent, asked, steps: own }) => (
            <div className="goal" key={agent.key}>
              <p>{asked ? <><b>{line(asked.words)}</b> <span className="quiet">asked of {agent.name}</span></> : <b>Handed on by {agent.name}</b>}</p>
              {own.map((c) => <Step key={c.id} card={c} to={agentOf(c)} choose={choose} />)}
            </div>
          ))}
          {others.map((c) => <Step key={c.id} card={c} to={agentOf(c)} choose={choose} />)}
          {!from.length && !others.length && <p className="quiet">{handoffs ? "No plan yet. When an agent hands work to another, it shows here." : "Hand-offs are off in Lillignode's settings, so there is no plan to show."}</p>}
        </section>
        {talk && (
          <section aria-label="Between agents">
            <h2>Between agents</h2>
            {held.map((t) => <p className="quiet" key={t.folder}>Held in {t.folder}: {t.held}</p>)}
            {lines.map((l, i) => <p className="talk" key={l.card + i}><b>{l.from.split(" (")[0]}</b> to <b>{l.to.split(" (")[0]}</b>{l.held ? " (held)" : l.dropped ? " (not sent)" : ""}<span>{line(l.words)}</span></p>)}
            {!lines.length && <p className="quiet">No messages yet.</p>}
          </section>
        )}
      </div>
    </>
  );
});
