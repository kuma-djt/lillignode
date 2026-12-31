import { Fragment, memo, useEffect, useRef, useState } from "react";
import { Card, plain, useHand } from "./Card.jsx";
import { land, still } from "./feel.js";
import { Grip, Tool } from "./Pane.jsx";
import { botsIn } from "./bots.js";
import { checkLine, forYou, isDone, lookAt, needing, onDraft, toStep } from "./progress.js";
import { Node, progOf } from "./signs.jsx";

export const line = (words) => plain(words).split("\n")[0].replace(/^(Do|Result): /, "");
const passed = (s) => s.state === "done" || s.state === "dropped";
// A step's sign. It lands anew when the step comes to stand otherwise: an answer given, or work finished.
function Sign({ step: s }) {
  const at = useRef(null), was = useRef(s.state);
  useEffect(() => { if (was.current !== s.state) { was.current = s.state; land(at.current); } }, [s.state]);
  return <span className="lands" ref={at}><Node state={s.state} shape={s.agent ? s.agent.shape || progOf(s.agent) : null} small lead={false} /></span>;
}
// Where a project's steps lead: a flag, filled once none is left.
const Flag = ({ left }) => <span className={"flag" + (left ? "" : " there")}><svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 11V1.500M3 2h6.500L7.800 4.300 9.500 6.600H3" /></svg></span>;

export const called = (job) => job.title || "Job " + job.job;
// A job's name over its steps, and closing it: what is left in it is dropped, so that is said before it is done.
function Job({ job, act, busy, can, folder }) {
  const [sure, setSure] = useState(false), left = job.steps.filter((s) => s.state === "open").length;
  return (
    <li className="job"><h3>{called(job)}</h3>
      {can && job.state === "open" && <button type="button" className="btn qui" disabled={busy} onBlur={() => setSure(false)} aria-label={`Close ${called(job)}`} onClick={() => (sure ? act({ action: "job-close", to: folder, id: String(job.job) }) : setSure(true))}>{!sure ? "Close" : left ? `Drop ${left} step${left === 1 ? "" : "s"}?` : "Close it as it is?"}</button>}
    </li>
  );
}
// Who does a step nobody has yet: the agent picked for it, which the user may change, or a tool of their own.
function Who({ step: s, agents, bots, act, busy, can }) {
  const { agent, prompt, because } = s.pick, name = agent && agent.replace(/ \(.*\)$/, "");
  const here = agents.filter((a) => a.folder_path === s.job.folder_path), lead = here.find((a) => a.lead), able = here.filter((a) => !a.helper_of || (lead && a.helper_of === lead.name));
  if (!can) return agent || prompt ? <span className="who">{prompt ? "You" : name}</span> : null;
  return (
    <select className="who" aria-label={`Who does "${line(s.words)}"`} title={because} value={prompt ? "own" : agent || ""} disabled={busy} onChange={(e) => act(toStep(s, "pick", e.target.value === "own" ? "" : e.target.value))}>
      {!agent && !prompt && <option value="">Not picked</option>}
      {agent && ![...able, ...bots].some((a) => a.label === agent) && <option value={agent} disabled>{name}</option>}
      {able.map((a) => <option key={a.key} value={a.label}>{a.name}</option>)}
      {bots.map((b) => <option key={b.id} value={b.label}>{b.name}, a bot</option>)}
      <option value="own">My own tool</option>
    </select>
  );
}
// A step the user does with a tool of their own: what to give it, and a place for what it answers.
export function Own({ step: s, act, busy, can }) {
  const [copied, setCopied] = useState("Copy the prompt"), [answer, setAnswer] = useState("");
  const copy = () => navigator.clipboard.writeText(s.pick.prompt).then(() => setCopied("Copied"), () => setCopied("Select it to copy"));
  return (
    <form className="own" onSubmit={(e) => { e.preventDefault(); act(toStep(s, "pick-answer", answer)); }}>
      <details><summary>The prompt</summary><p className="words">{plain(s.pick.prompt)}</p></details>
      <button type="button" className="btn sec" onClick={copy}>{copied}</button>
      {can && <><textarea rows={3} maxLength={4000} value={answer} aria-label="What it answered" placeholder="Paste what it answered" onChange={(e) => setAnswer(e.target.value)} />
        <button type="submit" className="btn pri" disabled={busy || !answer.trim()}>Give it to the lead</button></>}
    </form>
  );
}
// How the user will know a job worked, a line each with who checked it and how. A tick is the user's word, on any line.
function Known({ job, due, act, busy, can, folder }) {
  const who = (l) => (!l.how ? (l.yours ? "Only you can check this" : "An agent checks this") : l.by ? `${l.by.replace(/ \(.*\)$/, "")}: ${l.how}${l.seen ? ". " + l.seen : ""}` : l.holds ? "You checked it" : "You said not yet");
  return (
    <li className="known"><h4>It worked when</h4>
      <ul>{job.lines.map((l, i) => (
        <li key={l.words} className={due.some((d) => d.job === job && d.line === i) ? "need" : ""}><label><input type="checkbox" checked={l.holds} disabled={!can || busy} onChange={(e) => act(checkLine({ job, line: i, folder }, e.target.checked))} /><span>{l.words}</span></label><p className="quiet">{who(l)}</p></li>
      ))}</ul>
    </li>
  );
}
const named = (label) => label.replace(/ \(.*\)$/, "");
// A big job's second look, by an agent that did none of it: who, what it found with what shows it, and what the user
// can say of it. `job.look.far` is how far it is.
export function Look({ job, act, busy, can, folder }) {
  const { far, by, faults, remarks } = job.look, who = by ? named(by) : "", say = (action) => () => act(lookAt({ job, folder }, action)), waits = far === "yours" || far === "nobody";
  const words = { "to-come": isDone(job) ? "Waits for an agent to be free" : "Once the steps are done", nobody: "Nobody here can: each did some of this work, or cannot answer. Add one to look at it", with: `${who} is looking`, fixing: `${who} found this, and it is being put right`, yours: `${who} looked again, and it is still wrong`, passed: `${who} found nothing wrong` }[far];
  const press = (action, name, kind) => can && <button type="button" className={"btn " + kind} disabled={busy} onClick={say(action)}>{name}</button>;
  if (far === "off") return press("look-on", "Ask for a second look", "qui more") || null;
  return (
    <div className={"look" + (waits ? " need" : "")}><h4>Second look</h4>
      <p className="quiet">{words}</p>
      {(far === "fixing" || far === "yours") && <ul>{faults.map((f) => <li key={f.what}><details><summary>{f.what}</summary><p className="words">{plain(f.shown)}</p></details></li>)}</ul>}
      {remarks.length > 0 && far !== "with" && <details><summary>{remarks.length} remark{remarks.length === 1 ? "" : "s"}</summary><ul>{remarks.map((r) => <li key={r}>{r}</li>)}</ul></details>}
      {far !== "passed" && <div className="acts">{far === "yours" && press("look-more", "Fix it once more", "pri")}{press("look-off", waits || far === "fixing" ? "Take it as it is" : "Skip it", waits ? "sec" : "qui")}</div>}
    </div>
  );
}
// A draft whose work is not in the project yet: whose, of which files and, where the project's own files changed
// meanwhile, what the user says is to happen. `done`: its job has no step left, so it may only have been forgotten.
export function Draft({ job, draft: d, done, act, busy, can, folder }) {
  const who = named(d.by), files = d.files.join(", "), waits = d.state === "stopped" || (done && d.state === "open");
  const press = (action, name, kind) => <button type="button" className={"btn " + kind} disabled={busy} onClick={() => act(onDraft({ folder, job }, d, action))}>{name}</button>;
  return (
    <div className={"look" + (waits ? " need" : "")} data-draft={d.draft}><h4>Draft of {files}</h4>
      <p className="quiet">{d.state === "stopped" ? `${who} changed ${d.clash.join(", ")}, and so did ${d.changed_by === d.by ? "another of its drafts" : d.changed_by ? named(d.changed_by) : "something outside a draft"}. Nothing was moved in`
        : d.state === "joining" ? `${who} is putting both changes together` : done ? `${who} has not moved it in` : `${who} is working on it`}</p>
      {can && <div className="acts">{d.state === "stopped" ? <>{press("draft-both", "Keep both changes", "pri")}{press("draft-use", "Use the draft", "sec")}{press("draft-drop", "Keep the project's", "sec")}</>
        : <>{waits && press("draft-in", "Move it in", "pri")}{press("draft-drop", "Drop it", "qui")}</>}</div>}
    </div>
  );
}
// The jobs that are over, folded behind one line.
const Over = ({ jobs }) => (
  <details className="over"><summary>{jobs.length} earlier job{jobs.length === 1 ? "" : "s"}</summary>
    <ul>{jobs.map((j) => <li key={j.job}><span>{called(j)}</span><span className="quiet">{j.state === "closed" ? "Closed" : "Done"}</span></li>)}</ul>
  </details>
);

// What the agents of one project said to each other, whether their hand-offs go at once or wait for the user, and
// Pause, which holds every message there until Resume.
function Talk({ talk: t, bounds, act, busy, can }) {
  const [open, setOpen] = useState(false); // it opens by itself when held, and stays open after
  const near = [t.in_a_row && t.in_a_row.n > 1 && `${t.in_a_row.a} and ${t.in_a_row.z}, ${t.in_a_row.n} of ${bounds.turns} in a row`, t.quiet > 1 && `${t.quiet} of ${bounds.no_progress} with no file changed`].filter(Boolean);
  return (
    <details className="between" open={open || !!t.held} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>Between agents: {t.count} of {t.limit}</summary>
      {t.held && <p>Held: {t.held}</p>}
      {near.length > 0 && <p className="quiet">{near.join(". ")}</p>}
      <p className="quiet">{t.auto ? "Hand-offs go at once. Money, publishing and deleting ask first, but not every case is caught." : "You approve each hand-off."}</p>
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

// Each project's plan, one under the other, each under its own name and folded by itself (`shut`). The one the agent in
// front works in (`front`) is marked, and brought into view. A line runs from step to step, solid as far as they are
// finished, and ends at what was asked, which stays in view at the foot. Folded, the plan is the steps' signs alone.
// The button at the end of a project's line opens its page. `beside` has the agent of each card that an open pane shows: here such a card has only the way to that pane, so
// nothing is asked twice.
export const Plan = memo(({ state, agents, plan, front, hidden, shut, close, beside, choose, openProject, openBot, hand, handle, folded, fold, tools, lost }) => {
  const [shown, setShown] = useState(null); // the finished step whose record is open
  const body = useRef(null);
  const steps = plan.flatMap((p) => p.steps), needs = needing(plan), done = steps.filter((s) => s.state === "done").length, of = steps.filter((s) => s.state !== "dropped").length;

  const { act, busy, said } = useHand(hand, [...steps.filter((s) => s.state === "need"), ...plan.flatMap((p) => p.due)].map((s) => s.id).join());
  const can = !!(state.handoffs && state.handoffs.token) && !lost;
  const next = () => {
    for (const p of plan) if (shut[p.key] && needing([p])) close(p.key, false);
    requestAnimationFrame(() => body.current.querySelector(".step.need, .known .need").scrollIntoView({ block: "center", behavior: "smooth" }));
  };
  // Every project in the list has its place here, also before it has a plan.
  const all = [...plan, ...[...new Map(agents.map((a) => [a.folder_path, a.folder]))].filter(([key]) => !hidden.includes(key) && !plan.some((p) => p.key === key)).map(([key, name]) => ({ key, name, steps: [], over: [], due: [], unchecked: 0, done: 0, of: 0 }))];
  useEffect(() => {
    const box = body.current, at = box && [...box.children].find((n) => n.dataset.path === front);
    if (at && (at.offsetTop < box.scrollTop || at.offsetTop > box.scrollTop + box.clientHeight - 80)) box.scrollTo({ top: at.offsetTop, behavior: still.matches ? "auto" : "smooth" });
  }, [front, folded]);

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
          {plan.map((p) => <span key={p.key}>{p.steps.filter((s) => s.state !== "dropped").map((s) => <span key={s.id} className={"stop" + (passed(s) ? " passed" : "")}><Sign step={s} /></span>)}<Flag left={p.of - p.done + p.unchecked} /></span>)}
        </button>
      </header>
    );
  }
  // What was said between a project's agents, where one can write to another. The program lists only the projects
  // where something was said or chosen, each by its folder as shown, with ~ for the home folder.
  const crew = state.crew_talk, talkIn = (key) => {
    const here = agents.filter((a) => a.folder_path === key);
    return crew && here.length > 1 ? crew.talks.find((t) => t.folder === here[0].folder_shown) || { folder: here[0].folder_shown, count: 0, limit: crew.bounds.messages, quiet: 0, auto: true, lines: [] } : null;
  };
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
        {!steps.length && <p className="quiet">{state.handoffs ? "No plan yet. When an agent hands work to another, it shows here." : "Hand-offs are off in Lillignode's settings, so there is no plan to show."}</p>}
        {all.map((p) => {
          const next = p.steps.find((s) => (s.state === "idle" || s.own) && !s.agent), left = p.of - p.done, talk = talkIn(p.key), waits = needing([p]);
          const jobs = new Set(p.steps.map((s) => s.job).filter(Boolean)).size, folder = (agents.find((a) => a.folder_path === p.key) || {}).folder_shown;
          const open = !(shut[p.key] ?? !(p.steps.length || (talk && talk.held)));
          return (
          <section key={p.key} data-path={p.key} aria-label={p.name} className={p.key === front ? "front" : ""}>
            <h2><button type="button" aria-expanded={open} onClick={() => close(p.key, open)}><svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M4.500 2.500 8 6l-3.500 3.500" /></svg><span className="named">{p.name}</span>{!open && waits > 0 && <span className="needs">{waits} need{waits === 1 ? "s" : ""} you</span>}<span className="far">{p.steps.length ? `${p.done} of ${p.of}` : "No plan yet"}</span></button><Tool label={"Open " + p.name} d="M9.5 2.5h4v4M13 3 7.500 8.500M7 3H3v10h10V9" onClick={() => openProject(p.key)} /></h2>
            {open && <>
            {p.by && <p className="quiet">Listed by {p.by}</p>}
            {p.steps.length > 0 && <ol>
              {p.steps.map((s, i) => (
                <Fragment key={s.id}>
                {s.job && s.job !== (p.steps[i - 1] || {}).job && (s.job.title || jobs > 1 || s.job.state === "open") && <Job job={s.job} act={act} busy={busy} can={can} folder={folder} />}
                {!s.job && i > 0 && p.steps[i - 1].job && (p.steps[i - 1].job.title || jobs > 1) && <li className="job"><h3>Other asks</h3></li>}
                <li className={"step " + s.state + (passed(s) ? " passed" : "")} data-step={s.state} title={s.word}>
                  <Sign step={s} />
                  <div>
                    <p className="what"><span>{s.card && s.card.id === s.id && !forYou(s.card) && !beside.has(s.card.id) ? `Send this to ${s.card.to_label || s.card.to}?` : line(s.words)}</span>{s.agent && <button type="button" className="who" onClick={() => (s.agent.bot ? openBot(s.agent.bot.id) : choose(s.agent))} title={`${s.agent.name}: ${s.word}`}>{s.agent.name}</button>}{s.pick && <Who step={s} agents={agents} bots={botsIn(state, p.key)} act={act} busy={busy} can={can} />}</p>
                    {s.pick && s.pick.because && <p className="quiet">{s.pick.because}</p>}
                    {s.pick && s.pick.may_rule && can && <button type="button" className="btn qui more" disabled={busy} onClick={() => act(toStep(s, "pick-rule"))}>Always {s.pick.agent.replace(/ \(.*\)$/, "")} for {s.pick.work}</button>}
                    {s.own && <Own step={s} act={act} busy={busy} can={can} />}
                    <span className={s.state === "dropped" ? "quiet" : s.state === "work" || s === next ? "doing " + s.state : "gone"}>{s === next && !s.own ? "Next" : s.word}</span>
                    {s.state === "need" && !s.own && (s.card && !beside.has(s.card.id) ? <Card card={s.card} act={act} busy={busy} can={can} titled={s.card.id === s.id && forYou(s.card)} />
                      : <div className="acts"><button type="button" className="btn sec" onClick={() => choose(s.card ? beside.get(s.card.id) : s.asks)}>Show {(s.card ? beside.get(s.card.id) : s.asks).name}</button></div>)}
                    {s.record && <button type="button" className="btn qui more" aria-expanded={shown === s.id} onClick={() => setShown(shown === s.id ? null : s.id)}>{shown === s.id ? "Close its result" : "Show its result"}</button>}
                    {s.record && shown === s.id && <Card card={s.record} act={act} busy={busy} can={can} titled />}
                  </div>
                </li>
                {s.job && s.job !== (p.steps[i + 1] || {}).job && (s.job.lines || []).length > 0 && <Known job={s.job} due={p.due} act={act} busy={busy} can={can} folder={folder} />}
                {s.job && s.job !== (p.steps[i + 1] || {}).job && (s.job.drafts || []).map((d) => <li key={"draft " + d.draft} className="known"><Draft job={s.job} draft={d} done={isDone(s.job)} act={act} busy={busy} can={can} folder={folder} /></li>)}
                {s.job && s.job !== (p.steps[i + 1] || {}).job && s.job.look && (s.job.state === "open" || s.job.look.far === "passed") && <li className="known"><Look job={s.job} act={act} busy={busy} can={can} folder={folder} /></li>}
                </Fragment>
              ))}
              <li className="end"><Flag left={left + p.unchecked} /><div>{p.goal && <p className="goal">{line(p.goal)}</p>}<p className="quiet">{left ? `${left} ${left === 1 ? "step" : "steps"} to go` : p.unchecked ? `Every step is done, ${p.unchecked} still to check` : "Every step is done"}</p></div></li>
            </ol>}
            {p.over.length > 0 && <Over jobs={p.over} />}
            {talk && <Talk talk={talk} bounds={crew.bounds} act={act} busy={busy} can={can} />}
            </>}
          </section>
          );
        })}
      </div>
    </>
  );
});
