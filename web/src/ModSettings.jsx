import { useEffect, useRef, useState } from "react";
import { Guide } from "./Guide.jsx";

// What there is to choose about the mods here, and their guides. It opens at the mod `at`, where one is given.
export function ModSettings({ mods, at, read, connect }) {
  const list = mods.list.filter((m) => m.settings.length || m.guide || m.connect.length), first = useRef(null);
  useEffect(() => { if (first.current) first.current.scrollIntoView({ block: "center" }); }, []);
  if (!list.length) return null;
  return (
    <section>
      <h2>Your mods</h2>
      {list.map((m) => (
        <div key={m.id} className="mod-set" data-set={m.id} ref={m.id === at ? first : undefined}>
          <div className="choice"><div><b>{m.name}</b>{!m.on && <p className="quiet">Turned off</p>}</div>
            <div className="acts">{m.connect.length > 0 && !m.problem && <button type="button" className="btn pri" onClick={() => connect(m)}>Connect</button>}
              {m.guide && <button type="button" className="btn sec" onClick={() => read(m.id)}>Guide</button>}</div></div>
          {m.settings.map((s) => <Choose key={s.id} mod={m} setting={s} act={mods.act} />)}
        </div>
      ))}
    </section>
  );
}

// One thing to choose. What each option means stands under it, so it is read before it is pressed. The mark moves
// once the choice was kept, never before.
function Choose({ mod, setting, act }) {
  const [busy, setBusy] = useState(false), [said, setSaid] = useState("");
  const choose = async (option) => {
    setBusy(true);
    const done = await act({ action: "choose", id: mod.id, setting: setting.id, option });
    setBusy(false); setSaid(done.words);
  };
  return (
    <fieldset className="radios" disabled={busy}>
      <legend>{setting.name}</legend>
      {setting.options.map((o) => (
        <label key={o.id}><input type="radio" name={mod.id + "." + setting.id} checked={setting.chosen === o.id} onChange={() => choose(o.id)} />
          <span>{o.name}{o.note && <span className="quiet">{o.note}</span>}</span></label>
      ))}
      {said && <p role="status">{said}</p>}
    </fieldset>
  );
}

// A mod's guide, over the settings it was opened from.
export function Reading({ mod, source, back }) {
  const [got, setGot] = useState(null);
  useEffect(() => { let mine = true; source.guide(mod.id).then((x) => mine && setGot(x)); return () => { mine = false; }; }, [source, mod.id, mod.check]);
  return (
    <div className="home whole">
      <div className="mid">
        <header className="top-line"><b className="quiet">Guide</b><button type="button" autoFocus className="btn qui" onClick={back}>Back to Settings</button></header>
        {!got ? <p className="quiet">Reading.</p> : got.text ? <Guide text={got.text} /> : <p role="alert">{got.problem}</p>}
      </div>
    </div>
  );
}
