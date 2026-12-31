// The bots of the projects, as the page draws them.

const NONE = [];
export const botsIn = (state, path) => (state.bots ? state.bots.all.filter((b) => b.folder_path === path) : NONE);

// The sign, of those an agent has, that says how a bot stands. One that is away has no sign of its own: whether it
// works on something is not known.
export const signOf = (b) => ({ listening: "idle", "has-job": "work", "job-waits": "start" }[b.stand] || "unknown");

// Whether it can be given work without the user carrying the words: Lillignode starts it, or it came by itself once.
export const ready = (b) => b.starts || !!b.seen;

export const shapeOf = (kind) => ({ "Grok Bot": "grok" }[kind] || "spark");

// The bots as the plan reads whoever does a step.
export const botAgents = (bots) => (bots ? bots.all.map((bot) => ({ bot, key: "bot-" + bot.id, name: bot.name, label: bot.label, lead: false, folder_path: bot.folder_path, shape: shapeOf(bot.kind) })) : NONE);

// What a bot is told to begin with. It fits the 1,000 characters a Grok Bot's link takes.
const BEGIN = "Use the work tool from Lillignode now. It gives you a job, or waits for one. Do the job, then call work again with your full result. Keep calling it until I tell you to stop.";
// Opens Grok Bot with words ready to send, on a device that has its app.
export const wakes = (b) => (b.kind === "Grok Bot" ? "grokbot://app/v1/prompt?text=" + encodeURIComponent(BEGIN) : "");
export const begins = () => BEGIN;
