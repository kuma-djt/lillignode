// The plan as steps, worked out from Lillignode's state: what was asked in each project, what was handed out for
// it, and which of that is finished. The jobs its lead listed come first, each with its steps in order. A step is
// crossed off only when its agent said so: a record of finished work, or an answer to whoever gave it the step.
// An agent that only stopped working has not finished it.
import { botAgents } from "./bots.js";
import { stateOf, WORD } from "./signs.jsx";

export const forYou = (c) => c.to.trim().toLowerCase() === "you";
const open = (c) => c.state === "waiting" || c.state === "not-sent";
// Messages between agents that were stopped or paused wait together, behind one card or the user's own Pause.
const talkHolds = (talk) => new Set((talk ? talk.talks : []).flatMap((t) => t.lines.filter((l) => l.held).map((l) => l.card)));
const names = (said, a) => !!said && (said === a.label || said === a.name || said.startsWith(a.name + " ("));
// Words the user changed still belong to the agent that wrote them first.
const writer = (said) => said && said.replace(/, revised by you$/, "");
const agentIn = (agents, from) => { const said = writer(from); return agents.find((a) => a.label === said) || agents.find((a) => names(said, a)); };

// The cards that wait for the user, oldest first, by the key of the agent that raised them.
export function waiting({ agents, handoffs, crew_talk: talk }) {
  const out = {}, behind = talkHolds(talk);
  for (const c of [...(handoffs ? handoffs.cards : [])].sort((a, b) => a.made_at - b.made_at)) {
    const from = open(c) && !behind.has(c.id) && !(c.extra && c.extra.finished && !c.extra.finished.waits) && agentIn(agents, c.extra && c.extra.crew_talk ? c.extra.crew_talk.pair[0] : c.from);
    if (from) (out[from.key] ||= []).push(c);
  }
  return out;
}

// Which of several hand-offs for one step says most about where it stands.
const first = ["need", "start", "work", "idle"];

export function progress({ agents, bots, handoffs, plans = [], crew_talk: talk }) {
  const members = [...agents, ...botAgents(bots)]; // whoever can be handed something
  const cards = [...(handoffs ? handoffs.cards : [])].sort((a, b) => a.made_at - b.made_at);
  const behind = talkHolds(talk);
  const by = new Map(cards.map((c) => [c, agentIn(agents, c.from)]));
  const to = new Map(cards.map((c) => [c, forYou(c) ? null : agentIn(members, c.sent_to || c.to_label) || agentIn(members, c.to)]));
  const records = cards.filter((c) => c.extra && c.extra.finished && c.answer !== "send-back");
  // Between two agents one gives the work: the lead, or else whoever wrote first. Words the other way are its answer.
  const gives = (x, y) => (x.lead !== y.lead ? x.lead : by.get(cards.find((c) => c.state === "sent" && ((by.get(c) === x && to.get(c) === y) || (by.get(c) === y && to.get(c) === x)))) === x);
  const answers = cards.filter((c) => by.get(c) && to.get(c) && c.state === "sent" && !gives(by.get(c), to.get(c)));
  const handed = cards.filter((c) => !forYou(c) && !answers.includes(c) && c.state !== "dismissed");
  const used = new Set();

  // Where an agent stands that has not said its step is finished.
  const standing = (agent) => {
    if (!agent) return { agent, state: "unknown", word: "Its agent is gone" };
    const state = stateOf(agent);
    if (state === "need") return { agent, state, word: WORD.need, asks: agent };
    return state === "done" || state === "idle" ? { agent, state: "idle", word: "Stopped, and has not said it is finished" } : { agent, state, word: WORD[state] };
  };
  // A bot's job is on its seat until it hands it in, so where it stands is known.
  const withBot = ({ jobs, reports }, id) => {
    const job = jobs.find((j) => j.id === id), report = reports.find((r) => r.id === id);
    if (job) return job.given ? { state: "work", word: "Has it" } : { state: "start", word: "Waits for it to come" };
    return report ? { state: "done", word: report.failed ? "Could not do it" : "Handed in" } : { state: "dropped", word: "No longer with it" };
  };
  const step = (c) => {
    const agent = to.get(c), it = { id: c.id, words: c.words, agent, at: c.made_at };
    if (behind.has(c.id)) return { ...it, state: "start", word: "Held with the other messages" };
    if (open(c)) return { ...it, state: "need", word: "Waits for you", card: c };
    if (c.state !== "sent") return { ...it, state: "start", word: "Going" };
    if (!agent) return { ...it, ...standing(agent) };
    if (agent.bot) return { ...it, ...withBot(agent.bot, c.id) };
    // Up to the next step the same agent was given, a record is about this one.
    const next = handed.find((n) => n !== c && to.get(n) === agent && n.state === "sent" && n.sent_at > c.sent_at);
    const record = records.find((r) => by.get(r) === agent && r.made_at >= c.sent_at && !(next && r.made_at >= next.sent_at));
    if (record) {
      used.add(record);
      return open(record) && record.extra.finished.waits ? { ...it, state: "need", word: "Check it", card: record } : { ...it, state: "done", word: "Done", record };
    }
    const state = stateOf(agent), answer = answers.find((r) => by.get(r) === agent && r.made_at >= c.sent_at);
    // An agent still at work may only have asked something, unless it was given something new since.
    const since = answer && ((next && next.sent_at > answer.made_at) || (agent.asked || []).some((q) => q.at > answer.made_at));
    if (answer && (since || !["work", "need", "start"].includes(state))) return { ...it, state: "done", word: "Answered" };
    return { ...it, ...standing(agent) };
  };

  const projects = new Map();
  const add = (agent, s) => {
    const key = agent ? agent.folder_path : "";
    projects.set(key, [...(projects.get(key) || []), s]);
  };
  const named = new Set();
  for (const p of [...plans].sort((a, b) => a.job - b.job)) {
    projects.set(p.folder_path, [...(projects.get(p.folder_path) || []), ...p.steps.map((s, nth) => {
      const it = { id: p.folder_path + ":" + p.job + ":" + s.words, words: s.words, at: p.at, agent: null, job: p, nth };
      const card = (id) => { const c = cards.find((o) => o.id === id); if (c) { named.add(c); used.add(c); } return c; };
      const record = card(s.record);
      let told = record;
      const each = s.handed.map((h) => {
        told = card(h.record) || told;
        const c = card(h.card);
        return h.done ? { agent: agentIn(members, h.to), state: "done" } : c ? step(c) : standing(agentIn(members, h.to));
      });
      if (s.state === "dropped") return { ...it, state: "dropped", word: "Dropped" };
      if (s.state === "done") return { ...it, agent: each.length ? each.at(-1).agent : by.get(record) || null, state: "done", word: "Done", record: told };
      if (record && open(record)) return { ...it, agent: by.get(record), state: "need", word: "Check it", card: record };
      const one = first.map((state) => each.find((e) => e.state === state)).find(Boolean) || each.find((e) => e.state !== "done") || each[0];
      if (one) return { ...one, ...it, agent: one.agent };
      // Nobody has it yet, so who does it can still be changed. One the user does themselves waits for them at its turn.
      const own = s.pick && s.pick.prompt && !p.steps.slice(0, nth).some((b) => b.state === "open");
      return { ...it, pick: s.pick || {}, folder: (agents.find((a) => a.folder_path === p.folder_path) || {}).folder_shown, ...(own ? { state: "need", word: "Yours to do", own: true } : { state: "idle", word: "Still to come" }) };
    })]);
  }
  for (const c of handed) if (!named.has(c)) add(by.get(c), step(c));
  for (const c of cards) {
    // Work the user sent back is not finished: the step it was for is open again, and says where its agent stands.
    if (!forYou(c) || used.has(c) || c.answer === "send-back") continue;
    const it = { id: c.id, words: c.words, agent: by.get(c), at: c.made_at }, record = c.extra && c.extra.finished;
    if (open(c) && !(record && !record.waits)) add(by.get(c), { ...it, state: "need", word: "Waits for you", card: c });
    else if (c.answer || record) add(by.get(c), { ...it, state: "done", word: record ? "Done" : "Answered", record: record && c });
  }
  const told = [...projects.values()].flat();
  for (const a of agents) {
    if (stateOf(a) === "need" && !told.some((s) => s.asks === a)) add(a, { id: "ask-" + a.key, words: (a.question && a.question.text) || a.words || WORD.need, agent: a, at: a.needs_you_since || Infinity, state: "need", word: WORD.need, asks: a });
  }
  // By project, in the list's order. What was asked last, of those with a step after it, is the goal.
  return [...new Set([...agents.map((a) => a.folder_path), ""])].filter((key) => projects.has(key)).map((key) => {
    const here = agents.filter((a) => a.folder_path === key), lead = here.find((a) => a.lead);
    // The jobs still open are the plan, or the newest one when none is. The rest are over, and only named.
    const jobs = plans.filter((p) => p.folder_path === key).sort((a, b) => a.job - b.job), list = jobs.at(-1);
    const open_ = jobs.filter((p) => p.state === "open"), shown = open_.length ? open_ : jobs.slice(-1);
    const steps = projects.get(key).filter((s) => !s.job || shown.includes(s.job)).sort((a, b) => !a.job - !b.job || a.at - b.at);
    // What another agent handed the lead is among what it was asked, and is nobody's goal.
    const asked = ((lead && lead.asked) || []).filter((q) => !cards.some((c) => c.words.startsWith(q.words)));
    const goal = asked.filter((q) => (list ? q.at <= list.at : steps.some((s) => s.at >= q.at && s.at !== Infinity))).at(-1);
    const now = goal ? steps.filter((s) => s.job || s.at >= goal.at || s.state !== "done") : steps;
    // What only the user can check waits for them once nothing else in its job is left to do.
    const due = shown.filter((p) => p.state === "open" && isDone(p)).flatMap((p) => (p.lines || []).flatMap((l, line) => (l.yours && !l.holds ? [{ id: `${key}:${p.job}:line ${line}`, job: p, line, words: l.words, folder: here.length ? here[0].folder_shown : key, at: p.at }] : [])));
    // So does a job a second look keeps finding wrong, or one nobody else here can look at.
    due.push(...shown.filter((p) => p.look && (p.look.far === "yours" || p.look.far === "nobody") && p.state === "open").map((p) => ({ id: `${key}:${p.job}:look`, job: p, look: p.look, folder: here.length ? here[0].folder_shown : key, at: p.at })));
    // And a draft the project changed under, or one left behind once every step is done.
    due.push(...shown.filter((p) => p.state === "open").flatMap((p) => (p.drafts || []).filter((d) => d.state === "stopped" || (d.state === "open" && isDone(p))).map((draft) => ({ id: `${key}:${p.job}:draft ${draft.draft}`, job: p, draft, folder: here.length ? here[0].folder_shown : key, at: p.at }))));
    return {
      due, unchecked: shown.reduce((n, p) => n + (p.lines || []).filter((l) => !l.holds).length + (p.look && p.state === "open" && !["off", "passed"].includes(p.look.far) ? 1 : 0) + (p.drafts || []).length, 0),
      over: jobs.filter((p) => !shown.includes(p)).reverse(),
      key, name: here.length ? here[0].folder : "Sender not known", goal: goal ? goal.words : null, steps: now,
      done: now.filter((s) => s.state === "done").length, of: now.filter((s) => s.state !== "dropped").length,
      // Said when the lead is not, or no longer, the one that wrote the list.
      by: list && !(lead && lead.label === list.by) ? list.by : null,
    };
  });
}
// All that waits for the user, newest first: each agent that asks, and each card.
export const allWaiting = (agents, plan) => {
  const cards = plan.flatMap((p) => p.steps).filter((s) => s.state === "need" && s.card);
  return [...agents.filter((a) => stateOf(a) === "need").map((agent) => ({ id: "ask-" + agent.key, agent, at: agent.needs_you_since || Infinity })),
    ...plan.flatMap((p) => p.steps).filter((s) => s.own).map((own) => ({ id: own.id, own, at: own.at })),
    ...plan.flatMap((p) => p.due).map((due) => ({ id: due.id, due, at: due.at })),
    ...new Map(cards.map((s) => [s.card.id, { id: s.card.id, agent: s.agent, card: s.card, at: s.card.made_at }])).values()].sort((a, b) => b.at - a.at);
};
export const needing = (plan) => plan.flatMap((p) => p.steps).filter((s) => s.state === "need").length + plan.flatMap((p) => p.due).length;
// What is done to a step on the plan: who does it, that kept as a rule, or the answer of the user's own tool.
export const toStep = (s, action, words) => ({ action, to: s.folder, id: String(s.job.job), choice: s.nth, check: s.words, ...(words && { words }) });
// What is done about a job's second look: "look-on", "look-off" or "look-more".
export const lookAt = ({ job, folder }, action) => ({ action, to: folder, id: String(job.job) });
// What the user says of a draft: "draft-in", "draft-use", "draft-both" or "draft-drop".
export const onDraft = ({ folder, job }, draft, action) => ({ action, to: folder, id: String(job.job), choice: draft.draft });
export const isDone = (job) => !job.steps.some((s) => s.state === "open");
// What a press on a job's line says of it: that it holds, or no longer does.
export const checkLine = ({ job, line, folder }, holds) => ({ action: holds ? "line-holds" : "line-open", to: folder, id: String(job.job), choice: line });
