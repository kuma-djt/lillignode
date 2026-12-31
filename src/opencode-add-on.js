// Lillignode's add-on for OpenCode, given to each OpenCode it starts, for that
// run only.
//
// Unless its settings say otherwise, OpenCode runs every command its model
// asks for. With this it asks you first when a command deletes, throws changes
// away, pushes, publishes or deploys. What your settings refuse stays refused,
// and what they ask about is still asked. A command you type yourself is not
// asked about.
//
// It also keeps the model and the tokens of this seat's conversation in a file
// of Lillignode's, as OpenCode has them in a database of its own.
//
// Lillignode writes risk.js above this, which says what a command would do.
import { renameSync, writeFileSync } from "node:fs";

export default {
  id: "lillignode",
  async setup(ctx) {
    await ctx.permission.hook("evaluate", (event) => {
      if (event.action !== "shell" || event.effect !== "allow") return;
      const would = event.resources.map(risk).find(Boolean);
      if (!would) return;
      event.effect = "ask";
      event.message = `This would ${would.does}.`;
    });

    const { conversation, figures } = ctx.options;
    const keep = async () => {
      const { model, tokens } = await ctx.session.get({ sessionID: conversation });
      writeFileSync(`${figures}.new`, JSON.stringify({ conversation, model, tokens }));
      renameSync(`${figures}.new`, figures);
    };
    const stop = new AbortController();
    (async () => {
      const types = ["session.usage.updated", "session.model.selected"];
      for await (const event of ctx.event.subscribe({ types, signal: stop.signal })) {
        // Figures that could not be kept are read as not known; the asking goes on.
        if (event.data.sessionID === conversation) await keep().catch(() => {});
      }
    })().catch(() => {});
    return () => stop.abort();
  },
};
