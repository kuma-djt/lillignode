// Where the pane stands and how wide the rail is, kept in this browser.
const KEY = "lillignode.layout";
export const PLACES = ["fill", "left", "right", "top", "bottom"];
export const LEAST = 0.28, MOST = 0.72;
export const FIRST = { v: 1, place: "fill", share: 0.55, folded: false };

// A layout that cannot be read is dropped: the first one is used, and the page says so once.
export function readLayout() {
  let text = null;
  try { text = localStorage.getItem(KEY); } catch { /* this browser keeps nothing: the first layout */ }
  if (text === null) return { layout: FIRST, dropped: false };
  try {
    const l = JSON.parse(text);
    if (l.v === 1 && PLACES.includes(l.place) && l.share >= LEAST && l.share <= MOST && typeof l.folded === "boolean") return { layout: l, dropped: false };
  } catch { /* said below */ }
  keepLayout(FIRST);
  return { layout: FIRST, dropped: true };
}
export function keepLayout(layout) {
  try { localStorage.setItem(KEY, JSON.stringify(layout)); } catch { /* kept until the page closes */ }
}

// The place under a point of the work area: near an edge, that side; else all of it; outside it, none.
const EDGE = 0.24;
export function placeAt(area, x, y) {
  const across = (x - area.left) / area.width, down = (y - area.top) / area.height;
  if (across < 0 || across > 1 || down < 0 || down > 1) return null;
  const near = { left: across, right: 1 - across, top: down, bottom: 1 - down };
  const side = Object.keys(near).reduce((a, b) => (near[b] < near[a] ? b : a));
  return near[side] < EDGE ? side : "fill";
}

// How far in from each side of the work area a place stands, as CSS: top, right, bottom, left.
export function insets(place, share) {
  const rest = (1 - share) * 100 + "%";
  return { fill: "0 0 0 0", left: `0 ${rest} 0 0`, right: `0 0 0 ${rest}`, top: `0 0 ${rest} 0`, bottom: `${rest} 0 0 0` }[place];
}
