// The signs, shapes and words both older pages draw with (src/signs.js, loaded before this).
import { memo, useLayoutEffect, useRef } from "react";
import { ON_A_PHONE } from "./Phone.jsx";
export const { SIGN, WORD, PROG, HAT, MARK, stateOf, progOf, useKinds, kindOf, kindNamed, kindList, runsOf, modelWord, signedOut, signInEvery } = window.LG_SIGNS;

export const Drawn = memo(({ svg, className }) => <span className={className} aria-hidden="true" dangerouslySetInnerHTML={{ __html: svg }} />);

// How an agent stands, in a line. `waits` is how many of its cards wait for the user.
export const wordsOf = (a, waits) => (stateOf(a) === "need" && a.needs ? "Needs you: " + a.needs : waits ? (waits === 1 ? "A card for you" : waits + " cards for you") : WORD[stateOf(a)]);

// The key of the agent this one helps, or null.
export const helpedBy = (a, all) => { const one = a.helper_of && all.find((x) => x !== a && x.name === a.helper_of && x.folder_path === a.folder_path); return one ? one.key : null; };
export const isHelper = (a, all) => helpedBy(a, all) !== null;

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

// A kind's shape alone, for one that is not started yet; with the lead's cap.
export const Shape = ({ kind, lead }) => <span className="of-kind"><Drawn className="shape" svg={PROG[kindNamed(kind).shape]} />{lead && <Drawn className="cap" svg={HAT(11)} />}</span>;

// Signing in to one kind, as every page draws it: that program's own sign-in, in the browser. `own`: it signs in
// on its own screen instead, once started. It is done at the computer, so a phone is told only that.
export function SignIn({ kind, teams, read, own }) {
  const at = useRef(null);
  useLayoutEffect(() => {
    const draw = () => at.current && at.current.replaceChildren(window.LG_SIGNS.signIn(kind, { token: teams.signing_in, own, redraw: draw, changed: read }));
    draw();
  }, [kind, teams]); // drawn anew only when what it says changes, so a press is never lost
  return ON_A_PHONE ? <p className="d">Sign in to {kind.name} at the computer. This page sees it once you have.</p> : <div ref={at} />;
}
