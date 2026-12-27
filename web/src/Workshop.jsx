import { memo, useEffect, useImperativeHandle, useRef, useState } from "react";
import S from "../../assets/scene/scene.json";
import SPRITE from "../../src/gnome-screen.txt?raw";
import { still } from "./feel.js";
import { stateOf, WORD } from "./signs.jsx";

const KEPT = "lillignode.scene", REST = 2, MOST = 6;
export const workshopOn = () => { try { return localStorage.getItem(KEPT) !== "off"; } catch { return true; } };
export const setWorkshop = (on) => { try { localStorage.setItem(KEPT, on ? "on" : "off"); } catch { /* this browser keeps nothing */ } };

const FILES = [...S.heads, S.stills.reach, S.stills.on];
// Held for as long as the page is open, so that Home opened again does not ask for its pictures again.
const held = [];
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const share = (part, whole) => (part / whole) * 100 + "%";
const [W, H] = S.size, [GX, GY, GW, GH] = S.glass;
const GLASS = { left: share(GX, W), top: share(GY, H), width: share(GW, W), height: share(GH, H), borderRadius: S.glassRadius };

// The small gnome's drawing: its rows of letters, and how strong each letter's colour is.
const lines = SPRITE.split(/\r?\n/), top = lines.findIndex((l) => l.startsWith("template")) + 1;
const ROWS = lines.slice(top, lines.indexOf("", top));
const SHADE = Object.fromEntries(lines.map((l) => l.trim().split(/\s+/)).filter(([ch, , token]) => ch.length === 1 && token && token.startsWith("--")).map(([ch, , , mix]) => [ch, +mix / 100 || 1]));

// One agent in the cabinet's glass, in its state's colour.
function Gnome({ agent }) {
  const at = useRef(null), state = stateOf(agent);
  useEffect(() => {
    const g = at.current.getContext("2d");
    g.clearRect(0, 0, ROWS[0].length, ROWS.length);
    g.fillStyle = getComputedStyle(at.current).color;
    ROWS.forEach((row, y) => [...row].forEach((ch, x) => { if (SHADE[ch]) { g.globalAlpha = SHADE[ch]; g.fillRect(x, y, 1, 1); } }));
  }, [state]);
  return <canvas ref={at} width={ROWS[0].length} height={ROWS.length} className={state + (agent.running ? " up" : "")} title={`${agent.name}: ${WORD[state]}`} />;
}

// The workshop behind Home. Each picture is the whole scene, laid over the others: the one shown fades in on top
// while the last stays solid under it. The keeper looks to where the pointer is, or where a finger pressed.
// `lever.current()` has the keeper pull the lever, and is done once it is down. assets/scene/scene.json has the numbers.
export const Workshop = memo(({ source, agents, lever }) => {
  const [looks, setLooks] = useState(REST), [toward, setToward] = useState(REST), [pulled, setPulled] = useState(null);
  const stage = useRef(null), read = useRef(0), busy = useRef(false);
  if (!held.length) for (const f of FILES) { const i = new Image(); i.src = source.picture(f); held.push(i); }

  useEffect(() => {
    const look = (e) => {
      if (still.matches) return;
      const r = stage.current.parentElement.getBoundingClientRect(), at = ((e.clientX - r.left) / r.width) * 5;
      // Between two places it looks at, a little room where it stays as it is.
      if (Math.abs(at - Math.min(4, Math.max(1, Math.round(at)))) > S.turn.buffer) setToward(Math.min(4, Math.max(0, Math.floor(at))));
    };
    const rest = () => setToward(REST);
    document.addEventListener("pointermove", look);
    document.addEventListener("pointerdown", look);
    document.documentElement.addEventListener("mouseleave", rest);
    return () => { document.removeEventListener("pointermove", look); document.removeEventListener("pointerdown", look); document.documentElement.removeEventListener("mouseleave", rest); };
  }, []);
  // One picture at a time, and none before all are there.
  useEffect(() => {
    if (looks === toward || pulled) return undefined;
    const timer = setTimeout(() => { if (read.current === FILES.length) setLooks(looks + Math.sign(toward - looks)); }, S.turn.step);
    return () => clearTimeout(timer);
  }, [looks, toward, pulled]);
  useImperativeHandle(lever, () => async () => {
    if (busy.current || still.matches || read.current < FILES.length || !stage.current.offsetHeight) return;
    busy.current = true;
    setPulled(S.stills.rest); setLooks(REST);
    await wait(S.switch.reach);
    setPulled(S.stills.reach);
    await wait(S.switch.on - S.switch.reach);
    setPulled(S.stills.on);
    wait(S.switch.rest - S.switch.on).then(() => { busy.current = false; setPulled(null); });
  }, []);

  const running = agents.filter((a) => a.running).length, seen = agents.length > MOST ? MOST - 1 : MOST;
  return (
    <div className="scene" aria-hidden="true">
      <div className="behind">
        <div className="stage" ref={stage}>
          {FILES.map((f) => <img key={f} src={source.picture(f)} alt="" draggable={false} className={f === (pulled || S.heads[looks]) ? "on" : ""} onLoad={() => { read.current += 1; }} />)}
          <div className="glass" style={GLASS}>
            <b title={running === 1 ? "1 agent running" : running + " agents running"}>{running}</b>
            <span>{agents.slice(0, seen).map((a) => <Gnome key={a.key} agent={a} />)}{agents.length > seen && <small title={agents.length - seen + " more agents"}>+{agents.length - seen}</small>}</span>
          </div>
        </div>
      </div>
    </div>
  );
});
