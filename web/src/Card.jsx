import { createContext, useContext, useEffect, useRef, useState } from "react";
import { lift, usePress } from "./feel.js";
import { forYou } from "./progress.js";
import { Shape } from "./signs.jsx";

// Characters that do not show are named: what is approved is exactly what is read.
export const plain = (words) => words.replace(/[\u00AD\u034F\u061C\u115F\u1160\u180B-\u180F\u200B-\u200F\u2028-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]|[\u{E0000}-\u{E0FFF}]/gu, (c) => "[U+" + c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0") + "]");

// What a card asks of the user, in a line.
export const asks = (c) => (forYou(c) ? plain(c.words).split("\n")[0] : `Send this to ${c.to_label || c.to}?`);

const PARTS = ["Do", "Don't", "Done when", "Report"];
// Words written as "Do: ... Don't: ... Done when: ... Report: ...", as [label, text]. Null for any others: those
// are shown whole, as they are.
export function partsOf(words) {
  const rows = [];
  for (const line of words.split("\n")) {
    const m = line.match(/^(Do|Don't|Done when|Report): ?(.*)$/);
    if (m && (!rows.length || PARTS.indexOf(m[1]) > PARTS.indexOf(rows.at(-1)[0]))) rows.push([m[1], m[2]]);
    else if (rows.length) rows.at(-1)[1] += "\n" + line;
    else return null;
  }
  return rows[0][0] === "Do" ? rows : null;
}

// Acts on cards. `sign` changes with what is drawn: a press just after that is not taken, since another button may
// have come under the pointer. `follows` is for what goes with a press already taken.
export function useHand(hand, sign) {
  const [busy, setBusy] = useState(false), [said, setSaid] = useState(""), since = useRef({ sign, at: 0 });
  useEffect(() => { if (since.current.sign !== sign) since.current = { sign, at: Date.now() }; }, [sign]);
  const act = async (what, follows) => {
    if (!follows && Date.now() - since.current.at < 700) { setSaid("This had only just changed, so that press was not taken. Read it, then press again."); return null; }
    setBusy(true);
    const heard = await hand(what);
    setBusy(false);
    setSaid(heard.outcome === "sent" && !["open", "choose-rule"].includes(what.action) ? "" : heard.words);
    return heard;
  };
  return { act, busy, said };
}

const FIELDS = [["Asked", "asked"], ["Why", "why"], ["Changed", "changed"], ["Before", "before"], ["After", "after"], ["Checked", "checked"], ["Where", "path"]];
const Facts = ({ rows, title }) => <dl className="facts-of" title={title}>{rows.map(([label, text]) => <div key={label}><dt>{label}</dt><dd>{text}</dd></div>)}</dl>;

// A box to write in, in place of a card's buttons.
function Writing({ words, label, hint, needed, send, back, busy }) {
  const [text, setText] = useState(words);
  return (
    <form className="writing" onSubmit={(e) => { e.preventDefault(); const go = lift(e.currentTarget.querySelector(".pri"), true); send(text).then((heard) => { if (heard && heard.outcome === "sent") go(); }); }}>
      <textarea autoFocus rows={3} maxLength={2000} value={text} aria-label={hint} placeholder={hint} onChange={(e) => setText(e.target.value)} />
      <div className="acts"><button type="submit" className="btn pri" disabled={busy || (needed && !text.trim())}>{label}</button><button type="button" className="btn qui" onClick={back}>Back</button></div>
    </form>
  );
}

// Whether this page may start agents ("page_can_start" in the settings).
export const MayStart = createContext(true);

// What a card says and what can be done to it: a hand-off to send, a question with its options, agents to start,
// finished work, or a stopped talk between agents. `titled` when its first line stands over it already.
export function Card({ card: c, act, busy, can, titled }) {
  const [writing, setWriting] = useState(null), [asRule, setAsRule] = useState(false), [pressed, onPress] = usePress(), mayStart = useContext(MayStart);
  const x = c.extra || {}, mine = forYou(c), done = x.finished, talk = x.crew_talk, waits = c.state === "waiting" || c.state === "not-sent";
  const reply = (action, more, follows) => act({ action, id: c.id, check: c.check, ...more }, follows);
  const button = (label, kind, press) => <button key={label} type="button" className={"btn " + kind + (pressed === label ? " going" : "")} disabled={busy} onClick={(e) => onPress(e, label, press)}>{label}</button>;
  const write = (label, hint, send, more) => setWriting({ label, hint, send: async (text) => { const heard = await send(text); if (heard && heard.outcome === "sent") setWriting(null); return heard; }, ...more });
  const revise = async (words) => {
    // The revised words are a new card, which waits like any other; this one is put away.
    const heard = await act({ action: "propose", to: c.to_label || c.to, from: (c.from || "Unknown") + ", revised by you", words });
    if (heard && heard.outcome === "sent") await reply("revise", {}, true);
    return heard;
  };
  const all = plain(c.words), parts = !mine && partsOf(all), lines = all.split("\n");
  // A record's words end with its facts, which are listed under them.
  const facts = done ? FIELDS.filter(([, k]) => done[k]).map(([label, k]) => [label, plain(String(done[k]).trim())]) : [];
  const listed = facts.map(([label, text]) => `\n${label}: ${text}`).join("");
  const body = listed && all.endsWith(listed) ? all.slice(0, -listed.length) : all;
  const said = talk ? [lines[2], lines.find((l) => l.startsWith("Last: "))].filter(Boolean).join("\n") : x.start ? lines.slice(1).join("\n").split("\n- ")[0].trim() : titled ? body.split("\n").slice(1).join("\n").trim() : body;
  const acts = !can ? null : done ? [waits && done.waits && button("Accept it", "pri", () => reply("accept")), c.openable && button("Open the file", "sec", () => reply("open")),
    c.tied && button("Send it back", waits ? "sec" : "qui", () => write("Send it back", "What to change (optional)", (words) => reply("send-back", { words })))]
    : !waits ? null
      : talk ? [button("Tell them something", "pri", () => write("Send and go on", "What to tell both of them", (words) => reply("tell", { words }), { needed: true })), button("Keep going", "sec", () => reply("keep-going")), button("Stop", "sec", () => reply("stop"))]
        : x.start ? [mayStart && button(x.start.length === 1 ? "Start it" : `Start all ${x.start.length}`, "pri", () => reply("approve-all")), mayStart && x.start.length > 1 && button("Start one", "sec", () => reply("start-one")), button("Not now", "qui", () => reply("not-now"))]
          : !mine ? [button(`Send it to ${c.to_label || c.to}`, "pri", () => reply("approve")), button("Change the words", "sec", () => write("Use these words", "The words to send", revise, { words: c.words, needed: true })), button("Do not send", "qui", () => reply("dismiss"))]
            : x.options ? x.options.map((o, i) => button(o, x.recommended === i ? "pri" : "sec", () => reply(asRule ? "choose-rule" : "choose", { choice: i })))
              : button("Got it", "sec", () => reply("dismiss"));
  return (
    <>
      {parts ? <Facts rows={parts} title="Exactly these words are typed when you send it" /> : said && <p className="words">{said}</p>}
      {done && <Facts rows={facts} />}
      {x.start && <ul className="to-start">{x.start.map((a, i) => <li key={i}><Shape kind={a.kind} /><b>{a.kind}</b><span className="quiet">{a.model || "its default model"}</span></li>)}</ul>}
      {x.start && waits && !mayStart && <p>This page may not start agents: "page_can_start" is off in Lillignode's settings.</p>}
      {!talk && <p className="quiet">{c.from ? "Says it is from " + c.from : "Sender not said"}{c.state === "not-sent" ? ". Not sent: " + c.why : c.asks ? ". It waits for you because " + c.asks + "." : ""}</p>}
      {c.checklist && <p className="quiet">Read from the record of {c.from || "its sender"} by a script: {c.checklist}</p>}
      {c.rule && can && waits && <label className={"as-rule" + (c.rule.before ? "" : " quiet")}><input type="checkbox" checked={asRule} disabled={busy} onChange={(e) => setAsRule(e.target.checked)} />{c.rule.before ? `You chose "${c.rule.before}" last time too. Answer this the same from now on` : "Answer this the same from now on"}</label>}
      {writing ? <Writing words="" {...writing} busy={busy} back={() => setWriting(null)} /> : acts && <div className="acts">{acts}</div>}
    </>
  );
}
