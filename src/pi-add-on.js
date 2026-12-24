// Lillignode's add-on for Pi, given to each Pi it starts, for that run only.
//
// Pi runs every command its model asks for. With this it asks you first when
// a command deletes, throws changes away or pushes, and it refuses such a
// command where there is no screen to ask on. It goes by the words of the
// command: what a script does once it runs is not seen here, and a command
// you type yourself is not asked about.
//
// Lillignode writes CREW above this: its connector for this seat, or null.

const word = (names) => new RegExp(`(?<=^|[\\s;&|(){}"'\`\\\\/])(${names})(\\.exe)?(?=$|[\\s;&|(){}"'\`])`, "i");
// The first sign found names what is asked, so pushing comes before the rest.
const SIGNS = [
  ["push", /\b(git|hg|docker|podman)\b[^;&|\n]*(?<!\bstash)\spush(?=$|[\s;&|)"'`])/i],
  ["delete something", word("rm|rmdir|unlink|shred|del|erase|rd|ri|remove-item")],
  ["delete something", /\s--?delete\b/i],
  ["delete something", /\s(-X|--request|-Method)[\s=]*["']?delete\b/i],
  ["delete something", /\bgh\s[^;&|\n]*\bdelete\b/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\s(clean|restore)\b/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\sreset\b[^;&|\n]*\s--hard\b/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\scheckout\b[^;&|\n]*\s(--|\.|-f|--force)(?=\s|$)/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\sbranch\b[^;&|\n]*\s-[a-z]*d/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\sstash\s+(drop|clear)\b/i],
];

/** What a command would do that is asked about first, and where in it; null for any other. */
export function risk(command) {
  for (const [does, sign] of SIGNS) {
    const found = sign.exec(command);
    if (found) return { does, at: found.index };
  }
  return null;
}

/** A command on one line, or the part of a long one around `at`. */
export function shown(command, at) {
  const flat = (text) => text.replace(/[\s\p{C}]+/gu, " ").trim();
  if (command.length <= 300) return flat(command);
  const from = Math.max(0, at - 100);
  return `Part of a longer command, all of it above: … ${flat(command.slice(from, from + 280))} …`;
}

export default function (pi) {
  // Bash and PowerShell both take their words as `command`.
  pi.on("tool_call", async ({ input }, ctx) => {
    const command = input?.command;
    const would = typeof command === "string" && risk(command);
    if (!would) return;
    if (!ctx.hasUI) return { block: true, reason: `This would ${would.does}, and there is no one here to ask.` };
    const said = await ctx.ui.select(`${shown(command, would.at)}\n\nThis would ${would.does}. Run it?`, ["No", "Yes"]);
    if (said !== "Yes") return { block: true, reason: `The person said no: this would ${would.does}.` };
  });
  // After the question, so that a Pi that takes no servers still asks.
  if (CREW) pi.registerMcpServer?.("lillignode", { ...CREW, exposure: "direct" });
}
