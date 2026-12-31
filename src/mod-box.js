// The first script in a mod's frame: what a mod has to work with. The page hands the frame one end of a channel
// and nothing else, so all a mod knows came through it, and all it can ask for goes back through it. The page
// decides what is done (web/src/Mod.jsx).
/* exported lillignode -- the mod's own script, which comes after this one, uses it */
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
  // ---------- pages from the project, each in a box of its own that the page lays over a place in the mod ----------
  const stages = new Map();
  let staged = 0, placing = false;
  // The part of the mod that a place can be seen in: inside everything around it that scrolls.
  const seenIn = (at) => {
    let [l, t, r, b] = [0, 0, innerWidth, innerHeight];
    for (let e = at.parentElement; e && e !== document.body && e !== document.documentElement; e = e.parentElement) {
      if (getComputedStyle(e).overflow === "visible") continue;
      const is = e.getBoundingClientRect();
      [l, t, r, b] = [Math.max(l, is.left), Math.max(t, is.top), Math.min(r, is.right), Math.min(b, is.bottom)];
    }
    return [l, t, Math.max(0, r - l), Math.max(0, b - t)];
  };
  // Tells the page where each place is, whenever that changed. A place that is not shown has no size.
  const place = () => {
    for (const [id, s] of stages) {
      const is = s.at.getBoundingClientRect(), now = { stage: id, file: s.file, width: s.width, turn: s.turn, pointer: s.pointer, at: [is.left, is.top, is.width, is.height], within: seenIn(s.at) }, key = JSON.stringify(now);
      if (port && key !== s.told) { s.told = key; say(now); }
    }
    placing = stages.size > 0;
    if (placing) requestAnimationFrame(place);
  };
  addEventListener("error", (e) => wrong(e, e.lineno));
  addEventListener("unhandledrejection", (e) => wrong(e.reason));
  addEventListener("message", function first(e) {
    if (e.source !== parent || !e.ports[0]) return;
    removeEventListener("message", first);
    port = e.ports[0];
    port.onmessage = ({ data }) => {
      if (data.stage) { const s = stages.get(data.stage); if (s) s.on(data.said); return; }
      if (data.answered) { waits.get(data.answered)?.({ outcome: data.outcome, words: data.words, ...(data.more || {}) }); waits.delete(data.answered); return; }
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
    // Reads a file of the project in front, by its `path` in `state.pages.files`. Gives a promise of {outcome, words, bytes}.
    read: (path) => hear({ read: String(path) }),
    // Saves `bytes` as a file among the person's downloads. Gives a promise of how it went.
    download: (name, bytes) => hear({ ask: "download", name: String(name), bytes }),
    // Asks the person to let one version of a public repository, {repo: "owner/name", commit}, be copied into the
    // project. Gives a promise of {outcome, words, name, licence}.
    bring: ({ repo, commit }) => hear({ ask: "bring", repo: String(repo), commit: String(commit) }),
    // Opens the project in front in the person's own Obsidian, or with `note` one of `state.documents.files`, by its
    // `path`. Gives a promise of how it went.
    obsidian: ({ note = "" } = {}) => hear({ ask: "obsidian", note: String(note) }),
    // Shows a page of the project in front, by its `path` in `state.pages.files`, over the element `at`, as if on a
    // screen `width` wide. `on` hears {ready}, {broke, file, line}, {missing}, {outside}, {part}, {let_go} and {moment}.
    // With `pointer`, a game may hold the pointer after a press in it, until Esc.
    stage: (at, { file = "", width = 0, pointer = false, on = () => {} } = {}) => {
      const id = ++staged, s = { at, file, width, pointer: !!pointer, turn: 0, on };
      stages.set(id, s);
      if (!placing) { placing = true; requestAnimationFrame(place); }
      return Object.freeze({
        show: (next) => { for (const name of ["file", "width"]) if (name in next) s[name] = next[name]; },
        reload: () => { s.turn++; },
        // Gives it the keyboard, just after a press in the mod.
        focus: () => say({ stage: id, focus: true }),
        // Asks a game for the moment it is at. `on` hears {moment: {seconds, words, picture}}.
        moment: () => say({ stage: id, tell: { moment: true } }),
        // While on, a press picks a part of the page, told as {part}, in place of doing what it does.
        pick: (is) => say({ stage: id, tell: { pick: !!is } }),
        // Tries changes on the page as it is shown: [{path, words, colour, fill, does}]. No file changes.
        set: (changes) => say({ stage: id, tell: { set: changes } }),
        remove: () => { if (stages.delete(id)) say({ stage: id, gone: true }); },
      });
    },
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
