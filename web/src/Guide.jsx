import { memo } from "react";

// A mod's guide.md, drawn. It takes the plain part of Markdown: headings, paragraphs, lists, `code`, **bold** and
// links. Anything else, HTML too, is shown as the words it is written in.
const INLINE = /`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^()\s]+)\)/g;

// Where a link goes, or null. A guide comes from whoever wrote the mod, so it leads to https alone, and says where.
function placeOf(address) {
  try { const at = new URL(address); return at.protocol === "https:" && !at.username ? at : null; } catch { return null; }
}

function inline(text) {
  const out = [];
  let from = 0;
  for (const m of text.matchAll(INLINE)) {
    const at = m[4] && placeOf(m[4]), key = m.index;
    out.push(text.slice(from, key), m[1] ? <code key={key}>{m[1]}</code> : m[2] ? <b key={key}>{m[2]}</b>
      : at ? <span key={key}><a href={at.href} target="_blank" rel="noopener noreferrer">{m[3]}</a> <span className="quiet">({at.host})</span></span> : m[0]);
    from = key + m[0].length;
  }
  return [...out, text.slice(from)];
}

// The guide's parts, in order: {kind, lines}. A blank line ends a part, and so does one of another kind.
export function partsOf(text) {
  const parts = [];
  let open = null, fenced = false;
  const put = (kind, line) => { if (!open || open.kind !== kind) parts.push(open = { kind, lines: [] }); open.lines.push(line); };
  for (const line of text.replace(/\r\n?/g, "\n").split("\n")) {
    const heading = /^(#{1,3}) +(.+)$/.exec(line), item = /^ {0,3}([-*]|\d{1,2}\.) +(.+)$/.exec(line);
    if (/^```/.test(line)) { fenced = !fenced; open = null; } else if (fenced) put("pre", line);
    else if (heading) { open = null; put("h" + heading[1].length, heading[2]); open = null; }
    else if (item) put(/\d/.test(item[1]) ? "ol" : "ul", item[2]);
    else if (!line.trim()) open = null;
    // A line under an item or a paragraph goes on with it.
    else if (open) open.lines[open.lines.length - 1] += " " + line.trim();
    else put("p", line.trim());
  }
  return parts;
}

export const Guide = memo(({ text }) => (
  <article className="guide">
    {partsOf(text).map(({ kind: Tag, lines }, i) => (
      Tag === "ul" || Tag === "ol" ? <Tag key={i}>{lines.map((l, n) => <li key={n}>{inline(l)}</li>)}</Tag>
        : Tag === "pre" ? <pre key={i}>{lines.join("\n")}</pre> : <Tag key={i}>{inline(lines.join(" "))}</Tag>))}
  </article>
));
