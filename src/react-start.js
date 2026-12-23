// Loaded before the React page's own files. When one of them is missing, stops, or draws nothing within
// ten seconds, the browser goes to the next look, which says why. The settings are not changed.
"use strict";
(() => {
  let left = false;
  const goBack = (why) => {
    if (left) return;
    left = true;
    sessionStorage.setItem("lillignode.went-back", why);
    location.replace("next");
  };
  // A file that does not load says so on its own element, which the window hears only on the way down.
  const early = (e) => goBack(e.target && e.target.localName ? (e.target.src || e.target.href || "").split("/").pop() + " did not load" : e.message || "it stopped");
  const late = setTimeout(() => goBack("nothing was drawn in ten seconds"), 10000);
  window.addEventListener("error", early, true);
  // The page calls `drawn` at its first drawing, and `goBack` if a later one fails.
  window.LG_START = { goBack, drawn: () => { clearTimeout(late); window.removeEventListener("error", early, true); } };
})();
