// Lillignode's add-on for Pi, given to each Pi it starts, for that run only.
//
// Pi runs every command its model asks for. With this it asks you first when
// a command deletes, throws changes away, pushes, publishes or deploys, and it
// refuses such a command where there is no screen to ask on. A command you type
// yourself is not asked about.
//
// Lillignode writes two things above this: risk.js, which says what a command
// would do, and CREW, its connector for this seat, or null.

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
