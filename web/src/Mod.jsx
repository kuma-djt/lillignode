import { memo, useEffect, useRef, useState } from "react";
import { Adder } from "./Adder.jsx";
import { answerTo, broughtOf, buttonOf, downloadOf, fileAt, isPart, pageAt, pagesFor, placeOf, saidOnStage, shownTo, stagesAfter, wantsFeeds } from "./mods.js";
import { Grip } from "./Pane.jsx";
import { line } from "./Plan.jsx";
import { Vault } from "./Vault.jsx";

// A press gives a mod one thing to ask for, not several.
const ONE_PRESS = 1000;
// How long a browser counts a press as the person's, wherever on the page it was.
const PRESS_LASTS = 5000;
// How often, 20 ms apart, an ask is looked at again: it can get here before the browser says it was pressed.
const LOOKS = 5;
const TOUCH = matchMedia("(hover: none)");
let typedAt = 0, tabAt = 0, at = null; // the page's own last press, last Tab, and what the keyboard was in last
for (const kind of ["pointerdown", "keydown"]) addEventListener(kind, (e) => { typedAt = Date.now(); if (e.key === "Tab") tabAt = typedAt; }, true);
addEventListener("focusin", (e) => { if (e.target.tagName !== "IFRAME") at = e.target; });

// Keeps the pointer and the keyboard with the page until the person goes into `frame`: {cover, entered}, what lies
// over it until then, and whether they went into it.
function useEntered(frame) {
  const entered = useRef(false), cover = useRef(null), over = useRef(false);
  // Whether the pointer is over the frame. Chrome keeps that to the frame, so a cover over it hears the pointer
  // arrive, and lets it through from then on, until it is somewhere else on the page.
  const enter = (is) => { over.current = is; if (cover.current) cover.current.style.pointerEvents = is ? "none" : ""; };

  // Something dragged over it stays with the page: the frame would take the pointer, and the drag would never end.
  const reach = (e) => { if (!e.buttons || e.pointerType === "touch") enter(true); };

  // The keyboard goes into a frame only when the person goes there. One that takes it gives it back.
  useEffect(() => {
    const was = (e) => { if (e.target !== frame.current) entered.current = false; };
    // Once the browser is done moving it: until then it would only be moved on again.
    const blur = () => setTimeout(() => {
      if (!frame.current || document.activeElement !== frame.current) return;
      if (over.current || Date.now() - tabAt < 500 || (TOUCH.matches && navigator.userActivation.isActive)) entered.current = true;
      else if (at && at.isConnected) at.focus();
      else frame.current.blur();
    });
    const out = (e) => { if (e.target !== cover.current && e.target !== frame.current) enter(false); };
    addEventListener("pointerover", out);
    addEventListener("focusin", was); addEventListener("blur", blur);
    return () => { removeEventListener("pointerover", out); removeEventListener("focusin", was); removeEventListener("blur", blur); };
  }, [frame]);
  return { entered, cover: <div className="cover" ref={cover} onPointerEnter={reach} onPointerMove={reach} /> };
}

// Hands the browser a file to save, as it does with any download.
function save({ name, bytes }) {
  const link = Object.assign(document.createElement("a"), { href: URL.createObjectURL(new Blob([bytes])), download: name });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  return { outcome: "sent", words: "" };
}

// How much a page in a box may say in a second. One that says more is not heard until the next.
const MOST_SAID = 40;

// A page from the project, in a box over the place the mod gave it. It is a stranger to the page and to the mod: it
// has the files of its own folder and nothing else, and what it says is passed on only as `saidOnStage` has it.
function Stage({ id, src, what, says, hears, hidden }) {
  const frame = useRef(null), { cover } = useEntered(frame), to = useRef(says), scrolled = useRef(null);
  to.current = says;
  useEffect(() => {
    let since = 0, said = 0;
    const tell = (words) => { if (frame.current) frame.current.contentWindow.postMessage({ stage: words }, "*"); };
    const hear = (e) => {
      if (!frame.current || e.source !== frame.current.contentWindow || !e.data || typeof e.data !== "object") return;
      if (Date.now() - since > 1000) { since = Date.now(); said = 0; }
      if (++said > MOST_SAID) return;
      const words = e.data.stage, scroll = words && words.scroll;
      // Read again, a page is where the person left it.
      if (Array.isArray(scroll) && scroll.length === 2 && scroll.every(Number.isFinite)) { scrolled.current = scroll; return; }
      const is = saidOnStage(words);
      if (is && is.ready && scrolled.current) tell({ scroll: scrolled.current });
      if (is) to.current(id, is);
    };
    addEventListener("message", hear);
    // By its window: focused as an element, Chrome would go on calling it the one in use after a press elsewhere.
    hears.current.set(id, { tell, go: () => { if (frame.current) frame.current.contentWindow.focus(); } });
    const all = hears.current;
    return () => { removeEventListener("message", hear); all.delete(id); };
  }, [id, hears]);
  useEffect(() => { scrolled.current = null; }, [src]);
  const [x, y, w, h] = what.at, [l, t, wide, high] = what.within, by = what.width && w ? w / what.width : 1;
  return (
    <div className={"within" + (hidden || !src || !w || !h ? " coming" : "")} style={{ left: l, top: t, width: wide, height: high }}>
      <div className="shown" style={{ left: x - l, top: y - t, width: w, height: h }}>
        {src && <iframe key={src + what.turn} ref={frame} title={what.file} src={src} sandbox={"allow-scripts" + (what.pointer ? " allow-pointer-lock" : "")} referrerPolicy="no-referrer" inert={hidden} style={{ width: w / by, height: h / by, transform: `scale(${by})` }} />}
        {cover}
      </div>
    </div>
  );
}

// One version of a mod, in a frame that can reach nothing: not this page, not the network. All it knows comes
// through the port it is handed once, and all it asks for comes back through it. `ask` decides what is done.
function Frame({ src, shown, tell, hidden, name, pages }) {
  const frame = useRef(null), port = useRef(null), latest = useRef(shown), { entered, cover } = useEntered(frame);
  const [left, setLeft] = useState(false), [stages, setStages] = useState({}), hears = useRef(new Map());
  const now = useRef(pages);
  now.current = pages;
  latest.current = shown;
  const say = useRef(tell);
  say.current = tell;
  useEffect(() => { if (port.current) port.current.postMessage(shown); }, [shown]);
  useEffect(() => () => { if (port.current) port.current.close(); }, []);
  const says = (id, said) => { if (port.current) port.current.postMessage({ stage: id, said }); };

  const load = () => {
    // It is handed the port once. A second load is not the mod that was allowed, and gets nothing.
    if (port.current) { port.current.close(); setLeft(true); say.current({ problem: "It tried to go to another address." }, false); return; }
    const { port1, port2 } = new MessageChannel();
    port.current = port1;
    // One after the other, so that the first thing a press asks for is the one it gets.
    const pressed = () => entered.current && document.activeElement === frame.current && navigator.userActivation.isActive;
    const press = async () => { for (let i = 0; i < LOOKS && !pressed(); i++) await new Promise((done) => { setTimeout(done, 20); }); return pressed(); };
    const hear = async (what) => {
      if ("stage" in what) {
        const box = hears.current.get(what.stage);
        if (what.focus) { if (await press() && box) box.go(); } else if (!what.tell) setStages((was) => stagesAfter(was, what));
        else if (box) box.tell(what.tell);
        return;
      }
      // It was let read them when it was turned on, so this needs no press.
      if (typeof what.read === "string") { fileAt(now.current, what.read).then(({ bytes, words }) => port1.postMessage({ answered: what.id, outcome: bytes ? "sent" : "refused", words, more: { bytes } }, bytes ? [bytes] : [])); return; }
      if (what.ask) await press();
      // How it went goes back to it, whenever that is known: the next ask does not wait for it.
      Promise.resolve(say.current(what, pressed())).then((went) => { if (Number.isInteger(what.id)) port1.postMessage({ answered: what.id, outcome: went ? went.outcome : "refused", words: went ? went.words : "That needs a press in the mod, and leave to do it.", more: went && went.more }); });
    };
    let heard = Promise.resolve();
    port1.onmessage = ({ data }) => { heard = heard.then(() => hear(data && typeof data === "object" ? data : {})); };
    frame.current.contentWindow.postMessage("lillignode", "*", [port2]);
    port1.postMessage(latest.current);
  };
  if (left) return <p className="quiet stopped">It tried to go to another address, so it was stopped.</p>;
  return <><iframe ref={frame} title={name} src={src} sandbox="allow-scripts" referrerPolicy="no-referrer" className={hidden ? "coming" : undefined} inert={hidden} onLoad={load} />{!hidden && cover}
    {pages && Object.entries(stages).map(([id, what]) => <Stage key={id} id={Number(id)} src={pageAt(pages, what.file)} what={what} says={says} hears={hears} hidden={hidden} />)}</>;
}

// A mod's pane. A draft's next version comes in behind the one shown and takes its place once it works.
export const Mod = memo(({ mod, box, state, cards, plan, feeds, look, handle, back, tools, does, heard, allow, front, part }) => {
  const [shows, setShows] = useState(mod.check), [asks, setAsks] = useState(null), [said, setSaid] = useState(""), [helper, setHelper] = useState(null), [adding, setAdding] = useState(null);
  const took = useRef(0);
  const pages = pagesFor(mod, feeds, front);
  const shown = { state: shownTo(mod, state, cards, plan, feeds, front, part), look };
  // The same object until something in it changes, so a mod draws only then.
  const kept = useRef(null), text = JSON.stringify(shown);
  if (!kept.current || kept.current.text !== text) kept.current = { text, shown };

  const answer = async (what) => { const done = await does.answer(what); setSaid(done.outcome === "sent" ? "" : done.words); };
  // Asks the person first, in the pane. Resolves once they said yes or no.
  const waits = useRef(null);
  const first = (words, yes) => {
    if (waits.current) waits.current(false);
    return new Promise((done) => {
      waits.current = (is) => { waits.current = null; setAsks(null); done(is); };
      setAsks({ words, yes, done: waits.current });
    });
  };
  // A press elsewhere on the page a moment ago may be the one the browser counts, so then it is asked.
  const sure = () => Date.now() - typedAt > PRESS_LASTS;
  const NOT_SENT = { outcome: "refused", words: "You said no, so nothing was sent." };
  // The page itself says what went where, whatever the mod shows.
  const told = (agent, went) => { if (went.outcome === "sent") setSaid(`${mod.name} sent ${agent.name} a message.`); return went; };
  const send = async (agent, words) => {
    if (!sure() && !(await first(`Send this to ${agent.name}: "${line(words)}"?`, "Send it"))) return NOT_SENT;
    const went = await does.send(agent, words, false);
    if (went.outcome !== "ask") return told(agent, went);
    return (await first(went.words, "Send it")) ? told(agent, await does.send(agent, words, true)) : NOT_SENT;
  };
  // It always asks, and in the page's own words: what comes in was written by strangers.
  const bring = async ({ repo, commit }) => {
    if (!(await first(`Copy ${repo} from GitHub into ${front.name}? It goes in the folder found, at version ${commit.slice(0, 7)}. Strangers wrote it. Nothing in it is run.`, "Bring it in"))) return { outcome: "refused", words: "You said no, so nothing was copied." };
    setSaid(`Copying ${repo}...`);
    const { outcome, words, name, licence } = await does.bring({ id: mod.id, project: front.folder, repo, commit });
    setSaid(words);
    return { outcome, words, more: { name, licence } };
  };
  // Obsidian opens in a window of its own, so the page says that it did. A folder it does not have yet is added first.
  const obsidian = async (file) => {
    const { folder: project, name } = front, { outcome, words, needs, folder } = await does.obsidian({ id: mod.id, project, file });
    setSaid(words);
    if (outcome !== "sent" || !needs) return { outcome, words };
    if (adding) adding.done(false);
    return new Promise((done) => setAdding({ needs, folder, name, project, done: (is) => { setAdding(null); if (is) setSaid(`Obsidian has ${name} now.`); done({ outcome: is ? "sent" : "refused", words: is ? "" : "Nothing was opened." }); } }));
  };
  const showVaults = async () => { const { words } = await does.obsidian({ id: mod.id, project: adding.project, vaults: true }); setSaid(words); };
  const tell = (check) => (what, pressed) => {
    if (what.ready) { setShows(check); heard(mod.id, check, ""); return undefined; }
    if (typeof what.problem === "string") { heard(mod.id, check, "mod.js: " + what.problem.slice(0, 500)); return undefined; }
    if (!pressed) return undefined;
    // It opens a screen of the page's own, with what its mod.json says.
    if (what.ask === "connect" && mod.connect.length) return void does.connect(mod);
    if (!mod.wants.includes("ask " + what.ask)) return undefined;
    // Moving things about on it changes nothing else, so it may follow or come before another ask.
    if (what.ask === "keep") return placeOf(what.project) && what.value && typeof what.value === "object" ? does.store({ id: mod.id, project: placeOf(what.project), n: Number(what.n) || 0, value: what.value }) : undefined;
    if (Date.now() - took.current < ONE_PRESS) return { outcome: "refused", words: "That was a moment after another press. Press again." };
    took.current = Date.now();
    setSaid("");
    const agent = state.agents.find((a) => a.key === what.agent);
    if (what.ask === "open" && agent) does.open(agent, what.beside === true);
    if (what.ask === "draft" && agent && typeof what.words === "string") does.draft(agent, what.words.slice(0, 20000));
    if (what.ask === "send" && agent && typeof what.words === "string" && what.words.trim()) return send(agent, what.words.slice(0, 20000));
    if (what.ask === "download") { const file = downloadOf(what); return file ? save(file) : { outcome: "refused", words: "That is not a file it can save." }; }
    if (what.ask === "bring" && front && broughtOf(what)) return bring(broughtOf(what));
    if (what.ask === "obsidian" && front && typeof what.note === "string") return obsidian(what.note);
    if (what.ask === "pane" && isPart(what.part)) setSaid(does.pane(mod.id, what.part));
    if (what.ask === "helper" && agent && typeof what.name === "string" && typeof what.instructions === "string") {
      return new Promise((done) => setHelper({ of: agent, begin: { name: what.name.slice(0, 40), words: what.instructions.slice(0, 4000) }, done: (is) => { setHelper(null); done(is ? { outcome: "sent", words: "" } : { outcome: "refused", words: "No helper was added." }); } }));
    }
    if (what.ask === "answer") {
      const sends = answerTo(cards, what.card, what.answer);
      if (!sends) return undefined;
      const card = Object.values(cards).flat().find((c) => c.id === what.card);
      if (sure()) answer(sends);
      else first(`Answer "${line(card.words)}" with "${buttonOf(card, what.answer)}"?`, "Yes").then((is) => { if (is) answer(sends); });
    }
    return undefined;
  };
  const frames = [...new Set([shows, mod.check])];
  return (
    <>
      <header>
        <Grip handle={handle} label={"Move " + mod.name} back={back} />
        <h1>{mod.name}</h1>
        <span className="quiet where">{mod.draft ? "Draft" : "Mod"}</span>
        <span className="tools">{mod.connect.length > 0 && !part && <button type="button" className="btn sec connect" onClick={() => does.connect(mod)}>Connect</button>}{tools}</span>
      </header>
      {allow}
      {feeds && feeds.problem && wantsFeeds(mod) && <p className="quiet said" role="status">{feeds.problem}</p>}
      {asks && <div className="ask" role="alert"><div><p className="asked">{asks.words}</p><div className="acts"><button type="button" className="btn pri" onClick={() => asks.done(true)}>{asks.yes}</button><button type="button" className="btn sec" onClick={() => asks.done(false)}>No</button></div></div></div>}
      {helper && <div><Adder key={helper.of.key} of={helper.of} begin={helper.begin} ended={helper.done} add={(token, kind, h) => does.add(helper.of.folder_path, token, kind, h)} source={does.source} setUp={does.setUp} /></div>}
      {adding && <Vault of={adding} knows={feeds && feeds.obsidian && feeds.obsidian[adding.project] && feeds.obsidian[adding.project].knows} show={showVaults} done={adding.done} />}
      {said && <p className="quiet said" role="status">{said}</p>}
      <div className="mod">{frames.map((check) => <Frame key={check} name={mod.name} src={"../" + box + "/" + mod.id + "?" + check} shown={kept.current.shown} tell={tell(check)} hidden={check !== shows} pages={pages} />)}</div>
    </>
  );
});
