// What the page knows, from Lillignode: the state, each agent's last screen, and whether it still answers.
// The page reads it with `subscribe` and `get`, asks for the screens it draws with `show`, and acts with `send`.
// The names of the fields are listed in docs/page-interface.md.

// `next`, with every part that did not change taken from `was`: what drew that part is not drawn again.
export function kept(was, next) {
  if (was === next || !was || !next || typeof was !== "object" || typeof next !== "object") return next;
  if (Array.isArray(was) !== Array.isArray(next)) return next;
  const names = Object.keys(next);
  let same = names.length === Object.keys(was).length;
  const out = Array.isArray(next) ? [] : {};
  for (const n of names) {
    out[n] = kept(was[n], next[n]);
    if (out[n] !== was[n]) same = false;
  }
  return same ? was : out;
}

const NO_ANSWER = "No answer from Lillignode, so it is not known whether that was done. Look at the agent's screen before pressing again.";
const AGAIN_AFTER = 2000;
// What went wrong for an agent and is said in its pane, once: the events it is read from.
const TOLD = ["first-message-not-sent", "trust-not-answered", "choice-not-pressed", "no-crew-tools"];

// A file's bytes as base64, as `attach` takes them.
const base64 = (file) => new Promise((done, failed) => {
  const r = new FileReader();
  r.onload = () => done(r.result.slice(r.result.indexOf(",") + 1));
  r.onerror = () => failed(r.error);
  r.readAsDataURL(file);
});

// A phone on mobile data can take minutes to send the largest file there may be.
const FILE_WAIT = 5 * 60 * 1000;
const post = (path, body, wait = 10000) => fetch(path, { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), signal: AbortSignal.timeout(wait) })
  .then((r) => (r.ok ? r.json() : r.text().then((words) => ({ outcome: "refused", words: words || NO_ANSWER }))))
  .catch(() => ({ outcome: "refused", words: NO_ANSWER }));

// Reads from Lillignode. A browser now and then loses a request on its way, so one that got no connection is made
// once more. Only a read is: it changes nothing.
const reads = (path, wait) => {
  const get = () => fetch(path, { cache: "no-store", signal: AbortSignal.timeout(wait) });
  return get().catch((e) => { if (e.name === "TimeoutError") throw e; return new Promise((done) => setTimeout(done, 300)).then(get); });
};

// Answers what was asked for, or {problem}: with a `body` it is sent, without one it is read.
const ask = (path, body) => (body ? fetch(path, { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), signal: AbortSignal.timeout(40000) }) : reads(path, 40000))
  .then((r) => (r.ok ? r.json() : r.text().then((problem) => ({ problem: problem || NO_ANSWER }))))
  .catch(() => ({ problem: body ? NO_ANSWER : "Lillignode did not answer." }));

export function lillignode() {
  let now = { state: null, screens: {}, lostAt: null, told: {} };
  let lastEvent = 0;
  // One stream an agent shown, by its key; with none shown, one under null for the state alone.
  const streams = new Map();
  const readers = new Set();
  const tell = (change) => { now = { ...now, ...change }; for (const r of readers) r(); };

  function heard(message) {
    if (!message.state) { if (now.lostAt !== null) tell({ lostAt: null }); return; }
    const again = now.state && now.state.run !== message.state.run;
    if (again) lastEvent = 0;
    const { screen, ...news } = message.state;
    // Each stream sends the state. One that lags behind another has only its screen read.
    const late = now.state && !again && news.as_of < now.state.as_of;
    const state = late ? now.state : kept(now.state, news);
    let told = again ? {} : now.told;
    for (const e of news.events) {
      if (e.n <= lastEvent) continue;
      lastEvent = e.n;
      if (TOLD.includes(e.what)) told = { ...told, [e.agent]: e.what };
      else if (e.what === "agent-started" && told[e.agent]) told = { ...told, [e.agent]: undefined };
    }
    const screens = again ? {} : now.screens;
    if (!screen) return tell({ state, screens, told, lostAt: null });
    const was = screens[screen.key];
    // The history is sent only when it changed: until then, the one sent last.
    if (!screen.history && was && was.history) { screen.history = was.history; screen.history_n = was.history_n; }
    tell({ state, screens: { ...screens, [screen.key]: kept(was, screen) }, told, lostAt: null });
  }
  function listen(key) {
    if (streams.has(key)) streams.get(key).close();
    const mine = new EventSource("stream?after=" + lastEvent + (now.state ? "&run=" + now.state.run : "") + (key === null ? "" : "&agent=" + key));
    streams.set(key, mine);
    const lost = () => {
      if (streams.get(key) !== mine) return;
      mine.close();
      if (now.lostAt === null) tell({ lostAt: Date.now() });
      setTimeout(() => { if (streams.get(key) === mine) listen(key); }, AGAIN_AFTER);
    };
    mine.addEventListener("state", (e) => { if (streams.get(key) === mine) heard(JSON.parse(e.data)); });
    mine.addEventListener("ended", lost);
    mine.onerror = lost;
  }
  listen(null);

  return {
    get: () => now,
    subscribe: (reader) => { readers.add(reader); return () => readers.delete(reader); },
    show: (keys) => {
      const wanted = keys.length ? keys : [null];
      for (const [key, stream] of streams) if (!wanted.includes(key)) { stream.close(); streams.delete(key); }
      for (const key of wanted) if (!streams.has(key)) listen(key);
    },
    // Takes away what was said to have gone wrong for an agent.
    read: (agent) => tell({ told: { ...now.told, [agent]: undefined } }),
    // Answers {outcome, words}: "sent", "ask" (send again with `agreed` once the person said yes) or "refused".
    send: (agent, what) => post("send", { token: now.state.typing, run: now.state.run, agent, text: "", agreed: false, ...what }),
    // Keeps a file on this computer for a message to name: {outcome, words, path}.
    attach: (file) => base64(file).then((bytes) => post("attach", { token: now.state.typing, name: file.name, bytes }, FILE_WAIT), () => ({ outcome: "refused", words: "The browser could not read it." })),
    // One project, by its folder: {name, goal, instructions, files, more}, or a `problem`.
    projectPage: (folder) => (now.state.typing ? ask("project-page", { token: now.state.typing, folder, action: "open" }) : Promise.resolve({ problem: "This page may not change anything here. \"page_can_type\" is off in Lillignode's settings." })),
    // Keeps its name, what its agents are told first and, where one is given, its goal.
    describe: (folder, name, instructions, goal) => post("project-page", { token: now.state.typing, folder, action: "save", name, instructions, goal }),
    // Keeps how many agents its lead may have running; none, it asks for each.
    care: (folder, care) => post("project-page", { token: now.state.typing, folder, action: "care", care }),
    team: (folder, team) => post("project-page", { token: now.state.typing, folder, action: "team", team }),
    dropRule: (folder, rule) => post("project-page", { token: now.state.typing, folder, action: "rule-remove", rule }),
    // Changes the note that says `was`; with no `words` it is removed.
    note: (folder, was, words) => post("project-page", { token: now.state.typing, folder, action: "note", was, words }),
    // Puts a copy of a file in its folder, never over one that is there.
    addFile: (folder, file) => base64(file).then((bytes) => post("project-file", { token: now.state.typing, folder, name: file.name, bytes }, FILE_WAIT), () => ({ outcome: "refused", words: "The browser could not read it." })),
    // What an agent can call: its `skills` and tool `servers`, or a `problem`.
    about: (agent) => ask("about?agent=" + agent),
    // The projects, the saved setups, each program found here and how it is signed in, and the token to start with.
    // Null when Lillignode does not answer. `again` looks for the programs afresh.
    teams: (again) => reads("teams" + (again ? "?again=1" : ""), again ? 20000 : 5000).then((r) => (r.ok ? r.json() : null)).catch(() => null),
    // Starts agents, or keeps where new projects go: `token` is the one `teams` gave.
    start: (token, what) => post("start", { token, run: String(now.state.run), ...what }),
    // What a new project's name would make: {folder, exists, problem}. Makes nothing.
    project: (token, name) => post("project", { token, name }, 5000),
    // Asks for a folder in the system's own dialog, on the computer Lillignode runs on: {outcome, words, folder}.
    folder: (token, from) => post("folder", { token, from }, 30 * 60 * 1000),
    // The folders in one, for a phone: {folder, up, folders: [{name, path}], more}, or a `problem`.
    folders: (token, from) => ask("folders", { token, from }),
    // Installing a program with its maker's own line: without `action`, where that stands; else "run", "stop" or
    // "check". Answers what it printed and its `state`, or {problem}.
    setup: (token, agent, action) => ask("setup" + (action ? "" : "?agent=" + encodeURIComponent(agent)), action && { token, agent, action }),
    // Using this page from a phone: without `action`, where setting that up stands; else one step of it, with the
    // name or PIN it needs. Answers the whole picture, or {problem} with no `step`.
    phone: (token, action, value = "") => ask("phone", action && { token, action, value }),
    // Alerts on this phone: "look" and "off" with its own address, "on" with all its browser was given. Answers
    // {key, on} or {problem}. The computer sends a first one before it answers, so it can take a while.
    alerts: (token, action, value) => ask("alerts", { token, action, value }, 30000),
    // One skill's text, and what can be done to it (docs/page-interface.md).
    skill: (agent, id) => ask("skill?agent=" + agent + "&id=" + id),
    skillDo: (what) => (now.state.typing ? ask("skill", { token: now.state.typing, ...what }) : Promise.resolve({ problem: "This page may not change files, so nothing was changed. \"page_can_type\" is off in Lillignode's settings." })),
    // The text of one file an agent reads: the `index`th in its `about`, with that file's `check`.
    file: (agent, index, check) => ask("about?agent=" + agent + "&file=" + index + "&check=" + check),
    // Changes one agent: "rename" or "instructions" with `words`, "remove-ask" (what taking it out leaves), "remove".
    seat: (action, agent, words = "") => post("seat", { token: now.state.typing, id: String(agent.key), action, words }),
    // The tool servers each program has of its own, or {problem}. Runs each program's own list command.
    servers: () => ask("settings"),
    // The mods here, and the word their frames are read under, or {problem}.
    mods: () => ask("mods"),
    // The numbers saved for the mods that are on: {folder, feeds, problem}, or only a {problem}.
    feeds: () => ask("feeds"),
    // What a mod says of itself: {text}, or a {problem}.
    guide: (id) => ask("mod?guide=" + id),
    // Turns a mod on or off, starts a draft, gets one: `action` says which (docs/page-interface.md).
    mod: (what) => (now.state.typing ? post("mod", { token: now.state.typing, ...what }, what.action === "bring" ? 180000 : 60000) : Promise.resolve({ outcome: "refused", words: "This page may not change anything here. \"page_can_type\" is off in Lillignode's settings." })),
    // Where one of the workshop's pictures is read from.
    picture: (file) => "scene/" + file,
    // Turns Lillignode off, every agent with it.
    off: (token) => post("off", { token, run: String(now.state.run) }),
    // Acts on a hand-off or a card for the user, by its id and check, and answers the same way.
    hand: (what) => post("handoff", { token: now.state.handoffs.token, ...what }),
  };
}
