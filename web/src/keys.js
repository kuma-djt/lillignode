// What a key press is to a program in a terminal, or null for one that stays with the browser.
const NAMED = { Escape: "\x1b", Enter: "\r", Backspace: "\x7f", Tab: "\t", ArrowUp: "\x1b[A", ArrowDown: "\x1b[B", ArrowRight: "\x1b[C", ArrowLeft: "\x1b[D", Delete: "\x1b[3~", Home: "\x1b[H", End: "\x1b[F", PageUp: "\x1b[5~", PageDown: "\x1b[6~" };
export function keyOf(e) {
  if (e.isComposing || e.metaKey) return null;
  // Ctrl+C copies where words are selected. Ctrl+V reaches the box as a paste.
  if (e.ctrlKey && (/^v$/i.test(e.key) || (/^c$/i.test(e.key) && String(getSelection())))) return null;
  if (e.ctrlKey && !e.altKey && /^[a-z]$/i.test(e.key)) return String.fromCharCode(e.key.toUpperCase().charCodeAt(0) - 64);
  if (e.key === "Tab" && e.shiftKey) return "\x1b[Z";
  return NAMED[e.key] ?? (e.key.length === 1 && !e.ctrlKey && !e.altKey ? e.key : null);
}

// Sends keys in the order they were pressed, a few at a time. `send` answers whether they were taken; once they
// were not, the rest is dropped and `stop` is called.
export function inOrder(send, stop) {
  let waiting = "", timer = null, last = Promise.resolve(), stops = 0;
  const flush = () => {
    clearTimeout(timer);
    timer = null;
    const keys = waiting, before = stops;
    waiting = "";
    if (keys) last = last.then(async () => {
      if (stops > before || await send(keys)) return;
      stops += 1;
      waiting = "";
      stop();
    });
  };
  return { press: (key) => { waiting += key; if (waiting.length > 200) flush(); else timer ||= setTimeout(flush, 40); }, flush };
}
