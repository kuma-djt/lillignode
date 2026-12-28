import { useCallback, useEffect, useState } from "react";
import { signInEvery } from "./signs.jsx";
import { kept } from "./source.js";

// What Lillignode says of projects, setups and programs, asked again while a program waits to be signed in. What did
// not change stays the same object, so a button is not drawn anew under a press.
export function useTeams(source) {
  const [teams, setTeams] = useState(undefined);
  const read = useCallback((again) => source.teams(again === true).then((t) => setTeams((was) => (t ? kept(was, t) : was || null))), [source]);
  const every = teams ? signInEvery(teams.agents) : 0;
  useEffect(() => { read(); }, [read]);
  useEffect(() => {
    const look = () => { if (!document.hidden) read(); };
    addEventListener("focus", look);
    const timer = every ? setInterval(look, every) : 0;
    return () => { removeEventListener("focus", look); clearInterval(timer); };
  }, [read, every]);
  return [teams, read];
}
