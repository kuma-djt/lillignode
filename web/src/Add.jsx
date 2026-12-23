import { useEffect, useId, useImperativeHandle, useLayoutEffect, useRef, useState } from "react";

// What a message can call, from what the program answers about the agent: its skills, then its tool servers.
// One that is turned off cannot be called.
export const callable = (has) => (has ? [
  ...(has.skills || []).filter((s) => s.what !== "turned off").map((s) => ({ skill: true, name: s.call, about: s.whose })),
  ...(has.servers || []).filter((s) => s.state === "on").map((s) => ({ name: s.name, about: "tools, " + s.scope })),
] : []);

// The menu over the message box. Opened by the button it has a line to search in; opened by typing the agent's
// own mark (`typed` is what follows it) the message box is that line, and only skills are listed.
// The arrows move, Enter or Tab picks, Escape closes.
export function Add({ ref, agent, has, mark, typed, call, attach, full, close }) {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const id = useId(), menu = useRef(null);
  const want = (typed ?? query).toLowerCase();
  const all = callable(has).filter((x) => (x.skill ? mark : typed === null));
  const found = all.filter((x) => x.name.toLowerCase().includes(want)).sort((a, b) => !!b.skill - !!a.skill || b.name.toLowerCase().startsWith(want) - a.name.toLowerCase().startsWith(want));
  const rows = [...(typed === null && !want && !full ? [{ file: true, name: "Add a file" }] : []), ...found];
  const pick = (r) => (r.file ? attach() : call(r));

  useEffect(() => setAt(0), [want]);
  // No higher than its pane has room for, over the message and under the header.
  useLayoutEffect(() => { const m = menu.current; if (m) m.style.maxHeight = Math.max(120, Math.min(320, m.getBoundingClientRect().bottom - m.closest(".pane").getBoundingClientRect().top - 56)) + "px"; });
  useLayoutEffect(() => { const on = menu.current && menu.current.querySelector("[aria-selected=true]"); if (on) on.scrollIntoView({ block: "nearest" }); }, [at]);
  useEffect(() => {
    const out = (e) => { if (menu.current && !e.target.closest(".message")) close(); };
    document.addEventListener("pointerdown", out);
    return () => document.removeEventListener("pointerdown", out);
  }, []);

  // True when the key was the menu's. A skill typed out in full is sent by Enter, not picked again.
  const key = (e) => {
    if (e.key === "Escape") close();
    else if (!rows.length || (e.key === "Enter" && typed !== null && rows.some((r) => r.name === typed))) return false;
    else if (e.key === "ArrowDown") setAt((at + 1) % rows.length);
    else if (e.key === "ArrowUp") setAt((at + rows.length - 1) % rows.length);
    else if ((e.key === "Enter" && !e.shiftKey) || (e.key === "Tab" && !e.shiftKey)) pick(rows[Math.min(at, rows.length - 1)]);
    else return false;
    e.preventDefault();
    return true;
  };
  useImperativeHandle(ref, () => ({ key }));

  // Nothing of that name: the words are the agent's own command, and the box sends them as they are.
  if (typed !== null && !rows.length) return null;
  const none = !has ? "Reading what " + agent.name + " has." : has.problem ? has.problem : all.length ? "Nothing has that name." : "No skills or tools were found for " + agent.name + ".";
  return (
    <div ref={menu} className="menu">
      {typed === null && <input autoFocus value={query} placeholder="Search skills and tools" aria-label="Search skills and tools" role="combobox" aria-expanded="true" aria-controls={id} aria-activedescendant={rows.length ? id + at : undefined}
        onChange={(e) => setQuery(e.target.value)} onKeyDown={key} />}
      <ul id={id} role="listbox" aria-label={"What " + agent.name + " can use"}>
        {rows.map((r, i) => (
          <li key={(r.file ? "file" : r.skill ? "s" : "t") + r.name + i} id={id + i} role="option" aria-selected={i === at} onPointerMove={() => setAt(i)} onClick={() => pick(r)}>
            <span>{r.skill ? mark + r.name : r.name}</span><span className="quiet">{r.file ? "10 MB at most, or drop it here" : r.about}</span>
          </li>
        ))}
      </ul>
      {!found.length && <p className="quiet">{none}</p>}
      {typed !== null && <p className="quiet">Enter puts it in your message. Esc leaves what you typed.</p>}
    </div>
  );
}
