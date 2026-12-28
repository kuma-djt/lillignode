// The first script in a mod's frame: what a mod has to work with. The page hands the frame one end of a channel
// and nothing else, so all a mod knows came through it, and all it can ask for goes back through it. The page
// decides what is done (web/src/Mod.jsx).
// eslint-disable-next-line no-unused-vars -- the mod's own script, which comes after this one, uses it
const lillignode = (() => {
  // The one way out that no policy closes: a peer connection carries words to any address. A frame made of text
  // would have its own, and XSLT can make one; the policy refuses the other ways (POLICY in src/mods.rs).
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "XSLTProcessor"]) delete window[name];
  const readers = [], before = Number(document.currentScript.dataset.before);
  let port = null, last = null;
  const say = (what) => { if (port) port.postMessage(what); };
  // What waits for the page to say how it went, by its number.
  const waits = new Map();
  let asked = 0;
  const hear = (what) => new Promise((done) => { waits.set(++asked, done); say({ ...what, id: asked }); });
  let broken = "";
  const wrong = (e, line) => {
    const words = String((e && e.message) || e).slice(0, 500) + (line > before ? ` (line ${line - before})` : "");
    broken = broken || words;
    say({ problem: words });
  };
  const draw = () => { for (const read of readers) read(last); };
  addEventListener("error", (e) => wrong(e, e.lineno));
  addEventListener("unhandledrejection", (e) => wrong(e.reason));
  addEventListener("message", function first(e) {
    if (e.source !== parent || !e.ports[0]) return;
    removeEventListener("message", first);
    port = e.ports[0];
    port.onmessage = ({ data }) => {
      if (data.answered) { waits.get(data.answered)?.({ outcome: data.outcome, words: data.words }); waits.delete(data.answered); return; }
      const begins = !last;
      last = data.state;
      for (const [name, value] of Object.entries(data.look)) document.documentElement.style.setProperty(name, value);
      try { draw(); } catch (why) { wrong(why); }
      if (begins && broken) say({ problem: broken });
      else if (begins) say({ ready: true });
    };
  });
  return Object.freeze({
    // Calls `read` with the state now and at every change.
    on: (read) => { readers.push(read); if (last) read(last); },
    // Shows an agent, by its `key`: in the pane in front, or with `beside` in one of its own.
    open: (agent, { beside = false } = {}) => say({ ask: "open", agent, beside }),
    // Puts words in an agent's message box. They are sent only when the person sends them.
    draft: (agent, words) => say({ ask: "draft", agent, words: String(words) }),
    // Sends an agent words, at once. Gives a promise of how it went, as {outcome, words}: "sent", or "refused" and why.
    send: (agent, words) => hear({ ask: "send", agent, words: String(words) }),
    // Keeps an object for one project, by its id, in place of what `state.kept` has there. Gives such a promise too.
    keep: (project, value) => hear({ ask: "keep", project, n: last?.kept?.[project]?.n || 0, value }),
    // Opens a small pane of this mod, or shows the one there is. Its state has the `part` it is for.
    pane: (part) => say({ ask: "pane", part }),
    // Opens the form for a new helper, filled in. The person adds it. Gives a promise of whether they did.
    helper: ({ of, name = "", instructions = "" }) => hear({ ask: "helper", agent: of, name: String(name), instructions: String(instructions) }),
    // Opens the steps in this mod's "connect".
    connect: () => say({ ask: "connect" }),
    // Answers a card, by its `id`, with one of its `answers`.
    answer: (card, answer) => say({ ask: "answer", card, answer }),
    // Makes an element: el("button", { onclick: ... }, "Words", another).
    el: (tag, props, ...inside) => {
      const made = document.createElement(tag);
      for (const [name, value] of Object.entries(props || {})) {
        if (name.startsWith("on") || name in made) made[name] = value; else made.setAttribute(name === "className" ? "class" : name, value);
      }
      made.append(...inside.flat().filter((i) => i !== null && i !== undefined && i !== false));
      return made;
    },
  });
})();
