import { memo, useLayoutEffect, useMemo, useRef, useState } from "react";
import { inOrder, keyOf } from "./keys.js";

// The terminal's own 256 colours, as the next look draws them.
const NAMED = ["#1b2733", "#d9655f", "#7fbf7a", "#d9c85f", "#6c9bd9", "#b98ad9", "#4fb3a5", "#d8d2c4", "#5d6b78", "#f08a84", "#a3dd9d", "#f0e085", "#93b8ee", "#d3abee", "#7fd6c9", "#f2ead9"];
const STEPS = [0, 95, 135, 175, 215, 255];
function colour(c) {
  if (c == null) return undefined;
  if (typeof c !== "number") return `rgb(${c.join(",")})`;
  if (c < 16) return NAMED[c];
  const n = c - 16, grey = 8 + (c - 232) * 10;
  return c < 232 ? `rgb(${STEPS[Math.floor(n / 36)]},${STEPS[Math.floor(n / 6) % 6]},${STEPS[n % 6]})` : `rgb(${grey},${grey},${grey})`;
}
const drawn = (r) => r.fg != null || r.bg != null || r.b || r.d || r.i || r.u || r.v;
// A line drawn across the screen. Where long lines go on below, it is cut off instead.
const isRule = (runs) => /^\s*[─━═_╌┄-]{8,}\s*$/.test(runs.map((r) => r.t).join(""));
const Line = memo(({ runs }) => (
  <div className={"line" + (isRule(runs) ? " rule" : "")}>
    {runs.map((r, i) => {
      if (!drawn(r)) return r.t;
      const fg = colour(r.fg), bg = colour(r.bg);
      return <span key={i} className={[r.b && "b", r.d && "d", r.i && "i", r.u && "u"].filter(Boolean).join(" ") || undefined}
        style={r.v ? { color: bg || "var(--deep)", background: fg || "var(--text)" } : { color: fg, background: bg }}>{r.t}</span>;
    })}
    {"\n"}
  </div>
));

// A screen's rows down to the last with anything on it: an agent that fills only the top of its screen is
// not shown as an empty pane. The cursor's row counts.
function filled({ lines, cursor }) {
  let n = lines.length;
  while (n > (cursor ? cursor[0] + 1 : 0) && lines[n - 1].every((r) => !r.t.trim() && r.bg == null && !r.v)) n--;
  return lines.slice(0, n);
}

// An agent's screen, with what scrolled off it above. It stays at the newest line until it is scrolled back.
// A click in it, or Enter on it, gives it the keyboard: each key then goes to the agent through `type`, Escape too,
// until a click elsewhere. `type` is null where nothing may be typed.
export const Screen = memo(({ screen, name, type, say }) => {
  const taker = useRef(null), [typing, setTyping] = useState(false);
  const keys = useMemo(() => type && inOrder(type, () => taker.current && taker.current.blur()), [type]);
  const start = () => { if (type) taker.current.focus({ preventScroll: true }); };
  const box = useRef(null), stuck = useRef(true);
  const [back, setBack] = useState(false);
  const toLatest = () => { box.current.scrollTop = box.current.scrollHeight; };
  useLayoutEffect(() => { if (stuck.current) toLatest(); }, [screen]);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => { if (stuck.current) toLatest(); });
    watch.observe(box.current);
    return () => watch.disconnect();
  }, []);
  const scrolled = () => {
    const b = box.current;
    stuck.current = b.scrollTop + b.clientHeight >= b.scrollHeight - 4;
    setBack(!stuck.current);
  };
  const press = (key) => { toLatest(); keys.press(key); };
  const pressed = (e) => {
    const page = e.shiftKey && { PageUp: -0.9, PageDown: 0.9, End: 1e6 }[e.key], key = page ? null : keyOf(e);
    if (page) box.current.scrollBy(0, page * box.current.clientHeight);
    else if (key !== null) press(key);
    if (page || key !== null) { e.preventDefault(); e.stopPropagation(); }
  };
  // Words that come as input and not as keys: dictation, an input method, a typing tool.
  const wrote = (e) => { const words = e.target.value; if (words && !(e.nativeEvent.isComposing)) { e.target.value = ""; press(words.replace(/\n/g, "\r")); } };
  return (
    <div className={"screen" + (typing ? " typing" : "")}>
      {type && <textarea ref={taker} className="sr" tabIndex={-1} aria-label={"Typing to " + name} autoComplete="off" autoCapitalize="none" autoCorrect="off" spellCheck={false} onFocus={() => setTyping(true)} onBlur={() => { setTyping(false); keys.flush(); }}
        onKeyDown={pressed} onInput={wrote} onCompositionEnd={wrote} onPaste={(e) => { e.preventDefault(); say("To paste, use the message box: a paste is not typed key by key."); }} />}
      <pre ref={box} tabIndex={0} aria-label={name + "'s screen"} onScroll={scrolled}
        onMouseUp={(e) => { if (e.button === 0 && !String(getSelection())) start(); }} onKeyDown={(e) => { if (e.key === "Enter" && !e.repeat) { e.preventDefault(); start(); } }}>
        {!screen && <span className="reading">Reading {name}&apos;s screen.</span>}
        {screen && screen.history && <div className="history">{screen.history.map((runs, i) => <Line key={i} runs={runs} />)}</div>}
        {screen && filled(screen).map((runs, i) => <Line key={i} runs={runs} />)}
      </pre>
      {back && <button type="button" className="btn sec latest" onClick={toLatest}>Jump to latest</button>}
    </div>
  );
});
