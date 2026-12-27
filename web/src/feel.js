// How a press is felt: what was pressed keeps its look while it is on its way, and is seen to go once it went.
import { useState } from "react";

export const still = matchMedia("(prefers-reduced-motion: reduce)");
// One of tokens.css's lengths of time, in milliseconds. A tool that makes the page smaller may have written it in seconds.
export const time = (name) => {
  const said = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return parseFloat(said) * (said.endsWith("ms") ? 1 : 1000);
};
export const TICK = '<svg class="tick-of" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.500 6.500 5 9l4.500-6"/></svg>';

// A likeness of `el` as it stands now. The answer lets it go: it rises from there and is gone. The likeness is needed
// since what was pressed has often left the page by the time the answer is heard.
export function lift(el, ticked) {
  const at = el.getBoundingClientRect(), copy = el.cloneNode(true);
  return () => {
    if (still.matches || !at.width) return;
    copy.removeAttribute("disabled");
    copy.inert = true;
    copy.classList.add("ghost");
    if (ticked) copy.insertAdjacentHTML("afterbegin", TICK);
    Object.assign(copy.style, { left: at.left + "px", top: at.top + "px", width: at.width + (ticked ? 20 : 0) + "px", minHeight: at.height + "px" });
    document.body.append(copy);
    copy.animate([{ opacity: 1, transform: "none" }, { opacity: 1, transform: "translateY(-6px)", offset: 0.55 }, { opacity: 0, transform: "translateY(-22px)" }], { duration: 2 * time("--d-land"), easing: "ease-out" }).onfinish = () => copy.remove();
  };
}

// For a row of answers: which one was pressed and is on its way, and what a press does. `does` gives what was heard.
export function usePress() {
  const [pressed, setPressed] = useState(null);
  const press = async (e, name, does) => {
    const go = lift(e.currentTarget, true);
    setPressed(name);
    const heard = await does();
    setPressed(null);
    if (heard && heard.outcome === "sent") go();
  };
  return [pressed, press];
}

// Marks a sign whose meaning changed: it lands in its new look.
export const land = (el) => { if (!still.matches) el.animate([{ scale: 1.7, opacity: 0.3 }, { scale: 1, opacity: 1 }], { duration: time("--d-land"), easing: "cubic-bezier(.2,.8,.2,1)" }); };
