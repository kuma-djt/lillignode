// The first script in a page that a mod shows from a project (src/stage.rs), before anything of the page's own.
// It takes away the ways out that no policy closes, then tells the page around it what went wrong here and which
// part was pressed. The page's own code can say the same things, so whoever reads them takes them for its words.
(() => {
  // A peer connection carries words to any address. A frame made of text would have its own, so nothing here may
  // make one: not from text, and not from a document that was fetched.
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "XSLTProcessor"]) delete window[name];
  const asks = XMLHttpRequest.prototype, type = Object.getOwnPropertyDescriptor(asks, "responseType");
  delete asks.responseXML;
  Object.defineProperty(asks, "responseType", { ...type, configurable: false, set(to) { const as = String(to); if (as !== "document") type.set.call(this, as); } });
  // A browser too old to refuse such a frame shows nothing of the page (Safari before 26, Firefox before 148). All that
  // comes after this element is its words, never a page.
  if (!window.trustedTypes) { document.write("This browser is too old to show this page safely. Update it, or look on your computer.<plaintext hidden>"); return; }
  trustedTypes.createPolicy("default", { createHTML: (text, kind, sink) => (/srcdoc|<!entity/i.test(sink + text) ? null : text), createScript: (text) => text, createScriptURL: (text) => text });

  // A page here has no storage, and one that asks for it would stop there. This one lasts until the page is read again.
  for (const name of ["localStorage", "sessionStorage"]) {
    const has = new Map(), does = { getItem: (k) => has.get(String(k)) ?? null, setItem: (k, v) => { has.set(String(k), String(v)); }, removeItem: (k) => { has.delete(String(k)); }, clear: () => has.clear(), key: (n) => [...has.keys()][n] ?? null };
    const value = new Proxy({}, {
      get: (_, k) => (k === "length" ? has.size : Object.hasOwn(does, k) ? does[k] : has.get(k)), set: (_, k, v) => { has.set(String(k), String(v)); return true; }, deleteProperty: (_, k) => { has.delete(k); return true; },
      has: (_, k) => has.has(k), ownKeys: () => [...has.keys()], getOwnPropertyDescriptor: (_, k) => (has.has(k) ? { value: has.get(k), writable: true, enumerable: true, configurable: true } : undefined),
    });
    Object.defineProperty(window, name, { value, configurable: true });
  }

  const before = Number(document.currentScript.dataset.before), here = location.href.split(/[?#]/)[0], told = new Set();
  document.currentScript.remove();
  const say = (what) => parent.postMessage({ stage: what }, "*");
  // Each thing once: a mistake in something drawn again and again would be told for ever.
  const once = (what) => { const key = JSON.stringify(what); if (told.size < 50 && !told.has(key)) { told.add(key); say(what); } };
  const wrong = (words, file, line) => once({ broke: String(words).slice(0, 500), file: String(file || "").split(/[?#]/)[0].split("/").pop(), line: file && file.split(/[?#]/)[0] === here ? Math.max(line - before, 0) : line || 0 });
  addEventListener("error", (e) => {
    if (e.target === window) wrong(e.message, e.filename, e.lineno);
    else if (e.target.src || e.target.href) once({ missing: String(e.target.src || e.target.href).slice(0, 300) });
  }, true);
  addEventListener("unhandledrejection", (e) => wrong((e.reason && e.reason.message) || e.reason));
  addEventListener("securitypolicyviolation", (e) => { if (/^https?:/.test(e.blockedURI)) once({ outside: e.blockedURI.slice(0, 300) }); });

  // A browser says where a mistake is only for a script that was asked for this way.
  new MutationObserver((all) => { for (const { addedNodes } of all) for (const e of addedNodes) if (e.localName === "script" && e.hasAttribute("src") && !e.hasAttribute("crossorigin")) e.setAttribute("crossorigin", ""); }).observe(document, { childList: true, subtree: true });

  // ---------- pressing a part of the page, and trying a change on it ----------
  let picking = false, over = null, held = null;
  const css = new CSSStyleSheet();
  css.replaceSync("[data-lg-over]{outline:2px dashed #C17B3E!important;outline-offset:2px!important}[data-lg-held]{outline:2px solid #C17B3E!important;outline-offset:2px!important}html[data-lg-pick] *{cursor:crosshair!important}");
  document.adoptedStyleSheets.push(css);
  const mark = (name, to, was) => { if (was) was.removeAttribute(name); if (to) to.setAttribute(name, ""); return to; };
  // A part by the way to it from the top, or from the nearest one with an id.
  const pathOf = (e) => {
    const way = [];
    for (; e && e !== document.body && e.parentElement; e = e.parentElement) {
      if (e.id) { way.unshift("#" + CSS.escape(e.id)); break; }
      const alike = [...e.parentElement.children].filter((c) => c.tagName === e.tagName);
      way.unshift(CSS.escape(e.tagName.toLowerCase()) + (alike.length > 1 ? `:nth-of-type(${alike.indexOf(e) + 1})` : ""));
    }
    return way.join(" > ") || "body";
  };
  const hex = (colour) => { const n = (colour.match(/[\d.]+/g) || []).map(Number); return !/^rgb/.test(colour) || n[3] === 0 ? "" : "#" + n.slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, "0")).join(""); };
  const isWords = (e) => !e.children.length && e.textContent.trim() !== "" && !/^(input|select|textarea|option|style|script)$/i.test(e.tagName);
  // The colours most used on the page, for a change that fits it.
  const colours = () => {
    const n = {};
    for (const e of [document.body, ...document.body.querySelectorAll("*")].slice(0, 2000)) { const s = getComputedStyle(e); for (const c of [hex(s.color), hex(s.backgroundColor)]) if (c) n[c] = (n[c] || 0) + 1; }
    return Object.keys(n).sort((a, b) => n[b] - n[a]).slice(0, 6);
  };
  const about = (e) => { const s = getComputedStyle(e), fill = hex(s.backgroundColor); return { path: pathOf(e), tag: e.tagName.toLowerCase(), text: e.textContent.trim().replace(/\s+/g, " ").slice(0, 80), words: isWords(e) ? e.textContent.trim().slice(0, 2000) : null, fill: !!fill, colour: fill || hex(s.color), colours: colours() }; };
  const at = (e) => (e.target.nodeType === 1 && e.target !== document.documentElement ? e.target.closest("svg") || e.target : null);
  const stop = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
  addEventListener("pointerover", (e) => { if (picking) over = mark("data-lg-over", at(e), over); }, true);
  for (const kind of ["pointerdown", "mousedown", "pointerup", "mouseup", "submit", "dblclick"]) addEventListener(kind, (e) => { if (picking) stop(e); }, true);
  addEventListener("click", (e) => {
    if (picking) { stop(e); const part = at(e); if (part) { held = mark("data-lg-held", part, held); say({ part: about(part) }); } return; }
    // A link out of the folder would leave an empty box, so it is told instead.
    const link = e.target.closest && e.target.closest("a[href]");
    if (link && /^https?:/.test(link.href) && new URL(link.href).origin !== new URL(here).origin) { e.preventDefault(); say({ outside: link.href.slice(0, 300) }); }
  }, true);
  addEventListener("keydown", (e) => { if (picking && e.key === "Escape") { stop(e); say({ let_go: true }); } }, true);

  // ---------- a game's moment: how long it ran, what it says of itself, and its picture ----------
  const WIDE = 480;
  const picture = () => {
    const all = [...document.querySelectorAll("canvas")].filter((c) => c.width && c.height).sort((a, b) => b.width * b.height - a.width * a.height);
    if (!all.length) return "";
    const by = Math.min(1, WIDE / all[0].width), small = Object.assign(document.createElement("canvas"), { width: Math.round(all[0].width * by), height: Math.round(all[0].height * by) });
    small.getContext("2d").drawImage(all[0], 0, 0, small.width, small.height);
    return small.toDataURL("image/jpeg", 0.7);
  };
  const words = () => { const own = typeof window.moment === "function" ? window.moment() : ""; return (typeof own === "string" ? own : JSON.stringify(own) || "").slice(0, 300); };
  const tried = (what) => { try { return what(); } catch { return ""; } };
  // Asked for after a frame is done, it comes last in the next one: right after the game drew, while a 3D picture is there.
  const moment = () => requestAnimationFrame(() => setTimeout(() => requestAnimationFrame(() => say({ moment: { seconds: performance.now() / 1000, words: tried(words), picture: tried(picture) } }))));

  const times = (s, now, by) => { s.fontSize = parseFloat(now.fontSize) * by + "px"; if (now.paddingTop !== "0px") s.padding = `${parseFloat(now.paddingTop) * by}px ${parseFloat(now.paddingLeft) * by}px`; };
  const DOES = { bigger: (s, now) => times(s, now, 1.35), smaller: (s, now) => times(s, now, 0.8), rounder: (s) => { s.borderRadius = "24px"; }, bolder: (s) => { s.fontWeight = "800"; } };
  addEventListener("message", (e) => {
    if (e.source !== parent || !e.data || typeof e.data.stage !== "object") return;
    e.stopImmediatePropagation();
    const { pick, set, scroll } = e.data.stage;
    if (e.data.stage.moment === true) moment();
    if (typeof pick === "boolean") { picking = pick; document.documentElement.toggleAttribute("data-lg-pick", pick); if (!pick) { over = mark("data-lg-over", null, over); held = mark("data-lg-held", null, held); } }
    // On a slow computer it has no size yet, and a browser passes over a place it is given then.
    if (Array.isArray(scroll)) { if (innerHeight) scrollTo(...scroll); else addEventListener("resize", () => scrollTo(...scroll), { once: true }); }
    for (const change of Array.isArray(set) ? set : []) {
      let part = null;
      try { part = document.querySelector(change.path); } catch { /* not a way to a part */ }
      if (!part) continue;
      if (typeof change.words === "string" && isWords(part)) part.textContent = change.words;
      if (change.colour) part.style[change.fill ? "backgroundColor" : "color"] = change.colour;
      for (const what of change.does || []) if (Object.hasOwn(DOES, what)) DOES[what](part.style, getComputedStyle(part));
    }
  });
  let moved = 0;
  addEventListener("scroll", () => { clearTimeout(moved); moved = setTimeout(() => say({ scroll: [scrollX, scrollY] }), 100); }, true);
  addEventListener("load", () => say({ ready: true }));
})();
