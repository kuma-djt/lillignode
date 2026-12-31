import { memo, useCallback, useEffect, useRef, useState } from "react";
import { begins, botsIn, ready, shapeOf, signOf, wakes } from "./bots.js";
import { ON_A_PHONE } from "./Phone.jsx";
import { Drawn, Node, PROG } from "./signs.jsx";

const MOST_WORDS = 4000, DUET = "Duet";
// What each kind is, for whoever does not know the word.
const SAYS = { "Grok Bot": "In the Grok app", Hermes: "Lillignode starts it here", OpenClaw: "Lillignode starts it here", DeepSeek: "Lillignode starts it here", [DUET]: "Talks to a Claude Code agent by voice", "Another bot": "Anything that takes a connector" };
const STEPS = ["Pick your bot", "Add Lillignode to it", "Say the first words"];
const day = (at) => new Date(at).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

function Copy({ text, word = "Copy", kind = "sec", done }) {
  const [said, setSaid] = useState("");
  const copy = () => navigator.clipboard.writeText(text).then(() => { setSaid("Copied"); if (done) done(); }, () => setSaid("Select it to copy"));
  return <button type="button" className={"btn " + kind} onClick={copy}>{said || word}</button>;
}
const Line = ({ name, text }) => <div className="given"><span className="quiet">{name}</span><p className="line"><code>{text}</code><Copy text={text} /></p></div>;

// One step after the other, as setting up a phone is: what is done is ticked, and it goes on by itself.
const Steps = ({ at, children }) => (
  <ol>{STEPS.map((title, i) => (
    <li key={title} className={i < at ? "done" : i === at ? "now" : ""} aria-current={i === at ? "step" : undefined}><h2><i aria-hidden="true">{i < at ? "✓" : i + 1}</i>{title}{i < at && <span className="sr">, done</span>}</h2>{i === at && children}</li>
  ))}</ol>
);

// A bot joins a project. The kind and the name are all it takes; the rest is said once it has its place.
export const NewBot = memo(({ path, folder, name: project, source, state, lost, add, made, close }) => {
  const kinds = state.bots ? state.bots.kinds.map((k) => k.name) : [], all = [...kinds.slice(0, 1), DUET, ...kinds.slice(1)];
  const [kind, setKind] = useState(""), [name, setName] = useState(""), [busy, setBusy] = useState(false), [no, setNo] = useState("");
  const wanted = useRef("");
  // It is shown as soon as the state has it.
  useEffect(() => { const it = wanted.current && botsIn(state, path).find((b) => b.name === wanted.current); if (it) made(it.id); }, [state, path, made]);
  const join = async (e) => {
    e.preventDefault();
    setBusy(true); setNo("");
    const called = name.trim();
    if (kind === DUET) {
      const teams = await source.teams(), why = teams && teams.starting ? await add(path, teams.starting, "Claude Code", null, called) : "This page may not start agents just now.";
      setBusy(false);
      return setNo(why);
    }
    wanted.current = called;
    const heard = await source.hand({ action: "bot-add", to: folder, from: kind, words: called });
    setBusy(false);
    if (heard.outcome !== "sent") { wanted.current = ""; setNo(heard.words); }
    return undefined;
  };
  return (
    <div className="home phone bots"><div className="mid">
      <h1>Add a bot to {project}</h1>
      <p className="quiet">It gets a place here beside your agents. The lead can give it steps, and so can you.</p>
      {no && <p className="problem" role="alert">{no}</p>}
      {!state.bots ? <p className="note">Bots need hand-offs and the connector. One of them is off in Lillignode's settings.</p> : <Steps at={0}>
        <form onSubmit={join}>
          <div className="kinds" role="radiogroup" aria-label="Your bot">{all.map((k) => <label key={k} className={k === kind ? "on" : ""}><input type="radio" name="kind" checked={k === kind} onChange={() => { setKind(k); setNo(""); }} /><Drawn className="shape" svg={PROG[shapeOf(k)]} /><b>{k}</b><span className="quiet">{SAYS[k]}</span></label>)}</div>
          {kind && <label>{kind === DUET ? "Name the agent. Ask Duet for it by this name" : "Its name here"}<input value={name} maxLength={32} autoFocus spellCheck={false} placeholder="Scout" onChange={(e) => setName(e.target.value)} /></label>}
          {kind === DUET && <p className="quiet">A new Claude Code agent starts in this project with its Remote Control on. Duet finds it there, signed in with the same Claude account.</p>}
          <div className="acts"><button type="submit" className="btn pri" disabled={busy || lost || !kind || !name.trim()}>{kind === DUET ? "Start it" : "Add it"}</button></div>
        </form>
      </Steps>}
      <button type="button" className="btn qui" onClick={close}>Close</button>
    </div></div>
  );
});

// Where a bot that runs elsewhere is told of Lillignode. The person copies three things; the rest is seen.
function Connecting({ bot, source, by, setBy }) {
  const [how, setHow] = useState(null), [no, setNo] = useState(""), [added, setAdded] = useState(false);
  useEffect(() => { source.hand({ action: "bot-connect", id: bot.id }).then((x) => (x.outcome === "sent" ? setHow(JSON.parse(x.words)) : setNo(x.words))); }, [source, bot.id]);
  const grok = bot.kind === "Grok Bot", at = bot.connected || added ? 2 : 1;
  const hand = <button type="button" className="btn qui" onClick={() => setBy(true)}>{grok ? "I don't have the desktop app" : "It takes no connector"}</button>;
  if (by) return null;
  return <Steps at={at}>{at === 1 ? <>
    {no && <p className="problem" role="alert">{no}</p>}
    {ON_A_PHONE && <p>Do this at the computer Lillignode runs on. This page goes on by itself.</p>}
    <p>{grok ? <>On this computer, open the Grok app. Go to <b>Connect apps</b>, then <b>Add a custom connector</b> at the bottom. Choose the type <b>Command</b>, fill in these three, and press <b>Add plugin</b>. Then, in that connector's settings, change its permission from computer settings to <b>Always allow</b>, or Grok may ask you at every job.</> : <>In {bot.name}'s own settings, add a connector (an MCP server) that runs a command.</>}</p>
    {how && <><Line name="Name" text="Lillignode" /><Line name="Command" text={how.command} /><Line name="Arguments" text={how.arguments} /></>}
    <p className="quiet">It lets {bot.name} do one thing: take jobs from this project and hand them in. It can't read your files or your other projects.</p>
    <div className="acts"><button type="button" className="btn sec" onClick={() => setAdded(true)}>I added it</button>{hand}</div></>
    : <><p>Send {bot.name} these words. If it asks to use Lillignode, allow it.</p>
      <p className="words">{begins()}</p>
      <div className="acts">{wakes(bot) && <a className="btn pri" href={wakes(bot)}>Open Grok with these words</a>}<Copy text={begins()} kind={wakes(bot) ? "sec" : "pri"} /></div>
      <p className="quiet" role="status">Waiting for {bot.name}. This page goes on by itself when it comes.</p>
      {!bot.connected && <div className="acts"><button type="button" className="btn qui" onClick={() => setAdded(false)}>Show what to add again</button>{hand}</div>}</>}
  </Steps>;
}

// A job on its seat. Where the bot does not come for it, the user carries the words over and the answer back.
function Job({ bot, job, first, by, act }) {
  const [answer, setAnswer] = useState("");
  const send = async (e) => { e.preventDefault(); if (await act({ action: "bot-answer", words: answer })) setAnswer(""); };
  return (
    <li>
      <p className="words">{job.words}</p>
      <p className="quiet">{[job.from ? "From " + job.from.replace(/ \(.*\)$/, "") : "From you", job.given ? (by ? "copied" : "it has it") : "waits"].join(", ")}</p>
      <div className="acts">{!bot.starts && <Copy text={job.words} word="Copy the job" done={() => act({ action: "bot-copied", check: job.id })} />}<button type="button" className="btn qui" onClick={() => act({ action: "bot-drop", check: job.id })}>Take it back</button></div>
      {first && !bot.starts && (by || job.given) && <form onSubmit={send}><textarea rows={3} value={answer} aria-label={"What " + bot.name + " answered"} placeholder={"Or paste what " + bot.name + " answered"} onChange={(e) => setAnswer(e.target.value)} />{answer.trim() && <button type="submit" className="btn pri">Hand it in</button>}</form>}
    </li>
  );
}

// One bot: how it stands, what it is doing, what it handed in, and a box to give it something. Until it has come once,
// the steps to connect it.
export const Bot = memo(({ bot, source, lost, close, openProject }) => {
  const [words, setWords] = useState(""), [said, setSaid] = useState(""), [busy, setBusy] = useState(false), [sure, setSure] = useState(false);
  // One that has never come and has work, or gave some, is carried to by hand: its jobs are shown, not the steps.
  const [by, setBy] = useState(!bot.seen && bot.jobs.length + bot.reports.length > 0);
  const act = useCallback(async (what) => {
    setBusy(true); setSaid("");
    const heard = await source.hand({ id: bot.id, ...what });
    setBusy(false); setSaid(heard.words);
    return heard.outcome === "sent";
  }, [source, bot.id]);
  const give = async (e) => { e.preventDefault(); if (await act({ action: "bot-job", words })) setWords(""); };
  const remove = async () => { if (!sure) return setSure(true); return (await act({ action: "bot-remove" })) ? openProject(bot.folder_path) : setSure(false); };
  const joins = !ready(bot) && !by, away = ready(bot) && !bot.starts && (bot.stand === "away" || bot.stand === "job-waits");
  return (
    <div className="home phone bots"><div className="mid">
      <header className="top-line"><h1>{bot.name}</h1><button type="button" className="btn qui" onClick={close}>Done</button></header>
      <p className="stands" data-stand={bot.stand}><Node state={signOf(bot)} shape={shapeOf(bot.kind)} small /><span>{bot.words}</span><span className="quiet">{bot.kind}</span></p>
      {bot.trouble && <p className="problem" role="status">{bot.trouble}</p>}
      {joins && <Connecting key={bot.id} bot={bot} source={source} by={by} setBy={setBy} />}
      {!joins && <>
        {away && <div className="wake"><p>{bot.name} isn't listening now. Its jobs wait until it is.</p><div className="acts">{wakes(bot) && <a className="btn pri" href={wakes(bot)}>Wake it</a>}<Copy text={begins()} word="Copy the words that wake it" /></div></div>}
        {by && !ready(bot) && <div className="wake"><p>You carry the words: copy a job to {bot.name}, then paste what it answers.</p><div className="acts"><button type="button" className="btn sec" onClick={() => setBy(false)}>Connect it instead</button></div></div>}
        <form className="give" onSubmit={give}><textarea rows={3} maxLength={MOST_WORDS} value={words} disabled={lost} aria-label={"A job for " + bot.name} placeholder={"Give " + bot.name + " a job. It sees only these words"} onChange={(e) => setWords(e.target.value)} />
          <div className="acts"><button type="submit" className="btn pri" disabled={busy || lost || !words.trim()}>Give it</button></div></form>
        {bot.jobs.length > 0 && <section aria-label="Jobs"><h2>Jobs</h2><ul>{bot.jobs.map((j, i) => <Job key={j.id} bot={bot} job={j} first={!i} by={by || !bot.seen} act={act} />)}</ul></section>}
        {bot.reports.length > 0 && <section aria-label="Handed in"><h2>Handed in</h2><ul>{[...bot.reports].reverse().map((r) => <li key={r.at}><details><summary>{r.failed ? "Could not: " : ""}{r.job || r.words.split("\n")[0]}</summary><p className="words">{r.words}</p></details><p className="quiet">{day(r.at)}{r.pasted ? ", pasted by you" : ""}</p></li>)}</ul></section>}
      </>}
      {said && <p className="quiet" role="status">{said}</p>}
      <div className="acts"><button type="button" className="btn qui" disabled={busy || lost} onBlur={() => setSure(false)} onClick={remove}>{!sure ? "Remove " + bot.name : bot.jobs.length ? "Remove it, and take back its jobs?" : "Remove it?"}</button></div>
    </div></div>
  );
});
