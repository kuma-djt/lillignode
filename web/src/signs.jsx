// The signs, shapes and words both older pages draw with (src/signs.js, loaded before this).
import { memo } from "react";
export const { SIGN, WORD, PROG, HAT, MARK, stateOf, progOf, useKinds, kindOf, modelWord } = window.LG_SIGNS;

export const Drawn = memo(({ svg, className }) => <span className={className} aria-hidden="true" dangerouslySetInnerHTML={{ __html: svg }} />);

export const isHelper = (a, all) => !!a.helper_of && all.some((x) => x !== a && x.name === a.helper_of && x.folder_path === a.folder_path);

// The agents by project, each lead first and each helper under the agent it helps.
export function crews(agents) {
  const byFolder = new Map();
  for (const a of agents) byFolder.set(a.folder_path, [...(byFolder.get(a.folder_path) || []), a]);
  return [...byFolder].map(([path, all]) => {
    const tops = all.filter((a) => !isHelper(a, all)).sort((a, b) => b.lead - a.lead);
    return { path, name: all[0].folder, rows: tops.flatMap((a) => [a, ...all.filter((h) => h !== a && isHelper(h, all) && h.helper_of === a.name)]), all };
  });
}

// One agent as a node: its program's shape, inside a ring that says its status. The ring is never the
// only sign: the small one at its corner says the same without colour.
export const Node = memo(({ state, shape, small, lead }) => (
  <span className={"node " + state + (small ? " small" : "")} data-state={state}>
    <span className="ring" />
    {shape && <Drawn className="shape" svg={PROG[shape]} />}
    {lead && <Drawn className="cap" svg={HAT(13)} />}
    <Drawn className="badge" svg={SIGN[state]} />
  </span>
));
