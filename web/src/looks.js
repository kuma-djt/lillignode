// The looks that come with the page. Each is made of what a mod's look and layout are made of, and goes through the
// same checks; what those cannot say, such as where a pane has an edge, is in page.css under .look-<id>.
export const LOOK = "look"; // the place a look takes among the mods, in a layout

const MONO = '"Cascadia Mono", "Cascadia Code", Consolas, Menlo, monospace';
const SQUARE = { "--r-sm": "0px", "--r-md": "0px", "--r-lg": "0px" }, ROUND = { "--r-sm": "8px", "--r-md": "12px", "--r-lg": "16px" };

export const LOOKS = [
  { id: "", name: "Lillignode", about: "Panes side by side, as many as you need." },
  { id: "terminal", name: "Terminal", about: "One typeface, square edges and a prompt.", look: { ...SQUARE, "--ui": MONO, "--ground": "#0C0D0E", "--deep": "#0C0D0E" } },
  { id: "chat", name: "Chat", about: "One agent at a time, in one column.", look: { ...ROUND, "--t-lg": "15px", "--deep": "#111214" }, layout: "agent" },
  { id: "project", name: "Project", about: "One agent, with the plan beside it.", look: ROUND, layout: { row: ["agent", "plan"], shares: [0.66, 0.34] } },
];
export const lookBy = (id) => LOOKS.find((l) => l.id === id) || LOOKS[0];
