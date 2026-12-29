import { useEffect, useState } from "react";
import { Toggle } from "./Skill.jsx";

// Only a page opened from an iPhone's or iPad's Home Screen has this: elsewhere there is no way to be told.
const PUSH = navigator.standalone && window.pushManager;
const TITLE = "Tell me when something waits";

// Alerts on this phone while the page is closed. Its browser asks Apple for an address, which the computer then
// sends to by itself. `token` is null where the page may not ask.
export function Alerts({ source, token }) {
  const [now, setNow] = useState(null), [no, setNo] = useState(""), [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!PUSH || !token) return;
    (async () => {
      const had = await PUSH.getSubscription(), said = await source.alerts(token, "look", had ? had.endpoint : "");
      if (said.problem) return setNo(said.problem);
      // Ended at the computer since, or given for another computer's key: asked for afresh at the next press.
      if (had && !said.on) await had.unsubscribe();
      setNow(said);
    })().catch(() => setNo("This phone did not say whether alerts are on. Close this and open it again."));
  }, [source, token]);
  const flip = async () => {
    setBusy(true); setNo("");
    try {
      if (now.on) {
        const had = await PUSH.getSubscription(), said = await source.alerts(token, "off", had ? had.endpoint : "");
        if (said.problem) return setNo(said.problem);
        setNow(said);
        if (had) await had.unsubscribe();
        return;
      }
      // First of all: the phone asks the person only straight after a press.
      const got = await PUSH.subscribe({ userVisibleOnly: true, applicationServerKey: now.key });
      const said = await source.alerts(token, "on", JSON.stringify(got));
      if (!said.problem) return setNow(said);
      setNo(said.problem); await got.unsubscribe();
    } catch (e) {
      setNo(e.name === "NotAllowedError" ? "This phone blocks alerts from Lillignode. Allow them in its own Settings, under Notifications, then try again." : "This phone could not change its alerts. Try again.");
    } finally { setBusy(false); }
  };
  if (!PUSH) return <div className="choice"><div><b>{TITLE}</b><p className="quiet">An iPhone or iPad can do this once the page is on its Home Screen: press Share, then Add to Home Screen, and open it from there. It needs iOS or iPadOS 18.4 or later.</p></div></div>;
  return <div className="choice"><div><b>{TITLE}</b>
    <p className="quiet">Also when this page is closed. Your computer sends how many things wait, never what, through Apple. Only this phone can read it. Apple sees when one is sent.</p>
    {no && <p className="problem" role="alert">{no}</p>}</div>
    {now && <Toggle name={TITLE} on={now.on} press={() => busy || flip()} />}</div>;
}
