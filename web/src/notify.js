// The browser's own notification when an agent comes to need the user while this page is not in front.
// Off until the user turns it on. The choice is kept in this browser, under the older page's name for it.
import { stateOf } from "./signs.jsx";

const NAME = "lillignode-notify";
export const canNotify = typeof Notification === "function";
export const notifying = () => canNotify && localStorage.getItem(NAME) === "on";
export async function setNotify(on) {
  localStorage.setItem(NAME, on ? "on" : "off");
  if (on && Notification.permission === "default") await Notification.requestPermission();
}

// Tells of each wait once. `cards` is what waits for the user by the key of the agent that raised it.
// What waited already when the page opened is not told.
let told = null;
export function tell(state, cards, open) {
  const waits = state.agents.flatMap((a) => [
    ...(stateOf(a) === "need" ? [{ id: `${state.run}:${a.key}:${a.needs_you_since}`, a, title: a.name + " needs you", body: (a.question && a.question.text) || "It is waiting for you." }] : []),
    ...(cards[a.key] || []).map((c) => ({ id: c.id, a, title: "A card from " + a.name, body: c.words.split("\n")[0].slice(0, 160) })),
  ]);
  const before = told;
  told = new Set([...(before || []), ...waits.map((w) => w.id)]);
  if (!before || !notifying() || Notification.permission !== "granted" || (document.visibilityState === "visible" && document.hasFocus())) return;
  for (const w of waits) {
    if (before.has(w.id)) continue;
    const shown = new Notification(w.title, { body: w.body, tag: "lillignode-" + w.id });
    shown.onclick = () => { focus(); open(w.a); shown.close(); };
  }
}
