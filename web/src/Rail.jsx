import { memo, useCallback, useMemo, useState } from "react";
import { crews, Drawn, isHelper, MARK, Node, progOf, stateOf, WORD } from "./signs.jsx";

const Row = memo(({ agent, helper, on, choose, tip }) => {
  const state = stateOf(agent);
  const words = state === "need" && agent.needs ? "Needs you: " + agent.needs : WORD[state];
  return (
    <button type="button" className={"row" + (on ? " on" : "") + (helper ? " helper" : "")} aria-current={on || undefined} data-agent={agent.name}
      aria-label={agent.name + (helper ? ", helper of " + agent.helper_of : "") + (agent.lead ? ", the lead" : "") + ", " + agent.folder + ": " + words} onClick={() => choose(agent.key)}
      onPointerEnter={(e) => tip(e.currentTarget, agent.name, words)} onPointerLeave={() => tip(null)}
      onFocus={(e) => tip(e.currentTarget, agent.name, words)} onBlur={() => tip(null)}>
      <Node state={state} shape={progOf(agent)} small={helper} lead={agent.lead} />
      <span className="names">
        <span className="name">{agent.name}</span>
        <span className={"doing " + state}>{words}</span>
      </span>
    </button>
  );
});

// The left rail. Folded or not, each node stands in the same place: only the names come and go.
export const Rail = memo(({ agents, shown, choose, folded, fold }) => {
  const projects = useMemo(() => crews(agents), [agents]);
  const [said, setSaid] = useState(null);
  const tip = useCallback((el, name, words) => {
    if (!el) return setSaid(null);
    const at = el.getBoundingClientRect();
    setSaid({ name, words, top: at.top + at.height / 2, left: at.right + 8 });
  }, []);
  const asking = agents.filter((a) => stateOf(a) === "need").length;
  return (
    <nav className={"rail" + (folded ? " folded" : "")} aria-label="Agents">
      <div className="mark"><Drawn className="logo" svg={MARK} /><span className="names">Lillignode</span></div>
      <div className="list" onScroll={() => setSaid(null)}>
        {projects.map((p) => (
          <section key={p.path} aria-label={p.name}>
            <h2 title={p.path}><span className="names">{p.name}</span></h2>
            {p.rows.map((a) => <Row key={a.key} agent={a} helper={isHelper(a, p.all)} on={a.key === shown} choose={choose} tip={tip} />)}
          </section>
        ))}
      </div>
      <button type="button" className="fold" onClick={() => { setSaid(null); fold(); }} aria-expanded={!folded} aria-label={folded ? "Show the names" : "Fold to the signs"}>
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="1.75" y="2.5" width="12.5" height="11" rx="2" /><path d="M6 2.5v11" /></svg>
        <span className="names">Fold</span>
      </button>
      {folded && said && <div className="tip" style={{ top: said.top, left: said.left }} role="presentation"><b>{said.name}</b>{said.words}</div>}
      <div className="sr" role="status">{asking ? asking + (asking === 1 ? " agent needs you" : " agents need you") : ""}</div>
    </nav>
  );
});
