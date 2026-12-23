// A made-up crew for the try-out page: the same `get`, `subscribe`, `show` and `send` as src/source.js, with
// nothing behind it. No agent runs and nothing leaves the page. The fields are the ones docs/page-interface.md lists.
const DIM = { d: 1 }, TEAL = { fg: 6 }, GREEN = { fg: 2 };
const line = (t, how) => (t === "" ? [] : [{ t, ...how }]);
const SPIN = [..."⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"];
const KINDS = [["Claude Code", "ring"], ["Codex", "hex"], ["Grok Build", "prompt"], ["program", "spark"]].map(([name, shape]) => ({ name, shape, banner: false }));
const MAKER = { "Claude Code": "Anthropic", Codex: "OpenAI", "Grok Build": "xAI" };

const STEPS = [
  "Read src/cart/total.ts", "Read src/cart/total.test.ts", "Ran the cart checks: 41 passed, 1 failed", "The failing one rounds each line before adding them up",
  "Changed src/cart/total.ts to round once, at the end", "Ran the cart checks: 42 passed", "Read src/checkout/receipt.ts", "The receipt shows the same total as the cart", "Looked for other places that round early: none",
];
const ASKS = [
  { text: "Do you want to run this command?", context: ["npm run checks -- --all"], choices: ["Yes", "Yes, and don't ask again for this command", "No"] },
  { text: "Do you want to make this edit to receipt.test.ts?", context: ["+ expect(receipt.total).toBe(cart.total)"], choices: ["Yes", "Yes, allow all edits this session", "No"] },
];
const question = ({ text, context, choices }, n) => ({
  certain: true, text, context, check: "q" + n, about: null, folder: null, by_arrows: false,
  choices: choices.map((label, i) => ({ key: String(i + 1), label, detail: null, marked: i === 0, stops_asking: i === 1 ? "session" : null })),
});

export function madeUp() {
  let made = 0, asks = 0, shown = 1, ticks = 0, at = 0;
  const agent = (name, folder, kind_name, model, state, more) => ({
    key: ++made, name, folder, folder_path: "~/" + folder, label: `${name} (${folder})`, kind_name, vendor: MAKER[kind_name] || null, model, model_name: model,
    running: true, front: made === 1, lead: false, helper_of: null, state, words: "", needs_you: false, needs: null, question: null, ...more,
  });
  let agents = [
    agent("planner", "shop", "Claude Code", "Opus", "idle", { lead: true }),
    agent("tests", "shop", "Claude Code", "Sonnet", "needs-you", { helper_of: "planner", needs_you: true, needs: "permission", question: question(ASKS[0], asks++) }),
    agent("reader", "shop", "Claude Code", "Haiku", "done", { helper_of: "planner" }),
    agent("checkout", "shop", "Codex", "GPT", "working"),
    agent("writer", "handbook", "Grok Build", "Grok", "done", { lead: true }),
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
  const screens = () => {
    const lines = [...wrote.get(shown)], one = agents.find((a) => a.key === shown);
    if (one.state === "working") lines.push([], [{ t: SPIN[ticks % 10] + " ", fg: 6 }, { t: "Working", d: 1 }]);
    return { ...now.screens, [shown]: { key: shown, lines, cursor: null, history: null } };
  };
  let now = { state: null, screens: {}, lostAt: null };
  const readers = new Set();
  const tell = () => { now = { state: { run: "1", typing: "made up", kinds: KINDS, agents }, screens: screens(), lostAt: null }; for (const r of readers) r(); };
  const set = (key, part) => { agents = agents.map((a) => (a.key === key ? { ...a, ...part } : a)); };
  const say = (key, ...lines) => wrote.set(key, [...wrote.get(key), ...lines]);
  const later = (ms, what) => setTimeout(() => { what(); tell(); }, ms);
  const calm = { needs_you: false, needs: null, question: null };
  const ask = (key) => set(key, { state: "needs-you", needs_you: true, needs: "permission", question: question(ASKS[asks % ASKS.length], asks++) });

  tell();
  setInterval(() => {
    ticks++;
    const checkout = agents.find((a) => a.name === "checkout");
    if (ticks % 18 === 0 && checkout.state === "working") {
      say(checkout.key, line("  " + STEPS[at++ % STEPS.length], at % 3 ? DIM : undefined));
      // It finishes now and then, rests, and goes on.
      if (at % STEPS.length === 0) { set(checkout.key, { state: "done" }); later(12000, () => set(checkout.key, { state: "working" })); }
    }
    if (checkout.state === "working" || ticks % 10 === 0) tell();
  }, 100);

  return {
    get: () => now,
    subscribe: (r) => { readers.add(r); return () => readers.delete(r); },
    show: (key) => { shown = key; tell(); },
    send: (key, { text, answer }) => new Promise((done) => setTimeout(() => {
      const one = agents.find((a) => a.key === key);
      if (answer) {
        const label = one.question.choices.find((c) => c.key === answer).label;
        say(key, [], line("> " + label, { b: 1 }));
        set(key, { ...calm, state: "working" });
        later(4000, () => { say(key, line(answer === "3" ? "Left as it was." : "Done.", answer === "3" ? DIM : GREEN)); set(key, { state: "done" }); });
        later(25000, () => ask(key));
      } else {
        say(key, [], line("> " + text, { b: 1 }));
        set(key, { state: "working" });
        later(3000, () => { say(key, line("This is a made-up agent, so nothing was done.", DIM)); if (!agents.find((a) => a.key === key).needs_you) set(key, { state: "done" }); });
      }
      tell();
      done({ outcome: "sent", words: "Sent to " + one.name + "." });
    }, 120)),
  };
}
