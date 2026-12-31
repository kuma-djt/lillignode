// A small mod that works: it counts your agents by what they are doing. Change it into what you want.
const { on, el } = lillignode;
const WORDS = { need: "need you", work: "working", done: "done", idle: "idle" };

on(({ agents }) => {
  const count = (state) => agents.filter((a) => a.state === state).length;
  const words = (state) => (state === "need" && count(state) === 1 ? "needs you" : WORDS[state]);
  document.getElementById("mod").replaceChildren(
    el("h2", {}, agents.length === 1 ? "1 agent" : agents.length + " agents"),
    el("ul", {}, Object.keys(WORDS).filter(count).map((state) => el("li", { className: state }, count(state) + " " + words(state)))),
  );
});
