import { memo, useCallback, useEffect, useState } from "react";
import { useTeams } from "./useTeams.js";

// Whether this page is itself open on a phone: Lillignode answers this computer at 127.0.0.1 alone.
export const ON_A_PHONE = location.pathname.startsWith("/page/");

const EVERY = 1500;
const STEPS = ["Get Tailscale", "Sign in", "Name this computer", "Pick a PIN", "Allow the secure address", "Connect your phone"];
const AT = { get: 0, open: 0, "sign-in": 1, connect: 1, approve: 1, name: 2, pin: 3, secure: 4, opening: 4, phone: 5 };
const GET = { windows: "https://tailscale.com/download/windows", macos: "https://tailscale.com/download/mac" };

const Out = ({ to, children }) => <a className="btn pri" href={to} target="_blank" rel="noopener noreferrer">{children}</a>;
const Line = ({ text }) => {
  const [said, setSaid] = useState("Copy");
  return <p className="line"><code>{text}</code><button type="button" className="btn sec" onClick={() => navigator.clipboard.writeText(text).then(() => setSaid("Copied"), () => setSaid("Select it to copy"))}>{said}</button></p>;
};
// Dark on white with room around it, whatever the page's colours: a camera needs both.
const Code = ({ of, name }) => <svg className="code" role="img" aria-label={name} viewBox={`-4 -4 ${of.size + 8} ${of.size + 8}`} shapeRendering="crispEdges"><rect x="-4" y="-4" width="100%" height="100%" fill="#fff" /><path d={of.path} fill="#000" /></svg>;

// Sets a phone up to use this page, one step at a time. What is done already is passed over, and it goes on
// where it was left. Then it shows who is in, and turns it all off.
export const Phone = memo(({ source, close }) => {
  const [teams] = useTeams(source), token = teams && teams.phone;
  const [now, setNow] = useState(null), [no, setNo] = useState(""), [busy, setBusy] = useState(false);
  const read = useCallback(() => source.phone().then((x) => (x.problem !== undefined && !x.step ? setNo(x.problem) : setNow(x))), [source]);
  useEffect(() => {
    let timer = 0, open = true;
    const again = async () => { if (!document.hidden) await read(); if (open) timer = setTimeout(again, EVERY); };
    again();
    return () => { open = false; clearTimeout(timer); };
  }, [read]);
  // What is refused is said until something else is pressed. `done` runs only when it went through.
  const press = async (action, value, done) => {
    setBusy(true); setNo("");
    const x = await source.phone(token, action, value);
    setBusy(false);
    if (!x.step) return setNo(x.problem);
    setNow(x);
    return done && done();
  };
  const does = { press, busy: busy || !token };
  return (
    <div className="home phone">
      <div className="mid">
        <h1>Use Lillignode from your phone</h1>
        <p className="quiet">Your phone reaches this computer through Tailscale, a separate company's private network. Its free plan is for non-commercial use. Lillignode never sees your password there, and keeps no account name.</p>
        {no && <p className="problem" role="alert">{no}</p>}
        {!now ? !no && <p className="note" role="status">Looking at this computer.</p> : <>
          {now.problem && <p className="problem" role="status">{now.problem}</p>}
          <ol>{STEPS.map((title, i) => {
            const is = AT[now.step];
            return <li key={title} className={i < is ? "done" : i === is ? "now" : ""} aria-current={i === is ? "step" : undefined}><h2><i aria-hidden="true">{i < is ? "✓" : i + 1}</i>{title}{i < is && <span className="sr">, done</span>}</h2>{i === is && <Step now={now} {...does} />}</li>;
          })}</ol>
          {now.on && <On now={now} {...does} />}
        </>}
        <button type="button" className="btn qui" onClick={close}>Close</button>
      </div>
    </div>
  );
});

function Step({ now, press, busy }) {
  const again = <button type="button" className="btn sec" disabled={busy} onClick={() => press("check")}>Check again</button>;
  if (now.denied) return <><p>Tailscale takes orders only from an administrator of this computer. Nothing was changed. {now.allow ? "Run this once in a terminal, then check again." : "Sign in to this computer as one, then check again."}</p>{now.allow && <Line text={now.allow} />}<div className="acts">{again}</div></>;
  switch (now.step) {
    case "get": return <>
      <p>{now.install ? "Run this in a terminal. It is Tailscale's own line." : "Its own download page opens. Run the installer you get there."} This page goes on by itself when it is done.</p>
      {now.install ? <Line text={now.install} /> : null}
      <div className="acts">{!now.install && <Out to={GET[now.system] || "https://tailscale.com/download"}>Get Tailscale</Out>}{again}</div>
      <p className="quiet">I can't find Tailscale yet. If the installer finished, press Check again.</p></>;
    case "open": return <><p>Tailscale is on this computer but does not answer. Open the Tailscale app, then check again.</p><div className="acts">{again}</div></>;
    case "approve": return <><p>Your Tailscale admin has to approve this computer. Here is the link to send them.</p><Line text={now.approve_at} /><div className="acts">{again}</div></>;
    case "connect": return <><p>Tailscale is off. Your phone can't reach this computer until it is on.</p><div className="acts"><button type="button" className="btn pri" disabled={busy || now.signing_in} onClick={() => press("sign-in")}>{now.signing_in ? "Turning it on" : "Turn Tailscale on"}</button></div></>;
    case "sign-in": return now.signing_in
      ? <><p>{now.sign_in_at ? "Sign in on Tailscale's own page, or make an account there. This page goes on by itself." : "Asking Tailscale for its sign-in page."}</p>{now.sign_in_at && <div className="acts"><Out to={now.sign_in_at}>Open Tailscale's sign-in page</Out></div>}</>
      : <><p>You're not signed in to Tailscale on this computer.</p><div className="acts"><button type="button" className="btn pri" disabled={busy} onClick={() => press("sign-in")}>Sign in</button></div></>;
    case "name": return <Name now={now} press={press} busy={busy} />;
    case "pin": return <Pin press={press} busy={busy} label="Turn on phone access" />;
    case "secure": return <><p>Tailscale asks once whether this computer may have a secure address. Press Enable on its page. This page goes on by itself.</p><div className="acts"><Out to={now.consent_at}>Open Tailscale's page</Out></div><p className="quiet">If it says you are not an admin, your Tailscale admin has to approve this. Here is the link to send them.</p><Line text={now.consent_at} /></>;
    case "opening": return <p role="status">Opening the address for your phone.</p>;
    default: return <Scan now={now} />;
  }
}

function Name({ now, press, busy }) {
  const [name, setName] = useState("my-computer");
  return <form onSubmit={(e) => { e.preventDefault(); press("name", name.trim()); }}>
    <p>Tailscale calls this computer <b>{now.name}</b>. The name becomes part of a secure address, and those are on a public list. Pick one that says nothing about you.</p>
    <label>Its name<input value={name} maxLength={63} spellCheck={false} autoCapitalize="none" onChange={(e) => setName(e.target.value)} /></label>
    <div className="acts"><button type="submit" className="btn pri" disabled={busy || !name.trim()}>{busy ? "Setting the name" : "Use this name"}</button><button type="button" className="btn sec" disabled={busy} onClick={() => press("name", now.name)}>Keep {now.name}</button></div>
  </form>;
}

function Pin({ press, busy, label, done }) {
  const [pin, setPin] = useState("");
  return <form onSubmit={(e) => { e.preventDefault(); press("turn-on", pin, done); }}>
    <p>Your phone asks for it at each visit. 6 to 12 digits. Whoever has it and your Tailscale sign-in can tell your agents to do anything on this computer.</p>
    <label>PIN<input value={pin} type="password" inputMode="numeric" autoComplete="off" maxLength={12} onChange={(e) => setPin(e.target.value.replace(/\D/g, ""))} /></label>
    <div className="acts"><button type="submit" className="btn pri" disabled={busy || pin.length < 6}>{label}</button>{done && <button type="button" className="btn qui" onClick={done}>Cancel</button>}</div>
  </form>;
}

function Scan({ now }) {
  const [ready, setReady] = useState(false);
  if (!now.phone && !ready) return <div className="scan"><Code of={now.app_code} name="A code that opens Tailscale in the App Store" /><div>
    <p>Point your iPhone's camera at this. It opens Tailscale in the App Store. Install it, and sign in with the same account you used here.</p>
    <p className="quiet">On Android, get Tailscale from Google Play.</p>
    <p className="quiet" role="status">No phone on this account yet. This page goes on by itself when there is one.</p>
    <div className="acts"><button type="button" className="btn sec" onClick={() => setReady(true)}>My phone is signed in</button></div></div></div>;
  return <div className="scan"><Code of={now.open_code} name={"A code that opens " + now.address} /><div>
    <p role="status">{now.visits ? "Your phone is in." : now.phone ? "Your phone is connected to Tailscale. Now scan this one, and enter your PIN." : "Scan this one, and enter your PIN."}</p>
    <p>To keep it on your phone, press Share, then Add to Home Screen. It asks for the PIN once more there, and its Settings can then turn on alerts.</p>
    <p className="quiet path">{now.address}</p>
    {now.other_port && <p className="quiet">Tailscale is already sharing something from this computer. I left it alone and used a different address.</p>}</div></div>;
}

// Phone access is on: who is in, and the ways to end it.
function On({ now, press, busy }) {
  const [changing, setChanging] = useState(false);
  return <section aria-label="Phone access">
    <h2>Phone access is on</h2>
    <p role="status">{now.visits ? now.visits + (now.visits === 1 ? " phone visit is open." : " phone visits are open.") : "No phone is in now."}{now.shut_for ? ` Five wrong PINs were tried, so no new visit is let in for ${now.shut_for} min. A new PIN ends that.` : ""} A visit ends after 30 minutes without a press.</p>
    {now.alerts > 0 && <p>{now.alerts === 1 ? "1 phone gets alerts." : now.alerts + " phones get alerts."} Ending every visit or choosing a new PIN ends them too.</p>}
    {now.alert_problem && <p className="problem" role="status">The last alert was not sent. {now.alert_problem}</p>}
    {changing ? <Pin press={press} busy={busy} label="Use this PIN" done={() => setChanging(false)} />
      : <div className="acts">{now.visits > 0 && <button type="button" className="btn pri" disabled={busy} onClick={() => press("end-visits")}>End every phone visit</button>}{now.alerts > 0 && <button type="button" className="btn sec" disabled={busy} onClick={() => press("end-alerts")}>End alerts</button>}<button type="button" className="btn sec" disabled={busy} onClick={() => setChanging(true)}>New PIN</button><button type="button" className="btn sec" disabled={busy} onClick={() => press("turn-off")}>Turn off phone access</button></div>}
    <p className="quiet">Turning it off closes the way in and ends every phone visit. Tailscale stays on this computer. Remove it as you would any program.</p>
  </section>;
}
