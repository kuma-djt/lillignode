// A made-up crew for the try-out page: the same `get`, `subscribe`, `show` and `send` as src/source.js, with
// nothing behind it. No agent runs and nothing leaves the page. The fields are the ones docs/page-interface.md lists.
const DIM = { d: 1 }, TEAL = { fg: 6 }, GREEN = { fg: 2 };
const line = (t, how) => (t === "" ? [] : [{ t, ...how }]);
const SPIN = [..."⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"];
const KINDS = [["Claude Code", "claudecode", "/"], ["Codex", "codex", "$"], ["Grok Build", "grok", "/"], ["program", "spark", null]].map(([name, shape, skill_mark]) => ({ name, shape, skill_mark, banner: false, makes_skills: name !== "program", command: { "Claude Code": "claude", Codex: "codex", "Grok Build": "grok" }[name] || null, model: { at_start: name !== "program", live: name === "Claude Code" ? "/model" : null, resumes: true, names: { "Claude Code": ["opus", "sonnet", "haiku"] }[name] || [], shown: { opus: "Opus", sonnet: "Sonnet", haiku: "Haiku" } } }));
const named = (whose, ...names) => names.map((name) => ({ name, whose, what: "", call: name }));
const SKILLS = [...named("this project", "checkout-rules", "write-a-check"), ...named("its own folder", "find-the-cause", "release-notes", "review", "tidy", "translate")];
const SERVERS = [["issues", "project"], ["calendar", "user"], ["browser", "user"]].map(([name, scope]) => ({ name, scope, state: "on", program: name }));
const MAKER = { "Claude Code": "Anthropic", Codex: "OpenAI", "Grok Build": "xAI" };

const STEPS = [
  "Read src/cart/total.ts", "Read src/cart/total.test.ts", "Ran the cart checks: 41 passed, 1 failed", "The failing one rounds each line before adding them up",
  "Changed src/cart/total.ts to round once, at the end", "Ran the cart checks: 42 passed", "Read src/checkout/receipt.ts", "The receipt shows the same total as the cart", "Looked for other places that round early: none",
];
const ASK = { text: "Do you want to run this command?", context: ["npm run checks -- --all"], choices: ["Yes", "Yes, and don't ask again for this command", "No"] };
const question = ({ text, context, choices }) => ({
  certain: true, text, context, check: "q", about: null, folder: null, by_arrows: false,
  choices: choices.map((label, i) => ({ key: String(i + 1), label, detail: null, marked: i === 0, stops_asking: i === 1 ? "session" : null })),
});

const PICTURES = import.meta.glob("../../assets/scene/*.webp", { query: "?inline", import: "default", eager: true });

export function madeUp() {
  let made = 0, shown = [], ticks = 0, at = 0;
  const agent = (name, folder, kind_name, model, state, more) => ({
    key: ++made, name, folder, folder_path: "~/" + folder, folder_shown: "~/" + folder, label: `${name} (${folder})`, kind_name, vendor: MAKER[kind_name] || null, model, model_name: model,
    running: true, front: made === 1, lead: false, helper_of: null, state, words: "", needs_you: false, needs: null, question: null, ...more,
  });
  let agents = [
    agent("planner", "shop", "Claude Code", "Opus", "idle", { lead: true, asked: [{ words: "The cart and the receipt show different totals. Find out why and fix it.", at: Date.now() - 900000 }] }),
    agent("tests", "shop", "Claude Code", "Sonnet", "needs-you", { helper_of: "planner", needs_you: true, needs: "permission", question: question(ASK) }),
    agent("reader", "shop", "Claude Code", "Haiku", "done", { helper_of: "planner" }),
    agent("checkout", "shop", "Codex", "GPT", "working"),
    agent("writer", "handbook", "Codex", "GPT", "done", { lead: true }),
    agent("links", "handbook", "program", null, "unknown"),
  ];
  const wrote = new Map([
    [1, [line("> The cart and the receipt show different totals. Find out why and fix it.", { b: 1 }), [], line("Three parts:"), line("1. checkout finds where the totals part, and fixes it"), line("2. tests adds a check that compares the two"), line("3. reader lists every place that adds up money"), [], line("reader is done: four places, all in src/cart and src/checkout."), line("I am waiting for the other two.")]],
    [2, [line("> Add a check that the cart and the receipt agree.", { b: 1 }), [], line("Wrote src/checkout/receipt.test.ts", GREEN), line("Next I want to run every check once, to see that nothing else moved.")]],
    [3, [line("> List every place that adds up money.", { b: 1 }), [], ...["src/cart/total.ts", "src/cart/discount.ts", "src/checkout/receipt.ts", "src/checkout/refund.ts"].map((f) => line("  " + f, TEAL)), [], line("Only total.ts rounds before it adds.")]],
    [4, [line("> Find where the totals part, and fix it.", { b: 1 }), [], ...Array.from({ length: 60 }, (_, i) => line(`  ${String(i + 1).padStart(3)}  ${STEPS[i % 3]}`, DIM)), []]],
    [5, [line("> Write the page on returns.", { b: 1 }), [], line("Wrote handbook/returns.md: 6 short sections, 410 words.", GREEN), line("I left the refund time blank. I could not find it anywhere.")]],
    [6, [line("checking 212 links", DIM), line("212 of 212 answered", GREEN), line("next look in one hour", DIM)]],
  ]);
  const ago = (minutes) => Date.now() - minutes * 60000;
  const card = (id, from, to, words, state, minutes, more) => ({ id, check: id, from, to, to_label: to, words, state, made_at: ago(minutes), sent_at: state === "sent" ? ago(minutes) : null, sent_to: state === "sent" ? to : null, why: null, extra: null, ...more });
  let cards = [
    card("h1", "planner (shop)", "reader (shop)", "Do: List every place that adds up money.", "sent", 14),
    card("h2", "planner (shop)", "checkout (shop)", "Do: Find where the totals part, and fix it.", "sent", 11),
    card("h3", "planner (shop)", "tests (shop)", "Do: Add a check that the cart and the receipt agree.", "sent", 11),
    card("m1", "reader (shop)", "planner (shop)", "Four places. Only total.ts rounds before it adds.", "sent", 9),
    card("h4", "planner (shop)", "writer (handbook)", "Do: Say on the returns page that a refund uses the receipt's total.\nDone when: The page says it in one sentence.", "waiting", 2),
    card("d1", "writer (handbook)", "you", "How long does a refund take?\nI left it blank on the returns page. I could not find it anywhere.", "waiting", 5, { extra: { options: ["Up to 5 days", "Up to 10 days", "Leave it blank"], recommended: 2 }, rule: { before: null } }),
  ];
  // The planner's own list. A step nothing was handed out for is still to come.
  const listed = (words, card, to, state = "open") => ({ words, state, record: null, handed: card ? [{ card, to, done: state === "done", record: null }] : [] });
  let list = [
    listed("List every place that adds up money", "h1", "reader (shop)", "done"),
    listed("Find where the totals part, and fix it", "h2", "checkout (shop)"),
    listed("Add a check that the cart and the receipt agree", "h3", "tests (shop)"),
    listed("Ask the shop's bank how it rounds", null, null, "dropped"),
    listed("Say on the returns page which total a refund uses", "h4", "writer (handbook)"),
    { ...listed("Run every check once more"), pick: { agent: "tests (shop)", work: "checking", because: "It did step 3 too", yours: false, prompt: null, may_rule: false } },
    { ...listed("Write down what was changed"), pick: { agent: "reader (shop)", work: "writing", because: "The lead judges that Haiku is enough", yours: false, prompt: null, may_rule: false } },
  ];
  let known = [
    { words: "The cart and the receipt agree on 200 made-up orders", yours: false, holds: false, how: null, seen: null, by: null },
    { words: "The returns page reads right to you", yours: true, holds: false, how: null, seen: null, by: null },
  ];
  const done = (words) => ({ words, state: "done", record: null, handed: [] });
  let older = [
    { folder_path: "~/shop", job: 2, title: "A page for gift cards", state: "open", by: "planner (shop)", at: ago(3), steps: [listed("Write what a gift card can pay for"), listed("Draw the page")] },
    { folder_path: "~/shop", job: 0, title: "Faster search", state: "finished", by: "planner (shop)", at: ago(90), steps: [done("Find what is slow"), done("Keep the index in memory")] },
  ];
  let lines = [
    { card: "h1", from: "planner (shop)", to: "reader (shop)", words: "List every place that adds up money.", at: ago(14), held: false, dropped: false },
    { card: "m1", from: "reader (shop)", to: "planner (shop)", words: "Four places. Only total.ts rounds before it adds.", at: ago(9), held: false, dropped: false },
    { card: "m2", from: "planner (shop)", to: "checkout (shop)", words: "Start with total.ts: reader says it rounds early.", at: ago(8), held: false, dropped: false },
  ];
  const screens = () => Object.fromEntries(shown.map((key) => {
    const lines = [...wrote.get(key)];
    if (agents.find((a) => a.key === key).state === "working") lines.push([], [{ t: SPIN[ticks % 10] + " ", fg: 6 }, { t: "Working", d: 1 }]);
    return [key, { key, lines, cursor: null, history: null }];
  }));
  let now = { state: null, screens: {}, lostAt: null };
  // The second look at the job, which comes once its steps are done.
  let look = { far: "fixing", by: "reader (shop)", faults: [{ what: "The receipt rounds down where the cart rounds up", shown: "node totals.js 19.995\ncart 20.00\nreceipt 19.99" }], remarks: ["The two could share one function"] };
  // Two agents changed one file, and the same line of it.
  let drafts = [{ draft: 2, by: "tests (shop)", files: ["src/cart.js"], state: "stopped", clash: ["src/cart.js"], changed_by: "checkout (shop)" }];
  const readers = new Set();
  const tell = () => { now = { state: { run: "1", typing: "made up", kinds: KINDS, agents, hub: hub(), handoffs: { token: "made up", cards }, plans: [{ folder_path: "~/shop", job: 1, title: "Totals that agree", state: "open", by: "planner (shop)", at: ago(14.5), steps: list, lines: known, look, drafts }, ...older], crew_talk: { bounds: { turns: 6, no_progress: 4 }, talks: [{ folder: "~/shop", held: null, count: lines.length, limit: 40, in_a_row: null, quiet: 0, lines }] } }, screens: screens(), told: {}, lostAt: null }; for (const r of readers) r(); };
  const set = (key, part) => { agents = agents.map((a) => (a.key === key ? { ...a, ...part } : a)); };
  const say = (key, ...lines) => wrote.set(key, [...wrote.get(key), ...lines]);
  const later = (ms, what) => setTimeout(() => { what(); tell(); }, ms);
  const calm = { needs_you: false, needs: null, question: null };

  // An agent says it is finished, to the one who gave it the work. With nothing else going, the lead hands out the next.
  const report = (name, words) => {
    const from = agents.find((a) => a.name === name), at = Date.now(), id = "a" + at;
    if (!cards.some((c) => c.sent_to === from.label)) return;
    cards = [...cards, card(id, from.label, "planner (shop)", words, "sent", 0)];
    list = list.map((s) => (s.handed.some((h) => h.to === from.label) ? { ...s, state: "done", handed: s.handed.map((h) => ({ ...h, done: true })) } : s));
    lines = [...lines, { card: id, from: from.label, to: "planner (shop)", words, at, held: false, dropped: false }];
    later(2500, () => {
      const planner = agents.find((a) => a.name === "planner"), next = list.find((s) => s.state === "open" && !s.handed.length), to = agents.find((a) => a.name === "reader");
      if (!next || agents.some((a) => a.folder === "shop" && ["working", "needs-you"].includes(a.state))) return;
      const mine = "n" + Date.now();
      list = list.map((s) => (s === next ? listed(s.words, mine, to.label) : s));
      cards = [...cards, card(mine, planner.label, to.label, "Do: " + next.words, "sent", 0)];
      say(to.key, [], line("> " + next.words, { b: 1 }));
      set(to.key, { state: "working" });
      later(8000, () => { say(to.key, line("Done.", GREEN)); set(to.key, { state: "done" }); report("reader", "That is done."); });
    });
  };

  // Home and Set up: what is on this made-up computer. Grok Build is not, so that putting it there and signing
  // in to it can be tried.
  const found = { "Claude Code": true, Codex: true, "Grok Build": false }, signedIn = { "Claude Code": "signed in with claude.ai", Codex: "signed in with ChatGPT", "Grok Build": "not signed in" };
  let grok = "idle", home = "~/projects", job = { state: "idle", lines: [] };
  window.fetch = async (path, asked) => {
    if (path !== "signin") throw new Error("This page reaches nothing.");
    grok = JSON.parse(asked.body).action === "start" ? "waiting" : "cancelled";
    if (grok === "waiting") setTimeout(() => { if (grok === "waiting") { grok = "idle"; signedIn["Grok Build"] = "signed in with grok.com"; } }, 4000);
    return { ok: true };
  };
  const setup = async (_, agent, action) => {
    if (action === "run") {
      const mine = (job = { state: "running", lines: [] });
      ["Fetching the installer", "Unpacking", "Made up: nothing was installed"].forEach((l, i) => setTimeout(() => { if (mine.state === "running") mine.lines = [...mine.lines, l]; }, 900 * (i + 1)));
      setTimeout(() => { if (mine.state === "running") { mine.state = "finished"; found[agent] = true; } }, 3400);
    }
    if (action === "stop") job.state = "stopped";
    return { ...job, command: "curl -fsSL https://example.invalid/install.sh | bash", checked: { installed: { found: found[agent] } } };
  };
  const hour = 3600000, plan = (kind_name, tier, windows) => ({ kind_name, known: true, tier, as_of: ago(3), windows: windows.map(([name, used_percent, left]) => ({ name, used_percent, left_percent: 100 - used_percent, resets_at: Date.now() + left * hour })) });
  const plans = [plan("Claude Code", "Max", [["5 hours", 38, 2.5], ["Week", 51, 60]]), plan("Codex", "Plus", [["5 hours", 12, 4], ["Week", 27, 90]])];
  // The skills by id, for every program. A change here is made to these words alone.
  const skills = new Map(["checkout-rules", "write-a-check", "find-the-cause", "release-notes", "review", "tidy", "translate"].map((name, i) => [name, {
    name, tag: i < 2 ? "This project" : "Everywhere", whose: i < 2 ? "this project" : "its own folder", path: (i < 2 ? "~/shop" : "~") + "/.agents/skills/" + name + "/SKILL.md", off: name === "translate", editable: true, takes_effect: "next message",
    what: ["How money is added up and rounded.", "One check for each thing that went wrong.", "Look for the cause before changing anything.", "What changed, in plain words.", "Read a change the way a stranger would.", "Leave less code than there was.", "Say it in another language."][i], sum: "1",
    text: `---\nname: ${name}\n---\n${["Round once, at the end, never line by line.", "Write the check first and watch it fail.", "Say what you saw, then what would explain it.", "Lead with what a user will notice.", "Ask what would break.", "Take out what nothing uses.", "Keep the names of things as they are."][i]}\n`,
  }]));
  const undo = new Map();
  const skillDo = async ({ do: what, id, on, text, to, name, says, everywhere, receipt: r }) => {
    const s = skills.get(id), receipt = "r" + undo.size, before = s && { ...s }, back = () => undo.set(receipt, () => skills.set(id, before));
    const fresh = { name, tag: everywhere ? "Everywhere" : "This project", whose: everywhere ? "its own folder" : "this project", path: (everywhere ? "~" : "~/shop") + "/.agents/skills/" + name + "/SKILL.md", takes_effect: "next message", notes: [], what: (says || "").split("\n")[0], text: `---\nname: ${name}\n---\n${says}\n`, off: false, editable: true, sum: "1" };
    const answers = {
      switch_plan: () => ({ path: "~/.agents/settings", tag: s.tag, lines: [[" ", "skills:", 1], [on ? "-" : "+", "  " + s.name + ": off"]], when: "from its next message", notes: [], was: "" }),
      switch: () => { back(); skills.set(id, { ...s, off: !on }); return { receipt, id, name: s.name, when: "from its next message" }; },
      save: () => { back(); skills.set(id, { ...s, text }); return { receipt, name: s.name }; },
      targets: () => ({ targets: ["Claude Code", "Codex", "Grok Build"].map((kind) => ({ kind, plan: { path: "~/shop/." + kind.split(" ")[0].toLowerCase() + "/skills/" + s.name, tag: "This project", asks: [], taken: false, takes_effect: "next message" } })) }),
      copy: () => { undo.set(receipt, () => {}); return { receipt, name: s.name, path: "~/shop/." + to.split(" ")[0].toLowerCase() + "/skills/" + s.name, copied: { takes_effect: "next message" } }; },
      make_plan: () => (/^[a-z0-9-]+$/.test(name) ? fresh : { problem: "A skill's name is small letters, digits and dashes." }),
      make: () => { skills.set(name, fresh); undo.set(receipt, () => skills.delete(name)); return { ...fresh, id: name, receipt }; },
      undo: () => { undo.get(r)(); return { path: "It" }; },
    };
    const answer = answers[what]();
    setTimeout(tell);
    return answer;
  };
  const hub = () => {
    const plain = (name, what, tag) => ({ name, what, tag, whose: "" });
    return { read_at: Date.now(), plans, inventories: agents.filter((a) => a.kind_name !== "program").map((a) => ({ agent: a.key, sections: [
      { id: "skills", title: "Skills", items: [...skills].filter(([, s]) => s.tag === "Everywhere" || a.folder === "shop").map(([id, s]) => ({ id, name: s.name, what: s.what, whose: s.whose, tag: s.tag, off: s.off })) },
      { id: "servers", title: "Tools", items: [plain("issues", "Reads and writes the issue list", "This project"), plain("calendar", "Reads your calendar", "Everywhere"), plain("browser", "Opens pages", "Everywhere")] },
      { id: "hooks", title: "Hooks", items: a.kind_name === "Codex" ? [] : [plain("After a file changes", "npm run format", "This project")] },
    ] })) };
  };
  const setups = [{ name: "Review crew", shown: "made up", lead: "lead", first_message: false, agents: [["lead (site)", "claude --model opus", "opus"], ["second-look (site)", "codex", null, "lead", "Read each change once more. Say what could go wrong."]].map(([label, runs, model, of, told]) => ({ label, runs, model, helper_of: of || null, instructions: told || null, folder: "site", folder_path: "~/projects/site" })) }];
  // What the user gave each project, and the files in it: a made-up one keeps the names of those added, never a file.
  const pages = new Map(), page = (folder) => pages.get(folder) || pages.set(folder, { name: null, instructions: null, goal: folder.endsWith("/shop") ? "The cart and the receipt show the same total." : null, care: "normal", team_size: null, team_sizes: [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], notes: folder.endsWith("/shop") ? [{ words: "Prices are kept in cents, never as a fraction.", from: "reader (shop)", at: "2026-12-30 14:05 UTC", job: 1 }, { words: "The bank's test account resets every night.", from: "checkout (shop)", at: "2026-12-30 14:20 UTC", job: 1 }] : [], rules: folder.endsWith("/shop") ? [{ rule: 1, question: "Round before or after adding?", answer: "After", at: ago(300), used: 1, idle: false, uses: [{ by: "tests (shop)", at: ago(10), on: "job 1" }] }] : [], notes_problem: null, files: [{ name: "src", is_folder: true }, { name: "README.md", is_folder: false }], more: 0, problem: null }).get(folder);
  const projectPage = async (folder) => ({ ...page(folder) });
  const describe = async (folder, name, instructions, goal) => { Object.assign(page(folder), { name: name || null, instructions: instructions || null, ...(goal !== undefined && { goal: goal || null }) }); return { outcome: "sent", words: "Saved." }; };
  const care = async (folder, how) => { page(folder).care = how; return { outcome: "sent", words: "Saved." }; };
  const team = async (folder, size) => { page(folder).team_size = size; return { outcome: "sent", words: "Saved." }; };
  const note = async (folder, was, words) => { const p = page(folder); p.notes = p.notes.flatMap((n) => (n.words !== was ? [n] : words ? [{ ...n, words, from: "you" }] : [])); return { outcome: "sent", words: "Saved." }; };
  const dropRule = async (folder, rule) => { const p = page(folder); p.rules = p.rules.filter((r) => r.rule !== rule); return { outcome: "sent", words: "Saved." }; };
  const addFile = async (folder, { name }) => {
    const { files } = page(folder);
    if (files.some((f) => f.name === name)) return { outcome: "refused", words: `There is a ${name} in the project already. It was left as it is.` };
    files.push({ name, is_folder: false });
    return { outcome: "sent", words: "" };
  };
  const teams = async () => ({
    teams: setups, problem: null, starting: "made up", signing_in: "made up", projects_folder: home, projects: { known: [["~/shop", 2], ["~/handbook", 5], ["~/projects/garden-log", 4000]].map(([folder, minutes]) => ({ folder, folder_path: folder, used_at: ago(minutes), name: page(folder).name })), chosen: true, problem: null, folder: home },
    trust_new_folders: false, browse: false, agents: Object.keys(found).map((name) => ({ name, found: found[name], sign_in: found[name] ? signedIn[name] : null, signing_in: grok, plan: null, install: "curl -fsSL https://example.invalid/install.sh | bash", docs: null })),
  });
  const start = async (_, what) => {
    if (what.projects_folder) { home = what.projects_folder; return { outcome: "sent", words: "New projects go in " + home + " from now on." }; }
    const beside = agents.find((a) => a.key === what.beside), saved = setups.find((t) => t.name === what.name);
    const members = what.members || saved.agents.map((a) => ({ name: a.label.split(" ")[0], kind: a.runs.startsWith("codex") ? "Codex" : "Claude Code" }));
    const path = beside ? beside.folder_path : what.folder || (what.project ? home + "/" + what.project : "~/projects/site"), folder = path.split("/").pop();
    members.forEach((m, i) => {
      const one = { ...agent(m.name, folder, m.kind, m.model || null, "starting", { lead: !beside && !what.join && i === 0, helper_of: what.helper ? beside.name : null, instructions: what.instructions || null }), folder_path: path, folder_shown: path };
      agents = [...agents, one];
      wrote.set(one.key, i === 0 && what.first_message ? [line("> " + what.first_message, { b: 1 }), []] : []);
      later(1500, () => set(one.key, { state: i === 0 && what.first_message ? "working" : "idle" }));
      later(6000, () => { say(one.key, line("This is a made-up agent, so nothing was done.", DIM)); set(one.key, { state: "done" }); });
    });
    setTimeout(tell, 400);
    return { outcome: "sent", words: members.length === 1 ? "Started " + members[0].name + "." : "Started " + members.length + " agents." };
  };

  // A mod's agent saves its draft a few times, and the page changes at each save. A made-up mod has a look and a
  // layout alone: its own pane needs Lillignode, which serves it.
  let mods = [];
  const SAVES = [
    [2500, "Saved mod.json: a calmer ground", { look: { "--ground": "#12151A", "--deep": "#0D1014" } }],
    [5000, "Saved mod.json: the agent wide, the plan beside it", { layout: { row: ["agent", "plan"], shares: [0.7, 0.3] } }],
    [7500, "Saved mod.json: a second agent under the plan", { layout: { row: ["agent", { col: ["plan", "agent"], shares: [0.4, 0.6] }], shares: [0.6, 0.4] } }],
    [10000, "Saved mod.json: rounder, with larger words", { look: { "--ground": "#12151A", "--deep": "#0D1014", "--r-md": "14px", "--r-lg": "18px", "--t-md": "14px" } }],
  ];
  const write = (id) => {
    const save = (part) => { mods = mods.map((m) => (m.id === id ? { ...m, ...part, check: m.check + "+" } : m)); };
    for (const [ms, words, part] of SAVES) later(ms, () => { const by = agents.find((a) => a.folder === id.split("/")[1]); if (by) say(by.key, line(words, GREEN)); save(part); });
  };
  const mod = async ({ action, id }) => {
    const turn = (part) => { mods = mods.map((m) => (m.id === id ? { ...m, ...part } : m)); return { outcome: "sent", words: "" }; };
    if (action === "make") {
      mods = [...mods, { id: "drafts/" + id, name: id, about: "", by: "", version: "", draft: true, on: true, waits: false, pane: false, problem: null, look: null, layout: null, settings: [], connect: [], guide: false, wants: [], new: [], check: "1" }];
      write("drafts/" + id);
      return { outcome: "sent", words: "", folder: "~/.lillignode/mods/drafts/" + id };
    }
    if (action === "on" || action === "off") return turn({ on: action === "on" });
    if (action === "keep") return turn({ id: id.replace("drafts/", ""), draft: false });
    if (action === "remove") { mods = mods.filter((m) => m.id !== id); return { outcome: "sent", words: "Taken out." }; }
    return action === "shelf" ? { outcome: "refused", words: "This try-out reaches nothing, so there are no mods to get here." } : { outcome: "sent", words: "" };
  };
  const seat = async (action, { key }, words) => {
    const one = agents.find((a) => a.key === key);
    if (action === "remove-ask") return { outcome: "sent", words: `Take out ${one.name}? Its files stay.` };
    if (action === "remove") agents = agents.filter((a) => a.key !== key);
    if (action === "rename") set(key, { name: words, label: `${words} (${one.folder})` });
    if (action === "instructions") set(key, { instructions: words });
    tell();
    return { outcome: "sent", words: "Done." };
  };

  tell();
  setInterval(() => {
    ticks++;
    const checkout = agents.find((a) => a.name === "checkout");
    if (ticks % 18 === 0 && checkout.state === "working") {
      say(checkout.key, line("  " + STEPS[at++ % STEPS.length], at % 3 ? DIM : undefined));
      if (at === STEPS.length * 2) { set(checkout.key, { state: "done" }); report("checkout", "total.ts rounds once now, at the end. All 42 checks pass."); }
    }
    if (checkout.state === "working" || ticks % 10 === 0) tell();
  }, 100);

  return {
    get: () => now,
    subscribe: (r) => { readers.add(r); return () => readers.delete(r); },
    show: (keys) => { shown = keys; tell(); },
    teams, start, setup, skillDo, mod, seat, projectPage, describe, care, team, note, dropRule, addFile,
    guide: async () => ({ problem: "This try-out has no guides." }),
    feeds: async () => ({ problem: "This try-out has no feeds." }),
    mods: async () => ({ mods, box: "none", folder: "~/.lillignode/mods", problem: null }),
    servers: async () => ({ problem: "This try-out has no settings to read." }),
    picture: (file) => PICTURES["../../assets/scene/" + file],
    off: async () => ({ outcome: "refused", words: "This try-out has nothing to turn off." }),
    skill: async (_, id) => ({ ...skills.get(id) }),
    file: async () => ({ text: "Round once, at the end.\nEvery fix comes with a check." }),
    project: async (_, name) => ({ folder: home + "/" + name, exists: name === "garden-log", problem: null }),
    folder: async () => ({ outcome: "refused", words: "This try-out has no folders to show." }),
    attach: (file) => new Promise((done) => setTimeout(() => done({ outcome: "sent", words: "", path: "~/.lillignode/attached/" + file.name }), 400)),
    about: async (key) => (agents.find((a) => a.key === key).kind_name === "program" ? { skills: null, servers: [] } : { skills: SKILLS, servers: SERVERS, files: [{ group: "Instructions", whose: "this project", path: "~/shop/AGENTS.md", check: "1" }] }),
    hand: ({ action, id, choice, words }) => new Promise((done) => setTimeout(() => {
      if (action.startsWith("draft-")) {
        drafts = action === "draft-both" ? drafts.map((d) => ({ ...d, state: "joining" })) : []; tell(); return done({ outcome: "sent", words: "" });
      }
      if (action.startsWith("look-")) {
        look = { ...look, far: { "look-on": "to-come", "look-off": "off", "look-more": "fixing" }[action] }; tell(); return done({ outcome: "sent", words: "" });
      }
      if (action.startsWith("pick")) {
        const says = action === "pick-answer" ? { state: "done" } : {}, it = list[choice].pick || {};
        const pick = action === "pick" ? { agent: words || null, work: it.work || "", because: "", yours: true, prompt: words ? null : "Do only this step: " + list[choice].words, may_rule: !!(words && it.work) } : { ...it, may_rule: false, ...(action === "pick-rule" && { because: "Your rule for " + it.work }) };
        list = list.map((s, i) => (i === choice ? { ...s, ...says, pick } : s)); tell(); return done({ outcome: "sent", words: "" });
      }
      if (action.startsWith("line-")) { const holds = action === "line-holds"; known = known.map((l, i) => (i === choice ? { ...l, holds, how: holds ? "used it" : "failed", seen: null, by: null } : l)); tell(); return done({ outcome: "sent", words: "" }); }
      const c = cards.find((x) => x.id === id), turn = (part) => { cards = cards.map((x) => (x.id === id ? { ...x, ...part } : x)); };
      const to = agents.find((a) => a.label === (c.to === "you" ? c.from : c.to));
      if (action === "dismiss") turn({ state: "dismissed" });
      else {
        const words = action.startsWith("choose") ? c.extra.options[choice] : c.words;
        turn(action.startsWith("choose") ? { state: "dismissed", answer: "choose" } : { state: "held" });
        later(1200, () => {
          if (action === "approve") { turn({ state: "sent", sent_to: c.to, sent_at: Date.now() }); lines = [...lines, { card: id, from: c.from, to: c.to, words: c.words, at: Date.now(), held: false, dropped: false }]; }
          say(to.key, [], line("> " + words.split("\n")[0], { b: 1 }));
          set(to.key, { state: "working" });
          later(5000, () => { say(to.key, line("This is a made-up agent, so nothing was done.", DIM)); set(to.key, { state: "done" }); if (action === "approve") report(to.name, "The page says it now."); });
        });
      }
      tell();
      done({ outcome: "sent", words: "" });
    }, 120)),
    send: (key, { text, answer, switch_model, next_model }) => new Promise((done) => setTimeout(() => {
      const one = agents.find((a) => a.key === key);
      const model = switch_model || next_model || (text.match(/^\/model (.+)/) || [])[1];
      if (model) {
        set(key, next_model ? { next_model } : { model, model_name: model, next_model: null });
        tell();
        done({ outcome: "sent", words: next_model ? one.name + " starts on " + model + " next time." : one.name + " is on " + model + " now." });
        return;
      }
      if (answer) {
        const label = one.question.choices.find((c) => c.key === answer).label;
        say(key, [], line("> " + label, { b: 1 }));
        set(key, { ...calm, state: "working" });
        later(4000, () => { say(key, line(answer === "3" ? "Left as it was." : "Done.", answer === "3" ? DIM : GREEN)); set(key, { state: "done" }); report(one.name, "The check is there, and it passes."); });
      } else {
        say(key, [], ...text.split("\n").map((t, i) => line((i ? "  " : "> ") + t, { b: 1 })));
        set(key, { state: "working" });
        later(3000, () => { say(key, line("This is a made-up agent, so nothing was done.", DIM)); if (!agents.find((a) => a.key === key).needs_you) set(key, { state: "done" }); });
      }
      tell();
      done({ outcome: "sent", words: "Sent to " + one.name + "." });
    }, 120)),
  };
}
