import { memo, useCallback, useEffect, useRef, useState } from "react";
import { asks, Card, useHand } from "./Card.jsx";
import { Edit } from "./Edit.jsx";
import { usePress } from "./feel.js";
import { Message } from "./Message.jsx";
import { forYou } from "./progress.js";
import { Drawn, kindOf, modelWord, SIGN, SignIn, signedOut, stateOf, WORD } from "./signs.jsx";
import { Screen } from "./Screen.jsx";

// What went wrong for an agent, in words, or "" once it no longer holds.
const wrong = (what, { name, kind_name: kind, needs_you: asks, running }, wordsBack) => ({
  "first-message-not-sent": `Your first message to ${name} was not sent.${wordsBack ? " Its words are in the message box." : ""}`,
  "trust-not-answered": asks ? `Lillignode could not answer ${name}'s trust question. Choose here.` : running ? "" : `${name} stopped at its trust question, so it did not start.`,
  "choice-not-pressed": asks ? `Lillignode did not press Enter for ${name}: its screen never showed that option chosen. Choose again, or answer on its screen.` : "",
  "no-crew-tools": `${name} has no crew tools: ${kind} did not start Lillignode's connector for it. It can still work. To give it the tools, start it again.`,
}[what] || "");

// The question an agent asks, with its own options. Pressing one answers in its screen.
export function Question({ agent, answer, busy }) {
  const q = agent.question, [pressed, onPress] = usePress();
  if (!agent.needs_you) return null;
  return (
    <section className="ask" aria-label={agent.name + " needs you"}>
      <Drawn className="sign" svg={SIGN.need} />
      <div>
        <p className="asked">{(q && q.text) || agent.words}</p>
        {q && q.context.length > 0 && <pre className="about">{q.context.join("\n")}</pre>}
        {q && q.about === "trust-folder" && <p className="quiet">{agent.kind_name} keeps your answer, not Lillignode.</p>}
        {q && q.about === "its-screen" ? <p className="quiet">Lillignode cannot press its buttons, {q.choices.map((c) => `"${c.label}"`).join(" and ")}. Click its screen above and choose there.</p> : q && q.certain
          ? <div className="acts">{q.choices.map((c) => <button key={c.key} type="button" disabled={busy} className={"btn " + (c.marked ? "pri" : "sec") + (pressed === c.key ? " going" : "")} onClick={(e) => onPress(e, c.key, () => answer({ answer: c.key, check: q.check }))}>{c.label}{c.detail && <span className="does">{c.detail}</span>}</button>)}</div>
          : <p className="quiet">{q && q.about === "in-its-words" ? "It asked in its own words. Answer it with a message." : q && q.about === "could-not-run" ? "Its own record says so. See why on its screen, choose there what it may do (/permissions), then ask it again." : <>Lillignode could not read its options with certainty. Click its screen above and answer there.</>}</p>}
        {q && q.certain && q.choices.some((c) => c.stops_asking) && <p className="quiet">{q.choices.filter((c) => c.stops_asking).map((c) => `"${c.label}" stops ${c.stops_asking === "always" ? "every later ask" : "asks until it restarts"}`).join(". ")}: {agent.name} then runs without you.</p>}
      </div>
    </section>
  );
}

// What this agent raised and waits for the user: the oldest first, one at a time.
function Waiting({ agent, cards, hand, can }) {
  const [c] = cards, { act, busy, said } = useHand(hand, c.id);
  return (
    <section className="ask" aria-label={"Waiting for you from " + agent.name}>
      <Drawn className="sign" svg={SIGN.need} />
      <div className="waits">
        <p className="asked">{asks(c)}{cards.length > 1 && <span className="quiet"> 1 of {cards.length}</span>}</p>
        <Card key={c.id} card={c} act={act} busy={busy} can={can} titled={forYou(c)} />
        {said && <p className="quiet" role="status">{said}</p>}
      </div>
    </section>
  );
}

// What a pane is dragged by. On a small screen, the way back out of it; or nothing.
export const Grip = ({ handle, label, back }) => (back ? <Tool label="Back to your agents" d="M10 3 5 8l5 5" onClick={back} /> : handle &&
  <button type="button" className="grip" {...handle} aria-label={label} title="Drag to move this pane">
    <svg width="10" height="16" viewBox="0 0 10 16" fill="currentColor" aria-hidden="true">{[3, 8, 13].flatMap((y) => [2, 8].map((x) => <circle key={x + "," + y} cx={x} cy={y} r="1.25" />))}</svg>
  </button>
);

// A pane's own button: a sign, its words on hover and for a screen reader.
export const Tool = ({ label, d, onClick }) => (
  <button type="button" className="btn qui tool" aria-label={label} title={label} onClick={onClick}>
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={d} /></svg>
  </button>
);

// The buttons that size and place a pane, an agent's or a mod's, by the pane's own number.
export const Places = ({ pane, many, canSplit, canClose, does }) => (
  <>
    {canSplit && <Tool label="Make room beside it" d="M2 3h12v10H2zM8 3v10" onClick={() => does.room(pane)} />}
    {many && <Tool label="Fill the window" d="M9.5 2.5h4v4M6.5 13.5h-4v-4M13 3 9 7M3 13l4-4" onClick={() => does.fill(pane)} />}
    {canClose && <Tool label="Close this pane" d="M4 4l8 8M12 4l-8 8" onClick={() => does.close(pane)} />}
  </>
);

// One agent: who it is and how it stands, its screen, its question, and a message to it.
export const Pane = memo(({ agent, cards, canHand, told, wordsBack, screen, canType, source, teams, readTeams, setUp, handle, pane, many, canClose, canSplit, does, back }) => {
  const [busy, setBusy] = useState(false);
  const [heard, setHeard] = useState(null);
  const [editing, setEditing] = useState(false);
  const amiss = wrong(told, agent, wordsBack), state = stateOf(agent), perUse = /^API |api.?key/i.test(agent.plan || "");
  const runs = [agent.vendor && agent.kind_name, agent.model && modelWord(agent, false), perUse && "billed per use"].filter(Boolean).join(", ");
  const act = async (what) => {
    setBusy(true);
    const answer = await source.send(agent.key, what);
    setBusy(false);
    setHeard(answer);
    return answer;
  };
  const type = useCallback(async (keys) => {
    const answer = await source.send(agent.key, { keys });
    if (answer.outcome !== "sent") setHeard({ words: answer.words });
    return answer.outcome === "sent";
  }, [source, agent.key]);
  const say = useCallback((words) => setHeard({ words }), []);
  // Its program says it is not signed in. Once it is, that is said where the button was.
  const kind = teams && teams.agents.find((k) => k.name === agent.kind_name), out = agent.running && signedOut(kind), wasOut = useRef(false);
  const signsIn = kindOf(agent).login; // what its own screen takes to sign in
  useEffect(() => {
    if (wasOut.current && !out && agent.running && /^signed in/.test(kind?.sign_in || "")) say(`${kind.name} is signed in. If ${agent.name} still asks you to, start it again.`);
    wasOut.current = out;
  }, [out]);
  return (
    <>
      <header>
        <Grip handle={handle} label={"Move " + agent.name + "'s pane"} back={back} />
        <h1>{agent.name}</h1>
        <span className="quiet where">{agent.folder}</span>
        <span className="state" title={WORD[state]}><Drawn className="sign" svg={SIGN[state]} /><span className="word">{WORD[state]}</span></span>
        {runs && <button type="button" className="quiet model" title={perUse ? "Signed in with a key: every turn is charged, not covered by a plan" : "Its model, skills and tools"} onClick={() => setUp(agent.kind_name)}>{runs}</button>}
        <span className="tools">
          {canType && <Tool label={"Edit " + agent.name} d="M10.5 3l2.5 2.5L5.5 13H3v-2.5z" onClick={() => setEditing(!editing)} />}
          <Places pane={pane} many={many} canSplit={canSplit} canClose={canClose} does={does} />
        </span>
      </header>
      <Screen screen={screen} name={agent.name} type={canType && agent.running ? type : null} say={say} />
      {editing && canType && <Edit agent={agent} source={source} close={() => setEditing(false)} model={setUp} say={say} />}
      {amiss && <section className="ask" role="alert"><p>{amiss}</p><button type="button" className="btn qui end" onClick={() => source.read(agent.key)}>OK</button></section>}
      {out && <section className="ask" aria-label={kind.name + " is not signed in"}><div><p className="asked">{kind.name} is not signed in.</p>
        <SignIn kind={kind} teams={teams} read={readTeams} own={signsIn && canType && !agent.needs_you ? () => act({ text: signsIn }) : undefined} /></div></section>}
      <Question agent={agent} answer={act} busy={busy || !canType} />
      {cards && <Waiting agent={agent} cards={cards} hand={source.hand} can={canHand} />}
      {!agent.running && (
        <section className="ask" aria-label={agent.name + " has stopped"}>
          <Drawn className="sign" svg={SIGN[state]} />
          <div>
            <p className="asked">{agent.name + (agent.words ? ": " + agent.words : " has stopped.")}</p>
            {agent.program_note && <p>{agent.program_note}</p>}
            <div className="acts"><button type="button" className="btn pri" disabled={busy || !canType} onClick={() => act({ again: true })}>Start again</button></div>
          </div>
        </section>
      )}
      {agent.running && agent.held && agent.held.length > 0 && <p className="held-for quiet">Goes with your next message: {agent.held.join(" ")}</p>}
      <Message agent={agent} source={source} canType={canType} act={act} busy={busy} said={busy ? "Sending." : heard && !amiss ? heard.words : ""} agree={!busy && heard && heard.outcome === "ask"} forget={() => setHeard(null)} />
    </>
  );
});
