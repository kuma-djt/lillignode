import { useEffect } from "react";
import { Line } from "./Connect.jsx";

// What the person does once before Obsidian opens a project: adding its folder there, which only they can, or getting
// Obsidian. The page says it, not the mod, which never learns where the folder is. It closes by itself once Obsidian
// has the folder (`knows`).
export function Vault({ of, knows, show, done }) {
  const added = knows === "yes";
  useEffect(() => { if (added) done(true); }, [added, done]);
  return (
    <div className="ask" role="group" aria-label={"Add " + of.name + " to Obsidian"}><div>
      {of.needs === "get" ? <>
        <p className="asked">Obsidian was not found on this computer</p>
        <p>Get it, open it once, then press this again.</p>
        <div className="acts"><a className="btn pri" href="https://obsidian.md/download" target="_blank" rel="noopener noreferrer">Open obsidian.md</a><button type="button" className="btn sec" onClick={() => done(false)}>Close</button></div>
      </> : <>
        <p className="asked">Add {of.name} to Obsidian, once</p>
        <ol className="steps">
          <li><p>Copy the folder.</p><Line text={of.folder} /></li>
          <li><p>Show Obsidian's vaults.</p><div className="acts"><button type="button" className="btn pri" onClick={show}>Show them</button></div></li>
          <li><p>There, beside "Open folder as vault", press Open. Paste the folder and choose it.</p></li>
        </ol>
        <p className="quiet">Obsidian keeps its settings in a new folder there, named .obsidian. If it asks whether to trust plugins in the folder, say no unless you put them there: an agent can write one.</p>
        <div className="acts"><button type="button" className="btn sec" onClick={() => done(false)}>Not now</button></div>
      </>}
    </div></div>
  );
}
