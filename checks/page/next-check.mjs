// In a real browser with no window: the page and the hub.
// The real Lillignode with stand-in agents, in a throwaway folder; talks only to 127.0.0.1.
// No real agent, no real settings. Each check is written to fail on the fault it names.
//
//   node checks/page/next-check.mjs [folder for pictures] [only-these,comma,separated]
//
// NEXT_CHECK_ROOT names the throwaway folder; without it each run makes its own in the temp
// folder. It is emptied at the start and removed at the end.
//
// Needs: Node 22 or later, Edge or Chrome, and `cargo build --release --all-targets`.
import { spawn, execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync, existsSync, readFileSync, readdirSync, copyFileSync, realpathSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve, dirname, delimiter } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:net";

const here = dirname(fileURLToPath(import.meta.url));
const EXT = process.platform === "win32" ? ".exe" : "";
const BUILT = resolve(here, "../..", process.env.CARGO_TARGET_DIR || "target", "release");
const STANDIN = join(BUILT, "examples", "standin" + EXT);
// In this account's own temp folder: Lillignode trusts its setups file only where other accounts cannot write.
// The page writes the last folder's name in an agent's header, so it keeps one short name.
const OWN = join(realpathSync.native(tmpdir()), "lillignode-next-check-" + process.pid);
const ROOT = process.env.NEXT_CHECK_ROOT || join(OWN, "next-check");
const STATE = join(ROOT, "state");
const PROGRAM = join(ROOT, "bin", "lillignode" + EXT);
const CLAUDE_HOME = join(ROOT, "not-a-real-claude-config");
// A path as the page writes it: the home folder as ~.
const shown = (path) => (path.toLowerCase().startsWith(homedir().toLowerCase()) ? "~" + path.slice(homedir().length) : path);
const pictures = resolve(process.argv[2] || join(here, "next-out"));
const only = (process.argv[3] || "").split(",").filter(Boolean);
mkdirSync(pictures, { recursive: true });
// A failing check leaves its whole story in <pictures>/failed: <name>.log holds what it said, the page's
// console and errors, and what Lillignode printed while it ran, so a check that fails only sometimes can be
// read after the run (CI keeps the folder). failures.txt lists the failing checks' names.
const FAILED = join(pictures, "failed");
rmSync(FAILED, { recursive: true, force: true });
let heard = null; // the lines heard while a check runs, or null between checks
const say = console.log;
console.log = (...parts) => { if (heard) heard.push(parts.join(" ")); say(...parts); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const freePort = () => new Promise((done) => { const s = createServer(); s.listen(0, "127.0.0.1", () => { const { port } = s.address(); s.close(() => done(port)); }); });

// ---------- a fresh Lillignode with stand-ins ----------
rmSync(ROOT, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
for (const d of ["bin", "work", "state", "out", "w1", "w2", "w3", "w4", join("deep", "w1")]) mkdirSync(join(ROOT, d), { recursive: true });
copyFileSync(join(BUILT, "lillignode" + EXT), PROGRAM);
// Microsoft's two files, beside the build (scripts/package-windows.ps1 -BesideBuild). Without them the
// stand-ins' status reads "no report" on Windows, and the checks that read status fail.
for (const f of ["conpty.dll", "OpenConsole.exe"]) if (EXT) {
  if (!existsSync(join(BUILT, f))) {
    console.log(`${f} is not beside the build in ${BUILT}, so no check was run. scripts\\package-windows.ps1 -BesideBuild`
      + " puts both in target\\release; with CARGO_TARGET_DIR, copy them from there.");
    rmSync(ROOT, { recursive: true, force: true });
    process.exit(2);
  }
  copyFileSync(join(BUILT, f), join(ROOT, "bin", f));
}
for (const f of ["standin", "claude", "codex", "grok"]) copyFileSync(STANDIN, join(ROOT, "bin", f + EXT));
const port = await freePort();
writeFileSync(join(STATE, "config.json"), JSON.stringify({ page: true, page_look: "next", page_can_type: true, page_can_start: true, page_settings: true, handoffs: true, connector: true, hub: true, page_port: port, projects_folder: join(ROOT, "projects"), crew_talk: true }));
const sb = join(ROOT, "bin", "standin" + EXT);
writeFileSync(join(STATE, "workspace.json"), JSON.stringify({ version: 1, focused: 0, leads: [{ name: "a", folder: join(ROOT, "w1") }, { name: "e", folder: join(ROOT, "deep", "w1") }], agents: [
  { name: "a", command: sb, kind: "program", args: ["status"], folder: join(ROOT, "w1") },
  { name: "b", command: sb, kind: "program", args: ["echo"], folder: join(ROOT, "w2") },
  // Two at work, each redrawing a spinner ten times a second, as Claude Code does.
  { name: "g", command: sb, kind: "program", args: ["spin"], folder: join(ROOT, "w3") },
  { name: "d", command: sb, kind: "program", args: ["spin"], folder: join(ROOT, "w3") },
  // Asks a question the way Claude Code draws its permission box, and says which key answered it.
  { name: "ask", command: sb, kind: "program", args: ["ask"], folder: join(ROOT, "w1") },
  // A second project whose folder has the same last name as a's: two projects, each with its lead.
  { name: "e", command: sb, kind: "program", args: ["echo"], folder: join(ROOT, "deep", "w1") },
  // Open under the name New crew would suggest second: the form must suggest another (check g).
  { name: "claude-2", command: sb, kind: "program", args: ["echo"], folder: join(ROOT, "w3") },
  // The stand-in as claude: a folder trust question it says needs you, its question too far above
  // its options to read with certainty.
  // A Claude Code kind, so it has its own connector seat (check w raises a record from it).
  { name: "tr", command: join(ROOT, "bin", "claude" + EXT), kind: "claude-code", args: [], folder: join(ROOT, "w2") },
  // Grok Build 2's own start question, with letter keys and no status report (check waits).
  { name: "gt", command: sb, kind: "program", args: ["grok-trust"], folder: join(ROOT, "w4") },
  // Codex's update menu, whose heading asks nothing and which reports only "question". Only when check menu is
  // asked for by name: the scene checks count the agents.
  ...(only.includes("menu") ? [{ name: "up", command: sb, kind: "program", args: ["codex-update"], folder: join(ROOT, "w3") }] : []),
  // A Codex and a Grok Build by name, for the check of their own settings files. Only when check skillkinds is asked for.
  ...(only.includes("skillkinds") ? [["cx", "codex", "codex"], ["gk", "grok", "program"]].map(([name, program, kind]) => ({ name, command: join(ROOT, "bin", program + EXT), kind, args: ["echo"], folder: join(ROOT, "w3") })) : []),
  // Prints 300 lines, then echoes: far more than its screen holds (check scroll).
  { name: "st", command: sb, kind: "program", args: ["stream", "300"], folder: join(ROOT, "w4") },
] }));
// A saved setup of three of one kind: its card shows one icon with a count of 3.
// tr's folder names a model in its own Claude Code settings, as a project can (check z).
mkdirSync(join(ROOT, "w2", ".claude"), { recursive: true });
writeFileSync(join(ROOT, "w2", ".claude", "settings.json"), JSON.stringify({ model: "sonnet-check" }));
writeFileSync(join(STATE, "teams.json"), JSON.stringify({ teams: [{ name: "Trio", agents: ["t1", "t2", "t3"].map((name) => ({ name, command: sb, kind: "program", args: ["echo"], folder: join(ROOT, "w2") })) }] }));
// Lillignode asks each agent it finds whether it is signed in: a folder holding a real one is left off PATH.
const folders = process.env.PATH.split(delimiter).filter(Boolean);
const holds = (dir, name) => ["", ".exe", ".cmd", ".bat"].some((end) => existsSync(join(dir, name + end)));
const env = { ...process.env, PATH: folders.filter((dir) => !["claude", "codex", "grok", "pi", "agy", "opencode", "copilot", "qwen", "kimi", "muse"].some((name) => holds(dir, name))).join(delimiter) };
const holder = spawn(join(BUILT, "examples", "page_hold" + EXT), [PROGRAM, ROOT], { env, stdio: ["pipe", "pipe", "inherit"] });
let said = "";
holder.stdout.on("data", (d) => { said += d; });
const ended = new Promise((done) => holder.on("exit", done));
let url = null;
for (let i = 0; i < 240 && !url && holder.exitCode === null; i++) { await sleep(250); url = (said.match(/READY (http:\/\/127\.0\.0\.1:\d+\/[a-z0-9]+\/)/) || [])[1] || null; }
if (!url) { console.log("no page address:\n" + said); holder.stdin.end(); await Promise.race([ended, sleep(20000)]); process.exit(2); }

// ---------- a headless browser ----------
// A crash still closes this run's browser and Lillignode.
process.on("uncaughtException", (e) => { console.log("stopped: " + e); finish(1); });
const browserPath = [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
].find(existsSync);
if (!browserPath) { console.log("No Edge or Chrome found."); holder.stdin.end(); await Promise.race([ended, sleep(20000)]); process.exit(2); }
const profile = join(ROOT, "browser");
const debugPort = await freePort();
const browser = spawn(browserPath, ["--headless=new", `--remote-debugging-port=${debugPort}`, `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-gpu",
  // On Windows Chrome picks its own ports at random, now and then one Windows will not give, and that request is lost
  // (microsoft/playwright#43605, which the React page's check has from Playwright).
  "--disable-features=TcpPortRandomizationWin",
  // GitHub's Linux machines cannot give Chrome its sandbox; only there.
  ...(process.env.CI && process.platform === "linux" ? ["--no-sandbox"] : []), "about:blank"], { stdio: "ignore" });
let ws, nextId = 0; const pending = new Map();
const send = (method, params = {}) => { const id = ++nextId; ws.send(JSON.stringify({ id, method, params })); return new Promise((d, f) => pending.set(id, { d, f })); };
const ev = async (expression) => { const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }); if (r.result.value === undefined && process.env.EV_DEBUG) console.log("  EV undefined:", expression.slice(0, 60), JSON.stringify(r).slice(0, 400)); return r.result.value; };
let target;
for (let i = 0; i < 300 && !target; i++) { try { target = (await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json()).find((t) => t.type === "page"); } catch {} if (!target) await sleep(100); }
ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((d, f) => ((ws.onopen = d), (ws.onerror = f)));
// An error the page throws is printed as it happens: a check that fails for it then says why.
ws.onmessage = (e) => { const m = JSON.parse(e.data); if (heard && m.method === "Log.entryAdded" && /net::ERR_/.test(m.params.entry.text)) heard.push("  LOST  " + m.params.entry.text + " " + (m.params.entry.url || "")); if (heard && m.method === "Runtime.consoleAPICalled") heard.push("  PAGE " + m.params.type + "  " + m.params.args.map((a) => a.value !== undefined ? String(a.value) : a.description || a.type).join(" ")); if (m.method === "Runtime.exceptionThrown") { const d = m.params.exceptionDetails; console.log("  PAGE ERROR  " + ((d.exception && d.exception.description) || d.text).split("\n").slice(0, 3).join(" | ") + " at " + d.lineNumber + ":" + d.columnNumber); } if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); m.error ? p.f(new Error(JSON.stringify(m.error))) : p.d(m.result); } };
await send("Page.enable"); await send("Runtime.enable"); await send("Log.enable");
// LG_SLOW=4 runs the page as on a machine four times slower: how a check that fails only on a slow one is seen here.
if (process.env.LG_SLOW) await send("Emulation.setCPUThrottlingRate", { rate: Number(process.env.LG_SLOW) });
await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
// Motion on, whatever this machine is set to: GitHub's Windows machines have animations off.
const motion = (value) => send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value }] });
await motion("no-preference");
await send("Page.navigate", { url }); await sleep(4000);
// The first-start notice ("What Lillignode is using") is seen once and put away, as a person would.
const firstStart = await ev(`(() => { const hp = document.getElementById('help'); const shown = !hp.hidden && /What Lillignode is using/.test(hp.textContent); const use = [...hp.querySelectorAll('button')].find((b) => b.textContent === 'Use it'); if (use) use.click(); return shown; })()`);
console.log("  first-start notice shown: " + firstStart);
const picture = async (name, more = {}) => {
  const shot = await send("Page.captureScreenshot", { format: "png", ...more });
  writeFileSync(join(pictures, name), Buffer.from(shot.data, "base64"));
};

const mouse = async (x, y, ms = 0) => {
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
  if (ms) await sleep(ms);
  await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
};
const key = async (k, code, vk) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: k, code, windowsVirtualKeyCode: vk });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: k, code, windowsVirtualKeyCode: vk });
};
const rowIn = (name) => ev(`(() => { if (document.body.classList.contains('home')) return null; const r = [...document.querySelectorAll('#side .arow')].find((b) => b.querySelector('.nm') && b.querySelector('.nm').firstChild.textContent === ${JSON.stringify(name)}); if (!r || !r.getClientRects().length) return null; const b = r.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
// a project lists only its own agents. An agent in another project is reached the way a person
// reaches it: its name typed in the search box, and its line pressed, which opens its project.
const findAgent = (name) => ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
  const f = document.getElementById('find'); f.focus(); f.value = ${JSON.stringify(name)}; f.dispatchEvent(new Event('input', { bubbles: true })); await wait(300);
  const hit = () => [...document.querySelectorAll('#findpop .hit')].find((b) => b.querySelector('.nm') && b.querySelector('.nm').textContent === ${JSON.stringify(name)});
  if (!hit()) { const more = document.querySelector('#findpop .more'); if (more) { more.click(); await wait(200); } }
  const h = hit(); if (h) h.click(); await wait(500); return !!h; })()`);
const rowAt = async (name) => (await rowIn(name)) || ((await findAgent(name)) ? rowIn(name) : null);
const shownName = () => ev(`(() => { const r = document.querySelector('#side .arow.on .nm'); return r ? r.firstChild.textContent : null; })()`);

// Whether the agent's pane has the keyboard, as a person sees it: an outline on the pane, and no words.
const paneFocus = () => ev(`(() => { const t = document.getElementById('term'); const cs = getComputedStyle(t); const words = [...document.querySelectorAll('#pane *')].some((e) => e.children.length === 0 && /Typing to|Click outside/i.test(e.textContent) && e.getClientRects().length); return { on: t.classList.contains('typing') && cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) > 0, words }; })()`);
const leavePane = async () => { const p = await ev(`(() => { const r = document.getElementById('chead').getBoundingClientRect(); return { x: r.x + r.width * 0.5, y: r.y + r.height / 2 }; })()`); await mouse(p.x, p.y); await sleep(300); };
// Leaves an agent's pane by a click outside (Esc in the pane goes to the agent), then Esc puts away a sheet.
const away = async () => { if (await ev(`document.getElementById('term').classList.contains('typing')`)) await leavePane(); await key("Escape", "Escape", 27); };
const results = [];
const test = async (name, fn) => {
  if (only.length && !only.some((o) => name.startsWith(o))) return;
  heard = [];
  const printed = said.length, began = Date.now();
  try {
    // A check returns [true | false, detail], or [null, why] when this machine cannot give it what it checks: not run, said why.
    const [ok, detail] = await fn(); results.push([ok, name, detail]); console.log((ok === null ? "  NOT RUN " : ok ? "  ok    " : "  FAIL  ") + name + (detail ? "  (" + detail + ")" : ""));
    await picture(name.split(":")[0] + ".png");
  }
  catch (e) { results.push([false, name, String(e)]); console.log("  FAIL  " + name + "  (" + (e && e.stack || e) + ")"); }
  // A request that never arrived is said beside the failure it may explain.
  if (results.at(-1)[0] === false) for (const line of heard.filter((l) => l.startsWith("  LOST"))) say(line);
  if (results.at(-1)[0] === false) keepFailure(name, heard, said.slice(printed), Date.now() - began);
  heard = null;
};
// Writes one failing check's log to FAILED and adds its name to failures.txt.
function keepFailure(name, lines, printed, ms) {
  mkdirSync(FAILED, { recursive: true });
  const file = name.split(":")[0].replace(/[^\w.-]+/g, "-") + ".log";
  writeFileSync(join(FAILED, file), [name, "took " + ms + " ms", "", "-- what the check said and the page's console --", ...lines, "", "-- what Lillignode printed meanwhile --", printed].join("\n"));
  writeFileSync(join(FAILED, "failures.txt"), name + "\n", { flag: "a" });
}

// The first start's sheet ("What Lillignode is using") is read once and put away with Got it, as a person
// does, before anything else is checked.
// It comes once the agents' sign-in answers are in, up to seven seconds after the page opens.
for (let i = 0; i < 40 && !(await ev(`!document.getElementById('help').hidden`)); i++) await sleep(250);
await ev(`(() => { const h = document.getElementById('help'); if (!h || h.hidden) return; const b = [...h.querySelectorAll('button')].find((x) => x.textContent.trim() === 'Got it'); if (b) b.click(); })()`);
await sleep(300);

// the page opens on Home. A check that puts Home away opens a project, as a person does: by its
// tile (w1's, unless a check says another).
// A folder as the page names its project: any case on Windows only. Elsewhere case is part of the name.
const keyFor = (path) => { const k = shown(path).replace(/\\/g, "/"); return process.platform === "win32" ? k.toLowerCase() : k; };
const W1KEY = keyFor(join(ROOT, "w1"));
const LEAVE = `window.__leaveHome = () => { const st = document.getElementById('start'); if (st.hidden) return; const back = [...st.querySelectorAll('button')].find((b) => /Projects$/.test(b.textContent.trim()) && !b.classList.contains('ptile')); if (back && document.getElementById('np-name')) back.click(); const k = window.__homeTo || ${JSON.stringify(W1KEY)}; const t = [...st.querySelectorAll('.ptile')].find((x) => x.dataset.key === k) || st.querySelector('.ptile'); if (t) t.click(); }`;
// tr's connector, started from inside tr (as Claude Code starts it), with these lines as its input: only
// so does Lillignode give it tr's seat key. The stand-in starts what a RUN file names.
const fromTr = async (lines) => {
  const kit = join(STATE, "kit");
  // tr's own kit: the one whose seat is tr's, not another Claude Code's started since.
  const servers = existsSync(kit) ? readdirSync(kit).filter((f) => /^claude-mcp-.*\.json$/.test(f)).map((f) => JSON.parse(readFileSync(join(kit, f), "utf8")).mcpServers.lillignode) : [];
  const server = servers.find((x) => { const i = x.args.indexOf("--seat"); return i >= 0 && String(x.args[i + 1]).startsWith("tr ("); });
  if (!server) return "no connector kit for tr";
  const run = join(ROOT, "out", "run-" + Date.now() + ".json");
  writeFileSync(run, JSON.stringify({ command: server.command, args: server.args, input: lines.map((l) => JSON.stringify(l)).join("\n") + "\n" }));
  const heard = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const post = async (more) => { const s = (await (await fetch('state', { cache: 'no-store' })).json()).state; const tr = s.agents.find((a) => a.name === 'tr');
      const r = await fetch('send', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: s.typing, run: s.run, agent: tr.key, text: '', agreed: true, ...more }) });
      const j = r.ok ? await r.json() : { outcome: await r.text() }; return j.outcome === 'sent' ? 'sent' : j.outcome + ': ' + j.words; };
    try {
    let got = await post({ text: ${JSON.stringify("RUN " + run)} });
    // Its folder trust question first, if it still asks: Yes, as a person would answer it in its pane.
    if (/asking something/.test(got)) { await post({ keys: '\\x1b[B' }); await wait(300); await post({ keys: '\\r' }); await wait(1500); got = await post({ text: ${JSON.stringify("RUN " + run)} }); }
    return got; } catch (e) { return 'error: ' + e; } })()`);
  await sleep(3000);
  return heard === "sent" ? "" : "not sent: " + heard;
};
// ---------- the agent hub ----------
// The hub at a width, as a person opens it from the page: its own address, the page's word kept.
// The hub at a width, once its state, teams and tabs have each answered, however slow the machine is.
const HUB_DRAWN = `(async () => { const drawn = () => ['state', 'teams', 'tabs'].every((n) => performance.getEntriesByType('resource').some((e) => e.responseEnd && new URL(e.name).pathname.endsWith('/' + n))) && document.querySelector('#left > *');
  for (const end = Date.now() + 30000; !drawn() && Date.now() < end;) await new Promise((d) => setTimeout(d, 50)); })()`;
const hubAt = async (width, query = "") => {
  await send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: width < 600 });
  await send("Page.navigate", { url: url + "hub" + query });
  await ev(HUB_DRAWN); await sleep(3500);
};
// The page, once it has opened on Home or on an agent, however slow the machine is. Asked early, it may have no body yet.
const PAGE_DRAWN = `(async () => { const drawn = () => document.body?.classList.contains('home') || document.querySelector('#chead > *');
  for (const end = Date.now() + 30000; !drawn() && Date.now() < end;) await new Promise((d) => setTimeout(d, 50)); })()`;
const backToPage = async () => { await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false }); await send("Page.navigate", { url }); await ev(PAGE_DRAWN); await sleep(3500); await ev(LEAVE); };
const pickTab = (kind) => ev(`(async () => { const t = document.querySelector('.tab[data-kind=' + JSON.stringify(${JSON.stringify(kind)}) + ']'); if (t) t.click(); await new Promise((d) => setTimeout(d, 400)); return !!t; })()`);
// Visible words: what a person reads on the hub as it opens, at 1400 wide.
const hubWords = () => ev(`(document.body.innerText.match(/\\S+/g) || []).filter((w) => /[\\p{L}\\p{N}]/u.test(w)).length`);
await ev(LEAVE);
console.log("  opened on Home: " + await ev(`document.body.classList.contains('home') && !document.getElementById('start').hidden`));
await ev(`window.__leaveHome()`); await sleep(800);

// a. A click on another agent changes the view while the page is updating fast.
await test("a: a click on another agent shows it, while the page updates many times a second", async () => {
  let good = 0; const seen = [];
  for (let i = 0; i < 6; i++) {
    const want = i % 2 ? "a" : "ask";
    const at = await rowAt(want);
    if (!at) return [false, "no row for " + want];
    await mouse(at.x, at.y, 150);   // a person's click: about 150 ms between press and release
    await sleep(400);
    const now = await shownName(); seen.push(now === want ? now : now + "[hit " + (await ev(`(() => { const e = document.elementFromPoint(${at.x}, ${at.y}); return e ? (e.id || e.className || e.tagName) : null; })()`)) + "]");
    if (now === want) good++;
  }
  return [good === 6, `${good} of 6 clicks took: ${seen.join(", ")}`];
});

// b. Tab moves the outline one stop per press.
await test("b: each Tab moves the outline one stop on, while the page updates", async () => {
  await ev(`document.querySelector('#side .arow').focus()`);
  const at = [];
  for (let i = 0; i < 4; i++) {
    at.push(await ev(`(() => { const a = document.activeElement; return a && a !== document.body ? (a.id || a.className) + ':' + (a.textContent || '').trim().slice(0, 14) : 'body'; })()`));
    await key("Tab", "Tab", 9); await sleep(350);
  }
  const distinct = new Set(at).size;
  return [distinct === 4 && !at.includes("body"), at.join(" | ")];
});

// c. The "! N" filter never leaves an empty list with no way back.
await test("c: the needs-you filter says it is on, and how to clear it", async () => {
  // a bar under the header, with the count, Clear and Esc; the crew narrows.
  await ev(`document.getElementById('need').click()`); await sleep(500);
  const r = await ev(`(() => { const b = document.getElementById('fbar'); const rows = document.querySelectorAll('#side .arow').length; const clear = [...b.querySelectorAll('button')].find((x) => x.textContent === 'Clear'); return { shown: !b.hidden, rows, text: b.innerText.replace(/\\s+/g, ' ').trim(), clear: !!clear, pressed: document.getElementById('need').getAttribute('aria-pressed') }; })()`);
  await picture("c-filter.png");
  // Esc ends it.
  await ev(`document.body.focus()`); await key("Escape", "Escape", 27); await sleep(400);
  const after = await ev(`(() => ({ hidden: document.getElementById('fbar').hidden, rows: document.querySelectorAll('#side .arow').length }))()`);
  r.needing = Number((r.text.match(/needs you (\d+)/) || [0, -1])[1]);
  const good = r.shown && r.clear && r.pressed === "true" && /Showing only what needs you/.test(r.text) && r.rows === r.needing && after.hidden && after.rows > 1;
  return [good, `bar: ${JSON.stringify(r.text)}; rows ${r.rows} of ${r.needing}; after Esc: ${JSON.stringify(after)}`];
});

// The page holds still: what did not change is not made again. g redraws its spinner ten times a second,
// and the page hears of it each time; its header's Working arc must stay the same element, turning.
await test("steady: a working agent's header keeps its Working arc, so the arc completes its turns", async () => {
  const at = await rowAt("g"); if (!at) return [false, "no row for g"];
  await mouse(at.x, at.y, 120); await sleep(1500);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const first = document.querySelector('#chead .sg.work'); if (!first) return { arc: false };
    await wait(3000);
    const now = document.querySelector('#chead .sg.work');
    const turned = now ? Math.max(0, ...now.getAnimations({ subtree: true }).map((a) => Number(a.currentTime) || 0)) : 0;
    return { arc: true, same: first === now, turnedMs: Math.round(turned) }; })()`);
  const back = await rowAt("a"); if (back) { await mouse(back.x, back.y, 120); await sleep(500); }
  // One turn is 1.2 s: in 3 s on the one element, it has finished two.
  return [r.arc && r.same && r.turnedMs >= 2400, JSON.stringify(r)];
});

// A card arriving on the Board: the cards already there stay the same elements, and a button that has
// the keyboard keeps it. (The Board once made every card again when any card came.)
await test("keepfocus: a card arriving on the Board keeps the cards there, and the keyboard where it was", async () => {
  const made = new Date().toISOString();
  const card = (id, title) => ({ id, owner: "a", kind: "decide", tier: "now", title, recommendation: "Stand-in card " + id + ".", status: "queued", created_at: made });
  const shown = (ids) => ev(`[${ids.map((id) => JSON.stringify(id)).join(",")}].every((id) => document.querySelector('#board [data-id="' + id + '"]'))`);
  const until = async (ok) => { for (let i = 0; i < 30 && !(await ok()); i++) await sleep(250); return ok(); };
  writeFileSync(join(STATE, "board.json"), JSON.stringify({ cards: [card("k1", "First kept card"), card("k2", "Second kept card")] }));
  try {
    if (!(await until(() => shown(["k1", "k2"])))) return [false, "the two cards were not shown"];
    await sleep(800);
    const before = await ev(`(() => { for (const id of ['k1', 'k2']) document.querySelector('#board [data-id="' + id + '"]').__was = id;
      const b = document.querySelector('#board .card button:not([disabled])') || document.querySelector('#board [data-id="k1"]');
      b.focus(); window.__had = b; return { focused: (b.textContent || b.dataset.id).slice(0, 30), has: document.activeElement === b }; })()`);
    writeFileSync(join(STATE, "board.json"), JSON.stringify({ cards: [card("k1", "First kept card"), card("k2", "Second kept card"), card("k3", "Third card, arriving")] }));
    if (!(await until(() => shown(["k3"])))) return [false, "the third card was not shown"];
    await sleep(800);
    const r = await ev(`(() => ({ kept: ['k1', 'k2'].filter((id) => (document.querySelector('#board [data-id="' + id + '"]') || {}).__was === id).length,
      focusKept: document.activeElement === window.__had, now: document.activeElement === document.body ? 'body' : (document.activeElement.textContent || '').slice(0, 30) }))()`);
    return [before.has && r.kept === 2 && r.focusKept, JSON.stringify({ before, ...r })];
  } finally {
    rmSync(join(STATE, "board.json"), { force: true });
    await until(async () => !(await shown(["k1"])));
  }
});

// Home's box: Enter with words opens New project, with a name from the words (shown and
// editable), the folder it makes, and the words as the first message. An empty box only says what to
// do; the four starters fill the box; Back goes to the projects. Nothing is started here.
await test("d: before Enter, a line under Home's box says the name, the folder it makes and who starts; More opens the form with the words", async () => {
  mkdirSync(join(ROOT, "projects", "taken-one"), { recursive: true });
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1000);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const st = document.getElementById('start'); const out = {}; try {
    const shown = (e) => !!e && e.getClientRects().length > 0 && !e.closest('[hidden]');
    const box = () => document.getElementById('start-input');
    const enter = () => box().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    out.home = document.body.classList.contains('home') && !st.hidden;
    out.noTour = !st.querySelector('.tour');
    out.tiles = st.querySelectorAll('.ptile').length;
    // Empty: said, no form.
    box().value = ''; box().dispatchEvent(new Event('input')); enter(); await wait(300);
    out.emptySaid = !document.getElementById('np-name') && [...st.querySelectorAll('*')].some((e) => e.children.length === 0 && shown(e) && /Say what you're building/.test(e.textContent));
    // The four starters fill the box with their words.
    out.chips = [];
    for (const b of [...st.querySelectorAll('button.btn.sec')].filter((b) => /…$/.test(b.textContent.trim()))) { b.click(); await wait(120); out.chips.push(box().value.trim() === b.textContent.trim().replace(/…$/, '').trim()); }
    // Words: the line under the box says what Enter will do, before it is pressed. More on it opens the form.
    box().value = 'Fix the login page'; box().dispatchEvent(new Event('input')); await wait(900);
    const line = st.querySelector('.goline');
    out.line = line && shown(line) ? line.textContent : null;
    out.lineNoForm = !document.getElementById('np-name');
    const lmore = line && [...line.querySelectorAll('button')].find((b) => b.textContent.trim() === 'More');
    if (lmore) lmore.click(); await wait(900);
    const name = () => document.getElementById('np-name');
    out.form = shown(name());
    out.name = name() && name().value;
    out.where = (st.querySelector('.f-where') || {}).textContent;
    out.starts = (st.querySelector('.f-starts') || {}).textContent;
    const startBtn = () => [...st.querySelectorAll('.f-acts button')].find((b) => /^Start/.test(b.textContent.trim()));
    out.startOn = !!startBtn() && !startBtn().disabled;
    const more = st.querySelector('.f-starts .more'); if (more && !more.classList.contains('open')) { more.click(); await wait(200); }
    out.first = (st.querySelector('.fm-msg') || {}).value;
    out.formTrust = (st.querySelector('.nform') || {}).textContent || '';
    // A name a folder cannot use: one line under the name, and Start is off.
    const put = async (v) => { name().value = v; name().dispatchEvent(new Event('input')); await wait(900); };
    await put('con'); out.reserved = { line: (st.querySelector('.f-where.bad') || {}).textContent || '', off: !!startBtn() && startBtn().disabled };
    await put('a/b'); out.slash = { line: (st.querySelector('.f-where.bad') || {}).textContent || '', off: !!startBtn() && startBtn().disabled };
    // A folder that is already there: said, with what can be done, and nothing made over it.
    await put('taken-one'); out.taken = { line: (st.querySelector('.f-where.bad') || {}).textContent || '', buttons: [...st.querySelectorAll('.f-where.bad button')].map((b) => b.textContent), off: !!startBtn() && startBtn().disabled };
    await put('login-page');
    out.back = (() => { const b = [...st.querySelectorAll('button')].find((x) => /Projects$/.test(x.textContent.trim())); if (!b) return false; b.click(); return true; })(); await wait(500);
    out.backHome = !document.getElementById('np-name') && st.querySelectorAll('.ptile').length === out.tiles;
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  await picture("d-home.png");
  const ln = r.line || "";
  const lineGood = r.lineNoForm && /login/.test(ln) && ln.includes("Makes") && ln.includes(shown(join(ROOT, "projects"))) && /Starts 1 Claude Code/.test(ln) && /Trusts the new folder/.test(ln) && /More/.test(ln);
  const good = !r.error && lineGood && /Trusts the new folder/.test(r.formTrust) && r.home && r.noTour && r.tiles >= 3 && r.emptySaid && r.chips.length === 4 && r.chips.every(Boolean) && r.form
    && /^[a-z0-9-]+$/.test(r.name || "") && /login/.test(r.name || "") && (r.where || "").includes(shown(join(ROOT, "projects", r.name || "?"))) && /Makes/.test(r.where || "")
    && /Claude Code/.test(r.starts || "") && r.startOn && r.first === "Fix the login page"
    && r.reserved.off && r.reserved.line.length > 0 && r.slash.off && r.slash.line.length > 0
    && /already/.test(r.taken.line) && r.taken.buttons.includes("Use that folder") && r.taken.off && r.back && r.backHome;
  return [good, JSON.stringify(r)];
});



// An agent's question is a card: its own options, word for word; its plain Yes marked;
// a press types that option to that agent; the header count and the Board agree.
await test("e: an agent's question is a card with its own options, and a press answers it", async () => {
  await ev(`document.body.classList.remove('view-agent')`);
  let r = null;
  for (let i = 0; i < 20; i++) {
    r = await ev(`(() => { const q = [...document.querySelectorAll('#board .qcard')]; const asker = q.find((c) => /ask/.test(c.textContent)); const num = Number((document.getElementById('num') || {}).textContent); return { cards: q.length, num, buttons: asker ? [...asker.querySelectorAll('button')].map((b) => [b.textContent, b.classList.contains('pri')]) : null }; })()`);
    if (r.buttons) break;
    await sleep(500);
  }
  if (!r.buttons) { const st = await ev(`(async () => (await (await fetch('state', { cache: 'no-store' })).json()).state.agents.map((a) => [a.name, a.state, a.needs_you, a.words, !!a.question]))()`); return [false, "no question card for the asker: " + JSON.stringify(r) + " agents: " + JSON.stringify(st)]; }
  const openIn = r.buttons.some((b) => b[0] === "Open ask" && !b[1]);
  const labels = r.buttons.map((b) => b[0]).filter((l) => l !== "Open ask");
  const marked = r.buttons.filter((b) => b[1]).map((b) => b[0]);
  const words = labels.join(" | ");
  const ok1 = JSON.stringify(labels) === JSON.stringify(["Yes", "Yes, and don't ask again for this session (shift+tab)", "No"]);
  const ok2 = JSON.stringify(marked) === JSON.stringify(["Yes"]);
  const ok3 = r.num === r.cards;
  await ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => /ask/.test(x.textContent)); [...c.querySelectorAll('button')].find((b) => b.textContent === 'Yes').click(); })()`);
  let typed = false;
  for (let i = 0; i < 16 && !typed; i++) {
    await sleep(500);
    typed = await ev(`(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); const a = s.state.agents.find((x) => x.name === 'ask'); const one = await (await fetch('state?agent=' + a.key, { cache: 'no-store' })).json(); return JSON.stringify(one.state.screen || '').includes('ANSWERED 1'); })()`);
  }
  return [ok1 && ok2 && ok3 && openIn && typed, `options: ${words}; open in its pane: ${openIn}; marked: ${marked}; header ${r.num} = cards ${r.cards}: ${ok3}; typed 1: ${typed}`];
});

// A click in the pane types to that agent, with a sign of who, and a click outside to leave.
await test("f: a click in the pane types to that agent, outlines the pane with no words, and a click outside leaves", async () => {
  // What test d left open (the review and the start page) is put away first.
  await away(); await sleep(300);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`); await sleep(300);
  const at = await rowAt("b"); await mouse(at.x, at.y); await sleep(600);
  const t = await ev(`(() => { const r = document.getElementById('term').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
  await mouse(t.x, t.y); await sleep(300);
  const bar = await paneFocus();
  for (const ch of "hi") { await send("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch }); await send("Input.dispatchKeyEvent", { type: "keyUp", key: ch }); }
  // Text that comes as input, not as key presses (an input method, autocomplete, some typing tools).
  await send("Input.insertText", { text: "yo" }); await sleep(200);
  await key("Enter", "Enter", 13);
  // Read until it is there: on a busy machine the agent's answer can come late. What b shows is said if it never comes.
  const read = `(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); const a = s.state.agents.find((x) => x.name === 'b'); const one = await (await fetch('state?agent=' + a.key, { cache: 'no-store' })).json(); return JSON.stringify(one.state.screen || ''); })()`;
  let screen = "", got = false;
  for (const end = Date.now() + 8000; !got && Date.now() < end; await sleep(100)) { screen = await ev(read); got = /typed=hiyo/.test(screen) && /ENTER/.test(screen); }
  const missed = got ? "" : `; b shows ${(screen.match(/STATUS enters[^"]*|ENTER[^"]*/g) || ["nothing typed"]).slice(-3).join(" / ")}; still typing: ${JSON.stringify(await paneFocus())}`;
  await leavePane();
  const after = await paneFocus();
  return [bar.on && !bar.words && got && !after.on, `outline while typing: ${JSON.stringify(bar)}; reached b: ${got}${missed}; after a click outside: ${JSON.stringify(after)}`];
});

// Adding an agent to a running crew: kind, name, helper of the lead or member,
// the crew's folder. Add is not pressed: it would start a real agent.
await test("i: adding to a running crew offers kind, name, helper of its lead, and its folder", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`);
  const at = await rowAt("ask"); await mouse(at.x, at.y); await sleep(800);
  const r = await ev(`(async () => {
    const out = {}; try {
    const add = [...document.querySelectorAll('#chead button')].find((b) => b.textContent === 'Add to crew');
    out.button = !!add; if (!add) return out;
    add.click(); await new Promise((d) => setTimeout(d, 800));
    const rv = document.getElementById('review'); const q = (s) => [...rv.querySelectorAll(s)];
    out.title = rv.querySelector('h2').textContent;
    out.kinds = q('.kind').map((k) => k.textContent);
    out.helper = (q('.seg button').find((b) => b.classList.contains('on')) || {}).textContent;
    out.folder = (q('.li').find((li) => /^Folder/.test(li.textContent)) || {}).textContent;
    const go = () => q('button').find((b) => b.textContent === 'Add to crew');
    const name = rv.querySelector('.field');
    name.value = 'a'; name.dispatchEvent(new Event('input'));
    out.taken = go().disabled && /already named/.test(rv.querySelector('.why').textContent);
    name.value = 'docs'; name.dispatchEvent(new Event('input'));
    out.ok = !go().disabled;
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  await picture("i-add.png");
  await ev(`(() => { const c = [...document.querySelectorAll('#review button')].find((b) => b.textContent === 'Cancel'); if (c) c.click(); })()`);
  const good = !r.error && r.button && /w1/.test(r.title) && r.helper === "Helper of a" && /w1/.test(r.folder || "") && r.taken && r.ok;
  return [good, JSON.stringify(r)];
});

// A card that lands while the page is not in front raises a notification, once the person
// said yes; clicking it opens that card. A stand-in records it: no notification reaches Windows.
await test("h: a hand-off that lands while the page is behind is notified, and a click opens its card", async () => {
  await ev(`(() => {
    window.__shown = [];
    window.Notification = class { constructor(title, o) { this.title = title; this.o = o; window.__shown.push(this); } close() {} static get permission() { return "granted"; } static requestPermission() { return Promise.resolve("granted"); } };
    localStorage.setItem("lillignode-notify", "on");
    Object.defineProperty(document, "hasFocus", { value: () => false, configurable: true });
  })()`);
  // Off: nothing. Then on: a hand-off proposed through Lillignode's own command.
  execFileSync(PROGRAM, ["handoff", "--to", "b", "--from", "a", "--text", "notify check"], { env: { ...process.env, LILLIGNODE_STATE_DIR: STATE }, stdio: "ignore" });
  await sleep(2500);
  const r = await ev(`(() => { const n = window.__shown.find((x) => /hand-off/.test(x.title)); if (!n) return { titles: window.__shown.map((x) => x.title) }; n.onclick(); const f = document.activeElement; return { title: n.title, body: n.o.body, opened: !!(f && f.classList.contains("card") && /notify check/.test(f.textContent)), count: window.__shown.filter((x) => /hand-off/.test(x.title)).length }; })()`);
  await sleep(1500);
  const again = await ev(`window.__shown.filter((x) => /hand-off/.test(x.title)).length`);
  return [!!r.title && r.opened && again === 1, JSON.stringify({ ...r, after: again })];
});

// A hand-off in four parts is shown as Do / Don't / Done when / Report; the words
// on the card are still exactly the words that would be typed.
await test("j: a hand-off in four parts shows as a short list of the exact words", async () => {
  const words = "Do: Write failing tests for pay\nDon't: Change web/src\nDone when: Three tests fail\nReport: The test names";
  execFileSync(PROGRAM, ["handoff", "--to", "b", "--from", "a", "--text", words], { env: { ...process.env, LILLIGNODE_STATE_DIR: STATE }, stdio: "ignore" });
  await sleep(2500);
  await ev(`(() => { document.body.classList.add("view-board"); document.body.classList.remove("view-agent"); })()`); await sleep(600);
  const r = await ev(`(() => {
    const card = [...document.querySelectorAll('.card')].find((c) => /Write failing tests for pay/.test(c.textContent));
    if (!card) return { found: false };
    const dl = card.querySelector('dl.parts');
    return { found: true, labels: dl ? [...dl.querySelectorAll('dt')].map((x) => x.textContent) : null, text: dl ? [...dl.querySelectorAll('dd')].map((x) => x.textContent) : null };
  })()`);
  await picture("j-handoff.png");
  // The card's words are the words proposed, unchanged.
  const same = await ev(`(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); const c = s.state.handoffs.cards.find((x) => /Write failing tests for pay/.test(x.words)); return c ? c.words : null; })()`);
  const good = r.found && JSON.stringify(r.labels) === JSON.stringify(["Do", "Don't", "Done when", "Report"]) && same === words;
  return [good, JSON.stringify({ ...r, exact: same === words })];
});

// The lead's work: what it was asked from this page, what it handed off, what is out.
await test("k: the lead's work lists what it was asked, handed off, and what is still out", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.remove("view-board"); })()`);
  const at = await rowAt("a"); await mouse(at.x, at.y); await sleep(600);
  // Sent from the page's message box to the lead, a.
  await ev(`(() => { const m = document.getElementById('msg'); m.value = 'plan the checkout page'; m.dispatchEvent(new Event('input')); document.getElementById('send').click(); })()`);
  await sleep(1500);
  const r = await ev(`(async () => {
    const out = {}; try {
    const w = [...document.querySelectorAll('#chead button')].find((b) => /'s work$/.test(b.textContent));
    out.button = w ? w.textContent : null; if (!w) return out;
    w.click(); await new Promise((d) => setTimeout(d, 500));
    const b = document.getElementById('board');
    out.tabs = [...b.querySelectorAll('.rtabs > *')].map((x) => x.textContent.replace('×', '').trim());
    const groups = [...b.querySelectorAll('.work .grp')].map((g) => g.innerText.replace(/\s+/g, ' ').trim());
    out.asked = groups[0]; out.off = groups[1]; out.out = groups[2];
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  await picture("k-work.png");
  await ev(`(() => { const x = document.querySelector('#board .rtabs button[aria-label^="Close"]'); if (x) x.click(); })()`);
  const good = !r.error && r.button === "a's work" && /plan the checkout page/.test(r.asked || "") && /Write failing tests for pay|notify check/.test(r.off || "") && /Board/.test((r.tabs || [])[0] || "");
  return [good, JSON.stringify(r)];
});

// Save the running crew as a setup, with Undo; then rename and edit it.
await test("l: Save as setup opens the form unsaved with one Save; after Save, where it lives, Show it, and an Undo that does not count down", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`);
  const at = await rowAt("b"); await mouse(at.x, at.y); await sleep(600);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const sv = [...document.querySelectorAll('#chead button')].find((b) => b.textContent === 'Save as setup');
    out.button = !!sv; if (!sv) return out;
    const namesBefore = (await (await fetch('teams', { cache: 'no-store' })).json()).teams.map((x) => x.name);
    sv.click(); await wait(800);
    const b = document.getElementById('board');
    out.tab = (b.querySelector('.rtabs .on') || {}).textContent;
    // Not saved yet: the form, its name, and one Save; no countdown anywhere.
    out.unsaved = JSON.stringify((await (await fetch('teams', { cache: 'no-store' })).json()).teams.map((x) => x.name)) === JSON.stringify(namesBefore);
    const nm = b.querySelector('.setup .field'); out.name = nm && nm.value;
    // The form fits the Board's column: nothing runs off to the side, and the name field is wide enough to read.
    out.fits = { overflow: b.scrollWidth - b.clientWidth, nameWidth: nm ? Math.round(nm.getBoundingClientRect().width) : 0 };
    out.buttons = [...b.querySelectorAll('.setup .acts button')].map((x) => x.textContent);
    out.countdown = /Undo\s*·\s*\d/.test(b.textContent) || !!b.querySelector('.setup .receipt, .setup .bar');
    nm.value = 'Renamed crew'; nm.dispatchEvent(new Event('input'));
    b.querySelector('.setup .sw').click();
    [...b.querySelectorAll('.setup .acts button')].find((x) => x.textContent === 'Save').click(); await wait(1500);
    const t = await (await fetch('teams', { cache: 'no-store' })).json();
    const saved = t.teams.find((x) => x.name === 'Renamed crew');
    out.saved = saved ? { agents: saved.agents.length, first: saved.first_message } : null;
    out.old = !!t.teams.find((x) => x.name === out.name);
    // Saved: where it lives, Show it, and Undo, which is still there after eleven seconds.
    out.lives = (b.querySelector('.lives') || {}).textContent;
    await wait(11000);
    out.countdown = out.countdown || /Undo\s*·\s*\d/.test(b.textContent) || !!b.querySelector('.setup .receipt, .setup .bar');
    out.undoStays = [...b.querySelectorAll('.lives button, .lives a')].some((x) => x.textContent === 'Undo');
    // Just saved, nothing changed: Save changes and Discard are not offered as if something were unsaved.
    const sc = () => [...b.querySelectorAll('.setup .acts button')].filter((x) => /^(Save changes|Discard)$/.test(x.textContent));
    out.quietAfterSave = sc().length === 2 && sc().every((x) => x.disabled);
    { const f = b.querySelector('.setup .field'); f.value = 'Renamed crew 2'; f.dispatchEvent(new Event('input'));
      out.liveOnChange = sc().every((x) => !x.disabled);
      f.value = 'Renamed crew'; f.dispatchEvent(new Event('input')); }
    const show = [...b.querySelectorAll('.lives button')].find((x) => x.textContent === 'Show it');
    if (show) { show.click(); await wait(1200); }
    const card = document.querySelector('#start .setup.found');
    out.card = card ? card.dataset.name : null;
    // One icon per kind, with a count when more than one: the counts add up to the crew.
    if (card) { const icons = [...card.querySelectorAll('.crew .ico')]; out.icons = icons.length; out.counted = icons.reduce((n, i) => n + Number((i.querySelector('.n') || { textContent: '1' }).textContent), 0); out.kinds = new Set(saved ? saved.agents.map((x) => JSON.stringify(x.runs)) : []).size; }
    const trio = document.querySelector('#start .setup[data-name="Trio"]');
    out.trio = trio ? [...trio.querySelectorAll('.crew .ico')].map((i) => (i.querySelector('.n') || { textContent: '1' }).textContent + ':' + i.title) : null;
    if (trio) { trio.scrollIntoView({ block: 'center' }); await wait(200); const q = trio.getBoundingClientRect(); out.trioBox = { x: q.x - 8, y: q.y - 8, width: q.width + 16, height: q.height + 16, scale: 3 }; }
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  if (r.trioBox) await picture("l-setup-count.png", { clip: r.trioBox });
  await ev(`window.__leaveHome()`);
  await picture("l-setup.png");
  await ev(`(() => { const x = document.querySelector('#board .rtabs button[aria-label^="Close"]'); if (x) x.click(); })()`);
  const good = !r.error && r.fits && r.fits.overflow <= 1 && r.fits.nameWidth >= 160 && r.button && r.tab && /Setup/.test(r.tab) && r.unsaved && r.name === "w2 crew" && JSON.stringify(r.buttons) === JSON.stringify(["Save", "Cancel"]) && !r.countdown && r.undoStays && r.quietAfterSave && r.liveOnChange && r.saved && r.saved.first === true && !r.old && /is on Home/.test(r.lives || "") && r.card === "Renamed crew" && r.counted === r.saved.agents && r.icons <= r.saved.agents && JSON.stringify(r.trio) === JSON.stringify(["3:3 × standin" + EXT]);
  return [good, JSON.stringify(r)];
});

// Each agent has a pixel gnome on its row, drawn from the sprite file; the Gnomes
// switch empties every canvas without moving anything.
await test("m: each agent has a tile with its pixel gnome, and the switch empties them without moving anything", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`);
  await rowAt("b");
  await sleep(800);
  const shotP = (async () => { for (let i = 0; i < 40; i++) { await sleep(100); if (await ev("!!window.__shotNow")) break; } await sleep(700); await picture("m-gnomes.png", { clip: { x: 230, y: 40, width: 830, height: 560, scale: 1 } }); })();
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const painted = (cv) => { const d = cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; };
    const out = {}; try {
    // The Agents view: one tile per agent, its gnome at full size.
    // Off by default in 0.4: the "?" page's switch turns the view on.
    out.offByDefault = document.querySelector('#side .sidehead').hidden;
    document.getElementById('qbtn').click(); await wait(300);
    document.querySelector('#help .sw[aria-label="Agents view"]').click(); await wait(200);
    document.getElementById('help').hidden = true;
    [...document.querySelectorAll('#side .sidehead button')].find((b) => b.textContent === 'Agents').click(); await wait(800); window.__shotNow = true; await wait(1500);
    const cvs = [...document.querySelectorAll('#tiles .gtile .g canvas')];
    out.canvases = cvs.length; out.rows = document.querySelectorAll('#side .arow').length;
    out.sizes = [...new Set(cvs.map((c) => c.style.width + 'x' + c.style.height))];
    // The size the page draws comes from the sprite file itself.
    const f = (await (await fetch('gnome-tile.txt', { cache: 'no-store' })).text()).match(/^size\\s+(\\d+)\\s+(\\d+)/m);
    out.fileSize = f ? f[1] + 'px' + 'x' + f[2] + 'px' : null;
    out.painted = cvs.map(painted);
    // An agent with no report shows a still outline, strong enough to read as a gnome (not a faint trace).
    const strongest = (cv) => { const d = cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data; let m = 0; for (let i = 3; i < d.length; i += 4) m = Math.max(m, d[i]); return m; };
    out.unknownAlpha = cvs.filter((c) => c.closest('.gtile').classList.contains('st-unknown')).map(strongest);
    // Every tile is whole: the same height, none cut short.
    out.heights = [...document.querySelectorAll('#tiles .gtile')].map((t) => Math.round(t.getBoundingClientRect().height));
    const before = [...document.querySelectorAll('#tiles .gtile')].map((r) => Math.round(r.getBoundingClientRect().top));
    localStorage.setItem('lillignode.gnomes', 'off');
    document.getElementById('qbtn').click(); await wait(300);
    const sw = document.querySelector('#help .sw[aria-label="Gnomes"]'); if (sw) sw.click(); await wait(300);
    out.off = cvs.map(painted);
    out.moved = [...document.querySelectorAll('#tiles .gtile')].map((r) => Math.round(r.getBoundingClientRect().top)).some((t, i) => t !== before[i]);
    if (sw) sw.click(); await wait(300);
    document.getElementById('help').hidden = true;
    out.back = cvs.map(painted).filter((n) => n > 0).length;
    [...document.querySelectorAll('#tiles button')].find((b) => /^Back to/.test(b.textContent)).click();
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  await shotP;
  const good = !r.error && r.offByDefault && r.canvases === r.rows && r.sizes.length === 1 && r.sizes[0] === r.fileSize && r.painted.every((n) => n > 0) && r.unknownAlpha.length > 0 && r.unknownAlpha.every((a) => a >= 180) && r.off.every((n) => n === 0) && !r.moved && r.back === r.canvases && r.heights.length === r.canvases && r.heights.every((x) => x > 120);
  return [good, JSON.stringify(r)];
});


// A project is its full folder path. Two folders with the same last name are two projects: Home shows a
// tile for each, each with one lead at most, and the names tell them apart; the header does too.
await test("r: two folders with the same last name are two projects, each with one lead, named apart", async () => {
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const st = (await (await fetch('state', { cache: 'no-store' })).json()).state;
    const run = st.agents.filter((x) => x.running);
    out.paths = [...new Set(run.map((x) => x.folder_shown))].length;
    out.leadsPerPath = Object.values(run.reduce((m, x) => { if (x.lead) m[x.folder_shown] = (m[x.folder_shown] || 0) + 1; return m; }, {}));
    document.getElementById('brand').click(); await wait(1200);
    const tiles = [...document.querySelectorAll('#start .ptile')];
    out.tiles = tiles.length;
    out.tileNames = tiles.map((t) => t.querySelector('.pt-name').textContent);
    out.tileLeads = tiles.map((t) => t.querySelectorAll('.pt-lead').length);
    const open = async (re) => { const t = [...document.querySelectorAll('#start .ptile')].find((x) => re.test(x.querySelector('.pt-fold').textContent)); if (t) t.click(); await wait(600); return (document.getElementById('proj') || {}).textContent; };
    out.headA = await open(/[\\\\/]w1$/);
    document.getElementById('brand').click(); await wait(800);
    out.headE = await open(/deep[\\\\/]w1$/);
    out.sideE = [...document.querySelectorAll('#side .arow .nm')].map((x) => x.firstChild.textContent);
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  const good = !r.error && r.tiles === r.paths && new Set(r.tileNames).size === r.tiles && r.leadsPerPath.every((n) => n === 1) && r.tileLeads.every((n) => n <= 1) && r.headA && r.headE && r.headA !== r.headE && JSON.stringify(r.sideE) === JSON.stringify(["e"]);
  await ev(`window.__homeTo = null; document.getElementById('brand').click()`); await sleep(800); await ev(`window.__leaveHome()`); await sleep(500);
  return [good, JSON.stringify(r)];
});

// Each project shows only its own agents and Board: the list, the Board's cards, the count at top right,
// and the other projects' total as "N elsewhere". A card in another project is reached through it.
await test("scope: each project shows only its own agents, Board and count; the rest is \"elsewhere\"", async () => {
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const st = (await (await fetch('state', { cache: 'no-store' })).json()).state;
    const key = (a) => String(a.folder_shown || a.folder_path || '').replace(/\\\\/g, '/').replace(/\\/+$/, '')${process.platform === "win32" ? ".toLowerCase()" : ""};
    const here = localStorage.getItem('lillignode.here');
    out.here = here;
    const mine = st.agents.filter((a) => key(a) === here).map((a) => a.name).sort();
    out.side = [...document.querySelectorAll('#side .arow .nm')].map((x) => x.firstChild.textContent).sort();
    out.mine = mine;
    const needHere = st.agents.filter((a) => a.running && a.needs_you && key(a) === here).length;
    const needAll = st.agents.filter((a) => a.running && a.needs_you).length;
    out.count = Number((document.getElementById('num') || {}).textContent);
    out.needHere = needHere;
    const el = document.querySelector('#brand .else');
    out.elsewhere = el ? Number(el.querySelector('b').textContent) : 0;
    out.needOther = needAll - needHere;
    // Every card on the Board belongs here: a question card names an agent of this project.
    out.qcards = [...document.querySelectorAll('#board .qcard')].map((c) => c.textContent).filter((t) => !mine.some((n) => t.includes(n)));
    const bt = [...document.querySelectorAll('#board .rtabs button')].find((b) => /^Board/.test(b.textContent));
    out.boardCount = bt && bt.querySelector('.cnt') ? Number(bt.querySelector('.cnt').textContent) : 0;
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  const good = !r.error && r.here && JSON.stringify(r.side) === JSON.stringify(r.mine) && r.count === r.boardCount && r.count >= r.needHere && r.elsewhere >= r.needOther && r.elsewhere > 0 && r.qcards.length === 0;
  return [good, JSON.stringify(r)];
});

// Inside a project the header's name and folder never run under the search box, at any desktop width:
// the folder is cut with an ellipsis first. Checked at three widths, then put back.
await test("header: the project's name and folder end before the search box", async () => {
  const out = {};
  for (const w of [1400, 1100, 900]) {
    await send("Emulation.setDeviceMetricsOverride", { width: w, height: 900, deviceScaleFactor: 1, mobile: false }); await sleep(400);
    out[w] = await ev(`(() => {
      const r = (e) => e && e.getClientRects().length ? e.getBoundingClientRect() : null;
      const s = r(document.getElementById('search')), b = r(document.getElementById('brand'));
      const parts = [document.getElementById('proj'), document.querySelector('.crumbs .pfold')].map(r).filter(Boolean);
      if (!s || !parts.length) return 'not in a project';
      const right = Math.max(...parts.map((p) => p.right));
      return { right: Math.round(right), search: Math.round(s.left), brand: Math.round(b.right), clear: right <= s.left && parts.every((p) => p.left >= b.right) };
    })()`);
  }
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false }); await sleep(300);
  return [Object.values(out).every((x) => x && x.clear), JSON.stringify(out)];
});

// The page is drawn at 90% size. At 1440 and 1920 wide: it still fills the window to the bottom, a
// menu opened under a button sits under that button (not 10% short of it), and the agent's header
// stays one line, nothing in it wrapped or cut.
await test("zoom: at 90% size the page fills the window, menus open under their button, the agent header is one line", async () => {
  const out = {};
  for (const w of [1440, 1920]) {
    await send("Emulation.setDeviceMetricsOverride", { width: w, height: 900, deviceScaleFactor: 1, mobile: false }); await sleep(400);
    out[w] = await ev(`(async () => {
      const wait = (ms) => new Promise((d) => setTimeout(d, ms));
      const app = document.querySelector('.app').getBoundingClientRect();
      const o = { zoom: getComputedStyle(document.body).zoom, appBottom: Math.round(app.bottom), appRight: Math.round(app.right), inner: [innerWidth, innerHeight] };
      const pb = document.getElementById('proj');
      if (pb && pb.getClientRects().length) {
        pb.click(); await wait(250);
        const m = document.getElementById('pmenu');
        if (m) { const a = pb.getBoundingClientRect(), b = m.getBoundingClientRect(); o.menuGap = Math.round(b.top - a.bottom); o.menuLeft = Math.round(b.left - a.left); }
        document.body.click(); if (document.getElementById('pmenu')) pb.click(); await wait(150);
      }
      const ch = document.getElementById('chead');
      if (ch && ch.getClientRects().length) {
        const kids = [...ch.children].filter((k) => k.getClientRects().length && getComputedStyle(k).position !== 'absolute');
        const tops = kids.map((k) => Math.round(k.getBoundingClientRect().top + k.getBoundingClientRect().height / 2));
        o.headOneLine = Math.max(...tops) - Math.min(...tops) <= 3 && ch.scrollHeight <= ch.clientHeight + 1;
        o.headCut = kids.filter((k) => k.scrollWidth > k.clientWidth + 1 && getComputedStyle(k).textOverflow !== 'ellipsis').map((k) => k.className);
        o.headInside = kids.every((k) => k.getBoundingClientRect().right <= ch.getBoundingClientRect().right + 1);
      }
      return o;
    })()`);
  }
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false }); await sleep(300);
  // GitHub's Linux machines draw in a wider font, which moves the last button to a second row at 1440.
  // That is what the header does when its words do not fit; nothing may be cut or run out of it there either.
  const secondRow = (x) => process.platform === "linux" && x.inner[0] === 1440;
  const ok = Object.values(out).every((x) => x && x.zoom === "0.9" && Math.abs(x.appBottom - x.inner[1]) <= 2 && Math.abs(x.appRight - x.inner[0]) <= 2
    && x.menuGap !== undefined && x.menuGap >= 3 && x.menuGap <= 8 && Math.abs(x.menuLeft) <= 2 && (x.headOneLine || secondRow(x)) && x.headInside && !x.headCut.length);
  return [ok, JSON.stringify(out)];
});

// Search inside a project looks there first, then lists every other project's matches at once under
// that project's own name (no row to press first), and an agent found in another project opens that
// project. From Home it finds projects and agents by name.
await test("find: search looks in this project first, lists other projects under their names, and opens the other project", async () => {
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const f = document.getElementById('find');
    const type = async (v) => { f.focus(); f.value = v; f.dispatchEvent(new Event('input', { bubbles: true })); await wait(300); };
    const pop = () => document.getElementById('findpop');
    await type('tr');
    out.first = pop() ? pop().innerText.replace(/\\s+/g, ' ').trim() : null;
    out.more = !!(pop() && pop().querySelector('.more'));
    const hit = [...(pop() ? pop().querySelectorAll('.hit') : [])].find((b) => b.querySelector('.nm') && b.querySelector('.nm').textContent === 'tr');
    // The heading straight above tr's line names its project.
    let above = hit && hit.previousElementSibling; while (above && !above.classList.contains('h')) above = above.previousElementSibling;
    out.under = above ? above.textContent : null;
    out.hit = !!hit; if (hit) { hit.click(); await wait(600); }
    out.nowIn = localStorage.getItem('lillignode.here');
    out.shows = document.getElementById('chead').textContent.includes('tr');
    out.side = [...document.querySelectorAll('#side .arow .nm')].map((x) => x.firstChild.textContent).sort();
    // From Home: projects and agents.
    document.getElementById('brand').click(); await wait(800);
    await type('w1');
    out.homeHits = pop() ? [...pop().querySelectorAll('.h')].map((x) => x.textContent) : null;
    f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true })); await wait(100);
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  await ev(`window.__homeTo = null; window.__leaveHome()`); await sleep(500);
  const w2 = keyFor(join(ROOT, "w2"));
  const good = !r.error && /^Nothing in /.test(r.first || "") && !r.more && /^In \S/.test(r.under || "") && r.hit && r.nowIn === w2 && r.shows && r.side.includes("tr") && !r.side.includes("a") && (r.homeHits || []).includes("Projects");
  return [good, JSON.stringify(r)];
});

// + Add for a project: Agent or Helper of its lead, the kind, a name, in the project's folder. A name
// an open agent has is refused in words. Add is not pressed here: start checks the start itself.
await test("add: + Add offers an agent or a helper of the lead, a kind and a name, in the project's folder", async () => {
  await ev(`window.__homeTo = null; window.__leaveHome()`); await sleep(300);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const b = document.querySelector('#side .add'); out.button = !!b; if (!b) return out;
    b.click(); await wait(400);
    const ad = document.getElementById('adder'); out.open = !!ad; if (!ad) return out;
    out.title = (ad.querySelector('.ad-h') || {}).textContent;
    out.opts = [...ad.querySelectorAll('.ad-opt b')].map((x) => x.textContent);
    out.kinds = [...ad.querySelectorAll('.seg button')].map((x) => x.textContent);
    const name = ad.querySelector('.ad-f input');
    const go = () => [...ad.querySelectorAll('.ad-acts button')].find((x) => /^Add/.test(x.textContent));
    name.value = 'a'; name.dispatchEvent(new Event('input')); await wait(100);
    out.taken = go().disabled && /already/.test(ad.textContent);
    name.value = 'docs'; name.dispatchEvent(new Event('input')); await wait(100);
    out.ok = !go().disabled; out.go = go().textContent;
    const helper = [...ad.querySelectorAll('.ad-opt')].find((x) => /Helper/.test(x.textContent));
    if (helper) { helper.click(); await wait(150); }
    out.helperGo = (([...document.querySelectorAll('#adder .ad-acts button')].find((x) => /^Add/.test(x.textContent))) || {}).textContent;
    out.helperWhy = ((document.querySelector('#adder .why')) || {}).textContent;
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await wait(200);
    const left = document.getElementById('adder'); if (left) [...left.querySelectorAll('button')].find((x) => x.textContent === 'Cancel').click();
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  const good = !r.error && r.button && r.open && /w1/.test(r.title || "") && r.opts.length === 2 && /^Agent$/.test(r.opts[0]) && /^Helper for a$/.test(r.opts[1]) && r.kinds.includes("Claude Code") && r.taken && r.ok && r.go === "Add agent" && r.helperGo === "Add helper";
  return [good, JSON.stringify(r)];
});

// Where projects live is changed on the "?" page, for new projects only: a folder that cannot take
// projects is refused in one line; another is kept, and the New project form then makes its folder there.
await test("home: where projects live is changed on the ? page, for new projects only", async () => {
  const there = join(ROOT, "elsewhere-projects");
  const file = join(ROOT, "a-file"); writeFileSync(file, "x");
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    document.getElementById('qbtn').click(); await wait(400);
    const h = document.getElementById('help');
    const ed = () => h.querySelector('.f-home');
    out.shown = ed() ? ed().textContent : null;
    const change = [...ed().querySelectorAll('button')].find((b) => b.textContent === 'Change'); change.click(); await wait(100);
    const f = () => ed().querySelector('input');
    const save = () => [...ed().querySelectorAll('button')].find((b) => /^(Use it|Save|Keep)/.test(b.textContent));
    f().value = ${JSON.stringify(join(file, "under"))}; f().dispatchEvent(new Event('input')); save().click(); await wait(1200);
    out.refused = ed().textContent;
    f().value = ${JSON.stringify(there)}; f().dispatchEvent(new Event('input')); save().click(); await wait(1500);
    out.kept = (await (await fetch('teams', { cache: 'no-store' })).json()).projects_folder;
    out.said = (document.getElementById('said') || {}).textContent || ed().textContent;
    h.hidden = true;
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  const cfg = JSON.parse(readFileSync(join(STATE, "config.json"), "utf8"));
  // Put back for the checks after this one.
  const back = await ev(`(async () => { const t = await (await fetch('teams', { cache: 'no-store' })).json(); const r = await fetch('start', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: t.starting, run: String((await (await fetch('state', { cache: 'no-store' })).json()).state.run), projects_folder: ${JSON.stringify(join(ROOT, "projects"))} }) }); return r.status; })()`);
  await sleep(800);
  const good = !r.error && /Projects live in/.test(r.shown || "") && /is a file/.test(r.refused || "") && r.kept === shown(there) && cfg.projects_folder === there && !existsSync(there) && /stay where they are/.test(r.said || "");
  return [good, JSON.stringify({ ...r, file: cfg.projects_folder, back })];
});


// The agent's pane holds still: its whole screen fits (nothing scrolls, so a redraw from the top
// cannot jump), and typing on shows inside the pane's edge, moving nothing. In a wide, short window.
await test("s: the agent's whole screen fits its pane, and typing on moves nothing", async () => {
  await send("Emulation.setDeviceMetricsOverride", { width: 1706, height: 772, deviceScaleFactor: 1, mobile: false }); await sleep(400);
  await away(); await sleep(200);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`); await sleep(200);
  const at = await rowAt("b"); await mouse(at.x, at.y); await sleep(900);
  const look = () => ev(`(() => { const t = document.getElementById('term'); const r = t.getBoundingClientRect();
    const cs = getComputedStyle(t); const words = [...document.querySelectorAll('#pane *')].some((e) => e.children.length === 0 && /Typing to|Click outside/i.test(e.textContent) && e.getClientRects().length);
    return { top: Math.round(r.top), height: Math.round(r.height), fitsTall: t.scrollHeight <= t.clientHeight + 2, fitsWide: t.scrollWidth <= t.clientWidth + 2,
      rows: t.children.length, typing: t.classList.contains('typing'),
      outline: cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) > 0, words }; })()`);
  const before = await look();
  const t = await ev(`(() => { const r = document.getElementById('term').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
  await mouse(t.x, t.y); await sleep(400);
  const during = await look();
  await leavePane();
  const after = await look();
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false }); await sleep(300);
  const good = before.fitsTall && before.fitsWide && during.typing && during.outline && !during.words && !after.outline && during.top === before.top && during.height === before.height && after.top === before.top && after.height === before.height;
  return [good, JSON.stringify({ before, during, after })];
});


// A card that needs you, whose question cannot be read, offers "Open <agent>": it closes whatever sheet is
// over the page, shows that agent, and gives its pane the keyboard, ready to answer, even when that agent
// is already the one shown.
await test("v: Open on a card that needs you takes you to that agent's pane, ready to answer", async () => {
  await away(); await sleep(200);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`); await sleep(200);
  const out = {};
  for (const first of ["tr", "b"]) {
    const at = await rowAt(first); await mouse(at.x, at.y); await sleep(700);
    // A sheet over the page, as the first start's sheet is.
    await ev(`(() => { const h = document.getElementById('help'); h.replaceChildren(Object.assign(document.createElement('div'), { className: 'sheet', textContent: 'A sheet' })); h.hidden = false; })()`); await sleep(200);
    const b = await ev(`(() => { const b = [...document.querySelectorAll('#board button')].find((x) => x.textContent.trim() === 'Open tr' && x.getClientRects().length); if (!b) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
    if (!b) { out[first] = "no Open tr button"; continue; }
    // One press on the sheet's shade closes the sheet and is also Open's: the person pressed Open.
    await mouse(b.x, b.y); await sleep(600);
    out[first] = await ev(`({ sheetGone: document.getElementById('help').hidden, shows: document.getElementById('chead').textContent.startsWith('tr'), typing: document.getElementById('term').classList.contains('typing') })`);
    await away(); await sleep(300);
  }
  const ok = (x) => x && x.sheetGone && x.shows && x.typing;
  return [ok(out.tr) && ok(out.b), JSON.stringify(out)];
});

// The folder trust question of an agent in a folder that was there before: on a card, its own options
// as buttons, answered with one press. With the "?" page's switch off, a new folder is asked about too.
await test("trust: an agent's folder trust question is a card with its own options; the switch off leaves new folders on a card", async () => {
  const out = {};
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } })()`);
  await rowAt("tr"); await sleep(800);
  out.card = await ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => /tr/.test(x.textContent) && /trust/i.test(x.textContent)); if (!c) return null; return { text: c.textContent, buttons: [...c.querySelectorAll('.opts button')].map((b) => b.textContent.trim()), primary: [...c.querySelectorAll('.opts button.pri')].map((b) => b.textContent.trim()) }; })()`);
  // The switch on the "?" page, off.
  out.off = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); document.getElementById('qbtn').click(); await wait(400);
    const sw = document.querySelector('#help [aria-label="Trust new empty folders for Claude Code"]'); if (!sw) return null; const was = sw.getAttribute('aria-checked'); sw.click(); await wait(800);
    const now = document.querySelector('#help [aria-label="Trust new empty folders for Claude Code"]').getAttribute('aria-checked'); document.getElementById('help').hidden = true; return { was, now }; })()`);
  const cfg = JSON.parse(readFileSync(join(STATE, "config.json"), "utf8"));
  out.kept = cfg.trust_new_folders;
  // A new project with the switch off: its Claude Code asks, on a card.
  out.started = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); document.getElementById('brand').click(); await wait(1200);
    const box = document.getElementById('start-input'); box.value = 'Untrusted corner'; box.dispatchEvent(new Event('input')); await wait(1200);
    const line = document.querySelector('#start .goline'); const said = line ? line.textContent : '';
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    for (let i = 0; i < 40 && !document.getElementById('start').hidden; i++) await wait(250);
    let card = null; for (let i = 0; i < 30 && !card; i++) { await wait(300); card = [...document.querySelectorAll('#board .qcard')].find((x) => /trust/i.test(x.textContent)); }
    const yes = card ? [...card.querySelectorAll('.opts button')].find((b) => /^Yes/.test(b.textContent.trim())) : null; if (yes) yes.click(); await wait(1500);
    return { lineTrusts: /Trusts/.test(said), card: !!card, waits: !!card && /Your task is waiting: it goes to [^.]+ once you answer/.test(card.textContent), pressed: !!yes, after: !![...document.querySelectorAll('#board .qcard')].find((x) => /trust/i.test(x.textContent)) }; })()`);
  // Back on, as it ships.
  await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); document.getElementById('qbtn').click(); await wait(400); const sw = document.querySelector('#help [aria-label="Trust new empty folders for Claude Code"]'); if (sw && sw.getAttribute('aria-checked') === 'false') sw.click(); await wait(600); document.getElementById('help').hidden = true; })()`);
  const c = out.card || { text: "", buttons: [] };
  const good = /Claude Code asks: trust this folder\?/.test(c.text) && c.buttons.join("|") === "No, exit|Yes, I trust this folder" && (c.primary || []).join("|") === "Yes, I trust this folder" && !/could not read/.test(c.text)
    && out.off && out.off.was === "true" && out.off.now === "false" && out.kept === false
    && out.started && !out.started.lineTrusts && out.started.card && out.started.waits && out.started.pressed && !out.started.after;
  return [good, JSON.stringify(out)];
});

// Finished work: a record that waits on the person arrives loud on the Board (the gnome, "new",
// one button, Open it); one that waits on nobody and was not asked for here is a row in Done with "new".
// The header counts both as "2 new". Accept and Send back live in the opened record; once accepted, the
// loud one is a plain row in Done too, and a row opened is no longer new.
await test("w: finished work: one that waits arrives loud with Open it, any other is a new row in Done", async () => {
  const lines = [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } },
    { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "raise_card", arguments: { kind: "result", title: "Quiet tidy", words: "Done.", finished: { asked: "tidy the imports", path: "C:\\work\\shop\\lib.rs", waits: false } } } },
    { jsonrpc: "2.0", id: 2, method: "tools/call", params: { name: "raise_card", arguments: { kind: "result", title: "Loud tidy", words: "Ready.", finished: { asked: "tidy the tests", path: "C:\\work\\shop\\tests.rs", waits: true } } } }];
  const heard = await fromTr(lines);
  const cards = await ev(`(async () => JSON.stringify(((await (await fetch('state', { cache: 'no-store' })).json()).state.handoffs || { cards: [] }).cards.map((c) => [c.words.slice(0, 30), c.state, c.from])))()`);
  if (!/tidy/.test(cards)) return [false, "connector: " + heard.slice(0, 400) + " cards: " + cards];
  await away();
  await rowAt("tr");
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.add("view-board"); document.body.classList.remove("view-agent"); })()`); await sleep(600);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const tab = (re) => { const t = [...document.querySelectorAll('#board .rtabs button')].find((b) => re.test(b.textContent)); if (t) t.click(); return wait(400); };
    const line = (re) => [...document.querySelectorAll('#board .rec-line')].find((c) => re.test(c.textContent));
    const card = (re) => [...document.querySelectorAll('#board .card')].find((c) => re.test(c.textContent));
    await tab(/^Board/);
    out.quietNoCard = !card(/Quiet tidy/) && !line(/Quiet tidy/); out.boardText = document.getElementById("board").innerText.slice(0, 300);
    out.fresh = (document.getElementById('fresh') || {}).hidden === false ? document.getElementById('fresh').textContent.replace(/\\s+/g, '') : null;
    // The one that waits: loud, with its gnome, "new" and the one button; Accept is in its record.
    const loud = card(/Loud tidy/);
    out.loud = loud ? { cls: loud.className, acts: [...loud.querySelectorAll('.acts button')].map((b) => b.textContent).join(), gnome: !!loud.querySelector('canvas'), pill: (loud.querySelector('.newp') || {}).textContent || null, who: (loud.querySelector('.who') || {}).textContent || null } : null;
    if (loud) {
      [...loud.querySelectorAll('.acts button')].find((b) => b.textContent === 'Open it').click(); await wait(400);
      const rv = document.getElementById('review');
      out.loudRecord = [...rv.querySelectorAll('.acts button')].map((b) => b.textContent).join();
      const acc = [...rv.querySelectorAll('button')].find((b) => b.textContent === 'Accept'); if (acc) { acc.click(); await wait(1500); }
      out.loudClosed = rv.hidden;
    }
    out.loudGone = !card(/Loud tidy/) && !line(/Loud tidy/);
    await tab(/^Done/);
    const row = (re) => { const r = line(re); return r ? { pill: !!r.querySelector('.newp'), text: r.textContent } : null; };
    out.doneTab = ([...document.querySelectorAll('#board .rtabs button')].find((b) => /^Done/.test(b.textContent)) || {}).textContent || null;
    out.quietRow = row(/Quiet tidy/); out.loudRow = row(/Loud tidy/);
    // The quiet row opens its record, with Send back and a box for what to change.
    const q = line(/Quiet tidy/);
    if (q) {
      q.click(); await wait(400);
      const rv = document.getElementById('review');
      out.recordOpen = !rv.hidden && /tidy the imports/.test(rv.textContent);
      const sb = [...rv.querySelectorAll('button')].find((b) => b.textContent === 'Send back');
      out.sendBack = !!sb;
      if (sb) {
        sb.click(); await wait(200);
        const box = rv.querySelector('textarea'); out.box = !!box;
        if (box) { box.value = 'Keep the old order'; box.dispatchEvent(new Event('input')); [...rv.querySelectorAll('button')].find((b) => b.textContent === 'Send back').click(); await wait(1500); }
        out.closed = rv.hidden;
        out.said = (document.querySelector('#board .empty') || {}).textContent || '';
      }
    }
    out.quietSeen = row(/Quiet tidy/);
    out.freshAfter = (document.getElementById('fresh') || { hidden: true }).hidden;
    await tab(/^Board/);
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  const good = !r.error && r.quietNoCard && r.fresh === "2new" && r.loud && /\bloud\b/.test(r.loud.cls) && r.loud.acts === "Open it" && r.loud.gnome && r.loud.pill === "new" && /^tr finished/.test(r.loud.who || "")
    && r.loudRecord === "Accept,Send back" && r.loudClosed && r.loudGone && /new/.test(r.doneTab || "")
    && r.quietRow && r.quietRow.pill && r.loudRow && !r.loudRow.pill
    && r.recordOpen && r.sendBack && r.box && r.closed && !/Nothing was sent/.test(r.said) && r.quietSeen && !r.quietSeen.pill && r.freshAfter;
  return [good, JSON.stringify(r)];
});

// Unsent words stay with the agent they were written for: choosing another agent shows its own box, and
// a first message for a new crew is never put after (or sent to) another project's agent.
await test("y: each agent keeps its own unsent words", async () => {
  await away(); await sleep(200);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`); await sleep(200);
  const pick = async (n) => { const at = await rowAt(n); await mouse(at.x, at.y); await sleep(500); await away(); await sleep(200); };
  const box = () => ev(`({ v: document.getElementById('msg').value, ph: document.getElementById('msg').placeholder })`);
  await pick("b");
  await ev(`(() => { const m = document.getElementById('msg'); m.value = 'only for b'; m.dispatchEvent(new Event('input')); })()`); await sleep(200);
  await pick("e"); const atE = await box();
  await pick("b"); const backB = await box();
  await ev(`(() => { const m = document.getElementById('msg'); m.value = ''; m.dispatchEvent(new Event('input')); })()`);
  const good = atE.v === "" && /Message e$/.test(atE.ph) && backB.v === "only for b" && /Message b$/.test(backB.ph);
  return [good, JSON.stringify({ atE, backB })];
});

// The workshop scene: the full scene whether or not agents run; the glass shows
// the running count and one gnome per agent, matching the real agents; the rim is lit while one runs;
// the head follows the pointer; the scene's switch turns it off; Enter plays the switch first.
await test("o: the full scene with agents running, a live glass, the head, and the off switch", async () => {
  const out = {};
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 860, deviceScaleFactor: 1, mobile: false });
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1800);
  out.glass = await ev(`(async () => { const st = (await (await fetch('state', { cache: 'no-store' })).json()).state; const g = document.querySelector('#start .scene .glass'); if (!g) return null; return { full: document.getElementById('start').classList.contains('scene-full'), count: g.querySelector('.count').textContent, running: String(st.agents.filter((a) => a.running).length), gnomes: g.querySelectorAll('.g').length, agents: st.agents.length, lit: !!document.querySelector('#start .scene .rim') }; })()`);
  await picture("o-scene.png");
  const headIs = async () => (await ev(`(document.querySelector('#start .scene .still.on') || {}).src || ''`)).split("/").pop();
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 20, y: 400 }); await sleep(800); out.left = await headIs();
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 1380, y: 400 }); await sleep(800); out.right = await headIs();
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 700, y: 400 }); await sleep(800); out.middle = await headIs();
  out.off = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); document.getElementById('qbtn').click(); await wait(300); const sw = document.querySelector('#help .sw[aria-label="Workshop scene"]'); sw.click(); await wait(300); const off = !document.querySelector('#start .scene'); sw.click(); await wait(300); const back = !!document.querySelector('#start .scene'); document.getElementById('help').hidden = true; return { off, back }; })()`);
  await ev(`window.__leaveHome()`);
  const g = out.glass || {};
  const good = g.full && g.count === g.running && g.gnomes === g.agents && !g.lit && out.left === "head-1.webp" && out.right === "head-5.webp" && out.middle === "head-3.webp" && out.off.off && out.off.back;
  return [good, JSON.stringify(out)];
});

// The cabinet's glass at any window size: every gnome inside it with room around, as many as fit and
// "+N" for the rest, and no glow round it.
await test("x: the glass's gnomes fit inside it at any width, with +N past what fits, and no glow", async () => {
  const out = [];
  for (const [w, hgt] of [[1000, 700], [1706, 772], [2560, 900], [3840, 1000], [800, 260]]) {
    await send("Emulation.setDeviceMetricsOverride", { width: w, height: hgt, deviceScaleFactor: 1, mobile: false });
    await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1500);
    out.push(await ev(`(() => {
      const g = document.querySelector('#start .scene .glass'); if (!g) return { size: '${w}x${hgt}', glass: false };
      const r = g.getBoundingClientRect();
      const cv = [...g.querySelectorAll('.g canvas')].map((c) => c.getBoundingClientRect());
      const inside = cv.every((c) => c.left >= r.left + 4 && c.right <= r.right - 4 && c.top >= r.top + 4 && c.bottom <= r.bottom - 4 && c.width > 0);
      const more = g.querySelector('.more'); const n = more ? Number(more.textContent.replace(/[^0-9]/g, '')) : 0;
      const rim = document.querySelector('#start .scene .rim');
      const glow = !!rim || getComputedStyle(g).boxShadow !== 'none';
      return { size: '${w}x${hgt}', shown: cv.length, more: n, inside, glow, at: inside ? undefined : [Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height), cv.map((c) => [Math.round(c.left), Math.round(c.top), Math.round(c.width), Math.round(c.height)])[0], g.clientWidth] };
    })()`));
  }
  const agents = await ev(`(async () => (await (await fetch('state', { cache: 'no-store' })).json()).state.agents.length)()`);
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 860, deviceScaleFactor: 1, mobile: false });
  await ev(`window.__leaveHome()`);
  const good = out.every((o) => o.inside && !o.glow && o.shown + o.more === agents) && out.some((o) => o.more > 0);
  return [good, agents + " agents " + JSON.stringify(out)];
});

// Every agent of a kind has its model read the same way: Claude Code's from its folder's own settings
// too, as Claude Code reads it. A program that names no model says so.
await test("z: the model is read where the agent itself reads it, and said plainly", async () => {
  await rowAt("tr");
  const r = await ev(`(() => {
    const row = (n) => [...document.querySelectorAll('#side .arow')].find((b) => b.querySelector('.nm') && b.querySelector('.nm').firstChild.textContent === n);
    const m = (n) => { const x = row(n); if (!x) return null; const t = x.title.slice(x.title.indexOf(': ') + 2); return t.slice(t.indexOf(' \u00b7 ') + 3); };
    return { tr: m('tr'), b: m('b') };
  })()`);
  return [r.tr === "Anthropic · sonnet-check" && r.b === "model not read: program does not say which model it runs", JSON.stringify(r)];
});

// The Plan pill: what each vendor reports, "not reported" where nothing is; no estimate.
await test("p: the Plan pill says what each vendor reports, and not reported where nothing is", async () => {
  const r = await ev(`(async () => {
    const out = {}; try {
    window.__leaveHome();
    const b = document.getElementById('plan'); out.pill = !!b && b.textContent === 'Usage' && !b.querySelector('i'); if (!b) return out;
    // It reads as a button: the text colour, not the muted one, an outline like a secondary button, and a pointer.
    { const t = document.createElement('span'); t.style.color = 'var(--text)'; document.body.append(t); const cs = getComputedStyle(b); const ref = document.querySelector('.btn.sec'); out.button = { color: cs.color === getComputedStyle(t).color, cursor: cs.cursor, outline: ref ? cs.boxShadow === getComputedStyle(ref).boxShadow : null }; t.remove(); }
    b.click(); await new Promise((d) => setTimeout(d, 300));
    const pop = document.getElementById('planpop'); out.text = pop ? pop.innerText.replace(/\s+/g, ' ') : null;
    out.share = /%/.test(out.text || '');
    b.click();
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  return [!r.error && r.pill && r.button && r.button.color && r.button.cursor === 'pointer' && r.button.outline !== false && /not reported/.test(r.text || "") && !r.share && !/vendor report.{0,3}how much/.test(r.text || ""), JSON.stringify(r)];
});

// what the connector carries. Driven through the connector itself, as an agent would.
await test("q: options with one recommended, finished work as a card or a row, and agents only by a card", async () => {
  const rpc = (calls) => {
    const lines = [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } }, ...calls.map((c, i) => ({ jsonrpc: "2.0", id: i + 1, method: "tools/call", params: { name: c[0], arguments: c[1] } }))];
    return execFileSync(PROGRAM, ["connector", "--seat", "a (w1)", "--state", STATE], { input: lines.map((l) => JSON.stringify(l)).join("\n") + "\n", env: { ...process.env, LILLIGNODE_STATE_DIR: STATE } }).toString();
  };
  const said = rpc([
    ["raise_card", { kind: "decision", title: "Keep the old endpoint?", words: "One more release.", options: ["Keep it", "Drop it"], recommended: 0 }],
    ["raise_card", { kind: "result", title: "Checkout tests", words: "Done.", finished: { asked: "write the tests", changed: "3 files", checked: "cargo test", path: "C:\\work\\shop\\tests", waits: false } }],
    ["raise_card", { kind: "result", title: "Cart total", words: "Ready.", finished: { asked: "fix rounding", path: "C:\\work\\shop\\cart.rs", waits: true } }],
    ["propose_agents", { agents: [{ kind: "Codex", model: "o9" }, { kind: "Claude Code" }], why: "Two more for the tests." }],
    ["propose_agents", { agents: [{ kind: "Codex" }], why: "One more for the docs." }],
  ]);
  await sleep(2500);
  await rowAt("a");
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.add("view-board"); document.body.classList.remove("view-agent"); })()`); await sleep(600);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const out = {}; try {
    const card = (re) => [...document.querySelectorAll('#board .card')].find((c) => re.test(c.textContent));
    const opt = card(/Keep the old endpoint/);
    out.options = opt ? [...opt.querySelectorAll('.acts button')].map((b) => b.textContent + (b.classList.contains('pri') ? '*' : '')) : null;
    // Untied to its seat (this check is no agent), a record that waits on nobody waits all the same: it arrives loud.
    out.quietOnBoard = !!card(/Checkout tests/) && /\\bloud\\b/.test(card(/Checkout tests/).className);
    const fin = card(/Cart total/);
    out.finished = fin ? { where: /C:.work.shop.cart\\.rs/.test(fin.textContent), acts: [...fin.querySelectorAll('.acts button')].map((b) => b.textContent) } : null;
    const st = card(/Start 2 more agents/);
    out.start = st ? { rows: st.querySelectorAll('.grp .li').length, acts: [...st.querySelectorAll('.acts button')].map((b) => b.textContent), joins: (st.querySelector('.joins') || {}).textContent } : null;
    // Approve all on a card that is not tied to its sender's seat: refused, nothing starts.
    const before = (await (await fetch('state', { cache: 'no-store' })).json()).state.agents.length;
    [...st.querySelectorAll('.acts button')].find((b) => /^Add all 2 to crew$/.test(b.textContent)).click(); await wait(1200);
    out.after = (await (await fetch('state', { cache: 'no-store' })).json()).state.agents.length - before;
    out.said = (document.getElementById('said') || {}).textContent;
    // One agent: one Add to crew and Not now, not "Add all 1".
    const one = card(/Start 1 more agent/);
    out.one = one ? [...one.querySelectorAll('.acts button')].map((b) => b.textContent) : null;
    // Open it: the record, where Send back opens a box for what to change.
    const rv = document.getElementById('review');
    [...fin.querySelectorAll('.acts button')].find((b) => b.textContent === 'Open it').click(); await wait(300);
    [...rv.querySelectorAll('.acts button')].find((b) => b.textContent === 'Send back').click(); await wait(200);
    out.sendBackBox = !!rv.querySelector('textarea');
    [...rv.querySelectorAll('button')].find((b) => b.textContent === 'Send back').click(); await wait(1500);
    // Not from an agent's own connector: no agent can be told, so it is not said to be sent back.
    out.sendBackRefused = /no agent can be told/.test(document.getElementById('board').textContent);
    // Seen, it still waits: a row on the Board with its Needs-you sign, which opens the record with Accept.
    const waitRow = [...document.querySelectorAll('#board .rec-line')].find((x) => /Cart total/.test(x.textContent));
    out.waitRow = waitRow ? { need: !!waitRow.querySelector('.sg[title="Needs you"]'), loud: !!card(/Cart total/) } : null;
    if (waitRow) { waitRow.click(); await wait(300); const acc = [...rv.querySelectorAll('button')].find((b) => b.textContent === 'Accept'); if (acc) { acc.click(); await wait(1500); } }
    // Once answered, it is a row in Done that opens the full record.
    [...document.querySelectorAll('#board .rtabs button')].find((b) => /^Done/.test(b.textContent)).click(); await wait(400);
    const line = [...document.querySelectorAll('#board .rec-line')].find((x) => /Cart total/.test(x.textContent));
    out.doneLine = line ? line.textContent : null;
    if (line) { line.click(); await wait(300); out.record = !rv.hidden && /Asked/.test(rv.textContent) && /fix rounding/.test(rv.textContent); rv.hidden = true; }
    [...document.querySelectorAll('#board .rtabs button')].find((b) => /^Board/.test(b.textContent)).click(); await wait(400);
    // The choice: the card goes.
    [...opt.querySelectorAll('.acts button')].find((b) => b.textContent.startsWith('Drop it')).click(); await wait(1200);
    out.optionGone = !card(/Keep the old endpoint/);
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  await picture("q-cards.png");
  const good = !r.error && JSON.stringify(r.options) === JSON.stringify(["Keep it recommended*", "Drop it"]) && r.quietOnBoard && r.finished && r.finished.where && r.finished.acts.join() === "Open it" && r.start && r.start.rows === 2 && /^Joins \S*w1\. a stays the lead\.$/.test(r.start.joins || "") && r.after === 0 && r.optionGone && JSON.stringify(r.one) === JSON.stringify(["Add to crew", "Not now"]) && r.sendBackBox && r.sendBackRefused && r.waitRow && r.waitRow.need && !r.waitRow.loud && /Cart total/.test(r.doneLine || "") && r.record;
  return [good, JSON.stringify({ ...r, tools: (said.match(/"text":"[^"]{0,60}/g) || []).length })];
});

// Keys go to an agent's pane only while the pane holds the keyboard. A click into a card's text box or
// the message box leaves pane typing at once; what is typed and entered there never answers the agent's
// question. The "ask" stand-in says ANSWERED and the key whenever a digit reaches it.
await test("t: with typing in the pane on, a card's box and the message box never answer the agent", async () => {
  execFileSync(PROGRAM, ["connector", "--seat", "a (w1)", "--state", STATE], { input: [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } }, { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "raise_card", arguments: { kind: "result", title: "Pane keys", words: "Ready.", finished: { asked: "check the keys", path: "C:\\work\\keys.rs", waits: true } } } }].map((l) => JSON.stringify(l)).join("\n") + "\n", env: { ...process.env, LILLIGNODE_STATE_DIR: STATE } });
  await sleep(1500);
  await away(); await sleep(200);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`); await sleep(200);
  const at = await rowAt("ask"); await mouse(at.x, at.y); await sleep(900);
  const screenOf = () => ev(`(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); const a = s.state.agents.find((x) => x.name === 'ask'); const one = await (await fetch('state?agent=' + a.key, { cache: 'no-store' })).json(); return JSON.stringify(one.state.screen || ''); })()`);
  const answers = async () => ((await screenOf()).match(/ANSWERED/g) || []).length;
  const before = await answers();
  const typingOn = () => ev(`document.getElementById('term').classList.contains('typing')`);
  const centre = (sel) => ev(`(() => { const e = ${sel}; if (!e) return null; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return { x: r.x + Math.min(30, r.width / 2), y: r.y + r.height / 2 }; })()`);
  const typeKeys = async (text) => { for (const ch of text) { await send("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch }); await send("Input.dispatchKeyEvent", { type: "keyUp", key: ch }); } };
  const out = {};
  // The card's box.
  let t = await centre(`document.getElementById('term')`); await mouse(t.x, t.y); await sleep(300);
  out.onAtFirst = await typingOn();
  // The record's box: Open it on its card, then Send back in the record.
  const card = `[...document.querySelectorAll('#board .card')].find((c) => /Pane keys/.test(c.textContent))`;
  let o = await centre(`(() => { const c = ${card}; return c && [...c.querySelectorAll('.acts button')].find((x) => x.textContent === 'Open it'); })()`);
  if (o) { await mouse(o.x, o.y); await sleep(300); }
  let b = await centre(`[...document.querySelectorAll('#review .acts button')].find((x) => x.textContent === 'Send back')`);
  if (b) { await mouse(b.x, b.y); await sleep(300); }
  const box = await centre(`document.querySelector('#review textarea')`);
  out.cardBox = !!box;
  if (box) { await mouse(box.x, box.y); await sleep(200); out.offInCard = !(await typingOn()); await typeKeys("1"); await key("Enter", "Enter", 13); await sleep(1200); }
  out.afterCard = (await answers()) - before;
  await ev(`document.getElementById('review').hidden = true`);
  // The message box.
  t = await centre(`document.getElementById('term')`); await mouse(t.x, t.y); await sleep(300);
  out.onAgain = await typingOn();
  const m = await centre(`document.getElementById('msg')`); await mouse(m.x, m.y); await sleep(200);
  out.offInMsg = !(await typingOn());
  await typeKeys("1"); await key("Enter", "Enter", 13); await sleep(1500);
  out.afterMsg = (await answers()) - before;
  out.msgKept = await ev(`document.getElementById('msg').value`);
  out.said = await ev(`(document.getElementById('said') || {}).textContent || ''`);
  await ev(`(() => { document.getElementById('msg').value = ''; document.getElementById('msg').dispatchEvent(new Event('input')); })()`);
  const good = out.onAtFirst && out.cardBox && out.offInCard && out.afterCard === 0 && out.onAgain && out.offInMsg && out.afterMsg === 0 && out.msgKept === "1";
  return [good, JSON.stringify(out)];
});



// The agent's pane scrolls back through what scrolled off its screen: with the mouse wheel, and with
// Shift+Page Up while typing to it. Scrolled up, "Jump to latest" shows and takes the pane back. Typing
// still goes to the agent, and brings the newest lines back into view.
await test("scroll: the pane scrolls back with the wheel and keys, jumps to latest, and typing still reaches the agent", async () => {
  const out = {};
  await away(); await sleep(200);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.remove('view-board'); document.body.classList.add('view-agent'); })()`); await sleep(200);
  const at = await rowAt("st"); out.row = !!at; if (!at) return [false, JSON.stringify(out)];
  await mouse(at.x, at.y); await sleep(2500);
  const view = () => ev(`(() => { const t = document.getElementById('term'); const h = t.querySelector('.hist'); const j = document.querySelector('.latest');
    return { hist: h ? h.childNodes.length : 0, first: h ? h.firstChild.textContent.slice(0, 22) : '', live: (t.querySelector('.live') || {}).textContent || '',
      top: Math.round(t.scrollTop), bottom: t.scrollTop + t.clientHeight >= t.scrollHeight - 4, jump: !!(j && !j.hidden), typing: t.classList.contains('typing') }; })()`);
  const v0 = await view();
  out.hist = v0.hist; out.first = v0.first; out.atBottom = v0.bottom; out.jumpHidden = !v0.jump; out.done = /STREAM DONE 300/.test(v0.live);
  const t = await ev(`(() => { const r = document.getElementById('term').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
  // The wheel, three turns up.
  for (let i = 0; i < 3; i++) { await send("Input.dispatchMouseEvent", { type: "mouseWheel", x: t.x, y: t.y, deltaX: 0, deltaY: -400 }); await sleep(120); }
  await sleep(400);
  const v1 = await view();
  out.wheelUp = v1.top < v0.top && !v1.bottom; out.jumpShown = v1.jump;
  // Jump to latest.
  const j = await ev(`(() => { const b = document.querySelector('.latest'); if (!b || b.hidden) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
  if (j) { await mouse(j.x, j.y); await sleep(400); }
  const v2 = await view(); out.jumped = v2.bottom && !v2.jump;
  // The pane a few pixels smaller (the window resized, a line under it) while at the latest: still at the latest.
  const size = await ev(`({ w: innerWidth, h: innerHeight })`);
  await send("Emulation.setDeviceMetricsOverride", { width: size.w, height: size.h - 7, deviceScaleFactor: 1, mobile: false }); await sleep(500);
  const vS = await view(); out.shrunkStays = vS.bottom && !vS.jump;
  await send("Emulation.setDeviceMetricsOverride", { width: size.w, height: size.h, deviceScaleFactor: 1, mobile: false }); await sleep(500);
  // Typing to it: a click gives it the keyboard; Shift+Page Up scrolls and is not sent; a letter brings it back.
  await mouse(t.x, t.y); await sleep(300);
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "PageUp", code: "PageUp", windowsVirtualKeyCode: 33, modifiers: 8 });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: "PageUp", code: "PageUp", windowsVirtualKeyCode: 33, modifiers: 8 });
  await sleep(400);
  const v3 = await view(); out.typingOn = v3.typing; out.keyUp = !v3.bottom && v3.jump;
  for (const ch of "zq7") { await send("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch }); await send("Input.dispatchKeyEvent", { type: "keyUp", key: ch }); }
  await sleep(300);
  const v4 = await view(); out.typedBack = v4.bottom;
  await key("Enter", "Enter", 13); await sleep(1500);
  const screen = await ev(`(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); const a = s.state.agents.find((x) => x.name === 'st'); const one = await (await fetch('state?agent=' + a.key, { cache: 'no-store' })).json(); return JSON.stringify(one.state.screen || ''); })()`);
  out.reached = /zq7/.test(screen); out.pageUpSent = /\[5~/.test(screen);
  await away(); await sleep(200);
  const good = out.hist >= 250 && /stream line 00001/.test(out.first) && out.atBottom && out.jumpHidden && out.done && out.wheelUp && out.jumpShown && out.jumped && out.shrunkStays && out.typingOn && out.keyUp && out.typedBack && out.reached && !out.pageUpSent;
  return [good, JSON.stringify(out)];
});

// A file a finished record names has Open beside it. Lillignode opens it only inside the folder of the
// agent whose connector sent the record; a program or script shows its folder instead. (Opening
// a file for real would start a program on this machine, so the check stops at the refusals; the engine's
// own test covers which file is opened.)
await test("open: Open stands only where a file or folder can be opened or shown: for a script (its folder), not for a file outside the folder or a missing one", async () => {
  const kit = join(STATE, "kit");
  const file = existsSync(kit) ? readdirSync(kit).find((f) => /^claude-mcp-.*\.json$/.test(f)) : null;
  if (!file) return [false, "no connector kit for tr"];
  writeFileSync(join(ROOT, "w2", "run.bat"), "echo not run\r\n");
  writeFileSync(join(ROOT, "w1", "elsewhere.txt"), "not tr's\r\n");
  const rec = (id, title, path) => ({ jsonrpc: "2.0", id, method: "tools/call", params: { name: "raise_card", arguments: { kind: "result", title, words: "Done.", finished: { asked: "check open", path, waits: false } } } });
  const lines = [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } },
    rec(1, "Open a script", "run.bat"), rec(2, "Open elsewhere", join(ROOT, "w1", "elsewhere.txt")), rec(3, "Open missing", "gone.md"), rec(4, "Open a folder", ".")];
  const not = await fromTr(lines); if (not) return [false, not];
  const out = {};
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.remove('view-board'); document.body.classList.add('view-agent'); })()`);
  const tr = await rowAt("tr"); if (!tr) return [false, "no row for tr"];
  await mouse(tr.x, tr.y); await sleep(800);
  for (const [title, hasButton] of [["Open a script", true], ["Open elsewhere", false], ["Open missing", false], ["Open a folder", true]]) {
    const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
      for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; }
      const all = ((await (await fetch('state', { cache: 'no-store' })).json()).state.handoffs || { cards: [] }).cards;
      const card = all.find((x) => x.words.startsWith(${JSON.stringify(title)}) || x.words.includes(${JSON.stringify(title)}));
      if (!card) return { error: 'no card' };
      document.body.classList.remove('view-agent'); document.body.classList.add('view-board'); await wait(300);
      // Not asked for here and waiting on nobody: a row in Done.
      const tab = (re) => { const t = [...document.querySelectorAll('#board .rtabs button')].find((x) => re.test(x.textContent)); if (t) t.click(); return wait(300); };
      await tab(/^Done/);
      const line = [...document.querySelectorAll('.rec-line')].find((b) => b.textContent.includes(${JSON.stringify(title)}));
      await tab(/^Board/);
      if (!line) return { error: 'no line' };
      line.click(); await wait(300);
      const rv = document.getElementById('review'); const b = rv.querySelector('button.open');
      const back = [...rv.querySelectorAll('button')].find((x) => x.textContent === '×'); const has = !!b; if (back) back.click();
      return { has }; })()`);
    out[title] = r.error ? r : { ok: r.has === hasButton, has: r.has };
  }
  // Nothing was pressed, so nothing was opened: a window that opens takes the keyboard.
  const good = Object.values(out).every((v) => v.ok);
  return [good, JSON.stringify(out)];
});

// "About <name>" in an agent's header opens a read-only page: what it is, the tool servers it can call,
// the instruction, memory and skill files it reads (each opens as text), and its finished work. A
// credential file beside them is never listed. Nothing on it changes a setting.
await test("about: with the hub on, About opens the hub on its seat: its model, the files it reads (opening as text), nothing secret", async () => {
  const cc = CLAUDE_HOME;
  mkdirSync(join(cc, "projects"), { recursive: true });
  writeFileSync(join(ROOT, "w2", "CLAUDE.md"), "Project rule: keep it short.\n");
  writeFileSync(join(ROOT, "w2", ".mcp.json"), JSON.stringify({ mcpServers: { docs: { command: "docs-server" } } }));
  writeFileSync(join(cc, "CLAUDE.md"), "Own rule.\n");
  writeFileSync(join(cc, ".credentials.json"), "{\"never\":\"shown\"}");
  const slug = join(ROOT, "w2").replace(/[^A-Za-z0-9]/g, "-");
  mkdirSync(join(cc, "projects", slug, "memory"), { recursive: true });
  writeFileSync(join(cc, "projects", slug, "memory", "MEMORY.md"), "Remembered line.\n");
  mkdirSync(join(ROOT, "w2", ".claude", "skills", "tidy"), { recursive: true });
  writeFileSync(join(ROOT, "w2", ".claude", "skills", "tidy", "SKILL.md"), "Tidy skill.\n");
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.remove('view-board'); document.body.classList.add('view-agent'); })()`);
  const tr = await rowAt("tr"); if (!tr) return [false, "no row for tr"];
  await mouse(tr.x, tr.y); await sleep(900);
  const button = await ev(`(() => { const b = [...document.querySelectorAll('#chead button')].find((x) => x.textContent === 'About tr'); if (b) b.click(); return !!b; })()`);
  await sleep(3500);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = { href: location.pathname + location.search };
    out.scope = (document.querySelector('.scope .nm') || {}).textContent;
    const seat = [...document.querySelectorAll('.seat')].find((x) => (x.querySelector('.nm') || {}).textContent === 'tr');
    out.model = seat ? seat.querySelector('.mchip').textContent : '';
    const fs = document.querySelector('[data-section=files]');
    out.files = fs ? [...fs.querySelectorAll('.it .nm')].map((x) => x.textContent) : [];
    out.credential = /credential/i.test(document.body.innerText);
    out.inputs = document.querySelectorAll('#right input, #right textarea, #right select').length;
    const read = fs && [...fs.querySelectorAll('.it')].find((li) => /MEMORY\.md/.test(li.textContent));
    if (read) { read.querySelector('button').click(); await wait(1200); out.text = (document.querySelector('[data-section=files] .filetext') || {}).textContent || ''; }
    const key = (await (await fetch('state', { cache: 'no-store' })).json()).state.agents.find((x) => x.name === 'tr').key;
    out.forged = await (await fetch('about?agent=' + key + '&file=0&check=0123456789abcdef', { cache: 'no-store' })).text();
    return out; })().catch((e) => ({ err: String(e), href: location.href }))`);
  await backToPage();
  const good = button && /^\/[a-z0-9]+\/hub\?seat=\d+$/.test(r.href) && r.scope === "tr" && /sonnet-check/.test(r.model)
    && r.files.some((f) => /w2.CLAUDE\.md$/.test(f)) && r.files.some((f) => /MEMORY\.md$/.test(f)) && r.files.some((f) => /SKILL\.md$/.test(f)) && r.files.some((f) => /not-a-real-claude-config.CLAUDE\.md$/.test(f))
    && !r.credential && r.inputs === 0 && /Remembered line/.test(r.text || "") && /changed since/.test(r.forged || "") && !/Remembered|rule/.test(r.forged || "");
  return [good, JSON.stringify({ button, r })];
});

// One press opens it, as a person clicks: pressed and let go a moment later, while the agent in front
// redraws its spinner many times a second. The header's buttons must be the same ones under the pointer.
await test("save1: one click on Save as setup, Add to crew or the lead's work opens it while the agent redraws", async () => {
  const out = {};
  for (const [agent, label] of [["g", "Save as setup"], ["d", "Add to crew"], ["a", "a's work"]]) {
    await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); document.body.classList.remove('view-board'); document.body.classList.add('view-agent'); })()`);
    const at = await rowAt(agent); if (!at) { out[label] = "no row " + agent; continue; }
    await mouse(at.x, at.y); await sleep(700);
    const box = await ev(`(() => { const b = [...document.querySelectorAll('#chead button')].find((x) => x.textContent === ${JSON.stringify(label)}); if (!b) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
    if (!box) { out[label] = "no button"; continue; }
    // Held a quarter of a second, as a hand does: the header redraws several times meanwhile.
    await mouse(box.x, box.y, 250); await sleep(700);
    out[label] = await ev(`(() => {
      const rv = document.getElementById('review'); const b = document.getElementById('board');
      const tab = (b && b.querySelector('.rtabs .on') || {}).textContent || '';
      const opened = ${JSON.stringify(label)} === 'Add to crew' ? (rv && !rv.hidden && /Add to the crew/.test(rv.textContent))
        : ${JSON.stringify(label)} === 'Save as setup' ? /^Setup/.test(tab) && document.body.classList.contains('view-board')
        : /^a's work/.test(tab) && document.body.classList.contains('view-board');
      // Put away whatever opened, without saving or starting anything.
      if (rv && !rv.hidden) { const back = [...rv.querySelectorAll('button')].find((x) => x.textContent === 'Back'); if (back) back.click(); }
      const cancel = b && [...b.querySelectorAll('button')].find((x) => x.textContent === 'Cancel'); if (cancel) cancel.click();
      return opened ? 'opened' : 'not opened (' + tab + ')';
    })()`);
  }
  await ev(`(() => { document.body.classList.remove('view-board'); document.body.classList.add('view-agent'); })()`);
  return [Object.values(out).every((v) => v === 'opened'), JSON.stringify(out)];
});

// A folder the person already has is typed in full on the page, from any device: "Use a folder I
// already have" opens the typing, and the system's dialog (on the machine Lillignode runs on) opens only
// on its own Browse press. The folder answer is stood in for and counted, so no real dialog opens.
// The picture beside the form is the same one after an agent is added: drawn again, it blinks.
// The form is whole at once too: its place and its crew line filled a moment later, it jumps up and back.
await test("samepic: adding an agent to a new project draws the form whole and does not draw the picture again", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const until = async (find) => { const end = Date.now() + 5000; let v; while (!(v = find()) && Date.now() < end) await wait(50); return v; };
    const st = document.getElementById('start'), out = {};
    const box = await until(() => document.getElementById('start-input'));
    box.value = 'Tidy the shed'; box.dispatchEvent(new Event('input'));
    const more = await until(() => [...(st.querySelector('.goline') || st).querySelectorAll('button')].find((b) => b.textContent.trim() === 'More')); if (more) more.click();
    const plus = await until(() => st.querySelector('.f-more .stepper button:last-child'));
    const pic = await until(() => st.querySelector('.scene')), still = pic && pic.querySelector('img');
    out.form = !!plus; out.picture = !!pic;
    if (plus) plus.click();
    out.whole = !!st.querySelector('.f-where').childElementCount && /Starts/.test(st.querySelector('.f-starts').textContent);
    await wait(100);
    out.same = st.querySelector('.scene') === pic && !!still && still.isConnected;
    out.count = Number((st.querySelector('.f-more .stepper .n') || {}).textContent);
    const back = [...st.querySelectorAll('button')].find((x) => /Projects$/.test(x.textContent.trim())); if (back) back.click(); await wait(300);
    return out; })()`);
  return [r.form && r.picture && r.same && r.whole && r.count >= 1, JSON.stringify(r)];
});
await test("typed: a folder you already have is typed in full; the dialog opens only on Browse", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1000);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    // Each step waits for what it needs, up to 5 s, not for a fixed time.
    const until = async (find) => { const end = Date.now() + 5000; let v; while (!(v = find()) && Date.now() < end) await wait(50); return v; };
    const st = document.getElementById('start'); const out = { asked: 0 }; const real = window.fetch;
    // The answer about the project's name is held back, to arrive while the folder is being typed.
    let letGo; const heldBack = new Promise((d) => { letGo = d; });
    window.fetch = (url, opts) => { const to = String(url).split('?')[0]; if (to.endsWith('folder')) { out.asked++; return Promise.resolve(new Response(JSON.stringify({ outcome: "refused", words: "stood in" }), { status: 200, headers: { "Content-Type": "application/json" } })); } if (to.endsWith('project')) { out.checked = true; return heldBack.then(() => real(url, opts)); } return real(url, opts); };
    try {
    const box = document.getElementById('start-input');
    box.value = 'Tidy the site'; box.dispatchEvent(new Event('input'));
    const more = await until(() => [...(st.querySelector('.goline') || st).querySelectorAll('button')].find((b) => b.textContent.trim() === 'More')); out.more = !!more; if (more) more.click();
    const link = await until(() => [...st.querySelectorAll('.f-where button')].find((b) => /folder I already have/.test(b.textContent)));
    out.link = !!link; if (link) link.click();
    const typed = await until(() => st.querySelector('.f-where input.field'));
    out.typing = !!typed && typed.getClientRects().length > 0;
    out.focused = !!typed && !!(await until(() => document.activeElement === typed));
    out.browse = !!(await until(() => [...st.querySelectorAll('.f-where button')].find((b) => /^Browse/.test(b.textContent))));
    out.askedBefore = out.asked;
    if (typed) { typed.value = 'C:\\wor'; await until(() => out.checked); letGo(); await wait(400); out.kept = typed.isConnected && typed.value === 'C:\\wor'; }
    if (!out.link || !out.browse) out.form = (st.querySelector('.f-where') || st).innerText.slice(0, 300);
    if (typed) { typed.value = 'C:\\\\work\\\\old-site'; typed.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); await wait(400); }
    out.picked = (st.querySelector('.f-where .path') || {}).textContent || null;
    out.startShown = [...st.querySelectorAll('button')].some((b) => /^Start/.test(b.textContent) && !b.hidden);
    const back = [...st.querySelectorAll('button')].find((x) => /Projects$/.test(x.textContent.trim())); if (back) back.click(); await wait(500);
    } catch (e) { out.error = String(e); } finally { window.fetch = real; }
    return out;
  })()`);
  return [!r.error && r.link && r.typing && r.focused && r.kept && r.browse && r.askedBefore === 0 && r.picked === "C:\\work\\old-site" && r.startShown, JSON.stringify(r)];
});

// A folder's full path in Home's words ("Fix the failing tests in C:\work\shop") is where the project
// works: the line says "Works in" that folder, nothing is made and nothing trusted, and Enter starts
// there. The start is stood in for here, so nothing starts.
await test("homepath: a full path in Home's words is the folder worked in, not a new one", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1000);
  const folder = join(ROOT, "w1");
  // Typed without quotes, on every system.
  const typed = folder;
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const st = document.getElementById('start'); const out = {}; const real = window.fetch;
    window.fetch = (url, opts) => { if (String(url).split('?')[0].endsWith('start')) { out.sent = JSON.parse(opts.body); return Promise.resolve(new Response(JSON.stringify({ outcome: "refused", words: "stood in" }), { status: 200, headers: { "Content-Type": "application/json" } })); } return real(url, opts); };
    try {
    const box = document.getElementById('start-input');
    box.value = 'Fix the failing tests in ' + ${JSON.stringify(typed)}; box.dispatchEvent(new Event('input')); await wait(1200);
    out.line = (st.querySelector('.goline') || {}).innerText || '';
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); await wait(2500);
    const back = [...st.querySelectorAll('button')].find((x) => /Projects$/.test(x.textContent.trim())); if (back) back.click(); await wait(500);
    } catch (e) { out.error = String(e); } finally { window.fetch = real; }
    return out;
  })()`);
  const flat = (r.line || "").replace(/\s+/g, " ");
  const good = !r.error && flat.includes("Works in " + folder) && !/Makes|Trusts/.test(flat) && r.sent && r.sent.folder === folder && r.sent.create === false;
  return [good, JSON.stringify(r)];
});

// A folder dialog that cannot be shown: Browse says so and turns into typing the folder in full.
// The folder answer is stood in for inside the page, so no real dialog is ever asked for.
await test("browse: a dialog that cannot be shown says so and offers typing the folder", async () => {
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1000);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const until = async (find) => { const end = Date.now() + 5000; let v; while (!(v = find()) && Date.now() < end) await wait(50); return v; };
    const st = document.getElementById('start'); const out = {}; const real = window.fetch;
    window.fetch = (url, opts) => String(url).split('?')[0].endsWith('folder')
      ? Promise.resolve(new Response(JSON.stringify({ outcome: "refused", type_instead: true, words: "The folder dialog could not be shown on this screen. Type the folder's full path instead." }), { status: 200, headers: { "Content-Type": "application/json" } }))
      : real(url, opts);
    try {
    const box = document.getElementById('start-input');
    box.value = 'Tidy the docs'; box.dispatchEvent(new Event('input'));
    const more = await until(() => [...(st.querySelector('.goline') || st).querySelectorAll('button')].find((b) => b.textContent.trim() === 'More')); out.more = !!more; if (more) more.click();
    const browse = await until(() => [...st.querySelectorAll('.f-where button')].find((b) => /folder I already have/.test(b.textContent)));
    out.browse = !!browse; if (browse) browse.click();
    const dialog = await until(() => [...st.querySelectorAll('.f-where button')].find((b) => /^Browse/.test(b.textContent)));
    out.dialog = !!dialog; if (dialog) dialog.click();
    const said = await until(() => [...st.querySelectorAll('*')].some((e) => e.children.length === 0 && /could not be shown/.test(e.textContent)));
    const typed = st.querySelector('.f-where input.field');
    out.typing = !!typed && typed.getClientRects().length > 0;
    out.said = !!said;
    if (!out.browse || !out.dialog || !out.said) out.form = (st.querySelector('.f-where') || st).innerText.slice(0, 300);
    const cancel = [...st.querySelectorAll('.f-where button')].find((b) => b.textContent.trim() === 'Cancel'); if (cancel) cancel.click(); await wait(200);
    const back = [...st.querySelectorAll('button')].find((x) => /Projects$/.test(x.textContent.trim())); if (back) back.click(); await wait(500);
    } catch (e) { out.error = String(e); } finally { window.fetch = real; }
    return out;
  })()`);
  return [!r.error && r.browse && r.dialog && r.typing && r.said, JSON.stringify(r)];
});

// Start, last as it starts an agent (a stand-in): the keeper reaches and switches on before the project
// opens; the new project shows only its new agent, with the first message in its box, not sent; its
// folder is made in the projects folder; and the other project's cards stay there.
await test("start: Enter in Home's box plays the reach and the switch and starts the project, its new folder trusted, with no sheet over it", async () => {
  const before = await ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((j) => j.state.agents.length)`);
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } document.getElementById('brand').click(); })()`); await sleep(1000);
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const st = document.getElementById('start'); const out = {}; try {
    const box = document.getElementById('start-input');
    try { localStorage.removeItem('lillignode-used-seen'); } catch {}
    box.value = 'Write the release notes'; box.dispatchEvent(new Event('input')); await wait(1200);
    const line = st.querySelector('.goline'); out.name = line ? (line.querySelector('b') || {}).textContent : null;
    if (line) { const w0 = line.style.width; for (const w of [260, 320, 380, 440, 520]) { line.style.width = w + 'px'; await wait(30);
      for (const d of line.querySelectorAll('.dot')) { const nx = d.nextElementSibling, dr = d.getBoundingClientRect(); if (!nx || nx.getBoundingClientRect().top > dr.top + 4) out.dotAtEnd = w; } }
      line.style.width = w0; }
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    out.on = true; out.formShown = !!document.getElementById('np-name');
    const seen = [];
    for (let i = 0; i < 40; i++) { await wait(60); const on = document.querySelector('#start .scene .still.on'); seen.push((on ? on.src.split('/').pop().split('.')[0] : '-') + (st.hidden ? '+open' : '')); }
    out.seen = seen.join(' ');
    for (let i = 0; i < 40 && !st.hidden; i++) await wait(250);
    await wait(800);
    out.here = localStorage.getItem('lillignode.here');
    out.side = [...document.querySelectorAll('#side .arow .nm')].map((x) => x.firstChild.textContent);
    out.msg = document.getElementById('msg').value;
    out.head = (document.getElementById('proj') || {}).textContent;
    // The line saying what Start did belongs to the new project: it is not shown in another one,
    // and it is there again on coming back.
    const saidNow = () => document.getElementById('said').textContent;
    out.saidNew = saidNow();
    out.sheet = !document.getElementById('help').hidden;
    // The stand-in Claude Code asks whether to trust its new, empty folder; Lillignode answers it.
    for (let i = 0; i < 30 && !/trust/i.test(saidNow()); i++) await wait(300);
    out.saidTrust = saidNow();
    out.card = !![...document.querySelectorAll('#board .qcard')].find((c) => /trust/i.test(c.textContent));
    const switchTo = async (pick) => { document.getElementById('proj').click(); await wait(300); const items = [...document.querySelectorAll('.pmenu button, .pmenu [role=menuitem]')].filter((b) => b.getClientRects().length); const it = items.find(pick); if (it) it.click(); await wait(700); return !!it; };
    out.switched = await switchTo((b) => !b.textContent.includes(out.name) && !/All projects|New project/.test(b.textContent));
    out.saidOther = saidNow();
    out.back = await switchTo((b) => b.textContent.includes(out.name));
    out.saidBack = saidNow();
    } catch (e) { out.error = String(e); }
    return out;
  })()`);
  const saidRight = r.switched && r.back && /Started/.test(r.saidNew || "") && (r.saidNew || "").includes(r.name) && !(r.saidOther || "").includes(r.name) && (r.saidBack || "").startsWith("Started");
  // One line, built up: what Start did, then the trust answer, then the words sent, each said once.
  const line = r.saidBack || "";
  const builtUp = /^Started [^.]+ in [^.]+ \(a new folder\)\. Trusted the new folder for [^.]+\. Sent your words\.$/.test(line);
  const trustRight = /^Started [^.]+ in [^.]+ \(a new folder\)\./.test(r.saidNew || "") && /trusted/i.test(r.saidTrust || "") && builtUp && !r.card && !r.sheet && !r.formShown;
  const after = await ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((j) => j.state.agents.length)`);
  const made = r.name ? existsSync(join(ROOT, "projects", r.name)) : false;
  const want = r.name ? keyFor(join(ROOT, "projects", r.name)) : "?";
  const seen = r.seen || "";
  const trusted = r.name ? existsSync(join(ROOT, "standin-conversations", "trusted.txt")) && readFileSync(join(ROOT, "standin-conversations", "trusted.txt"), "utf8").includes(join(ROOT, "projects", r.name)) : false;
  const good = !r.error && !r.dotAtEnd && trustRight && trusted && r.on && after === before + 1 && made && r.here === want && r.side.length === 1 && r.msg === "" /* the words are sent by Lillignode once the agent is ready, not left in the box */ && (r.head || "").includes(r.name) && saidRight
    && /reach/.test(seen) && /\bon\b/.test(seen) && seen.indexOf("reach") < seen.indexOf(" on") && (seen.indexOf("+open") === -1 || seen.indexOf("+open") > seen.indexOf("reach"));
  return [good, JSON.stringify({ ...r, started: after - before, made, trusted })];
});


// A Claude Code that draws its trust menu but never reads the arrows (the stand-in in a "deaf" folder,
// as Claude Code 2.1.332 did before it read keys): Lillignode never presses Enter on "No, exit". The
// question goes on the Board with its two buttons, and the project's line says so. A Yes pressed on the
// card is not pressed either while the screen does not show it chosen. "No, exit" stops it; Start again,
// in its header and under its terminal, starts it fresh, with no conversation to continue.
await test("deaf: an unanswerable trust question is a card with two buttons; Start again starts a stopped agent", async () => {
  const out = {};
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } })()`);
  const before = (await (await fetch(url + "state")).json()).state.agents.length;
  out.started = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); document.getElementById('brand').click(); await wait(1200);
    const box = document.getElementById('start-input'); box.value = 'Deaf corner'; box.dispatchEvent(new Event('input')); await wait(1200);
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    for (let i = 0; i < 40 && !document.getElementById('start').hidden; i++) await wait(250);
    return document.getElementById('start').hidden; })()`);
  let a = null;
  for (let i = 0; i < 40 && !a; i++) { await sleep(250); const s = (await (await fetch(url + "state")).json()).state; if (s.agents.length > before) a = s.agents[s.agents.length - 1]; }
  if (!a) return [false, "no new agent " + JSON.stringify(out)];
  out.name = a.name;
  // Lillignode moves the cursor, sees it stay on No, tries again, then gives up: about five seconds.
  let line = "";
  for (let i = 0; i < 60 && !/on the Board/.test(line); i++) { await sleep(250); line = await ev(`(document.getElementById('said') || {}).textContent || ''`); }
  out.line = line;
  const card = () => ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => x.textContent.includes(${JSON.stringify(a.name)}) && /trust/i.test(x.textContent)); if (!c) return null; return { buttons: [...c.querySelectorAll('.opts button')].map((b) => b.textContent.trim()) }; })()`);
  out.card = await card();
  const st = async () => (await (await fetch(url + "state")).json()).state.agents.find((x) => x.key === a.key);
  out.runningAfterGiveUp = (await st()).running;
  // Yes on the card: not pressed, the screen never shows it chosen.
  await ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => x.textContent.includes(${JSON.stringify(a.name)}) && /trust/i.test(x.textContent)); const b = c && [...c.querySelectorAll('.opts button')].find((x) => /^Yes/.test(x.textContent.trim())); if (b) b.click(); })()`);
  line = "";
  for (let i = 0; i < 60 && !/did not press Enter/.test(line); i++) { await sleep(250); line = await ev(`(document.getElementById('said') || {}).textContent || ''`); }
  out.yesLine = line;
  out.runningAfterYes = (await st()).running;
  // The pane's layout while it runs, to compare once it has stopped: the Exited bar must not move it.
  const layout = `(() => { const t = document.getElementById('term'), r = t.getBoundingClientRect(); return { top: Math.round(r.top), height: Math.round(r.height), font: t.style.fontSize, scroll: Math.round(scrollY) }; })()`;
  { const row = await rowAt(a.name); if (row) { await mouse(row.x, row.y); await sleep(900); } }
  out.layoutRunning = await ev(layout);
  // No, exit: the cursor is on it, so Enter; the stand-in leaves.
  await ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => x.textContent.includes(${JSON.stringify(a.name)}) && /trust/i.test(x.textContent)); const b = c && [...c.querySelectorAll('.opts button')].find((x) => /^No/.test(x.textContent.trim())); if (b) b.click(); })()`);
  for (let i = 0; i < 40 && (await st()).running; i++) await sleep(250);
  out.stopped = !(await st()).running;
  const row = await rowAt(a.name); if (row) { await mouse(row.x, row.y); await sleep(900); }
  out.layoutStopped = await ev(layout);
  out.again = await ev(`(() => ({ head: [...document.querySelectorAll('#chead button')].some((b) => b.textContent === 'Start again'), bar: !!document.querySelector('#stopped:not([hidden]) button.again') }))()`);
  await ev(`(() => { const b = document.querySelector('#stopped button.again'); if (b) b.click(); })()`);
  let back = null; for (let i = 0; i < 40 && !(back && back.running); i++) { await sleep(250); back = await st(); }
  out.runningAgain = !!(back && back.running);
  out.againLine = await ev(`(document.getElementById('said') || {}).textContent || ''`);
  out.barGone = await ev(`!document.querySelector('#stopped:not([hidden])')`);
  out.noConversation = /No conversation found/.test(await ev(`document.getElementById('term').textContent`));
  const c = out.card || { buttons: [] };
  const good = out.started && /It is on the Board: choose Yes or No on its card/.test(out.line) && c.buttons.join("|") === "No, exit|Yes, I trust this folder"
    && out.runningAfterGiveUp && /did not press Enter/.test(out.yesLine) && out.runningAfterYes && out.stopped && out.again.head && out.again.bar
    && out.runningAgain && /again/.test(out.againLine) && out.barGone && !out.noConversation
    && JSON.stringify(out.layoutRunning) === JSON.stringify(out.layoutStopped);
  return [good, JSON.stringify(out)];
});

// The About page shows skills, hooks and tasks, read only, and "None found." once where there are none;
// Lillignode's own tools are not on it, but once on the ? page.
await test("about2: the hub lists its skills and hooks; Lillignode's own tools are on the ? page only", async () => {
  const key = await ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((g) => g.state.agents.find((x) => x.name === 'tr').key)`);
  await hubAt(1400, "?seat=" + key);
  const r = await ev(`(() => { const part = (id) => (document.querySelector('[data-section=inv-' + id + ']') || {}).innerText || '';
    return { skills: part('skills'), hooks: part('hooks'), tools: /list_crew|raise_card/.test(document.body.innerText) }; })()`);
  await backToPage();
  const help = await ev(`(async () => { document.getElementById('qbtn').click(); await new Promise((d) => setTimeout(d, 600)); const t = document.getElementById('help').innerText; document.getElementById('help').hidden = true;
    return { n: (t.match(/raise_card/g) || []).length, head: /Lillignode's own tools for Claude Code and Codex/.test(t) }; })()`);
  const good = /tidy/.test(r.skills) && /None found\./.test(r.hooks) && !r.tools && help.n === 1 && help.head;
  return [good, JSON.stringify({ r, help })];
});

await test("about3: on the hub, a section's button opens its card and types nothing; its own screen is the second way, and goes to that seat", async () => {
  const key = await ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((g) => g.state.agents.find((x) => x.name === 'tr').key)`);
  await hubAt(1400, "?seat=" + key);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {};
    const real = window.fetch, sent = []; sessionStorage.setItem('sent', '[]');
    window.fetch = (u, o) => { if (u === 'send') { sent.push(JSON.parse(o.body)); sessionStorage.setItem('sent', JSON.stringify(sent)); return Promise.resolve(new Response(JSON.stringify({ outcome: 'sent', words: 'Sent.' }))); } return real(u, o); };
    out.cmds = [...document.querySelectorAll('button.cmd')].map((x) => x.textContent).sort();
    const hk = [...document.querySelectorAll('button.cmd')].find((x) => x.textContent === '/hooks');
    if (hk) { hk.click(); await wait(400); }
    const card = document.getElementById('card'); out.card = card && !card.hidden ? card.querySelector('h2').textContent + '|' + card.querySelector('.of').textContent : null; out.typed = sent.length;
    const own = card && [...card.querySelectorAll('button')].find((x) => x.textContent === 'Open in its own screen'); if (own) setTimeout(() => own.click(), 50);
    return out; })()`);
  await sleep(4500);
  const after = await ev(`({ sent: JSON.parse(sessionStorage.getItem('sent') || '[]'), path: location.pathname, hash: location.hash, home: document.body.classList.contains('home') })`);
  const shown = await shownName();
  await ev(`sessionStorage.removeItem('sent')`); await backToPage();
  const good = JSON.stringify(r.cmds) === JSON.stringify(["/hooks", "/mcp", "/plugin", "/skills"]) && r.card === "Hooks|tr" && r.typed === 0
    && after.sent.length === 1 && after.sent[0].text === "/hooks" && !after.path.endsWith("/hub") && after.hash === "" && !after.home && shown === "tr";
  return [good, JSON.stringify({ ...r, after, shown })];
});
await test("keeper: a program that keeps the Board says on the page that it stopped, what it refused, and who reports through it", async () => {
  const r = await ev(`(async () => { const real = window.fetch;
    const card = { id: 'k1', kind: 'decide', tier: 'now', status: 'queued', title: 'Ship it?', raised_by: 'ops', actions: [] };
    const adapter = { name: 'Keeper', stopped: 'Keeper stopped.', problem: null, board_quiet_secs: 90, reporting: [{ agent: 'ops', line: 'deployed' }], actions: [{ card: 'k1', state: 'refused', words: 'Refused by Keeper: closed.' }] };
    window.fetch = (u, o) => u === 'board' ? Promise.resolve(new Response(JSON.stringify({ board: { decide: [card], yours: [], know: [], adapter } }))) : real(u, o);
    const words = () => document.getElementById('board').textContent; const has = () => ['Keeper stopped.', 'until Keeper is heard from again', 'ops, through Keeper: deployed', 'Refused by Keeper: closed.'].map((w) => words().includes(w));
    try { for (let i = 0; i < 40 && has().includes(false); i++) await new Promise((d) => setTimeout(d, 150)); return { has: has(), words: words().slice(0, 300) }; } finally { window.fetch = real; } })()`);
  return [!r.has.includes(false), JSON.stringify(r)];
});
// ---------- a skill, opened, edited and copied from the hub ----------
// tr's tidy skill (made by the about check above) opens beside its list; on a phone it is the screen, with Back.
const TIDY = join(ROOT, "w2", ".claude", "skills", "tidy", "SKILL.md");
const agentKey = (name) => ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((g) => (g.state.agents.find((x) => x.name === ${JSON.stringify(name)}) || {}).key)`);
const trKey = () => agentKey("tr");
const openTidy = `(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
  const find = () => [...document.querySelectorAll('#right button.it.opens')].find((b) => b.querySelector('.nm').textContent === 'tidy');
  for (let i = 0; i < 40 && !find(); i++) await wait(150); const row = find();
  if (!row) return false; row.click(); for (let i = 0; i < 20 && !document.querySelector('.pane .ptext'); i++) await wait(150); return !!document.querySelector('.pane .ptext'); })()`;
const press = (words) => ev(`(async () => { const b = [...document.querySelectorAll('.pane button')].find((x) => x.textContent === ${JSON.stringify(words)}); if (b) b.click(); await new Promise((d) => setTimeout(d, 900)); return !!b; })()`);
await test("skillopen: a skill row opens its text beside the list; on a phone it takes the screen, with Back", async () => {
  if (!existsSync(TIDY)) { mkdirSync(dirname(TIDY), { recursive: true }); writeFileSync(TIDY, "Tidy skill.\n"); }
  const key = await trKey();
  await hubAt(1440, "?seat=" + key);
  const opened = await ev(openTidy);
  const tags = await ev(`[...document.querySelectorAll('[data-section=inv-skills] .it')].map((r) => (r.querySelector('.tag') || {}).textContent || 'none')`);
  const wide = await ev(`(() => { const p = document.querySelector('.pane').getBoundingClientRect(), l = document.querySelector('#right .mcol').getBoundingClientRect();
    return { beside: p.left >= l.right - 1 && p.top < l.bottom, text: document.querySelector('.pane .ptext').innerText, tag: document.querySelector('.pane .tag').textContent,
      path: document.querySelector('.pane .ppath').textContent, href: location.search, back: getComputedStyle(document.querySelector('.pane .back')).display }; })()`);
  await picture("skill-open-1440.png");
  await hubAt(390, "?seat=" + key);
  const opened2 = await ev(openTidy);
  const phone = await ev(`(() => { const p = document.querySelector('.pane').getBoundingClientRect();
    return { full: p.width >= 340, left: getComputedStyle(document.getElementById('left')).display, list: getComputedStyle(document.querySelector('#right .mcol')).display,
      back: (document.querySelector('.pane .back') || {}).textContent, backShown: getComputedStyle(document.querySelector('.pane .back')).display !== 'none' }; })()`);
  await picture("skill-open-390.png");
  await ev(`document.querySelector('.pane .back').click()`); await sleep(900);
  const after = await ev(`({ pane: !!document.querySelector('.pane'), href: location.search, list: !!document.querySelector('#right .mcol') && getComputedStyle(document.querySelector('#right .mcol')).display !== 'none' })`);
  // A write without the page's own token is refused, and changes nothing.
  const forged = await ev(`fetch('skill', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: 'not-the-token', agent: ${key}, do: 'save', id: 'x', was: '', text: 'gone' }) }).then((r) => r.status)`);
  await backToPage();
  const good = opened && opened2 && tags.every((t) => t === "This project" || t === "Everywhere") && tags.length >= 1 && wide.beside && /1\s*Tidy skill\./.test(wide.text) && wide.tag === "This project"
    && /tidy.SKILL\.md$/.test(wide.path) && /open=\d+\.[0-9a-f]{16}/.test(wide.href) && wide.back === "none"
    && phone.full && phone.left === "none" && phone.list === "none" && /^‹ tr · Skills$/.test(phone.back) && phone.backShown
    && !after.pane && !/open=/.test(after.href) && after.list && forged === 403 && readFileSync(TIDY, "utf8") !== "gone";
  return [good, JSON.stringify({ tags, wide, phone, after, forged })];
});

// Editing goes through a change card: the exact change, when it takes effect, a backup first, and Undo.
// What is typed survives the hub's redraws and a reload of the page.
await test("skilledit: an edit is saved through a change card, with a backup and Undo; typed text survives a hub update", async () => {
  writeFileSync(TIDY, "Tidy skill.\nKeep imports sorted.\n");
  const key = await trKey();
  await hubAt(1440, "?seat=" + key);
  await ev(openTidy); await press("Edit");
  const typed = "Tidy skill.\nKeep imports sorted and grouped.\nNew line here.\n";
  await ev(`(() => { const t = document.querySelector('.pane textarea'); t.focus(); t.value = ${JSON.stringify(typed)}; t.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await sleep(7000); // two of the hub's redraws, with new state each time
  const kept = await ev(`(() => { const t = document.querySelector('.pane textarea'); return { same: !!t && t.value === ${JSON.stringify(typed)}, focus: document.activeElement === t }; })()`);
  await picture("skill-edit-1440.png");
  await ev(`location.reload()`); await sleep(3500);
  const reloaded = await ev(`(async () => { for (let i = 0; i < 20 && !document.querySelector('.pane'); i++) await new Promise((d) => setTimeout(d, 150));
    const b = [...document.querySelectorAll('.pane button')].find((x) => x.textContent === 'Go on editing'); if (b) b.click(); await new Promise((d) => setTimeout(d, 400));
    const t = document.querySelector('.pane textarea'); return { button: !!b, same: !!t && t.value === ${JSON.stringify(typed)} }; })()`);
  await press("Review the change");
  const card = await ev(`(() => { const c = document.querySelector('.pane .card'); if (!c) return null;
    return { text: c.innerText, add: [...c.querySelectorAll('.dl.add')].map((x) => x.innerText), del: [...c.querySelectorAll('.dl.del')].map((x) => x.innerText),
      buttons: [...c.querySelectorAll('button')].map((x) => x.textContent) }; })()`);
  await picture("skill-card-1440.png");
  const before = readFileSync(TIDY, "utf8");
  await press("Save it"); await sleep(600);
  const saved = readFileSync(TIDY, "utf8");
  const backups = join(STATE, "backups"), dirs = existsSync(backups) ? readdirSync(backups) : [];
  const backup = dirs.map((d) => join(backups, d, "SKILL.md")).filter((f) => existsSync(f)).map((f) => readFileSync(f, "utf8"));
  const receipt = await ev(`(document.querySelector('.pane .rcpt') || {}).innerText || ''`);
  await press("Undo"); await sleep(600);
  const undone = readFileSync(TIDY, "utf8");
  // The phone: the change card at 390 wide.
  await hubAt(390, "?seat=" + key);
  await ev(openTidy); await press("Edit");
  await ev(`(() => { const t = document.querySelector('.pane textarea'); t.value = ${JSON.stringify(typed)}; t.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await picture("skill-edit-390.png");
  await press("Review the change"); await picture("skill-card-390.png");
  await press("Back to editing"); await press("Cancel");
  await backToPage();
  const good = kept.same && reloaded.button && reloaded.same && card && card.add.some((l) => /grouped/.test(l)) && card.add.some((l) => /New line here/.test(l)) && card.del.some((l) => /Keep imports sorted\.\s*$/.test(l))
    && /next turn/.test(card.text) && /Backup first/.test(card.text) && /Undo/.test(card.text) && JSON.stringify(card.buttons) === '["Save it","Back to editing"]'
    && before === "Tidy skill.\nKeep imports sorted.\n" && saved === typed && backup.includes(before) && /Saved tidy/.test(receipt) && undone === before;
  return [good, JSON.stringify({ kept, reloaded, card, saved, backups: backup.length, receipt, undone })];
});

// A plain copy is one press with Undo; one into a folder every project uses, or one the other agent already
// reads, gets a card first.
await test("skillcopy: a plain copy is one press with Undo; Everywhere and a skill already read ask first", async () => {
  writeFileSync(TIDY, "Tidy skill.\n");
  const codexCopy = join(ROOT, "w2", ".agents", "skills", "tidy", "SKILL.md");
  const codexHome = join(ROOT, "not-a-real-codex-home", "skills", "tidy", "SKILL.md");
  const key = await trKey();
  await hubAt(1440, "?seat=" + key);
  await ev(openTidy); await press("Copy to…"); await sleep(600);
  const rows = await ev(`[...document.querySelectorAll('.pane .tgt')].map((r) => ({ kind: r.dataset.kind, buttons: [...r.querySelectorAll('button')].map((b) => b.textContent), tag: (r.querySelector('.tag') || {}).textContent }))`);
  await picture("skill-copy-1440.png");
  const pressIn = (kind, words) => ev(`(async () => { const r = document.querySelector('.pane .tgt[data-kind=' + JSON.stringify(${JSON.stringify(kind)}) + ']'); const b = r && [...r.querySelectorAll('button')].find((x) => x.textContent === ${JSON.stringify(words)}); if (b) b.click(); await new Promise((d) => setTimeout(d, 900)); return !!b; })()`);
  await pressIn("Codex", "Copy");
  const plain = { card: await ev(`!!document.querySelector('.pane .card')`), file: existsSync(codexCopy) && readFileSync(codexCopy, "utf8"), receipt: await ev(`(document.querySelector('.pane .rcpt') || {}).innerText || ''`) };
  await picture("skill-copied-1440.png");
  await press("Undo"); await sleep(400);
  plain.undone = !existsSync(codexCopy);
  await press("Copy to…"); await sleep(600);
  await pressIn("Codex", "Everywhere…");
  const ev1 = await ev(`(() => { const c = document.querySelector('.pane .card'); return c ? { text: c.innerText, buttons: [...c.querySelectorAll('button')].map((x) => x.textContent) } : null; })()`);
  const notYet = !existsSync(codexHome);
  await picture("skill-copy-card-1440.png");
  await press("Copy it"); await sleep(400);
  const home = existsSync(codexHome);
  await press("Undo"); await sleep(400);
  const homeGone = !existsSync(codexHome);
  await press("Copy to…"); await sleep(600);
  await pressIn("Grok Build", "Copy…");
  const twin = await ev(`(() => { const c = document.querySelector('.pane .card'); return c ? { text: c.innerText, buttons: [...c.querySelectorAll('button')].map((x) => x.textContent) } : null; })()`);
  await press("Leave it as it is");
  const grokNone = !existsSync(join(ROOT, "w2", ".grok", "skills", "tidy"));
  await hubAt(390, "?seat=" + key);
  await ev(openTidy); await press("Copy to…"); await sleep(600); await picture("skill-copy-390.png");
  await press("Done");
  await backToPage();
  const codexRow = rows.find((r) => r.kind === "Codex") || {};
  const good = codexRow.buttons && codexRow.buttons[0] === "Copy" && codexRow.tag === "This project"
    && !plain.card && plain.file === "Tidy skill.\n" && /Copied tidy to Codex/.test(plain.receipt) && plain.undone
    && ev1 && /every project uses/.test(ev1.text) && JSON.stringify(ev1.buttons) === '["Copy it","Cancel"]' && notYet && home && homeGone
    && twin && /already reads this skill from Claude Code's folder/.test(twin.text) && JSON.stringify(twin.buttons) === '["Leave it as it is","Copy as tidy-grok"]' && grokNone;
  return [good, JSON.stringify({ rows, plain, ev1, notYet, home, homeGone, twin, grokNone })];
});


const view = async (w) => { await send("Emulation.setDeviceMetricsOverride", { width: w, height: 900, deviceScaleFactor: 1, mobile: w < 768 }); await sleep(700); };
// Home is waited for before its tile is pressed, and the project after: on a busy machine either is drawn later than a fixed wait.
const openProj = async (key) => { await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; }
  document.getElementById('brand').click(); const st = document.getElementById('start'), k = ${JSON.stringify(key)};
  for (let i = 0; i < 100 && (st.hidden || ![...st.querySelectorAll('.ptile')].some((x) => x.dataset.key === k)); i++) await wait(100);
  window.__homeTo = k; window.__leaveHome(); window.__homeTo = null;
  for (let i = 0; i < 100 && !st.hidden; i++) await wait(100); })()`); await sleep(900); };
const keyOf = (dir) => keyFor(join(ROOT, dir));

// A crew hand-off card with its longest button: no card scrolls sideways, at any width; buttons stack down.
await test("cards: no Board card scrolls sideways at any width, and its buttons stack downward", async () => {
  execFileSync(PROGRAM, ["handoff", "--to", "ask", "--from", "a", "--text", "cards check: one project's two agents"], { env: { ...process.env, LILLIGNODE_STATE_DIR: STATE }, stdio: "ignore" });
  await sleep(2500); await openProj(W1KEY);
  const out = [];
  for (const w of [1400, 1024, 768, 640, 375]) {
    await view(w);
    out.push(await ev(`(() => { document.body.classList.add('view-board'); document.body.classList.remove('view-agent');
      const cards = [...document.querySelectorAll('#board .card')].filter((c) => c.getClientRects().length);
      const bad = [];
      for (const c of cards) {
        const r = c.getBoundingClientRect();
        if (c.scrollWidth > c.clientWidth + 1) bad.push('scrolls:' + c.scrollWidth + '>' + c.clientWidth);
        for (const b of c.querySelectorAll('button')) { const q = b.getBoundingClientRect(); if (!q.width) continue; if (q.right > r.right + 1 || q.left < r.left - 1 || b.scrollWidth > b.clientWidth + 1) bad.push(b.textContent.slice(0, 24)); }
      }
      document.body.classList.remove('view-board');
      return { w: ${w}, cards: cards.length, bad }; })()`));
  }
  await view(1400);
  return [out.every((o) => o.cards && !o.bad.length), JSON.stringify(out)];
});

// The agent header from 640 wide up: nothing in it breaks inside a word or runs past its end.
await test("head: from 640 wide up, the agent header never breaks a word and fits", async () => {
  await openProj(keyOf("w3")); const at = await rowAt("claude-2"); if (at) await mouse(at.x, at.y); await sleep(600);
  const out = [];
  for (const w of [640, 768, 960, 1280]) {
    await view(w);
    out.push(await ev(`(() => { document.body.classList.add('view-agent'); const hd = document.getElementById('chead'); const r = hd.getBoundingClientRect(); const bad = [];
      for (const el of hd.querySelectorAll('span, button')) { if (!el.getClientRects().length || el.children.length && el.tagName === 'SPAN' && !el.textContent) continue; const q = el.getBoundingClientRect(); if (q.width && (q.right > r.right + 1)) bad.push('past:' + el.textContent.slice(0, 20)); const tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT); let lines = false; for (let n = tw.nextNode(); n; n = tw.nextNode()) { const rg = document.createRange(); rg.selectNodeContents(n); if (new Set([...rg.getClientRects()].filter((x) => x.width).map((x) => Math.round(x.top))).size > 1) lines = true; } if (lines && el.textContent.trim()) bad.push('broken:' + el.textContent.slice(0, 20)); }
      if (hd.scrollWidth > hd.clientWidth + 1) bad.push('scrolls');
      document.body.classList.remove('view-agent'); return { w: ${w}, bad }; })()`));
  }
  await view(1400);
  return [out.every((o) => !o.bad.length), JSON.stringify(out)];
});

// Esc typed in an agent's pane goes to the agent; a click outside the pane leaves it.
await test("esc: in an agent's pane Esc goes to the agent, and a click outside leaves the pane", async () => {
  await openProj(keyOf("w2")); const at = await rowAt("b"); await mouse(at.x, at.y); await sleep(600);
  await ev(`(() => { window.__keys = []; window.__realFetch = window.__realFetch || window.fetch; window.fetch = (u, o) => { if (u === 'send' && o && o.body) { const b = JSON.parse(o.body); if (b.keys) window.__keys.push(b.keys); } return window.__realFetch(u, o); }; })()`);
  const t = await ev(`(() => { const r = document.getElementById('term').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
  await mouse(t.x, t.y); await sleep(300);
  await key("Escape", "Escape", 27); await sleep(400);
  const typing = (await paneFocus()).on;
  await leavePane();
  const left = !(await paneFocus()).on;
  const r = await ev(`(() => { const out = { keys: window.__keys }; window.fetch = window.__realFetch; return out; })()`);
  return [typing && (r.keys || []).some((k) => k.includes("")) && left, JSON.stringify({ typing, left, ...r })];
});

// A result asked for on this page arrives loud even when it waits on nobody; Open it shows the record
// and folds it: off the Board, a plain row in Done (no "new").
await test("done: a result asked for here arrives loud, and Open it folds it into a plain row in Done", async () => {
  // tr was asked something on this page (as if typed to it): its finished records are results.
  await ev(`(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); const tr = s.state.agents.find((a) => a.name === 'tr'); sessionStorage.setItem('lillignode.asked', JSON.stringify([String(tr.key)])); })()`);
  await send("Page.reload"); await sleep(4000); await ev(LEAVE);
  await ev(`(() => { const h = document.getElementById('help'); if (h && !h.hidden) for (const b of h.querySelectorAll('button')) if (/Got it|Use it/.test(b.textContent)) b.click(); })()`); await sleep(300);
  const not = await fromTr([{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } },
    { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "raise_card", arguments: { kind: "result", title: "Asked result", words: "Done.", finished: { asked: "sum the coupons", checked: "4 of 4 checks pass", waits: false } } } }]);
  if (not) return [false, not];
  await openProj(keyOf("w2"));
  await ev(`document.body.classList.add('view-board'); document.body.classList.remove('view-agent')`);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {};
    let card = null; for (let i = 0; i < 20 && !card; i++) { card = [...document.querySelectorAll('#board .card.loud')].find((c) => /Asked result/.test(c.textContent)); if (!card) await wait(300); }
    if (!card) return { none: true, board: document.getElementById('board').innerText.slice(0, 300) };
    out.id = card.dataset.id; out.proof = (card.querySelector('.proof') || {}).textContent || null;
    const o = [...card.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Open it'); out.button = !!o; if (!o) return out;
    o.click(); await wait(600);
    const rv = document.getElementById('review'); out.record = !rv.hidden && /sum the coupons/.test(rv.textContent); rv.hidden = true;
    out.onBoard = [...document.querySelectorAll('#board [data-id]')].some((x) => x.dataset.id === out.id);
    const tab = [...document.querySelectorAll('#board .rtabs button')].find((b) => /^Done/.test(b.textContent)); if (tab) tab.click(); await wait(400);
    const row = [...document.querySelectorAll('#board .work.done .rec-line')].find((x) => /Asked result/.test(x.textContent));
    out.inDone = !!row; out.pill = row ? !!row.querySelector('.newp') : null;
    const bt = [...document.querySelectorAll('#board .rtabs button')].find((b) => /^Board/.test(b.textContent)); if (bt) bt.click();
    return out; })()`);
  return [r.button && r.record && /4 of 4 checks pass/.test(r.proof || "") && r.onBoard === false && r.inDone && r.pill === false, JSON.stringify(r)];
});


// The stand-in cannot be signed out, billed per use, or say a model's name: the page is told so
// here, by a patch in the page itself (a state's agents' fields, and the teams answer's), kept in
// sessionStorage so it holds across a reload.
const PATCH = `(() => { const P = () => JSON.parse(sessionStorage.getItem('patch') || '{}');
  // A hub turned off, a settings problem, and tokens per agent (named, given their key here), on both paths.
  // Finished-work records, made_at relative to the state's own time, in place of the run's own (check mk).
  window.__more = (d, p) => { if ('settings_problem' in p) d.settings_problem = p.settings_problem; if (p.hub === null) d.hub = null;
    if (p.handoffs && d.handoffs) d.handoffs.cards = p.handoffs.cards.map((c) => Object.assign({}, c, { made_at: d.taken_at + c.made_at }));
    else if (p.hub && p.hub.projects && d.hub) d.hub.projects = p.hub.projects.map((x) => Object.assign({}, x, { agents: x.agents.map((a) => Object.assign({}, a, { agent: typeof a.agent === 'string' ? (d.agents.find((y) => y.name === a.agent) || {}).key : a.agent })) })); };
  const RealES = window.EventSource;
  window.EventSource = function (u) { const es = new RealES(u); const add = es.addEventListener.bind(es);
    es.addEventListener = (type, fn) => add(type, type !== 'state' ? fn : (e) => { const d = JSON.parse(e.data); const p = P().agents || {}; if (d.state) for (const a of d.state.agents || []) Object.assign(a, p[a.name] || {}); { const hp = P().hub, hs = d.state && d.state.hub; if (hp && hs) { const at = (v) => (typeof v === 'number' && Math.abs(v) < 1e11 ? d.state.taken_at + v : v); hs.plans = (hp.plans || []).map((x) => Object.assign({}, x, { as_of: at(x.as_of), windows: (x.windows || []).map((w) => Object.assign({}, w, { resets_at: at(w.resets_at) })) })); } } if (d.state) window.__more(d.state, P()); const give = () => fn({ data: JSON.stringify(d) }); if (P().late) setTimeout(give, P().late); else give(); });
    return es; };
  const rf = window.fetch.bind(window);
  window.fetch = (u, o) => rf(u, o).then((r) => { const path = String(u).split('?')[0];
    if (path === 'state' && r.ok && P().late) return new Promise((d) => setTimeout(d, P().late, r));
    if (path === 'state' && r.ok) return r.clone().json().then((g) => { const p = P(), d = g.state; if (d) { for (const a of d.agents || []) Object.assign(a, (p.agents || {})[a.name] || {});
      if (p.table) d.kinds = [...p.table, ...(d.kinds || [])];
      if (p.hub && d.hub) { const at = (v) => (typeof v === 'number' && Math.abs(v) < 1e11 ? d.taken_at + v : v);
        const plans = (p.hub.plans || []).map((x) => Object.assign({}, x, { as_of: at(x.as_of), windows: (x.windows || []).map((w) => Object.assign({}, w, { resets_at: at(w.resets_at) })) }));
        const key = (n) => (typeof n === 'number' ? n : (d.agents.find((a) => a.name === n) || {}).key);
        Object.assign(d.hub, { plans, cost_on: p.hub.cost_on ?? d.hub.cost_on, projects: p.hub.projects || d.hub.projects,
          inventories: p.hub.inventories ? p.hub.inventories.map((i) => ({ agent: key(i.agent), sections: i.sections })) : d.hub.inventories }); } } if (d) window.__more(d, p);
      return new Response(JSON.stringify(g), { status: 200, headers: { 'Content-Type': 'application/json' } }); });
    if (path !== 'teams' || !r.ok) return r; return r.clone().json().then((t) => { const p = P(); for (const k of t.agents || []) Object.assign(k, (p.kinds || {})[k.name] || {}); if (p.projects && t.projects) Object.assign(t.projects, p.projects); if (p.no_start) delete t.starting; return new Response(JSON.stringify(t), { status: 200, headers: { 'Content-Type': 'application/json' } }); }); });
})()`;
const patched = async (patch) => {
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(patch))})`);
  await send("Page.reload"); await sleep(4500); await ev(LEAVE);
  await ev(`(() => { const h = document.getElementById('help'); if (h && !h.hidden) for (const b of h.querySelectorAll('button')) if (/Got it|Use it/.test(b.textContent)) b.click(); })()`); await sleep(300);
};
await send("Page.addScriptToEvaluateOnNewDocument", { source: PATCH });
// Finished work, drawn: the loud card directly under the questions, never above; "1 new" in
// the header; no sideways scroll at 320, 520 and 1400; no orange or teal on the card or the count. The
// record arrives before a reload and is still new after it (the mark is kept until seen).
const LOUD_HUES = `(() => { const bad = [];
  const hue = (v) => /227, 154, 85/.test(v) ? "orange" : /79, 179, 165/.test(v) ? "teal" : null;
  for (const e of document.querySelectorAll("#board .card.loud, #board .card.loud *, #fresh, #fresh *")) {
    const cs = getComputedStyle(e), svgish = e instanceof SVGElement;
    for (const v of svgish ? [cs.fill, cs.stroke] : [cs.color, cs.backgroundColor, cs.boxShadow, cs.borderTopColor, cs.outlineColor]) { const k = hue(v); if (k && !(k === "teal" && e === document.activeElement)) bad.push(k + " on " + e.tagName.toLowerCase() + "." + String(e.className && e.className.baseVal != null ? e.className.baseVal : e.className)); } }
  return [...new Set(bad)].join(", "); })()`;
const QUESTION = { needs_you: true, state: "needs-you", question: { certain: true, about: "its-screen", text: "Allow command?", context: ["npx vitest run coupon.test.ts"], choices: [{ key: "1", typed: "", label: "Yes", marked: true }, { key: "2", typed: "", label: "No", marked: false }], check: "x" } };
const rec = (title, more) => [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } },
  { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "raise_card", arguments: { kind: "result", title, words: "Ready.", finished: Object.assign({ asked: "fix the cart", checked: "21 of 21 checks pass", waits: true }, more || {}) } } }];
const boardOf = async (w) => {
  await send("Emulation.setDeviceMetricsOverride", { width: w, height: 860, deviceScaleFactor: 1, mobile: w < 768 });
  await ev(`(() => { document.getElementById('review').hidden = true; document.body.classList.add('view-board'); document.body.classList.remove('view-agent'); const t = [...document.querySelectorAll('#board .rtabs button')].find((b) => /^Board/.test(b.textContent)); if (t) t.click(); })()`); await sleep(500);
};
const LOUD_AT = (title) => `(() => { const board = document.getElementById('board'); const kids = [...board.querySelectorAll('.card')];
  const loud = kids.find((c) => c.classList.contains('loud') && c.textContent.includes(${JSON.stringify(title)}));
  const fresh = document.getElementById('fresh');
  if (!loud) return { loud: false, board: board.innerText.slice(0, 200) };
  const q = kids.filter((c) => c.querySelector('.sg[title="Needs you"]') && !c.classList.contains('loud'));
  const r = loud.getBoundingClientRect(), t = loud.querySelector('.lt');
  return { loud: true, under: q.length > 0 && q.every((c) => kids.indexOf(c) < kids.indexOf(loud)), questions: q.length,
    fresh: fresh && !fresh.hidden ? fresh.textContent.replace(/\\s+/g, '') : null, sw: document.documentElement.scrollWidth, iw: innerWidth,
    inside: r.left >= 0 && r.right <= innerWidth, title: t ? getComputedStyle(t).fontSize + " " + getComputedStyle(t).fontWeight : null,
    acts: [...loud.querySelectorAll('.acts button')].map((b) => b.textContent + (b.classList.contains('pri') ? '*' : '')).join() }; })()`;
for (const w of [1400, 520, 320]) {
  await test("loud" + w + ": a result arrives loud under the questions at " + w + " wide, with 1 new, no sideways scroll, no orange", async () => {
    if (w === 1400) { const not = await fromTr(rec("Cart rule")); if (not) return [false, not]; await sleep(800); }
    await patched({ agents: { b: QUESTION } });
    await openProj(keyOf("w2")); await boardOf(w);
    const r = await ev(LOUD_AT("Cart rule"));
    const hues = await ev(LOUD_HUES);
    await picture("loud-" + w + ".png", { captureBeyondViewport: true });
    await ev(`sessionStorage.removeItem('patch')`);
    return [r.loud && r.under && r.fresh === "1new" && r.sw <= r.iw && r.inside && r.title === "17px 700" && r.acts === "Open it*" && !hues, JSON.stringify(r) + (hues ? " hues: " + hues : "")];
  });
}
// A question whose options each have a line saying what they do: on its card each option shows its name
// and, under it, that line, as two parts and never run together, at 1400 and 320 wide.
for (const w of [1400, 320]) {
  await test("qparts" + w + ": an option's name and its description are two parts, the description under the name, at " + w + " wide", async () => {
    const choices = [{ key: "1", label: "report.md", detail: "Write the 40-line hash map explanation to report.md", marked: false }, { key: "2", label: "Chat only", detail: "Answer here and write no file", marked: false }, { key: "3", label: "Type something.", detail: null, marked: false }];
    await patched({ agents: { b: { needs_you: true, state: "needs-you", question: { certain: true, text: "Where should the explanation go?", context: [], choices, check: "x" } } } });
    await openProj(keyOf("w2")); await boardOf(w);
    const r = await ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => x.textContent.includes('Where should the explanation go?')); if (!c) return null;
      return [...c.querySelectorAll('.opts button')].filter((b) => !/^Open/.test(b.textContent)).map((b) => { const on = b.querySelector('.on'), od = b.querySelector('.od');
        return { name: on ? on.textContent : b.textContent, said: od ? od.textContent : null, under: !!(on && od) && od.getBoundingClientRect().top >= on.getBoundingClientRect().bottom - 1 }; }); })()`);
    await picture("qparts-" + w + ".png");
    await ev(`sessionStorage.removeItem('patch')`);
    const good = r && r.length === 3 && r[0].name === "report.md" && r[0].said === choices[0].detail && r[0].under && r[1].under && r[2].said === null && r[2].name === "Type something.";
    return [good, JSON.stringify(r)];
  });
}
// It folds once seen: ten seconds on screen with the window focused, not before; it still waits, so it
// is then a row on the Board with its Needs-you sign, and the header's "new" goes.
await test("fold: the loud card folds after ten seconds on screen with the window focused, not before", async () => {
  await send("Page.reload"); await sleep(4000); await ev(LEAVE);
  await openProj(keyOf("w2")); await boardOf(1400);
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  const at = () => ev(`(() => { const loud = [...document.querySelectorAll('#board .card.loud')].some((c) => /Cart rule/.test(c.textContent)); const row = [...document.querySelectorAll('#board .rec-line')].find((x) => /Cart rule/.test(x.textContent)); return { loud, row: row ? !!row.querySelector('.sg[title="Needs you"]') : null, fresh: !document.getElementById('fresh').hidden }; })()`);
  const start = await at(); await sleep(5000); const five = await at(); await sleep(7500); const after = await at();
  await send("Emulation.setFocusEmulationEnabled", { enabled: false });
  return [start.loud && start.fresh && five.loud && !after.loud && after.row === true && !after.fresh, JSON.stringify({ start, five, after })];
});
// The Board's motions, watched in the page while one plays (on `el`, or on each of a list, the first
// sampled for its look): what it animates, for how long and on what curve, the colours and shadow it
// shows, how far it moves, and whether anything else (in `scope`, else the whole page) moves or starts to
// move meanwhile. `during(el)` runs once, on its first frame, to act while it plays.
const WATCH_MOTION = `window.__watchMotion = async (el, ms, during, scope) => {
  const frame = () => new Promise((d) => requestAnimationFrame(() => d()));
  const els = [].concat(el); el = els[0];
  const mine = (e) => els.some((x) => x.contains(e));
  // Not the motion: every element drawn, but the agents' own screens and the signs that turn.
  const list = [...(scope || document.body).querySelectorAll('*')].filter((e) => !mine(e) && !e.closest('#term, .sg.work, .sg.start, .gnomes') && e.getClientRects().length);
  const where = () => list.filter((e) => document.contains(e)).map((e) => { const r = e.getBoundingClientRect(); return [e, [r.x, r.y, r.width, r.height]]; });
  // What was already playing is noted now, before the browser draws: a motion that starts on the next
  // frame (a card moved in the page playing its own again) counts as started.
  const before = new Set(document.getAnimations());
  // One frame first: the rest of the page that this card's arrival changes (the header's count) is drawn.
  await frame();
  const first = new Map(where());
  // A move is half a pixel or more. Rounded places are not compared: a width of 139.5 rounds either way from one frame to the next.
  const near = (a, b) => !!a && a.every((v, i) => Math.abs(v - b[i]) < 0.5), whole = (a) => a && a.map(Math.round).join();
  // The words and the unrounded width of each, for the line a move prints.
  const exact = (e) => JSON.stringify(e.textContent.slice(0, 24)) + ' ' + e.getBoundingClientRect().width.toFixed(2), first0 = new Map(list.map((e) => [e, exact(e)]));
  // Anything added to or taken off the page outside the motion meanwhile: a move after it is that change's, not the motion's.
  const outside = new Set(), ob = new MutationObserver((recs) => { for (const r of recs) if (r.type === 'childList' && !mine(r.target) && !r.target.closest('#term') && [...r.addedNodes, ...r.removedNodes].some((n) => n.nodeType === 1)) outside.add(r.target.tagName.toLowerCase() + (r.target.id ? '#' + r.target.id : '.' + r.target.className)); });
  ob.observe(scope || document.body, { childList: true, subtree: true });
  const out = { names: {}, colours: new Set(), shadow: new Set(), lowest: 0, started: new Set(), moved: new Set(), others: list.length, flow: new Set(), flowBad: new Set() };
  // The page's own continuity (a row or card going from where it was to where it goes, a part shown or
  // gone) is not another motion, but it is held to the same rules: only opacity and a transform of its
  // own, and only for one of the named lengths.
  const root = getComputedStyle(document.documentElement);
  // What the change slid from where it was to where it goes: its move is that continuity's, checked below.
  const sliding = [];
  const lengths = ['--d-quick', '--d-leave', '--d-swap', '--d-enter', '--d-move', '--m-swap'].map((n) => parseFloat(root.getPropertyValue(n)));
  const box = () => { const r = el.getBoundingClientRect(); return [r.width, r.height].map(Math.round).join(); };
  // What inside it changed size, if it did: the reason anything after it moved.
  const parts = () => new Map([...el.querySelectorAll('*')].map((e) => { const r = e.getBoundingClientRect(); return [e, Math.round(r.width) + 'x' + Math.round(r.height)]; }));
  const parts0 = parts(); out.size = [box()];
  const look = () => { if (!el.getClientRects().length) return; out.size.push(box()); if (out.size[0] !== box()) out.inside = [...parts()].filter(([e, v]) => parts0.get(e) !== v).map(([e, v]) => e.tagName.toLowerCase() + '.' + e.className + ' ' + (parts0.get(e) || 'new') + ' to ' + v).slice(0, 6); for (const [e, r] of where()) if (!near(first.get(e), r) && !sliding.some((f) => f.contains(e))) out.moved.add(e.tagName.toLowerCase() + '.' + e.className + ' ' + whole(first.get(e)) + ' to ' + whole(r) + ' at ' + Math.round(performance.now() - t0) + ' (' + first0.get(e) + ' to ' + exact(e) + ')'); };
  const t0 = performance.now(); let looked = false;
  for (let n = 0; performance.now() - t0 < ms; n++) {
    for (const a of document.getAnimations()) {
      const t = a.effect && a.effect.target; if (!t) continue;
      if (a.id === 'flow-move' && !sliding.includes(t)) sliding.push(t); // begun with the change, maybe a frame before the watch
      if (mine(t)) { const k = a.effect.getKeyframes(); out.names[a.animationName || a.transitionProperty] = { ms: Number(a.effect.getTiming().duration), easing: (k[0] && k[0].easing) || a.effect.getTiming().easing,
        props: [...new Set(k.flatMap((f) => Object.keys(f)).filter((x) => !['offset', 'computedOffset', 'easing', 'composite'].includes(x)))] }; }
      else if (!before.has(a) && /^flow-/.test(a.id || '')) { const k = a.effect.getKeyframes(), d = Number(a.effect.getTiming().duration);
        const props = [...new Set(k.flatMap((f) => Object.keys(f)).filter((x) => !['offset', 'computedOffset', 'easing', 'composite'].includes(x)))];
        out.flow.add(a.id + ' on ' + t.tagName.toLowerCase() + '.' + t.className);
        if (!lengths.includes(d)) out.flowBad.add(a.id + ' is ' + d + ' ms, not a named length');
        if (props.some((x) => !/^(opacity|transform)$/.test(x))) out.flowBad.add(a.id + ' animates ' + props.join(', ')); }
      else if (!before.has(a) && a.effect.getTiming().iterations !== Infinity) { let at = ''; for (let e = t; e && e !== document.body; e = e.parentElement) at = e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + (e.getAttribute('class') ? '.' + e.getAttribute('class') : '') + (at ? ' > ' + at : '');
        out.started.add((a.animationName || a.transitionProperty) + ' on ' + (document.contains(t) ? at : 'a part taken off the page: ' + at)); }
    }
    const cs = getComputedStyle(el);
    out.colours.add(cs.backgroundColor); out.colours.add(cs.borderTopColor); out.shadow.add(cs.boxShadow + ' ' + cs.filter);
    if (cs.transform !== 'none') out.lowest = Math.min(out.lowest, new DOMMatrixReadOnly(cs.transform).m42);
    if (n === 0 && during) out.during = await during(el);
    if (!looked && performance.now() - t0 > ms / 3) { looked = true; look(); }
    await frame();
  }
  look(); ob.disconnect();
  out.pageChanged = [...outside].slice(0, 4);
  return { ...out, colours: [...out.colours], shadow: [...out.shadow], started: [...out.started], moved: [...out.moved].slice(0, 8), flow: [...out.flow].slice(0, 8), flowBad: [...out.flowBad] };
}`;
// The named lengths and the curve, as the page's style sheet holds them.
const TOKENS = () => ev(`(() => { const cs = getComputedStyle(document.documentElement); const out = {};
  for (const n of ['--m-curve', '--m-land', '--m-settle', '--m-tick', '--m-swap']) out[n] = cs.getPropertyValue(n).trim(); return out; })()`);
// Still Lillignode: only the cream at an opacity (or nothing), no shadow or filter that comes and goes, a
// curve that never overshoots, never moved past its place, and each motion as long as its named length.
// Nothing else moves: it animates only what cannot move another box, and, where the rest of the page held
// still meanwhile, nothing else on it moved.
const OWN_LOOK = (m, want, tokens) => {
  const bad = [];
  const ms = (v) => parseFloat(v);
  for (const [name, token] of Object.entries(want)) {
    const got = m.names[name];
    if (!got) { bad.push(name + " did not play"); continue; }
    if (got.ms !== ms(tokens[token])) bad.push(name + " is " + got.ms + " ms, not " + token);
    const y = (got.easing.match(/^cubic-bezier\(([^)]+)\)$/) || [0, ""])[1].split(",").map(Number);
    if (y.length !== 4 || [y[1], y[3]].some((v) => v < 0 || v > 1)) bad.push(name + " has a curve that overshoots: " + got.easing);
    // Only what cannot move another box: opacity, a transform of its own, colours, a line's dash.
    const moves = (got.props || []).filter((x) => !/^(opacity|transform|backgroundColor|border\w*Color|color|strokeDashoffset)$/.test(x));
    if (moves.length) bad.push(name + " animates " + moves.join(", "));
  }
  for (const n of Object.keys(m.names)) if (!(n in want)) bad.push("also played: " + n);
  if (m.inside) bad.push("it changed size inside: " + m.inside.join(", "));
  for (const c of m.colours) if (!/^rgba?\(236, 236, 238(, [\d.]+)?\)$/.test(c) && c !== "rgba(0, 0, 0, 0)" && !(m.ownColours || []).includes(c)) bad.push("colour " + c);
  if (m.shadow.length > 1) bad.push("shadow or filter changed: " + m.shadow.join(" / "));
  if (m.lowest < 0) bad.push("moved " + m.lowest + " px past its place");
  if (m.started.length) bad.push("started elsewhere: " + m.started.join(", "));
  for (const f of m.flowBad || []) bad.push("continuity: " + f);
  // Moves are the motion's only while nothing else on the page was added or taken off meanwhile.
  if (m.moved.length && !m.pageChanged.length) bad.push("moved elsewhere: " + m.moved.join(", "));
  return bad;
};
// Finished work lands: it catches the eye, then settles. At desktop and phone width; nothing else moves; a
// press on it is taken while it plays; with reduced motion it does not play.
await test("land: a finished card lands and settles, moves nothing else, takes a press as it plays, and is still under reduced motion", async () => {
  // At most five cards wait for the person at once; earlier checks' finished records are accepted first to make room.
  await ev(`(async () => { const s = (await (await fetch('state', { cache: 'no-store' })).json()).state;
    for (const c of s.handoffs.cards.filter((x) => x.extra && x.extra.finished && x.state === 'waiting'))
      await fetch('handoff', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: s.handoffs.token, action: 'accept', id: c.id, check: c.check }) }); })()`);
  await ev(WATCH_MOTION);
  const tokens = await TOKENS();
  const long = parseFloat(tokens["--m-settle"]) + 150;
  await openProj(keyOf("w2"));
  // The card is watched from the moment it is first drawn, before the browser shows it.
  const land = async (title, during) => {
    await ev(`(() => { window.__landed = null; const board = document.getElementById('board');
      const ob = new MutationObserver(() => { const c = [...board.querySelectorAll('.card.loud')].find((x) => x.textContent.includes(${JSON.stringify(title)}));
        if (c) { ob.disconnect(); window.__landed = window.__watchMotion(c, ${long}, ${during || "null"}); } });
      ob.observe(board, { childList: true, subtree: true }); })()`);
    const not = await fromTr(rec(title)); if (not) return { not };
    return ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
      for (let i = 0; i < 100 && !window.__landed; i++) await wait(100);
      return window.__landed ? await window.__landed : { none: document.getElementById('board').innerText.slice(0, 200) }; })()`);
  };
  const want = { land: "--m-land", settle: "--m-settle" };
  await boardOf(1400);
  const wide = await land("Land wide");
  await boardOf(390);
  const narrow = await land("Land narrow");
  await boardOf(1400);
  // Open it, pressed where it is drawn on the motion's first frame: the record opens in that same press.
  const press = await land("Land press", `(el) => { const b = [...el.querySelectorAll('.acts button')].find((x) => x.textContent === 'Open it');
    const r = b.getBoundingClientRect(), hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    const playing = el.getAnimations().some((a) => a.playState === 'running'); (hit.closest('button') || hit).click();
    return { playing, onButton: hit.closest('button') === b, open: !document.getElementById('review').hidden }; }`);
  await ev(`document.getElementById('review').hidden = true`);
  // At most five finished records wait at once: room is made before each of the two still ones.
  const room = () => ev(`(async () => { const s = (await (await fetch('state', { cache: 'no-store' })).json()).state;
    for (const c of s.handoffs.cards.filter((x) => x.extra && x.extra.finished && x.state === 'waiting'))
      await fetch('handoff', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: s.handoffs.token, action: 'accept', id: c.id, check: c.check }) }); })()`);
  await motion("reduce");
  await room();
  const still = await land("Land still");
  // The same arrival at phone width with no motion: what moves then is not the motion's doing.
  await boardOf(390);
  await room();
  const narrowStill = await land("Land still narrow");
  await boardOf(1400);
  await motion("no-preference");
  // Played once: no card keeps a motion's class after it, so a card moved in the page later does not play it again.
  const leftOn = await ev(`[...document.querySelectorAll('#board .land, #board .arrive')].map((c) => c.className)`);
  const r = { tokens, leftOn, wide: OWN_LOOK(wide, want, tokens), narrow: OWN_LOOK(narrow, want, tokens), press: press.during, still: still.names || still, counted: [wide.others, narrow.others], changed: [wide.pageChanged, narrow.pageChanged],
    stillNarrow: { not: narrowStill.not, moved: narrowStill.moved } };
  const good = !wide.not && !narrow.not && r.wide.length === 0 && r.narrow.length === 0 && press.during && press.during.playing && press.during.onButton && press.during.open
    && still.names && Object.keys(still.names).length === 0 && wide.others > 50 && narrow.others > 20
    // At least one of the two watched with the rest of the page holding still, so "moved" was looked at.
    && (!wide.pageChanged.length || !narrow.pageChanged.length) && leftOn.length === 0;
  return [!!good, JSON.stringify(r)];
});
// Accept answers the press with a tick, once Lillignode has the answer, and the record closes as it ends.
// The button keeps its size and nothing else in the record moves; Esc is taken while it plays; with
// reduced motion there is no tick and the record closes at once. Desktop and phone width.
await test("tick: Accept draws a tick, then the record closes; nothing else moves, Esc is taken as it plays, none under reduced motion", async () => {
  await ev(`(async () => { const s = (await (await fetch('state', { cache: 'no-store' })).json()).state;
    for (const c of s.handoffs.cards.filter((x) => x.extra && x.extra.finished && x.state === 'waiting'))
      await fetch('handoff', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: s.handoffs.token, action: 'accept', id: c.id, check: c.check }) }); })()`);
  await ev(WATCH_MOTION);
  const tokens = await TOKENS();
  await openProj(keyOf("w2"));
  const accept = async (title, during) => {
    const not = await fromTr(rec(title)); if (not) return { not };
    // Its own landing over, Open it, then Accept pressed where it is drawn.
    await sleep(parseFloat(tokens["--m-settle"]) || 0);
    return ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)), frame = () => new Promise((d) => requestAnimationFrame(() => d()));
      const card = [...document.querySelectorAll('#board .card.loud')].find((x) => x.textContent.includes(${JSON.stringify(title)}));
      if (!card) return { none: document.getElementById('board').innerText.slice(0, 200) };
      [...card.querySelectorAll('.acts button')].find((b) => b.textContent === 'Open it').click(); await wait(300);
      const rv = document.getElementById('review'), sheet = rv.querySelector('.sheet');
      const ok = [...rv.querySelectorAll('.acts button')].find((b) => b.textContent === 'Accept');
      if (!ok) return { noAccept: rv.innerText.slice(0, 200) };
      const size = () => { const r = ok.getBoundingClientRect(); return [r.width, r.height].map(Math.round).join(); };
      const out = { size: size() }; const t = performance.now();
      const r = ok.getBoundingClientRect(), hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); hit.click();
      while (!ok.classList.contains('ticked') && !rv.hidden && performance.now() - t < 2000) await frame();
      out.answeredMs = Math.round(performance.now() - t); out.ticked = ok.classList.contains('ticked'); out.closedAtOnce = rv.hidden;
      if (out.ticked) { out.sizeNow = size(); out.m = await window.__watchMotion(ok, ${parseFloat(tokens["--m-tick"]) || 0} - 40, ${during || "null"}, sheet); }
      for (let i = 0; i < 60 && !rv.hidden; i++) await frame();
      out.closedMs = Math.round(performance.now() - t);
      // The record fades out as a copy of itself: the copy does not draw the tick a second time.
      await frame(); out.again = document.getAnimations().some((a) => a.animationName === 'tick' && a.effect.target.closest('.flow-gone'));
      out.onBoard = [...document.querySelectorAll('#board .card.loud')].some((x) => x.textContent.includes(${JSON.stringify(title)}));
      return out; })()`);
  };
  const want = { tick: "--m-tick" };
  const copper = ["rgb(193, 123, 62)", "rgb(17, 18, 20)"];
  const looks = (a) => (a && a.m ? OWN_LOOK({ ...a.m, ownColours: copper }, want, tokens) : ["no tick"]);
  await boardOf(1400);
  const wide = await accept("Tick wide");
  await boardOf(390);
  const narrow = await accept("Tick narrow");
  await boardOf(1400);
  const esc = await accept("Tick esc", `() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); return document.getElementById('review').hidden; }`);
  await motion("reduce");
  const still = await accept("Tick still");
  await motion("no-preference");
  const tick = parseFloat(tokens["--m-tick"]);
  const r = { tokens, wide: looks(wide), narrow: looks(narrow), esc: esc.m ? esc.m.during : null, still, w: { ...wide, m: undefined }, n: { ...narrow, m: undefined }, changed: [wide.m && wide.m.pageChanged, narrow.m && narrow.m.pageChanged] };
  const fine = (a) => a && a.ticked && !a.again && a.size === a.sizeNow && a.answeredMs < 1000 && a.closedMs >= tick && a.closedMs < tick + 600 && !a.onBoard;
  const good = r.wide.length === 0 && r.narrow.length === 0 && fine(wide) && fine(narrow) && esc.m && esc.m.during === true
    && still && !still.ticked && still.closedAtOnce && !still.onBoard && (!wide.m.pageChanged.length || !narrow.m.pageChanged.length);
  return [!!good, JSON.stringify(r)];
});
// Switching agents: the name in the pane's header fades in (the message box's "Message <agent>" changes
// at once: browsers play no motion on a placeholder); the Working arc in the header stays the same element
// and goes on turning; letters typed as it plays reach the message box; nothing else moves; with reduced
// motion it does not play. Desktop and phone width.
await test("swap: another agent's name fades in, the Working arc is kept, typing is taken as it plays", async () => {
  await ev(WATCH_MOTION);
  const tokens = await TOKENS();
  const swap = parseFloat(tokens["--m-swap"]) || 0;
  await openProj(keyOf("w3"));
  await ev(`(() => { document.getElementById('review').hidden = true; document.body.classList.remove('view-board'); })()`);
  const pick = (name) => `[...document.querySelectorAll('#side .arow')].find((b) => b.querySelector('.nm') && b.querySelector('.nm').firstChild.textContent === ${JSON.stringify(name)})`;
  // From one agent at work to the other: the click, then the watch from the next frame, while letters are typed.
  const switchTo = async (from, to, phone) => {
    await ev(`(() => { const r = ${pick(from)}; if (r) r.click(); })()`); await sleep(1200);
    if (phone) { await ev(`document.body.classList.remove('view-agent')`); await sleep(300); }
    await ev(`(() => { window.__swapped = null; window.__typedWhile = null; const msg = document.getElementById('msg'); msg.value = '';
      const arc = document.querySelector('#chead .sg.work'), turned = () => Math.max(0, ...(arc ? arc.getAnimations({ subtree: true }) : []).map((a) => Number(a.currentTime) || 0));
      const arcAt = turned(), r = ${pick(to)}; if (!r) { window.__swapped = Promise.resolve({ noRow: true }); return; }
      r.click();
      requestAnimationFrame(() => { const nm = document.querySelector('#chead .nm'), t0 = performance.now();
        msg.addEventListener('input', () => { window.__typedWhile = { ms: Math.round(performance.now() - t0), playing: nm.getAnimations().some((a) => a.playState === 'running'), value: msg.value }; }, { once: true });
        window.__swapped = window.__watchMotion(nm, ${swap + 120}, () => { msg.focus(); return true; }, document.getElementById('pane')).then((m) => ({ m, shown: nm.textContent, holder: msg.placeholder,
          arcKept: !!arc && document.querySelector('#chead .sg.work') === arc, arcGoesOn: turned() > arcAt })); }); })()`);
    // The watch gives the message box the keyboard two frames after the click: typed once it has it.
    for (let i = 0; i < 100 && !(await ev(`document.activeElement === document.getElementById('msg')`)); i++) await sleep(10);
    await send("Input.insertText", { text: "hi" });
    const got = await ev(`(async () => { for (let i = 0; i < 50 && !window.__swapped; i++) await new Promise((d) => setTimeout(d, 20)); return window.__swapped; })()`);
    const typed = await ev(`(() => { const t = window.__typedWhile; const msg = document.getElementById('msg'); msg.value = ''; msg.dispatchEvent(new Event('input', { bubbles: true })); msg.blur(); return t; })()`);
    return { ...got, typed };
  };
  const want = { swap: "--m-swap" };
  const looks = (a) => (a && a.m ? OWN_LOOK(a.m, want, tokens) : ["no switch"]);
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
  const wide = await switchTo("g", "d");
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  const narrow = await switchTo("d", "g", true);
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
  await motion("reduce");
  const still = await switchTo("g", "d");
  await motion("no-preference");
  const ok = (a, name, arc) => a && a.shown === name && a.holder === "Message " + name && a.typed && a.typed.playing && a.typed.value === "hi" && (!arc || (a.arcKept && a.arcGoesOn));
  const r = { tokens, wide: looks(wide), narrow: looks(narrow), still: still.m && still.m.names, w: { ...wide, m: undefined }, n: { ...narrow, m: undefined }, changed: [wide.m && wide.m.pageChanged, narrow.m && narrow.m.pageChanged] };
  // Both a pair at work: the arc is the one already there. (On a phone the header is drawn as the pane opens.)
  const good = r.wide.length === 0 && r.narrow.length === 0 && ok(wide, "d", true) && ok(narrow, "g", false)
    && still.m && Object.keys(still.m.names).length === 0 && still.shown === "d" && (!wide.m.pageChanged.length || !narrow.m.pageChanged.length);
  return [!!good, JSON.stringify(r)];
});
// An agent seen before shows its last screen from the click's first frame, never a blank or "Waiting" pane first.
await test("noblink: switching back to an agent shows its screen at once", async () => {
  await openProj(keyOf("w3"));
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)), term = document.getElementById('term');
    const pick = (name) => [...document.querySelectorAll('#side .arow')].find((b) => b.querySelector('.nm') && b.querySelector('.nm').firstChild.textContent === name).click();
    const settled = async () => { for (let i = 0; i < 40 && (!term.textContent.trim() || term.querySelector('.note')); i++) await wait(100); await wait(300); return term.textContent.trim().length; };
    pick('g'); await settled(); pick('d'); const d = await settled(); pick('g'); await settled();
    const least = []; pick('d'); for (let i = 0; i < 20; i++) { least.push(term.querySelector('.note') ? 0 : term.textContent.trim().length); await new Promise((n) => requestAnimationFrame(n)); }
    return { d, least: Math.min(...least) }; })()`);
  return [r.d > 0 && r.least > 0, JSON.stringify(r)];
});
// A part kept by a redraw stays where it is: when the part before it is drawn anew (the header's age,
// "now" then "2m"), the Working arc after it is not moved, so its turn is not started again.
// Nothing jumps: in a list kept across redraws, a part that goes fades out where it was, a part that
// comes fades in, and a part the change puts elsewhere slides there from where it was; a sheet over the
// page rises in and fades out; a part of the page that comes into view fades in. Each plays only opacity
// and a transform, for one of the named lengths, and a part that goes is unreachable at once. Under reduced
// motion nothing plays and a part that goes is gone at once. It waits for each motion to end, never a set time.
await test("flow: parts that come, go and move between redraws slide and fade by the tokens, and not at all under reduced motion", async () => {
  const run = () => ev(`(async () => { const { keep, flow } = window.LG_SIGNS, out = {};
    const root = getComputedStyle(document.documentElement), len = (n) => parseFloat(root.getPropertyValue(n));
    const seen = (a) => ({ id: a.id, ms: Number(a.effect.getTiming().duration), wait: Number(a.effect.getTiming().delay), props: [...new Set(a.effect.getKeyframes().flatMap((f) => Object.keys(f)).filter((x) => !['offset', 'computedOffset', 'easing', 'composite'].includes(x)))] });
    const box = document.createElement('div'); box.style.cssText = 'position:fixed;left:0;top:0;width:200px'; document.body.append(box);
    const row = (id) => { const d = document.createElement('div'); d.dataset.id = id; d.textContent = id; d.style.height = '20px'; return d; };
    box.flow = { gone: true, enter: true, move: true };
    keep(box, ['a', 'b', 'c'].map(row));
    const b = box.querySelector('[data-id="b"]');
    // b goes, c moves before a, d is new: b fades out, then c and a slide, then d comes in.
    keep(box, ['c', 'a', 'd'].map(row));
    const all = (e) => e.getAnimations().map(seen);
    out.leave = all(b); out.leaveReachable = !!box.querySelector('[data-id="b"]') || (b.isConnected && !b.inert);
    out.move = all(box.querySelector('[data-id="c"]')); out.enter = all(box.querySelector('[data-id="d"]'));
    await Promise.all(box.getAnimations({ subtree: true }).map((a) => a.finished.catch(() => {})));
    out.goneAfter = !b.isConnected; out.order = [...box.children].map((e) => e.dataset.id || '?').join('');
    box.remove();
    // A sheet over the page: the help sheet shown, then put away.
    const help = document.getElementById('help');
    help.hidden = false; await new Promise((d) => requestAnimationFrame(d));
    out.over = [...help.getAnimations(), ...help.querySelectorAll('.sheet')].flatMap((e) => (e.getAnimations ? e.getAnimations() : [e])).map(seen);
    await Promise.all(help.getAnimations({ subtree: true }).map((a) => a.finished.catch(() => {})));
    help.hidden = true; await new Promise((d) => requestAnimationFrame(d));
    const copy = [...document.body.children].find((e) => e.classList.contains('flow-gone') && e.classList.contains('help'));
    out.out = copy ? copy.getAnimations().map(seen) : [];
    out.copyReachable = !!copy && !copy.inert;
    if (copy) await Promise.all(copy.getAnimations().map((a) => a.finished.catch(() => {})));
    // Taken away as its fade ends: within a few frames of it.
    for (let i = 0; i < 10 && copy && copy.isConnected; i++) await new Promise((d) => requestAnimationFrame(d));
    out.copyGone = !copy || !copy.isConnected;
    out.lengths = ['--d-quick', '--d-leave', '--d-swap', '--d-enter', '--d-move'].map(len);
    return out; })()`);
  const fine = (list) => list.every((a) => /^flow-/.test(a.id) && a.props.every((p) => p === "opacity" || p === "transform"));
  await motion("no-preference");
  const on = await run();
  await motion("reduce");
  const off = await run();
  await motion("no-preference");
  const named = (list, len) => list.length > 0 && list.every((a) => a.ms === len);
  const [quick, leave, swap, enter, move] = on.lengths;
  const good = named(on.leave, leave) && named(on.move, move) && named(on.enter, enter) && named(on.over, enter) && named(on.out, leave)
    && fine([...on.leave, ...on.move, ...on.enter, ...on.over, ...on.out])
    // In turn, so nothing is drawn over anything else: the slide waits for the fade out, the new part for both.
    && on.leave[0].wait === 0 && on.move.every((a) => a.wait === leave) && on.enter.every((a) => a.wait === leave + move / 2) && !on.leaveReachable && !on.copyReachable && on.goneAfter && on.copyGone && on.order === "cad"
    && off.leave.length + off.move.length + off.enter.length + off.over.length + off.out.length === 0 && off.goneAfter && off.order === "cad";
  return [good, JSON.stringify({ on, off, quick, swap })];
});
// The Starting sign sits in its line, in the list and in the help sheet's legend: Home's own style, also
// named "start", is not on it (it pinned the sign to the corner of the page).
await test("startsign: the Starting sign is drawn in its line, not pinned over the page", async () => {
  const r = await ev(`(async () => { const h = document.getElementById('help'); document.getElementById('qbtn').click();
    for (let i = 0; i < 40 && !h.querySelector('.sg.start'); i++) await new Promise((d) => requestAnimationFrame(d));
    const signs = [...h.querySelectorAll('.sg.start')], out = signs.map((e) => getComputedStyle(e).position);
    h.hidden = true; return { n: signs.length, positions: out }; })()`);
  return [r.n > 0 && r.positions.every((p) => p !== "fixed"), JSON.stringify(r)];
});
await test("keepplace: a kept part is not moved when the part before it is new, so the Working arc keeps turning", async () => {
  const r = await ev(`(async () => { const keep = window.LG_SIGNS.keep, box = document.createElement('span'); document.body.append(box);
    const part = (cls, html) => { const e = document.createElement('span'); e.className = cls; e.innerHTML = html; return e; };
    const arc = () => part('sg work', '<svg viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>');
    keep(box, [part('age', 'now'), arc()]);
    const shown = box.querySelector('.sg'), turned = () => Math.max(0, ...shown.getAnimations({ subtree: true }).map((a) => Number(a.currentTime) || 0));
    await new Promise((d) => setTimeout(d, 400)); const before = turned();
    keep(box, [part('age', '2m'), arc()]);
    const after = turned(), same = box.querySelector('.sg') === shown, age = box.querySelector('.age').textContent; box.remove();
    return { same, before: Math.round(before), after: Math.round(after), age }; })()`);
  return [r.same && r.age === "2m" && r.before > 0 && r.after >= r.before, JSON.stringify(r)];
});
const headOf = async (name, dir) => { await openProj(keyOf(dir)); const at = await rowAt(name); if (at) await mouse(at.x, at.y); await sleep(900); return ev(`document.getElementById('chead').innerText`); };

// The header says the plan, or per-use billing with the warning sign, and the model by its name.
await test("plan: the agent's header says its plan, marks per-use billing with the warning sign, and names the model plainly", async () => {
  await patched({ agents: { tr: { plan: "API Usage Billing", model: "fable[1m]", model_name: "Fable 5.2" } } });
  const one = await headOf("tr", "w2");
  await patched({ agents: { tr: { plan: "Claude Max" } } });
  const two = await headOf("tr", "w2");
  const good = /⚠\s*API Usage Billing/.test(one) && /Fable 5\.2/.test(one) && !/fable\[1m\]/.test(one) && /Claude Max/.test(two) && !/⚠/.test(two);
  return [good, JSON.stringify({ one, two })];
});

// A signed-out agent's card says so, with its Sign in button; its own screen is the other way, where the
// agent's own sign-in command is typed.
await test("signin: a signed-out agent's card has Sign in, and its own screen as the way out when that did not finish", async () => {
  await patched({ kinds: { "Claude Code": { sign_in: "not signed in", signing_in: "not-finished" } } });
  await openProj(keyOf("w2"));
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = { sent: [] };
    document.body.classList.add('view-board');
    const card = [...document.querySelectorAll('#board .card')].find((c) => /tr/.test(c.textContent) && /not signed in/i.test(c.textContent));
    if (!card) { out.none = document.getElementById('board').innerText.slice(0, 300); return out; }
    out.text = card.innerText; out.buttons = [...card.querySelectorAll('button')].map((b) => b.textContent);
    const real = window.fetch; window.fetch = (u, o) => { if (u === 'send') { const b = JSON.parse(o.body); if (!b.opened) out.sent.push(b); return Promise.resolve(new Response(JSON.stringify({ outcome: 'sent', words: 'Sent.' }))); } return real(u, o); };
    // A press that starts nothing says why on the card: the stand-in says it is signed in.
    const now = () => [...document.querySelectorAll('#board .card .signin')].map((c) => c.innerText).join(' ');
    [...card.querySelectorAll('button')].find((b) => b.textContent === 'Try again').click();
    for (let i = 0; i < 40 && !/nothing was started/.test(out.refused = now()); i++) await wait(150);
    [...document.querySelectorAll('#board .card .signin button')].find((b) => b.textContent === 'Use its own screen').click(); await wait(600); window.fetch = real;
    const s = await (await fetch('state', { cache: 'no-store' })).json(); const tr = s.state.agents.find((a) => a.name === 'tr');
    out.trKey = tr.key; out.shown = (document.querySelector('#chead .nm') || {}).textContent;
    document.body.classList.remove('view-board'); return out; })()`);
  const sent = (r.sent || [])[0] || {};
  // Text and Enter-alone together is refused by Lillignode: the button sends text only.
  return [(r.buttons || []).join() === "Try again,Use its own screen" && /did not finish/.test(r.text) && /nothing was started/.test(r.refused) && sent.text === "/login" && !sent.enter && sent.agent === r.trKey && r.shown === "tr", JSON.stringify(r)];
});

// The Sign in button starts the agent's own sign-in, for real, with a stand-in as the agent: the button, the
// words for each state, Start turning on by itself, and nothing the sign-in printed anywhere.
const signInFile = (prog, what) => join(ROOT, "bin", prog + what);
const signInForm = () => ev(`(() => { const st = document.getElementById('start'), b = [...st.querySelectorAll('.f-acts button')].find((x) => /^Start/.test(x.textContent.trim())), box = st.querySelector('.nform .signin');
  return { off: b ? b.disabled : null, words: box ? box.innerText : '', buttons: box ? [...box.querySelectorAll('button')].map((x) => x.textContent) : [], form: st.innerText, said: /is signed in\\.(\\n|$)/.test(st.innerText), mark: window.__mark || 0 }; })()`);
const pressSignIn = (words) => ev(`(() => { const b = [...document.querySelectorAll('#start .nform .signin button')].find((x) => x.textContent === ${JSON.stringify(words)}); if (b) b.click(); return !!b; })()`);
const signInUntil = async (ok) => { let f; for (let i = 0; i < 80 && !ok(f = await signInForm()); i++) await sleep(250); return f; };
// The New project form with one kind of agent, which says it is not signed in; then put back as it was.
const withSignedOut = async (prog, kind, notIn, body) => {
  try {
    writeFileSync(signInFile(prog, ".sign-in"), notIn);
    const word = () => ev(`fetch('teams?again=1', { cache: 'no-store' }).then((r) => r.json()).then((t) => (t.agents.find((k) => k.name === ${JSON.stringify(kind)}) || {}).sign_in)`);
    for (let i = 0; i < 60 && (await word()) !== "not signed in"; i++) await sleep(250);
    await ev(`(() => { localStorage.setItem('lillignode.last-crew', JSON.stringify([${JSON.stringify(kind)}])); })()`);
    await patched({});
    await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)), st = document.getElementById('start'); window.__mark = 1;
      document.getElementById('brand').click(); await wait(900);
      const box = document.getElementById('start-input'); box.value = 'Tidy the notes'; box.dispatchEvent(new Event('input')); await wait(900);
      [...st.querySelectorAll('.goline button')].find((b) => b.textContent.trim() === 'More').click(); await wait(900); })()`);
    return await body();
  } finally {
    await ev(`fetch('teams').then((r) => r.json()).then((t) => fetch('signin', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: t.signing_in, agent: ${JSON.stringify(kind)}, action: 'cancel' }) })).then(() => 1).catch(() => 0)`);
    for (const what of [".sign-in", ".sign-in-goes"]) rmSync(signInFile(prog, what), { force: true });
    await ev(`(() => { localStorage.removeItem('lillignode.last-crew'); const b = [...document.querySelectorAll('#start button')].find((x) => /Projects$/.test(x.textContent.trim())); if (b) b.click(); window.__leaveHome(); })()`);
  }
};
const SIGNED_OUT = [["claude", "Claude Code", '{"loggedIn": false}'], ["codex", "Codex", "Not logged in"], ["grok", "Grok Build", "You are not authenticated."]];
await test("signhere: Sign in runs each agent's own sign-in, says it waits in the browser, and turns Start on by itself", async () => {
  const out = [];
  for (const [prog, kind, notIn] of SIGNED_OUT) out.push(await withSignedOut(prog, kind, notIn, async () => {
    const before = await signInForm(); if (prog === "codex") await picture("sign-1-before.png");
    // By keyboard, as a person without a mouse would: the button is reached, Enter presses it, and the keyboard is then on Cancel.
    const pressed = await ev(`(() => { const b = [...document.querySelectorAll('#start .nform .signin button')].find((x) => x.textContent === 'Sign in'); if (b) b.focus(); return document.activeElement === b; })()`);
    // With the character it types, as a keyboard sends it: a button is pressed by that, not by the key going down alone.
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r" });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
    const waits = await signInUntil((f) => /Waiting for you in the browser/.test(f.words));
    const keys = await ev(`document.activeElement ? document.activeElement.textContent : ''`);
    if (prog === "codex") await picture("sign-2-waiting.png");
    writeFileSync(signInFile(prog, ".sign-in-goes"), "done");
    const after = await signInUntil((f) => f.off === false && !f.words); if (prog === "codex") await picture("sign-3-signed-in.png");
    return { kind, before, pressed, waits, keys, after };
  }));
  const good = out.every((o) => o.pressed && o.before.off === true && o.before.buttons.join() === "Sign in" && /sees no password, key or code/.test(o.before.words)
    && o.waits.off === true && o.waits.buttons.join() === "Cancel,Use its own screen" && o.keys === "Cancel" && o.after.off === false && o.after.said && o.after.mark === 1);
  return [good, JSON.stringify(out.map((o) => ({ ...o, before: { ...o.before, form: 0 }, waits: { ...o.waits, form: 0 }, after: { ...o.after, form: 0 } })))];
});
await test("signout: a sign-in that is cancelled or does not finish says so, offers it again, and its own screen lets Start on", async () => {
  const r = await withSignedOut("codex", "Codex", "Not logged in", async () => {
    await pressSignIn("Sign in"); await signInUntil((f) => /Waiting/.test(f.words));
    await pressSignIn("Cancel"); const cancelled = await signInUntil((f) => /Cancelled/.test(f.words)); await picture("sign-4-cancelled.png");
    writeFileSync(signInFile("codex", ".sign-in-goes"), "fail");
    await pressSignIn("Sign in"); const failed = await signInUntil((f) => /did not finish/.test(f.words)); await picture("sign-5-did-not-finish.png");
    await pressSignIn("Use its own screen"); const own = await signInUntil((f) => f.off === false); await picture("sign-6-own-screen.png");
    return { cancelled, failed, own };
  });
  return [r.cancelled.off === true && r.cancelled.buttons[0] === "Sign in" && r.failed.off === true && r.failed.buttons.join() === "Try again,Use its own screen"
    && r.own.off === false && /asks you to sign in on its own screen/.test(r.own.form), JSON.stringify(r)];
});
await test("signsafe: an agent that is signed in is never signed in again, and what a sign-in prints is kept nowhere", async () => {
  // Signed in elsewhere since the page last looked: the press is refused, and the sign-in that works stays.
  const r = await withSignedOut("codex", "Codex", "Not logged in", async () => {
    const page = await ev(`(async () => { const t = await (await fetch('teams')).json(); const post = (token, agent, action) => fetch('signin', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token, agent, action }) }).then(async (r) => [r.status, await r.text()]);
      return { wrong: await post('nope', 'Codex', 'start'), typed: await post(t.signing_in, 'Codex', 'sign-out'), start: await post(t.signing_in, 'Codex', 'start'), twice: await post(t.signing_in, 'Codex', 'start'), cancel: await post(t.signing_in, 'Codex', 'cancel') }; })()`);
    writeFileSync(signInFile("codex", ".sign-in"), "Logged in using ChatGPT");
    const again = await ev(`(async () => { const t = await (await fetch('teams')).json(); const r = await fetch('signin', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: t.signing_in, agent: 'Codex', action: 'start' }) }); return [r.status, await r.text()]; })()`);
    return { page, again, seen: await ev(`(async () => JSON.stringify([await (await fetch('teams')).text(), await (await fetch('state')).text(), document.documentElement.outerHTML]))()`) };
  });
  // A file Lillignode holds locked cannot be read here, and may only be one of its locks.
  const found = [], locked = [];
  const look = (dir) => { for (const e of readdirSync(dir, { withFileTypes: true })) { const p = join(dir, e.name); if (e.isDirectory()) look(p); else { let words; try { words = readFileSync(p, "latin1"); } catch { locked.push(e.name); continue; } if (/STANDIN-(LINK-SECRET|CODE|ACCOUNT)/.test(words)) found.push(p); } } };
  look(STATE);
  return [r.page.wrong[0] === 403 && r.page.typed[0] === 409 && r.page.start[0] === 200 && r.page.twice[0] === 409 && r.page.cancel[0] === 200 && r.again[0] === 409 && /signed in already/.test(r.again[1])
    && !found.length && locked.every((n) => /lock/.test(n)) && !/STANDIN-(LINK-SECRET|CODE|ACCOUNT)/.test(r.seen), JSON.stringify({ page: r.page, again: r.again, found, locked })];
});
await test("signparts: the button's words follow the sign-in, an agent gone is not one signed in, and a failed look keeps them", async () => {
  await patched({ kinds: { "Claude Code": { sign_in: "not signed in", signing_in: "waiting" } } });
  await openProj(keyOf("w2"));
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const { signIn, newlyIn } = window.LG_SIGNS; const out = {};
    const real = window.fetch, host = document.createElement('div'); document.body.append(host);
    const k = { name: 'Made Up', found: true, sign_in: 'not signed in', signing_in: 'idle' }, o = { token: 't', redraw: () => 0, changed: () => 0, own: () => 0 };
    const put = (x) => { host.replaceChildren(signIn(k, x || o)); return host.innerText; };
    // A refusal is said, and gives way once the sign-in moves on.
    window.fetch = (u, q) => u === 'signin' ? Promise.resolve(new Response('Refused, made up.', { status: 409 })) : real(u, q);
    put(); host.querySelector('button').click(); await wait(50); out.refused = put(); k.signing_in = 'unsaid'; out.unsaid = put();
    window.fetch = real;
    // The keyboard stays on the button through a redraw, and its own screen is offered with signing in off.
    [...host.querySelectorAll('button')].find((b) => b.textContent === 'Use its own screen').focus(); put(); await wait(20); out.focus = document.activeElement.textContent;
    document.activeElement.blur(); out.off = put({ ...o, token: null }); k.signing_in = 'starting'; out.starting = put(); host.remove();
    const was = [k]; out.gone = newlyIn(was, [{ ...k, found: false }]).length; out.now = newlyIn(was, [{ ...k, sign_in: 'signed in with x' }]).length;
    // Lillignode does not answer once: the page keeps what it knew.
    const box = () => [...document.querySelectorAll('#board .card .signin')].map((c) => c.innerText).join(' ');
    document.body.classList.add('view-board'); await wait(300); out.before = box();
    window.fetch = (u, q) => u === 'signin' ? Promise.resolve(new Response('{}')) : String(u).startsWith('teams') ? Promise.reject(new Error('made up')) : real(u, q);
    [...document.querySelectorAll('#board .card .signin button')].find((b) => b.textContent === 'Cancel').click(); await wait(700); out.after = box();
    window.fetch = real; document.body.classList.remove('view-board'); return out; })()`);
  await patched({});
  return [/Refused, made up/.test(r.refused) && /did not say whether it worked/.test(r.unsaid) && !/Refused/.test(r.unsaid) && r.focus === "Use its own screen" && /on its own screen/.test(r.off) && /Use its own screen/.test(r.off)
    && /Starting/.test(r.starting) && /Cancel/.test(r.starting) && r.gone === 0 && r.now === 1 && /Waiting for you/.test(r.before) && r.after === r.before, JSON.stringify(r)];
});
// Signed in, and not yet asked anything: the plan's name is already known from the agent's own status,
// and is said; how much of it is used is still unknown, and still said so.
await test("planname: a signed-in agent's plan is named before its first report of use, in the hub and in Usage", async () => {
  const r = {};
  const tab = () => ev(`(() => { const t = document.querySelector('.tab[data-kind="Claude Code"]'); return t ? t.innerText.replace(/\\s+/g, ' ') : ''; })()`);
  try {
    await hubAt(1400, "?tab=" + encodeURIComponent("Claude Code")); r.before = await tab();
    writeFileSync(signInFile("claude", ".sign-in"), '{"loggedIn": true, "authMethod": "claude.ai", "email": "someone@example.com", "subscriptionType": "max"}');
    await ev(`fetch('teams?again=1', { cache: 'no-store' })`);
    for (let i = 0; i < 60 && !/max plan/.test(r.tab || ""); i++) { await sleep(500); await send("Page.reload"); await sleep(2500); r.tab = await tab(); }
    r.block = await ev(`(() => { const b = [...document.querySelectorAll('.ub')].find((x) => /Claude Code/.test(x.innerText)); return b ? b.innerText.replace(/\\s+/g, ' ') : ''; })()`);
    r.who = /someone/.test(await ev(`document.documentElement.outerHTML`));
    await picture("plan-named-hub.png");
    await backToPage();
    r.usage = await ev(`(async () => { window.__leaveHome(); const b = document.getElementById('plan'); b.click(); await new Promise((d) => setTimeout(d, 400)); const pop = document.getElementById('planpop'), t = pop ? pop.innerText.replace(/\\s+/g, ' ') : ''; b.click(); return t; })()`);
  } finally { rmSync(signInFile("claude", ".sign-in"), { force: true }); await ev(`fetch('teams?again=1', { cache: 'no-store' })`); await backToPage(); }
  return [/Plan: Unknown/.test(r.before) && /max plan, use not reported yet/.test(r.tab) && /Claude Code max/.test(r.block) && /Unknown Claude Code has not reported how much of its plan is used yet/.test(r.block) && !r.who && /max plan, use not reported yet/.test(r.usage), JSON.stringify(r)];
});
await test("signhub: in the hub a seat whose agent is not signed in has the button, and it starts that agent's sign-in", async () => {
  let r;
  try {
    writeFileSync(signInFile("claude", ".sign-in"), '{"loggedIn": false}');
    for (let i = 0; i < 60 && !(await ev(`fetch('teams?again=1').then((r) => r.json()).then((t) => t.agents[0].sign_in === 'not signed in')`)); i++) await sleep(250);
    await hubAt(1400, "?tab=" + encodeURIComponent("Claude Code"));
    const seat = () => ev(`(() => { const s = [...document.querySelectorAll('.seat')].find((x) => x.querySelector('.signin')); return s ? s.innerText : ''; })()`);
    const until = async (re) => { let t = ""; for (let i = 0; i < 60 && !re.test(t = await seat()); i++) await sleep(250); return t; };
    const before = await until(/not signed in/); await picture("sign-7-hub-before.png");
    await ev(`(() => { [...document.querySelectorAll('.seat .signin button')].find((b) => b.textContent === 'Sign in').click(); })()`);
    const waits = await until(/Waiting for you in the browser/);
    await picture("sign-8-hub-waiting.png");
    writeFileSync(signInFile("claude", ".sign-in-goes"), "done");
    let left = 1; for (let i = 0; i < 60 && (left = await ev(`document.querySelectorAll('.seat .signin').length`)); i++) await sleep(250);
    r = { before, waits, left, said: await ev(`document.getElementById('said').textContent`) };
  } finally { for (const what of [".sign-in", ".sign-in-goes"]) rmSync(signInFile("claude", what), { force: true }); await backToPage(); }
  return [/not signed in/.test(r.before) && /Waiting for you/.test(r.waits) && r.left === 0 && /Claude Code is signed in/.test(r.said), JSON.stringify(r)];
});

// Signing in elsewhere turns Start on by itself, on the page as it stands: no reload, no restart. The stand-in
// codex says what the file beside it says, as Codex's own status command would.
await test("signedin: Start is off while an agent is not signed in, and turns on by itself once it is", async () => {
  const file = join(ROOT, "bin", "codex.sign-in");
  const word = () => ev(`fetch('teams?again=1', { cache: 'no-store' }).then((r) => r.json()).then((t) => (t.agents.find((k) => k.name === 'Codex') || {}).sign_in)`);
  const form = () => ev(`(() => { const st = document.getElementById('start'), b = [...st.querySelectorAll('.f-acts button')].find((x) => /^Start/.test(x.textContent.trim()));
    return { off: b ? b.disabled : null, says: /Codex is not signed in/.test(st.innerText), itself: /turns on by itself/.test(st.innerText), name: (document.getElementById('np-name') || {}).value, mark: window.__mark || 0 }; })()`);
  const out = {};
  try {
    writeFileSync(file, "Not logged in");
    for (let i = 0; i < 60 && (out.word = await word()) !== "not signed in"; i++) await sleep(250);
    await ev(`(() => { localStorage.setItem('lillignode.last-crew', '["Codex"]'); })()`);
    await patched({});
    await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)), st = document.getElementById('start'); window.__mark = 1;
      document.getElementById('brand').click(); await wait(900);
      const box = document.getElementById('start-input'); box.value = 'Tidy the notes'; box.dispatchEvent(new Event('input')); await wait(900);
      [...st.querySelectorAll('.goline button')].find((b) => b.textContent.trim() === 'More').click(); await wait(900); })()`);
    out.before = await form();
    writeFileSync(file, "Logged in using ChatGPT");
    for (let i = 0; i < 60 && ((out.after = await form()).off || out.after.says); i++) await sleep(250);
  } finally {
    rmSync(file, { force: true });
    await ev(`(() => { localStorage.removeItem('lillignode.last-crew'); const b = [...document.querySelectorAll('#start button')].find((x) => /Projects$/.test(x.textContent.trim())); if (b) b.click(); window.__leaveHome(); })()`);
  }
  const { before: b, after: a } = out;
  return [out.word === "not signed in" && b.off === true && b.says && b.itself && a.off === false && !a.says && a.name === b.name && a.mark === 1, JSON.stringify(out)];
});

// Lines held for an agent go only with its next message: opening it types nothing; the page shows them under the message box.
await test("held: opening an agent types nothing, and its held lines show under the message box", async () => {
  await patched({ agents: { tr: { held: ["c (work) joined the crew (Claude Code)."] } } });
  await openProj(keyOf("w2"));
  await ev(`(() => { window.__posts = []; const real = window.fetch; window.__realFetch = real; window.fetch = (u, o) => { if (u === 'send') window.__posts.push(JSON.parse(o.body)); return real(u, o); }; })()`);
  const at = await rowAt("tr"); if (at) await mouse(at.x, at.y); await sleep(900);
  const r = await ev(`(() => { window.fetch = window.__realFetch; const n = document.getElementById('heldnote'); return { posts: window.__posts, shown: n && !n.hidden ? n.textContent : null }; })()`);
  await patched({});
  return [(r.posts || []).length === 0 && /next message to tr/.test(r.shown || "") && /c \(work\) joined the crew/.test(r.shown || ""), JSON.stringify(r)];
});

// A hand-off between two agents of one project, proposed through the real connector, is typed at once:
// no card to approve, a line in Crew talk. "Ask me first" brings the card back, and "Send at once" takes it away.
await test("atonce: a hand-off inside a project goes without a card to approve, until the person asks to approve each", async () => {
  await openProj(keyOf("w2"));
  const give = (id, what) => [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18" } },
    { jsonrpc: "2.0", id, method: "tools/call", params: { name: "propose_hand_off", arguments: { to: "b", do: what, report: "Say when it is done." } } }];
  const seen = (what) => ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); let out = {};
    for (let i = 0; i < 40; i++) { const s = (await (await fetch('state', { cache: 'no-store' })).json()).state;
      const c = s.handoffs.cards.find((x) => x.words.includes(${JSON.stringify(what)}));
      const t = (s.crew_talk.talks || []).find((x) => x.lines.some((l) => l.words.includes(${JSON.stringify(what)})));
      out = { state: c && c.state, line: !!t, held: !!t && t.lines.some((l) => l.words.includes(${JSON.stringify(what)}) && l.held), auto: t ? t.auto : null,
        card: [...document.querySelectorAll('#board .card')].some((x) => /^.?\s*Send this to b\?/.test(x.textContent.trim()) && x.textContent.includes(${JSON.stringify(what)})), id: c && c.id, check: c && c.check, token: s.handoffs.token };
      if (c && (c.state !== 'waiting' || out.card)) break; await wait(250); }
    return out; })()`);
  const link = (words) => ev(`(async () => { const b = [...document.querySelectorAll('#board section.talk button.lnk')].find((x) => x.textContent === ${JSON.stringify(words)}); if (!b) return false; b.click(); for (let i = 0; i < 40 && b.isConnected; i++) await new Promise((d) => setTimeout(d, 100)); return true; })()`);
  let not = await fromTr(give(1, "Count the plums in the bowl")); if (not) return [false, not];
  const first = await seen("Count the plums in the bowl");
  const asked = await link("Ask me first");
  not = await fromTr(give(2, "Count the pears in the bowl")); if (not) return [false, not];
  const second = await seen("Count the pears in the bowl");
  // The card that waited is thrown away, and the project is left as it ships.
  if (second.id) await ev(`fetch('handoff', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: ${JSON.stringify(second.token)}, action: 'dismiss', id: ${JSON.stringify(second.id)}, check: ${JSON.stringify(second.check)} }) })`);
  const back = await link("Send at once");
  const good = first.state && first.state !== "waiting" && first.line && !first.held && !first.card && asked && second.state === "waiting" && second.card && back;
  return [!!good, JSON.stringify({ first: { ...first, token: undefined, check: undefined }, asked, second: { ...second, token: undefined, check: undefined }, back })];
});
// The crew talk panel only where the project has two or more agents.
await test("crew: the crew talk panel shows only in a project of two or more agents", async () => {
  await patched({});
  const panel = async (dir) => { await openProj(keyOf(dir)); return ev(`!!document.querySelector('#board section.talk')`); };
  const alone = await panel(join("deep", "w1")), two = await panel("w1");
  return [!alone && two, JSON.stringify({ alone, two })];
});

// Model: a header button types the agent's own model command; New project and + Add offer a model for that launch.
await test("model: Model in the header sends the agent's own model command; + Add and New project offer its default and the names its program knows", async () => {
  await openProj(keyOf("w2")); let at = await rowAt("tr"); if (at) await mouse(at.x, at.y); await sleep(700);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = { sent: [], started: [] };
    const real = window.fetch;
    window.fetch = (u, o) => { if (u === 'send') { out.sent.push(JSON.parse(o.body)); return Promise.resolve(new Response(JSON.stringify({ outcome: 'sent', words: 'Sent.' }))); } if (String(u).split('?')[0].endsWith('start') && o && o.body) { out.started.push(JSON.parse(o.body)); return Promise.resolve(new Response(JSON.stringify({ outcome: 'refused', words: 'stood in' }))); } return real(u, o); };
    try {
    const m = [...document.querySelectorAll('#chead button')].find((b) => b.textContent === 'Model'); out.button = !!m; if (m) { m.click(); await wait(300); }
    const add = document.getElementById('add') || [...document.querySelectorAll('button')].find((b) => /^\\+ Add/.test(b.textContent.trim())); if (add) add.click(); await wait(800);
    const pop = document.getElementById('adder');
    if (pop) { const agentOpt = [...pop.querySelectorAll('.seg button')].find((b) => b.textContent === 'Claude Code'); if (agentOpt) { agentOpt.click(); await wait(200); }
      const sel = document.getElementById('adder').querySelector('select'); out.addModels = sel ? [...sel.options].map((o) => o.textContent) : null;
      if (sel) { sel.value = 'opus'; sel.dispatchEvent(new Event('change')); await wait(100); const go = [...document.getElementById('adder').querySelectorAll('button')].find((b) => /^Add /.test(b.textContent)); if (go) { go.disabled = false; go.click(); await wait(500); } }
      const c = [...(document.getElementById('adder') || document).querySelectorAll('button')].find((b) => b.textContent === 'Cancel'); if (c && document.getElementById('adder')) c.click(); }
    } catch (e) { out.error = String(e); } finally { window.fetch = real; }
    return out; })()`);
  const s = await ev(`(async () => { const s = await (await fetch('state', { cache: 'no-store' })).json(); return s.state.agents.find((a) => a.name === 'tr').key; })()`);
  const typed = (r.sent || [])[0] || {};
  const member = (((r.started || [])[0] || {}).members || [])[0] || {};
  const models = JSON.stringify(r.addModels);
  const good = r.button && typed.text === "/model" && typed.agent === s && models === JSON.stringify(["its default", "fable", "opus", "sonnet", "haiku"]) && member.model === "opus";
  return [good, JSON.stringify(r)];
});

// Where new projects go, set on the page, sets that and nothing else; Home asks it while it is not set.
await test("projhome: while where projects go is not set, Home asks it; setting it on the page sets it and starts nothing", async () => {
  await patched({ projects: { chosen: false } });
  // Home is waited for, not given a second: on a busy machine it is drawn later than that.
  for (let i = 0; i < 40 && !(await ev(`!!document.getElementById('start-input') && document.body.classList.contains('home')`)); i++) { await ev(`document.getElementById('brand').click()`); await sleep(250); }
  const folder = join(ROOT, "projects-two");
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = { posts: [] };
    const st = document.getElementById('start'); out.asks = /Where do new projects go\\?/.test(st.innerText);
    const real = window.fetch; window.fetch = (u, o) => { if (String(u).split('?')[0].endsWith('start') && o && o.body) { out.posts.push(JSON.parse(o.body)); return Promise.resolve(new Response(JSON.stringify({ outcome: 'sent', words: 'New projects go in it.' }))); } return real(u, o); };
    try {
      const box = document.getElementById('start-input'); box.focus(); box.value = ${JSON.stringify(folder)}; box.dispatchEvent(new Event('input')); await wait(1200);
      box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); await wait(1500);
      out.form = !!document.getElementById('np-name');
    } catch (e) { out.error = String(e); } finally { window.fetch = real; }
    return out; })()`);
  await patched({});
  const p = (r.posts || [])[0] || {};
  const good = r.asks && (r.posts || []).length === 1 && p.projects_folder === folder && !p.folder && !p.name && !p.members && !r.form;
  return [good, JSON.stringify(r)];
});

// In Add to the crew, an agent not on this machine is a tile that names its agent, opens what it is, its maker's install line and
// instructions, where signing in happens, and Check again; once Lillignode finds it, the tile can be
// picked. Found is made real by putting the stand-in on Lillignode's PATH as that agent's program,
// removed again after. Last in the run, so no other check sees it found. Add is never pressed.
await test("setup: a Set up tile names its agent, says how to set it up, and Check again makes it usable once found", async () => {
  await patched({});
  await ev(`(() => { for (const id of ['review', 'help']) { const e = document.getElementById(id); if (e) e.hidden = true; } window.__leaveHome(); })()`); await sleep(500);
  const at = await rowAt("ask"); await mouse(at.x, at.y); await sleep(800);
  const open = async () => ev(`(async () => {
    const out = {}; try {
    const add = [...document.querySelectorAll('#chead button')].find((b) => b.textContent === 'Add to crew');
    out.button = !!add; if (!add) return out;
    add.click(); await new Promise((d) => setTimeout(d, 800));
    const rv = document.getElementById('review');
    out.tiles = [...rv.querySelectorAll('.kind')].map((k) => ({ text: k.textContent, setup: !!k.querySelector('.tag'), disabled: k.disabled }));
    } catch (e) { out.error = String(e); }
    return out; })()`);
  const first = await open();
  const off = (first.tiles || []).find((k) => k.setup);
  if (!off) return [first.button && !first.error ? null : false, "no Set up tile: every agent Lillignode knows was found on this machine, so this cannot be checked here. " + JSON.stringify(first)];
  const name = off.text.replace(/Set up$/, "");
  const command = { "Codex": "codex", "Grok Build": "grok", "Claude Code": "claude", "Pi": "pi", "Antigravity": "agy", "OpenCode": "opencode", "Copilot CLI": "copilot", "Qwen Code": "qwen", "Kimi Code": "kimi", "Muse Code": "muse" }[name];
  if (!command) return [false, name + "'s command is missing from the list above"];
  // Check again reads this machine's own PATH afresh, so it would find, and ask, the real one.
  if (folders.some((dir) => holds(dir, command))) return [null, name + " is installed on this machine, so Check again would find the real one"];
  const r = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const rv = document.getElementById('review');
    const tile = () => [...rv.querySelectorAll('.kind')].find((k) => k.textContent.startsWith(${JSON.stringify(name)}));
    out.expandedBefore = tile().getAttribute('aria-expanded');
    tile().click(); await wait(300);
    const box = rv.querySelector('.agent-setup');
    out.panel = !!box; if (!box) return out;
    out.expanded = tile().getAttribute('aria-expanded');
    out.focused = document.activeElement === tile();
    out.text = box.innerText;
    out.install = (box.querySelector('code') || {}).textContent;
    out.link = (box.querySelector('a') || {}).href;
    out.runHere = [...box.querySelectorAll('button')].some((b) => b.textContent === 'Run it here');
    out.window = (box.querySelector('.su-scr') || {}).textContent;
    const again = [...box.querySelectorAll('button')].find((b) => b.textContent === 'I’ve run it: check');
    out.again = !!again; if (!again) return out;
    again.click(); await wait(2500);
    out.still = (rv.querySelector('.agent-setup .su-result') || {}).textContent;
    } catch (e) { out.error = String(e); }
    return out; })()`);
  await picture("setup-panel.png");
  // Now it is on this machine, as far as Lillignode can tell.
  const placed = join(ROOT, "bin", command + EXT);
  copyFileSync(STANDIN, placed);
  const r2 = await ev(`(async () => {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const rv = document.getElementById('review');
    const again = [...rv.querySelectorAll('.agent-setup button')].find((b) => b.textContent === 'I’ve run it: check');
    again.click(); await wait(3500);
    out.found = (rv.querySelector('.agent-setup .su-result') || {}).textContent;
    const back = [...rv.querySelectorAll('.agent-setup button')].find((b) => /^Back, with/.test(b.textContent));
    if (back) { back.click(); await wait(1500); }
    const tile = [...rv.querySelectorAll('.kind')].find((k) => k.textContent.startsWith(${JSON.stringify(name)}));
    out.text = tile.textContent; out.on = tile.classList.contains('on'); out.disabled = tile.disabled;
    out.panelGone = !rv.querySelector('.agent-setup');
    out.said = document.body.innerText.includes(${JSON.stringify(name)} + ' was found');
    const c = [...rv.querySelectorAll('button')].find((b) => b.textContent === 'Cancel'); if (c) c.click();
    } catch (e) { out.error = String(e); }
    return out; })()`);
  for (let i = 0; i < 20; i++) { try { rmSync(placed, { force: true }); break; } catch { await sleep(250); } }
  const good = !r.error && !r2.error && off.disabled === false && name.length > 0 && r.expandedBefore === "false" && r.panel && r.expanded === "true" && r.focused
    && r.text.includes(name + " is not on this computer yet") && /Or run it yourself/.test(r.text) && r.runHere && (r.install || "").length > 10
    && (r.window || "").includes(r.install.split(String.fromCharCode(10))[0]) && /^https:\/\//.test(r.link || "") && /never sees your sign-in/.test(r.text)
    && /still not found/.test(r.still || "") && r2.text === name && r2.on && r2.panelGone && r2.said;
  return [good, JSON.stringify({ name, first, r, r2 })];
});

await test("hubwords: the hub's visible words, counted", async () => {
  await hubAt(1400); const n = await hubWords(); const where = await ev("location.href + ' ' + document.title + ' ' + document.body.innerHTML.length"); await backToPage();
  return [n > 0, "words: " + n + " at " + where];
});

// Orange only in the Needs you sign, teal only in the Working arc (the keyboard ring is not drawn while nothing has focus).
const HUE_CHECK = `(() => { const bad = [];
  const hue = (v) => /227, 154, 85/.test(v) ? "orange" : /79, 179, 165/.test(v) ? "teal" : null;
  for (const e of document.querySelectorAll("body *")) {
    const cs = getComputedStyle(e), svgish = e instanceof SVGElement;
    const vals = svgish ? [cs.fill, cs.stroke] : [cs.color, cs.backgroundColor, cs.boxShadow, cs.borderTopColor, cs.outlineColor];
    for (const v of vals) { const k = hue(v); if (!k) continue;
      const ok = k === "orange" ? e.closest('.sg[title="Needs you"]') : e.closest(".sg.work");
      if (!ok) bad.push(k + " on " + e.tagName.toLowerCase() + "." + String(e.className && e.className.baseVal != null ? e.className.baseVal : e.className)); } }
  return [...new Set(bad)].join(", "); })()`;
// The hub on stand-in readings: plans read (one report old, Grok Build's one window),
// models and a next start, a Needs you with its own buttons, a seat whose program is not on this machine.
const HUB_STAGE = {
  agents: {
    tr: { model: "claude-sonnet-4-5", model_name: "sonnet", next_model: "opus", lead: true },
    "claude-2": { kind: "claude-code", kind_name: "Claude Code", model: "opus", running: true, state: "working", needs_you: false },
    ask: { kind_name: "Grok Build", model: "grok-build-1", needs_you: true, state: "needs-you",
      question: { certain: true, about: "its-screen", text: "Help improve Grok", context: ["Share your sessions to improve the model."], choices: [{ key: "1", typed: "", label: "Yes", marked: false }, { key: "2", typed: "", label: "No", marked: false }], check: "x" } },
    st: { kind_name: "Codex", running: false, state: "not-started", needs_you: false, model: null },
  },
  kinds: { Codex: { found: false, install: "npm install -g @openai/codex" } },
  hub: {
    cost_on: true,
    plans: [
      { vendor: "Anthropic", kind_name: "Claude Code", known: true, tier: "Max", as_of: -70 * 60000, read_from: "its status line",
        windows: [{ name: "5 hours", used_percent: 62, left_percent: 38, resets_at: 90 * 60000 }, { name: "7 days", used_percent: 38, left_percent: 62, resets_at: 3 * 86400000 }] },
      { vendor: "OpenAI", kind_name: "Codex", known: true, tier: "plus", as_of: -60000, read_from: "its session record",
        windows: [{ name: "5 hours", used_percent: 20, left_percent: 80, resets_at: 200 * 60000 }, { name: "week", used_percent: 55, left_percent: 45, resets_at: 4 * 86400000 }] },
      { vendor: "xAI", kind_name: "Grok Build", known: true, tier: "SuperGrok", as_of: -3 * 60000, read_from: "its status line",
        windows: [{ name: "period", used_percent: 12, left_percent: 88, resets_at: null }] },
    ],
    // Each project's agents and the tokens each ran, as its own program counts them; dollars only where billed per use.
    projects: [{ folder: "/work/shop", agents: [
        { agent: null, name: "ask", kind_name: "Grok Build", tokens: 182400, why: null, read_from: "its own usage file for the conversation", dollars: null },
        { agent: null, name: "a", kind_name: "program", tokens: null, why: "Lillignode cannot read what this program used", read_from: null, dollars: null }] },
      { folder: "/work/docs", agents: [
        { agent: null, name: "tr", kind_name: "Claude Code", tokens: 1250000, why: null, read_from: "its own record of the conversation", dollars: 4.18 }] }],
    inventories: [{ agent: "tr", sections: [
      { id: "skills", title: "Skills", read_from: "its skills folders", problem: null, count: 8, items: [["cart-rules", "this project", "How totals and coupons must add up"], ["test-first", "this project", "Writes the failing test before the fix"], ["review-pr", "your own", "Reads a diff and lists what to fix"], ["e2e-testing", "your own", "Playwright tests, page objects, flaky runs"], ["deploy", "your own", ""], ["docs", "your own", ""], ["sql", "your own", ""], ["ui", "your own", ""]].map(([name, whose, what]) => ({ name, whose, what })) },
      { id: "servers", title: "Tool servers", read_from: "its settings files", problem: null, count: 2, items: [{ name: "github", whose: "your own", what: "26 tools" }, { name: "playwright", whose: "this project", what: "a browser it drives" }] },
      { id: "hooks", title: "Hooks", read_from: "its settings files", problem: "Its settings file could not be read: it is not valid JSON.", count: null, items: [] },
    ] }],
  },
};
for (const w of [1400, 520, 320]) {
  await test("hubstage" + w + ": the hub drawn on readings at " + w + " wide, no sideways scroll, orange and teal only where they mean", async () => {
    await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(HUB_STAGE))})`);
    await hubAt(w, "?tab=Claude%20Code");
    await ev(`(() => { const r = [...document.querySelectorAll('.seat')].find((x) => x.querySelector('.nm').textContent === 'tr'); r.querySelector('.pickme').click(); })()`); await sleep(200);
    await ev(`(() => { const r = [...document.querySelectorAll('.seat')].find((x) => x.querySelector('.nm').textContent === 'tr'); r.querySelector('button.mchip').click(); })()`); await sleep(300);
    const sw = await ev(`[...document.querySelectorAll('.under .btn')].some((b) => b.textContent === 'Switch now')`);
    await picture("hubpick-" + w + ".png", { captureBeyondViewport: true });
    const next = await ev(`!!document.querySelector('.mchip .nx')`), hooks = await ev(`document.querySelector('[data-section=inv-hooks] .n').textContent.includes('?')`);
    const hued = [await ev(HUE_CHECK)];
    await pickTab("Codex"); const setup = await ev(`!!document.querySelector('.seat.missing')`); hued.push(await ev(HUE_CHECK));
    await pickTab("Grok Build");
    await ev(`[...document.querySelectorAll('.seat .btn')].find((b) => b.textContent === 'Answer').click()`); await sleep(300);
    const r = await ev(`(() => { try { return ({ sw: document.documentElement.scrollWidth, iw: window.innerWidth, old: !!document.querySelector('.ub.old .refresh'), pace: document.querySelectorAll('.tr u').length,
      next: ${next}, switch: ${sw}, own: document.querySelectorAll('.ownbtn').length, setup: ${setup}, unknownHooks: ${hooks} }); } catch (e) { return { err: String(e), left: document.getElementById('left').innerText.slice(0, 300) }; } })()`);
    hued.push(await ev(HUE_CHECK)); const hues = hued.filter(Boolean).join(" ");
    await picture("hubstage-" + w + ".png", { captureBeyondViewport: true });
    await ev(`sessionStorage.removeItem('patch')`); await backToPage();
    return [r.sw <= r.iw && r.old && r.pace >= 3 && r.next && r.switch && r.own === 2 && r.setup && r.unknownHooks && !hues, JSON.stringify(r) + (hues ? " hues: " + hues : "")];
  });
}
// One equal tab for each program, in the order its first seat was added: its seats' signs, its plan's left and
// when that resets, or Unknown. The tab picked shows that program's seats and things alone, its sections in one order.
const tabsNow = `[...document.querySelectorAll('#tabs .tab')].map((t) => t.dataset.kind)`;
const TABS_STAGE = { ...HUB_STAGE, hub: { ...HUB_STAGE.hub, plans: HUB_STAGE.hub.plans.map((p) => (p.kind_name === "Grok Build" ? { vendor: "xAI", kind_name: "Grok Build", known: false, why: "It writes it nowhere Lillignode reads", windows: [] } : p)),
  inventories: ["tr", "claude-2", "ask", "st"].map((agent) => ({ agent, sections: ["skills", "plugins", "hooks", "servers", "tasks"].map((id) => ({ id, title: { skills: "Skills", plugins: "Plugins", hooks: "Hooks", servers: "Tool servers", tasks: "Scheduled tasks" }[id], read_from: "its files", problem: null, count: 2, state: "read",
    items: [{ name: "shared-" + id, whose: "its own folder", what: "", tag: "Everywhere" }, { name: agent + "-" + id, whose: "this project", what: "", tag: "This project" }] })) })) } };
const stageTabs = () => ev(`localStorage.removeItem('hub-shut'); sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(TABS_STAGE))})`);
await test("tabs: one equal tab per program, in the order added, with its seats, its plan left and its reset; each opens the same five kinds", async () => {
  await stageTabs();
  const out = {};
  for (const w of [1440, 1100, 390]) {
    await hubAt(w);
    out[w] = await ev(`(() => { const tabs = [...document.querySelectorAll('#tabs .tab')], box = tabs.map((t) => t.getBoundingClientRect());
      return { kinds: ${tabsNow}, words: tabs.map((t) => t.innerText.replace(/\\s+/g, ' ')), signs: tabs.map((t) => [...t.querySelectorAll('.sg')].map((s) => s.title)),
        equal: new Set(box.map((b) => Math.round(b.width) + 'x' + Math.round(b.height))).size === 1, rows: new Set(box.map((b) => Math.round(b.top))).size,
        on: tabs.filter((t) => t.getAttribute('aria-selected') === 'true').length, sw: document.documentElement.scrollWidth <= innerWidth,
        under: document.querySelector('.hhead').getBoundingClientRect().bottom <= box[0].top && box[box.length - 1].bottom <= document.querySelector('#shown').getBoundingClientRect().top }; })()`);
    out[w].hues = await ev(HUE_CHECK);
    await picture("setup-tabs-" + w + ".png", { captureBeyondViewport: true });
  }
  await hubAt(1440); out.pages = {};
  for (const kind of ["Claude Code", "Grok Build", "Codex"]) {
    await pickTab(kind);
    out.pages[kind] = await ev(`({ sections: [...document.querySelectorAll('#right section.sec')].filter((s) => s.dataset.section !== 'files').map((s) => s.dataset.section).sort(),
      first: [...document.querySelectorAll('#right .mcol')].map((c) => c.querySelector('section').dataset.section), seats: [...document.querySelectorAll('.seat .nm')].map((x) => x.textContent),
      skills: [...document.querySelectorAll('[data-section=inv-skills] .it .nm')].map((x) => x.textContent), href: location.search,
      looked: [...new Set([...document.querySelectorAll('.ub')].filter((b) => b.querySelector('.looked')).map((b) => b.querySelector('.uh b').textContent))],
      lookedWords: [...document.querySelectorAll('.ub .looked')].map((x) => x.textContent) })`);
    if (kind !== "Claude Code") await picture("setup-tab-" + kind.split(" ")[0].toLowerCase() + "-1440.png");
  }
  await ev("location.reload()"); await sleep(3500);
  out.reloaded = await ev(`document.querySelector('.tab[aria-selected=true]').dataset.kind`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const want = ["program", "Grok Build", "Claude Code", "Codex"], word = (w, k) => out[w].words[want.indexOf(k)];
  const good = [1440, 1100, 390].every((w) => JSON.stringify(out[w].kinds) === JSON.stringify(want) && out[w].equal && out[w].on === 1 && out[w].sw && out[w].under && !out[w].hues && out[w].rows === (w === 390 ? 4 : 1)
      && word(w, "Claude Code").includes(out.pages["Claude Code"].seats.length + " seats 38% left resets ") && /1 seat 45% left resets /.test(word(w, "Codex")) && /Plan: Unknown/.test(word(w, "Grok Build")) && out[w].signs[1].includes("Needs you"))
    && Object.values(out.pages).every((p) => JSON.stringify(p.sections) === JSON.stringify(["inv-hooks", "inv-plugins", "inv-servers", "inv-skills", "inv-tasks"]) && JSON.stringify(p.first) === JSON.stringify(["inv-skills", "inv-plugins", "inv-hooks"]))
    && ["claude-2", "tr"].every((n) => out.pages["Claude Code"].seats.includes(n)) && !out.pages["Claude Code"].seats.includes("ask") && JSON.stringify(out.pages["Claude Code"].skills.sort()) === '["claude-2-skills","shared-skills","tr-skills"]'
    && JSON.stringify(out.pages["Grok Build"].seats) === '["ask"]' && out.reloaded === "Codex"
    // Grok Build's plan is Unknown, and still says when Lillignode last looked; a plan Lillignode read says "as of" instead.
    && Object.values(out.pages).every((p) => JSON.stringify(p.looked) === '["Grok Build"]' && p.lookedWords.every((t) => /^looked \d/.test(t)));
  return [good, JSON.stringify(out)];
});
// Turning a skill off and on goes through a card that says the change, when, and what else it touches; Undo puts it
// back. Claude Code's skill is moved out of its folder; Codex's and Grok Build's is one value in their settings file.
const until = async (expression, ms = 12000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) if (await ev(expression).catch(() => false)) return true; return false; };
// A reload, and the new page loaded: the old page's rows answer a wait until the browser lets it go, so a look right after reads the new page still empty.
// An ask that lands as the old page goes is refused by the browser; the wait asks again.
const reload = async () => { await ev(`window.oldPage = true; location.reload()`); await until(`!window.oldPage && document.readyState === 'complete'`); };
const rowNamed = (name) => `[...document.querySelectorAll('#right .itr')].find((r) => r.querySelector('.nm').textContent === ${JSON.stringify(name)})`;
const switchSeen = (name) => ev(`(() => { const r = ${rowNamed(name)}, c = document.querySelector('.pane .card'), p = document.querySelector('.pane .phead .sw'); return { row: !!r, on: r && r.querySelector('.sw').getAttribute('aria-checked'), word: !!r && !!r.querySelector('.offw'), pane: p && p.getAttribute('aria-checked'),
  card: c && c.innerText, tag: c && (c.querySelector('.tag') || {}).textContent, add: c && [...c.querySelectorAll('.dl.add')].map((x) => x.innerText), del: c && [...c.querySelectorAll('.dl.del')].map((x) => x.innerText), receipt: (document.querySelector('.pane .rcpt') || {}).innerText || '', wide: document.documentElement.scrollWidth > innerWidth }; })()`);
const pressSwitch = async (name) => { await until(`!!${rowNamed(name)}`); await ev(`${rowNamed(name)}.querySelector('.sw').click()`); await until(`!!document.querySelector('.pane .card .pacts')`); };
const pressFor = async (words, then) => { await ev(`[...document.querySelectorAll('.pane button')].find((x) => x.textContent === ${JSON.stringify(words)}).click()`); return until(then); };
const paneIs = (on) => `(() => { const s = document.querySelector('.pane .phead .sw'); return !!s && s.getAttribute('aria-checked') === '${on}' && !document.querySelector('.pane .card'); })()`;
await test("skillswitch: a skill is turned off and on behind a card, its folder held while it is off, with Undo", async () => {
  mkdirSync(dirname(TIDY), { recursive: true }); writeFileSync(TIDY, "Tidy skill.\n");
  const q = "?seat=" + await trKey(), out = {}, there = () => existsSync(TIDY);
  await hubAt(1440, q); await pressSwitch("tidy");
  out.card = await switchSeen("tidy"); out.untouched = there(); await picture("skill-off-1440.png");
  out.cancelled = await pressFor("Cancel", paneIs(true)) && there();
  await pressSwitch("tidy"); out.went = await pressFor("Turn off", paneIs(false)); out.off = await switchSeen("tidy"); out.gone = !there();
  await picture("skill-is-off-1440.png");
  // The hub's own next readings say the same, and so does a new visit at the same address.
  await sleep(9000); out.later = await switchSeen("tidy");
  await reload(); await until(`!!${rowNamed("tidy")} && ${paneIs(false)}`); out.again = await switchSeen("tidy");
  await pressSwitch("tidy"); out.back = await pressFor("Turn on", paneIs(true)); out.on = await switchSeen("tidy"); out.returned = there() && readFileSync(TIDY, "utf8");
  out.undone = await pressFor("Undo", paneIs(false)) && !there();
  await pressSwitch("tidy"); await pressFor("Turn on", paneIs(true));
  // A reload at once, before Lillignode has read the folders again: the list still says what was done.
  await reload(); await until(`!!${rowNamed("tidy")} && !!document.querySelector('.pane .phead .sw')`); out.atOnce = await switchSeen("tidy");
  // Where the list does not come back, what the page had instead is said with the failure.
  if (!out.atOnce.row) out.atOnceWas = await ev(`({ ready: document.readyState, at: location.search, right: (document.querySelector('#right') || {}).innerText?.slice(0, 300), said: (document.getElementById('said') || {}).textContent, flips: sessionStorage.getItem('skill-flips') })`);
  await hubAt(390, q); await pressSwitch("tidy"); out.phone = await switchSeen("tidy"); await picture("skill-off-390.png");
  await backToPage();
  const good = /Turn off tidy/.test(out.card.card) && /From[\s\S]*tidy[\s\S]*To[\s\S]*held/.test(out.card.card) && /Grok Build and Copilot CLI also read this folder/.test(out.card.card) && /next turn/.test(out.card.card) && out.card.tag === "This project" && out.untouched && out.cancelled
    && out.went && out.gone && [out.off, out.later, out.again].every((x) => x.row && x.on === "false" && x.word && x.pane === "false") && /Turned off tidy/.test(out.off.receipt)
    && out.back && out.on.on === "true" && !out.on.word && out.returned === "Tidy skill.\n" && out.undone && there() && out.atOnce.on === "true" && out.atOnce.pane === "true" && /Turn off tidy/.test(out.phone.card) && !out.phone.wide;
  return [good, JSON.stringify(out)];
});
await test("skillkinds: Codex's and Grok Build's skills are turned off in their own settings file, one value changed, and back", async () => {
  if (!only.includes("skillkinds")) return [null, "it needs two more agents: run it by name: node checks/page/next-check.mjs <pictures> skillkinds"];
  const out = {}, kinds = { cx: [".agents", "not-a-real-codex-home", "enabled = false"], gk: [".grok", "not-a-real-grok-home", 'disabled = ["tidy"]'] };
  for (const [name, [own, home, line]] of Object.entries(kinds)) {
    const md = join(ROOT, "w3", own, "skills", "tidy", "SKILL.md"), file = join(ROOT, home, "config.toml"), before = '# mine\nkey = "not-shown"\n';
    mkdirSync(dirname(md), { recursive: true }); writeFileSync(md, "---\nname: tidy\n---\nTidy skill.\n"); mkdirSync(dirname(file), { recursive: true }); writeFileSync(file, before);
    const q = "?seat=" + await agentKey(name), o = out[name] = {};
    await hubAt(1440, q); await pressSwitch("tidy"); o.card = await switchSeen("tidy"); o.untouched = readFileSync(file, "utf8") === before;
    await picture("skill-off-" + name + "-1440.png");
    o.went = await pressFor("Turn off", paneIs(false)); o.off = await switchSeen("tidy"); o.file = readFileSync(file, "utf8");
    await sleep(9000); o.later = await switchSeen("tidy");
    o.undone = await pressFor("Undo", paneIs(true)) && readFileSync(file, "utf8") === before;
    await pressSwitch("tidy"); await pressFor("Turn off", paneIs(false)); await pressSwitch("tidy"); o.back = await pressFor("Turn on", paneIs(true)) && !readFileSync(file, "utf8").includes(line);
    await hubAt(390, q); await pressSwitch("tidy"); o.phone = await switchSeen("tidy"); await picture("skill-off-" + name + "-390.png");
    o.good = o.card.tag === "Everywhere" && /for every project, not this one alone/.test(o.card.card) && /when it starts/.test(o.card.card) && o.card.add.some((l) => l.includes(line)) && !o.card.del.length && !/not-shown/.test(o.card.card) && o.untouched
      && o.went && o.file.startsWith(before) && o.file.includes(line) && existsSync(md) && [o.off, o.later].every((x) => x.on === "false" && x.word) && o.undone && o.back && !o.phone.wide;
  }
  await backToPage(); return [out.cx.good && out.gk.good, JSON.stringify(out)];
});
// A new skill: typed, reviewed as the whole file, then made; nothing is written before that, and Undo takes it away.
await test("skillmake: a new skill is typed, reviewed as a whole file and made, here or Everywhere, and Undo takes it away", async () => {
  const q = "?seat=" + await trKey(), out = {}, here = join(ROOT, "w2", ".claude", "skills", "check-links", "SKILL.md"), every = join(CLAUDE_HOME, "skills", "check-links", "SKILL.md");
  const says = "Use before a release: check each link.\nOpen every link and note the ones that fail.\n";
  const start = async () => { await until(`!!document.querySelector('[aria-label="New skill"]')`); await ev(`document.querySelector('[aria-label="New skill"]').click()`); await until(`!!document.querySelector('.fresh textarea')`); };
  const type = (name) => ev(`(() => { for (const [s, v] of [['.fresh input[type=text]', ${JSON.stringify(name)}], ['.fresh textarea', ${JSON.stringify(says)}]]) { const t = document.querySelector(s); t.focus(); t.value = v; t.dispatchEvent(new Event('input', { bubbles: true })); } })()`);
  const form = () => ev(`(() => { const n = document.querySelector('.fresh input[type=text]'), t = document.querySelector('.fresh textarea'), c = document.querySelector('.pane .card'); return { name: n && n.value, says: t && t.value, focus: document.activeElement.tagName, where: [...document.querySelectorAll('.seg label')].map((l) => l.textContent + (l.querySelector('input').checked ? '*' : '')), why: (document.querySelector('.fresh .st.cant') || {}).textContent, card: c && c.innerText, tag: c && c.querySelector('.tag').textContent, wide: document.documentElement.scrollWidth > innerWidth }; })()`);
  await hubAt(1440, q); await start(); out.empty = await form();
  await type("check links"); await pressFor("Review it", `!!document.querySelector('.fresh .st.cant')`); out.refused = await form();
  await type("check-links"); await sleep(7000); out.kept = await form(); await picture("skill-new-1440.png");
  await reload(); await until(`!!document.querySelector('.fresh textarea')`); out.again = await form();
  await pressFor("Review it", `!!document.querySelector('.pane .card')`); out.card = await form(); out.untouched = !existsSync(here); await picture("skill-make-1440.png");
  out.made = await pressFor("Make it", `!!document.querySelector('.pane .ptext')`); out.file = existsSync(here) && readFileSync(here, "utf8"); out.listed = await until(`!!${rowNamed("check-links")}`); await picture("skill-made-1440.png");
  out.undone = await pressFor("Undo", `!document.querySelector('.pane')`) && !existsSync(here); out.unlisted = await until(`!${rowNamed("check-links")}`);
  await hubAt(390, q); await start(); await type("check-links"); await ev(`[...document.querySelectorAll('.seg label')].find((l) => l.textContent === 'Everywhere').click()`); await sleep(300); out.phone = await form(); await picture("skill-new-390.png");
  await pressFor("Review it", `!!document.querySelector('.pane .card')`); out.phoneCard = await form(); await picture("skill-make-390.png");
  out.phoneMade = await pressFor("Make it", `!!document.querySelector('.pane .ptext')`) && existsSync(every); await pressFor("Undo", `!document.querySelector('.pane')`); out.everyGone = !existsSync(every);
  await backToPage();
  const good = out.empty.focus === "INPUT" && /\*$/.test(out.empty.where[0]) && (out.empty.where.length > 2 || out.empty.where[0] === "This project*") && out.empty.where.at(-1) === "Everywhere" && /letters, digits/.test(out.refused.why) && [out.kept, out.again].every((x) => x.name === "check-links" && x.says === says) && out.kept.focus === "TEXTAREA" && !out.kept.why
    && /Make check-links/.test(out.card.card) && out.card.tag === "This project" && /next turn/.test(out.card.card) && /Grok Build and Copilot CLI also read this folder/.test(out.card.card) && out.untouched
    && out.made && out.file === '---\nname: check-links\ndescription: "Use before a release: check each link."\n---\n\n' + says && out.listed && out.undone && out.unlisted
    && out.phone.where.at(-1) === "Everywhere*" && out.phoneCard.tag === "Everywhere" && !out.phone.wide && !out.phoneCard.wide && out.phoneMade && out.everyGone;
  return [good, JSON.stringify(out)];
});
// On a phone an open thing is the whole page. Back, its button or the phone's own, returns the head, the tabs and the
// place in the list. At a desk the head and the tabs stay.
await test("openphone: on a phone an open thing hides the head and the tabs, and Back returns them and the place in the list", async () => {
  if (!existsSync(TIDY)) { mkdirSync(dirname(TIDY), { recursive: true }); writeFileSync(TIDY, "Tidy skill.\n"); }
  const q = "?tab=Claude%20Code&seat=" + await trKey(), out = {};
  const seen = `(() => { const on = (s) => { const e = document.querySelector(s); return !!e && e.getClientRects().length > 0; }; return { head: on('.hdr'), find: on('.hhead'), tabs: on('#tabs'), usage: on('#foot'), pane: on('.pane'), at: Math.round(scrollY), focus: (document.activeElement.dataset.id || '').slice(0, 3), tab: (document.querySelector('.tab[aria-selected=true]') || { dataset: {} }).dataset.kind, wide: document.documentElement.scrollWidth > innerWidth }; })()`;
  await hubAt(390, q);
  for (const how of ["button", "phone"]) {
    // The list is scrolled to the skill, and that is waited for: a page just opened is still laying itself out.
    for (let i = 0; i < 40 && !(await ev(`(() => { const b = [...document.querySelectorAll('#right button.it.opens')].find((x) => x.querySelector('.nm').textContent === 'tidy'); if (b) b.scrollIntoView({ block: 'center' }); return scrollY > 100; })()`)); i++) await sleep(100);
    const from = await ev(seen); await ev(openTidy); const open = await ev(seen);
    if (how === "button") { await picture("setup-open-390.png"); await ev(`document.querySelector('.pane .back').click()`); } else await ev(`history.back()`);
    for (let i = 0; i < 40 && await ev(`!!document.querySelector('.pane')`); i++) await sleep(100);
    await sleep(300); out[how] = { from, open, back: await ev(seen) };
  }
  await hubAt(1440, q); await ev(openTidy); out.desk = await ev(seen);
  await backToPage();
  const good = ["button", "phone"].every((k) => { const { from, open, back } = out[k];
    return from.head && from.tabs && from.at > 100 && open.pane && !open.head && !open.find && !open.tabs && !open.usage && !open.wide && back.head && back.find && back.tabs && back.usage && !back.pane && Math.abs(back.at - from.at) <= 1 && back.focus === "sk:" && back.tab === "Claude Code"; })
    && out.desk.pane && out.desk.head && out.desk.tabs;
  return [good, JSON.stringify(out)];
});
// The tabs are put in another order by dragging, with a mouse or a held finger, and by Shift and an arrow. The order is
// kept in Lillignode's own folder (read back here; a unit test reads it as a new start does), and by every page.
const tabSpot = (kind) => ev(`(() => { const b = document.querySelector('.tab[data-kind=' + JSON.stringify(${JSON.stringify(kind)}) + ']').getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`);
const keptTabs = () => { const f = join(STATE, "hub-tabs.json"); return existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : null; };
await test("taborder: tabs are dragged, or moved with Shift and an arrow, into an order that is kept and said", async () => {
  await stageTabs(); await hubAt(1440);
  const out = { before: await ev(tabsNow) };
  const mouseTo = (type, at, buttons = 1) => send("Input.dispatchMouseEvent", { type, x: at.x, y: at.y, button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
  const codex = await tabSpot("Codex"), first = await tabSpot("program");
  await mouseTo("mouseMoved", codex, 0); await mouseTo("mousePressed", codex);
  for (const t of [0.1, 0.4, 0.7, 1]) { await mouseTo("mouseMoved", { x: codex.x + (first.x - codex.x) * t, y: codex.y + 6 * t }); await sleep(60); }
  out.lifted = await ev(`({ el: (document.querySelector('.tab.lifted') || { dataset: {} }).dataset.kind, others: [...document.querySelectorAll('.tab:not(.lifted)')].every((t) => /translate\\((?!0px, 0px)/.test(t.style.transform)) })`);
  // The hub reads Lillignode again while the tab is held: it stays held.
  await sleep(3500); out.stillLifted = await ev(`!!document.querySelector('.tab.lifted')`);
  await picture("setup-reorder-1440.png");
  await mouseTo("mouseReleased", first, 0); await sleep(900);
  out.dragged = await ev(tabsNow); out.kept = keptTabs();
  out.shown = await ev(`({ tab: document.querySelector('.tab[aria-selected=true]').dataset.kind, left: document.querySelectorAll('.tab.lifted, .tabs.moving').length, said: document.getElementById('said').textContent })`);
  // Esc puts a held tab back, and letting go after it picks nothing.
  const grok = await tabSpot("Grok Build"), at0 = await tabSpot("Codex");
  await mouseTo("mousePressed", grok); await mouseTo("mouseMoved", at0); await sleep(60); await key("Escape", "Escape", 27); await sleep(200); await mouseTo("mouseReleased", at0, 0); await sleep(300);
  out.esc = await ev(tabsNow); out.escTab = await ev(`document.querySelector('.tab[aria-selected=true]').dataset.kind`);
  // By the keyboard: an arrow goes to the next tab; Shift and an arrow moves the one in hand, which keeps the keyboard.
  const arrow = async (k, modifiers) => { for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key: k, code: k, windowsVirtualKeyCode: k === "ArrowLeft" ? 37 : 39, modifiers }); await sleep(500); };
  await ev(`document.querySelector('.tab[aria-selected=true]').focus()`);
  await arrow("ArrowLeft", 0); out.arrow = await ev(`({ tab: document.querySelector('.tab[aria-selected=true]').dataset.kind, focus: document.activeElement.dataset.kind })`);
  await arrow("ArrowRight", 8); out.keys = await ev(tabsNow); out.keyFocus = await ev(`document.activeElement.dataset.kind`);
  out.keySaid = await ev(`document.getElementById('said').textContent`); out.live = await ev(`document.getElementById('said').getAttribute('role')`);
  await arrow("ArrowLeft", 8); await arrow("ArrowLeft", 8); out.edge = await ev(tabsNow);
  // A new visit, and the phone: the same order. A finger holds a tab before it moves.
  await hubAt(390); out.phone = await ev(tabsNow);
  await ev(`document.getElementById('tabs').scrollIntoView({ block: 'start' })`); await sleep(200);
  await send("Emulation.setTouchEmulationEnabled", { enabled: true });
  const touch = (type, at) => send("Input.dispatchTouchEvent", { type, touchPoints: at ? [{ x: at.x, y: at.y }] : [] });
  const a = await tabSpot("Codex"), b = await tabSpot("Claude Code");
  await touch("touchStart", a); await sleep(500); for (const t of [0.3, 0.7, 1]) { await touch("touchMove", { x: a.x, y: a.y + (b.y - a.y) * t }); await sleep(80); }
  await picture("setup-reorder-390.png");
  await touch("touchEnd"); await sleep(900); out.finger = await ev(tabsNow);
  // A swipe that does not hold first scrolls, and moves nothing.
  const c = await tabSpot("Codex"); await touch("touchStart", c); await touch("touchMove", { x: c.x, y: c.y - 60 }); await touch("touchMove", { x: c.x, y: c.y - 120 }); await touch("touchEnd"); await sleep(500); out.swipe = await ev(tabsNow);
  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
  out.forged = await ev(`fetch('tabs', { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: 'not-the-token', order: ['x'] }) }).then((r) => r.status)`);
  rmSync(join(STATE, "hub-tabs.json"), { force: true });
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const is = (x, ...want) => JSON.stringify(x) === JSON.stringify(want);
  const good = is(out.before, "program", "Grok Build", "Claude Code", "Codex") && out.lifted.el === "Codex" && out.lifted.others && out.stillLifted
    && is(out.dragged, "Codex", "program", "Grok Build", "Claude Code") && is(out.kept, ...out.dragged) && out.shown.tab === "program" && !out.shown.left && /^Codex moved to place 1 of 4\.$/.test(out.shown.said)
    && is(out.esc, ...out.dragged) && out.escTab === "program" && out.arrow.tab === "Codex" && out.arrow.focus === "Codex" && is(out.keys, "program", "Codex", "Grok Build", "Claude Code") && out.keyFocus === "Codex"
    && /^Codex moved to place 2 of 4\.$/.test(out.keySaid) && out.live === "status" && is(out.edge, ...out.dragged) && is(out.phone, ...out.dragged)
    && is(out.finger, "program", "Grok Build", "Claude Code", "Codex") && is(out.swipe, ...out.finger) && out.forged === 403;
  return [good, JSON.stringify(out)];
});
// A fourth kind, added to the table and nothing else: Pebble, whose row says spark, small and large, /use live, skills only.
const PEBBLE = { name: "Pebble", command: "pebble", vendor: null, shape: "spark", state: "screen", questions: true, login: null, banner: false,
  model: { at_start: true, names: ["small", "large"], live: "/use", resumes: false, read_from: null }, windows: null, tokens: null, inventory: [{ id: "skills", command: "/skills" }] };
await test("pebble: a fourth kind added as a row is drawn and offered what its row says, and nothing else", async () => {
  const stage = { table: [PEBBLE], agents: { b: { kind_name: "Pebble", model: "large", model_name: "large" } },
    hub: { cost_on: true, plans: [], projects: [], inventories: [{ agent: "b", sections: [{ id: "skills", title: "Skills", read_from: "its skills folders", problem: null, count: 1, items: [{ name: "tidy", whose: "this project", what: "" }] }] }] } };
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  await hubAt(1400, "?tab=Pebble");
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const seat = () => [...document.querySelectorAll('.seat')].find((x) => x.querySelector('.nm').textContent === 'b');
    const t = document.createElement('template'); t.innerHTML = window.LG_SIGNS.PROG.spark.trim(); out.shape = seat().querySelector('.ico svg').outerHTML === t.content.firstChild.outerHTML;
    seat().querySelector('button.mchip').click(); await wait(300);
    out.names = [...document.querySelectorAll('.under .opt .n')].map((x) => x.textContent);
    out.now = [...document.querySelectorAll('.under .opt')].filter((o) => o.querySelector('.d b')).map((o) => o.querySelector('.n').textContent);
    out.buttons = [...document.querySelectorAll('.under .btn')].map((x) => x.textContent);
    document.querySelector('.under .qmark').click(); await wait(200);
    out.help = (document.querySelector('.under p.help') || {}).textContent || '';
    seat().querySelector('.pickme').click(); await wait(400);
    out.sections = [...document.querySelectorAll('#right section.sec')].map((x) => x.dataset.section);
    out.cmds = [...document.querySelectorAll('#right .cmd')].map((x) => x.textContent);
    } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const good = !r.error && r.shape && JSON.stringify(r.names) === '["small","large"]' && JSON.stringify(r.now) === '["large"]'
    && r.buttons.includes("Switch now") && r.buttons.includes("At its next start") && /types \/use and the model/.test(r.help)
    && r.sections.includes("inv-skills") && !r.sections.some((x) => /inv-(servers|hooks|plugins)/.test(x)) && (r.cmds.length === 0 || JSON.stringify(r.cmds) === '["/skills"]');
  return [good, JSON.stringify(r)];
});
// A redraw keeps the parts that look the same, and a kept button must still act on what is shown now: the
// model picked since, the question that took the place of one with the same words, and the agent now in
// view, though another has the same name. What a press sends is caught here and reaches no agent.
await test("hubacts: a button the redraw kept sends the model, the question and the agent shown now", async () => {
  const pebble = { kind_name: "Pebble", model: "large", model_name: "large", name: "twin", running: true };
  const asks = (check) => ({ needs_you: true, state: "needs-you", question: { certain: true, text: "Run it?", context: [], check,
    choices: [{ key: "1", typed: "1", label: "Yes", marked: true }, { key: "2", typed: "2", label: "No", marked: false }] } });
  const has = (agent, name) => ({ agent, sections: [{ id: "skills", title: "Skills", read_from: "its skills folders", problem: null, count: 1, items: [{ name, whose: "this project", what: "" }] }] });
  const agents = await ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((g) => g.state.agents)`);
  const key = (name) => agents.find((a) => a.name === name).key;
  const stage = { table: [PEBBLE], agents: { b: pebble, "claude-2": pebble, ask: { kind_name: "Pebble", ...asks("first") } },
    hub: { cost_on: true, plans: [], projects: [], inventories: [has(key("b"), "from-b"), has(key("claude-2"), "from-other")] } };
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  await hubAt(1400, "?tab=Pebble");
  const later = JSON.stringify({ ...stage, agents: { ...stage.agents, ask: { kind_name: "Pebble", ...asks("second") } } });
  const r = await ev(`(async () => { const until = async (what) => { for (let i = 0; i < 300; i++) { const got = what(); if (got) return got; await new Promise((d) => setTimeout(d, 50)); } throw new Error('never came: ' + what); };
    const out = { sent: [] }, real = window.fetch; try {
    window.fetch = (path, init) => { if (path !== 'send') return real(path, init); out.sent.push(JSON.parse(init.body)); return Promise.resolve(new Response(JSON.stringify({ outcome: 'sent', words: '' }), { status: 200 })); };
    const seats = (name) => [...document.querySelectorAll('.seat')].filter((x) => x.querySelector('.nm').textContent === name);
    const button = (words) => [...document.querySelectorAll('.under .btn')].find((b) => b.textContent === words);
    seats('twin')[0].querySelector('button.mchip').click();
    const small = await until(() => [...document.querySelectorAll('.under .opt')].find((o) => o.querySelector('.n').textContent === 'small'));
    small.click(); await until(() => document.querySelector('.under .opt[aria-checked=true] .n').textContent === 'small');
    button('At its next start').click();
    await until(() => out.sent.length === 1 && !document.querySelector('.under'));
    [...seats('ask')[0].querySelectorAll('.btn')].find((b) => b.textContent === 'Answer').click();
    await until(() => button('Yes'));
    sessionStorage.setItem('patch', ${JSON.stringify(later)});
    let reads = 0; const count = window.fetch; window.fetch = (path, init) => { if (String(path).startsWith('state')) reads++; return count(path, init); };
    await until(() => reads >= 2);
    button('Yes').click(); await until(() => out.sent.length === 2);
    out.cards = [];
    for (const seat of [0, 1]) {
      seats('twin')[seat].querySelector('.pickme').click();
      await until(() => seats('twin')[seat].classList.contains('on'));
      (await until(() => document.querySelector('[data-id="cmd:skills"]'))).click();
      out.cards.push(await until(() => { const m = /from-(b|other)/.exec((document.querySelector('[role=dialog]') || {}).innerText || ''); return m && m[0]; }));
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await until(() => document.querySelector('[role=dialog]').hidden);
    }
    } catch (e) { out.error = String(e); } window.fetch = real; return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const [model, answer] = r.sent;
  return [!r.error && model.next_model === "small" && answer.answer === "1" && answer.check === "second" && r.cards.join() === "from-b,from-other",
    JSON.stringify({ ...r, sent: r.sent.map(({ token, ...rest }) => rest) })];
});
// Codex lists the models its sign-in can use: the hub offers those by the names Codex shows, marks the one it runs
// by that name, and picks it by its id. With no list read, the typed name starts empty: the name an agent shows
// ("GPT-6.3-Astra") is not one Codex takes, and once filled in, it was sent as is.
const LISTED = { ...PEBBLE, name: "Codex", command: "codex", shape: "hex", model: { at_start: true, names: ["gpt-6.3-astra", "gpt-6-luna"],
  shown: { "gpt-6.3-astra": "GPT-6.3-Astra", "gpt-6-luna": "GPT-6-Luna" }, listed: true, live: null, resumes: true, read_from: null } };
await test("listed: Codex offers the models its own list names, by the names it shows, and a typed model starts empty", async () => {
  const look = async (table) => {
    await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify({ table, agents: { b: { kind_name: "Codex", model: "GPT-6-Luna", model_name: "GPT-6-Luna" } }, hub: { cost_on: true, plans: [], projects: [], inventories: [] } }))})`);
    await hubAt(1400, "?tab=Codex");
    return ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
      const seat = [...document.querySelectorAll('.seat')].find((x) => x.querySelector('.nm').textContent === 'b');
      seat.querySelector('button.mchip').click(); await wait(300);
      out.names = [...document.querySelectorAll('.under .opt .n')].map((x) => x.textContent);
      out.now = [...document.querySelectorAll('.under .opt')].filter((o) => o.querySelector('.d b')).map((o) => o.querySelector('.n').textContent);
      out.picked = [...document.querySelectorAll('.under .opt')].filter((o) => o.getAttribute('aria-checked') === 'true').map((o) => o.querySelector('.n').textContent);
      const typed = document.querySelector('.under .typed input'); out.typed = typed ? typed.value : null;
      } catch (e) { out.error = String(e); } return out; })()`);
  };
  const listed = await look([LISTED]);
  const unread = await look([{ ...LISTED, model: { ...LISTED.model, names: [], shown: {}, listed: false } }]);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const good = !listed.error && JSON.stringify(listed.names) === '["GPT-6.3-Astra","GPT-6-Luna"]' && JSON.stringify(listed.now) === '["GPT-6-Luna"]'
    && JSON.stringify(listed.picked) === '["GPT-6-Luna"]' && listed.typed === null && !unread.error && unread.typed === "" && unread.names.length === 0;
  return [good, JSON.stringify({ listed, unread })];
});
// The same control for every agent: Grok Build's long list is radio rows too, scrolling in its own box, with
// the model it runs first and marked.
await test("longlist: a list of sixty models is radio rows like the others, scrolls in its own box, and marks the one that runs", async () => {
  const names = Array.from({ length: 60 }, (_, i) => "m-" + i), grok = { ...LISTED, name: "Grok Build", command: "grok", shape: "prompt", model: { ...LISTED.model, names, shown: { "m-41": "Model 41" } } };
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify({ table: [grok], agents: { b: { kind_name: "Grok Build", model: "m-41", model_name: "Model 41" } }, hub: { cost_on: true, plans: [], projects: [], inventories: [] } }))})`);
  await hubAt(1400, "?tab=Grok%20Build");
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    [...document.querySelectorAll('.seat')].find((x) => x.querySelector('.nm').textContent === 'b').querySelector('button.mchip').click(); await wait(300);
    const rows = () => [...document.querySelectorAll('.under [role=radiogroup] [role=radio]')], box = () => document.querySelector('.under [role=radiogroup]');
    out.selects = document.querySelectorAll('.under select').length; out.rows = rows().length; out.first = rows()[0].innerText.replace(/\\s+/g, ' ').trim();
    out.high = Math.round(box().getBoundingClientRect().height); out.scrolls = box().scrollHeight > box().clientHeight;
    box().scrollTop = 900; await wait(50); const at = box().scrollTop; rows()[40].click(); await wait(300);
    out.stays = at > 0 && Math.abs(box().scrollTop - at) < 2; out.picked = rows().filter((x) => x.getAttribute('aria-checked') === 'true').length; out.on = rows()[40].getAttribute('aria-checked');
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  return [!r.error && r.selects === 0 && r.rows === 60 && r.first === "Model 41 now" && r.high <= 330 && r.scrolls && r.stays && r.picked === 1 && r.on === "true", JSON.stringify(r)];
});
// Every row keeps its tag, and a section's four states read apart: can't read, none found, has none of its own, waits for trust.
await test("skillstates: rows keep their tags, and can't read, none found, none of its own and waits for trust are worded apart", async () => {
  const stage = { agents: { b: { kind_name: "Codex" } },
    hub: { cost_on: true, plans: [], projects: [], inventories: [{ agent: "b", sections: [
      { id: "plugins", title: "Plugins", read_from: "", problem: "Its settings file could not be read.", count: null, items: [], state: "cant_read" },
      { id: "skills", title: "Skills", read_from: "its skills folders", problem: null, count: 2, state: "read", items: [{ name: "tidy", whose: "this project", what: "", tag: "This project" }, { name: "wide", whose: "its own folder", what: "", tag: "Everywhere" }] },
      { id: "hooks", title: "Hooks", read_from: "", problem: null, count: 0, items: [], state: "none_found" },
      { id: "servers", title: "Tool servers", read_from: "", problem: null, count: 1, state: "waits_for_trust", items: [{ name: "docs", whose: "this project", what: "waits for your approval", tag: "This project", waits_for_trust: true }] },
      { id: "tasks", title: "Scheduled tasks", read_from: "", problem: null, count: 0, items: [], state: "none_of_its_own", none_of_its_own: "Codex's command line has no scheduled tasks of its own: the ChatGPT app runs them." }] }] } };
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  await hubAt(1440, "?tab=Codex");
  const r = await ev(`(() => { const part = (id) => document.querySelector('[data-section=inv-' + id + ']');
    const st = (id) => [...(part(id) || document).querySelectorAll('[data-state]')].map((x) => x.dataset.state + ':' + x.innerText.replace(/\\s+/g, ' ').trim());
    return { tags: [...document.querySelectorAll('#right .it .tag')].map((t) => t.textContent), plugins: st('plugins'), hooks: st('hooks'), servers: st('servers'), tasks: st('tasks') }; })()`);
  await picture("skill-states-1440.png");
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const good = JSON.stringify([...r.tags].sort()) === '["Everywhere","This project","This project","Waits for trust"]'
    && r.tasks.length === 1 && /^ownless:Has none of its own\. .*no scheduled tasks of its own/.test(r.tasks[0])
    && JSON.stringify(r.hooks) === '["none:None found."]' && r.servers.length === 1 && /^trust:Waits for trust:/.test(r.servers[0])
    && r.plugins.length === 1 && /^cant:Can't read\./.test(r.plugins[0]) && !/from \./.test(r.plugins[0]);
  return [good, JSON.stringify(r)];
});
// The card holds the whole list, found in place; a list that can't be read says so there, and the four states stay apart.
await test("toolcard: a section's card lists everything, finds in place through redraws, says what can't be read, and gives the keyboard back", async () => {
  const items = Array.from({ length: 40 }, (_, i) => ({ name: "plug-" + i, whose: "its own folder", what: i === 33 ? "draws a lighthouse" : "", tag: "Everywhere" }));
  const stage = { agents: { b: { kind_name: "Codex", running: true } }, hub: { cost_on: true, plans: [], projects: [], inventories: [{ agent: "b", sections: [
    { id: "plugins", title: "Plugins", read_from: "its plugin folders", problem: null, count: 40, items },
    { id: "skills", title: "Skills", read_from: "", problem: "Its skills folder could not be read.", count: null, items: [] },
    { id: "hooks", title: "Hooks", read_from: "its settings", problem: null, count: 0, items: [] },
    { id: "servers", title: "Tool servers", read_from: "", problem: null, count: 0, items: [], none_of_its_own: "It has no tool servers of its own." }] }] } };
  const key = await ev(`fetch('state', { cache: 'no-store' }).then((r) => r.json()).then((g) => g.state.agents.find((x) => x.name === 'b').key)`);
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  await hubAt(1400, "?tab=Codex&seat=" + key);
  const look = `(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const card = document.getElementById('card'), open = async (cmd) => { [...document.querySelectorAll('button.cmd')].find((x) => x.textContent === cmd).click(); await wait(400); };
    const esc = async () => { document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await wait(300); };
    const states = () => [...card.querySelectorAll('[data-state]')].map((x) => x.dataset.state + ':' + x.innerText.replace(/\\s+/g, ' ').trim()), own = () => { const o = [...card.querySelectorAll('button')].find((x) => x.textContent === 'Open in its own screen'); return !!o && !o.disabled; };
    await open('/plugins'); const q = card.querySelector('input');
    out.rows = card.querySelectorAll('.it').length; out.focus = document.activeElement === q; out.behind = document.querySelector('.hub').inert;
    out.wide = document.documentElement.scrollWidth - innerWidth; const box = card.querySelector('.sheet').getBoundingClientRect(); out.inView = box.top >= 0 && box.bottom <= innerHeight + 1 && box.left >= 0 && box.right <= innerWidth + 1;
    q.value = 'Lighthouse'; q.dispatchEvent(new Event('input', { bubbles: true })); await wait(3800);
    out.found = [...card.querySelectorAll('.it .nm')].map((x) => x.textContent); out.count = card.querySelector('.field .n').textContent; out.kept = document.activeElement === q && q.value === 'Lighthouse';
    q.value = 'zzz'; q.dispatchEvent(new Event('input', { bubbles: true })); await wait(100); out.nothing = card.querySelector('.clist').innerText.trim();
    await esc(); await open('/plugins'); const q2 = card.querySelector('input'); out.again = q2.value + '|' + card.querySelectorAll('.it').length + '|' + card.querySelector('.field .n').textContent;
    await esc(); out.closed = card.hidden && !document.querySelector('.hub').inert; out.back = document.activeElement.textContent;
    await open('/skills'); out.cant = states(); out.cantOwn = own(); await esc();
    await open('/hooks'); out.none = states();
    // Opened after others, its button types its own command, once, and a refusal is said in the card.
    const real = window.fetch, sent = []; window.fetch = (u, o) => (u === 'send' ? (sent.push(JSON.parse(o.body).text), wait(300).then(() => new Response(JSON.stringify({ outcome: 'refused', words: 'Refused for this check.' })))) : real(u, o));
    const press = () => [...card.querySelectorAll('button')].find((x) => x.textContent === 'Open in its own screen').click(), why = card.querySelector('.own .why');
    press(); press(); await wait(900); window.fetch = real;
    out.typed = sent; out.refused = why.isConnected && why.textContent; out.live = own(); await esc();
    await open('/mcp'); out.ownless = states(); await esc();
  } catch (e) { out.error = String(e); } return out; })()`;
  const wide = await ev(look);
  await ev(`[...document.querySelectorAll('button.cmd')].find((x) => x.textContent === '/plugins').click()`); await sleep(500); await picture("tool-card-1400.png");
  await hubAt(375, "?tab=Codex&seat=" + key); const thin = await ev(look);
  await ev(`[...document.querySelectorAll('button.cmd')].find((x) => x.textContent === '/plugins').click()`); await sleep(500); await picture("tool-card-375.png");
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const fine = (r) => !r.error && r.rows === 40 && r.focus && r.behind && r.wide <= 0 && r.inView && JSON.stringify(r.found) === '["plug-33"]' && r.count === "1 of 40" && r.kept && r.again === "|40|40"
    && JSON.stringify(r.typed) === '["/hooks"]' && r.refused === "Refused for this check." && r.live
    && /Nothing here matches/.test(r.nothing) && r.closed && r.back === "/plugins" && r.cant.length === 1 && /^cant:Can't read\..*could not be read/.test(r.cant[0]) && r.cantOwn
    && JSON.stringify(r.none) === '["none:None found."]' && r.ownless.length === 1 && /^ownless:Has none of its own\./.test(r.ownless[0]);
  return [fine(wide) && fine(thin), JSON.stringify({ wide, thin })];
});
// What a program keeps where Lillignode cannot read it is said beside what is read, so a list is never taken as all.
await test("keptunread: a section with things read and things kept unread lists the first and says Can't read all of them", async () => {
  const stage = { agents: { b: { kind_name: "Grok Build" } },
    hub: { cost_on: true, plans: [], projects: [], inventories: [{ agent: "b", sections: [
      { id: "tasks", title: "Scheduled tasks", read_from: "", problem: null, count: 1, state: "read", kept_unread: "Grok Build keeps its own scheduled tasks (/loop) inside its background service, in no file Lillignode reads: Ctrl+G in its pane lists them.",
        items: [{ name: "ci.yml", whose: "this project", what: "a GitHub workflow", tag: "This project" }] }] }] } };
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  await hubAt(1440, "?tab=Grok%20Build");
  const r = await ev(`(() => { const part = document.querySelector('[data-section=inv-tasks]');
    return { rows: [...part.querySelectorAll('.it .nm')].map((x) => x.textContent), n: (part.querySelector('.sh .n') || {}).textContent,
      st: [...part.querySelectorAll('[data-state]')].map((x) => x.dataset.state + ':' + x.innerText.replace(/\\s+/g, ' ').trim()) }; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const good = JSON.stringify(r.rows) === '["ci.yml"]' && r.n === "1+?" && r.st.length === 1 && /^cant:Can't read all of them\..*Ctrl\+G/.test(r.st[0]);
  return [good, JSON.stringify(r)];
});
// Each program's tab, as its readers fill it: Claude Code's, Codex's and Grok Build's sections in one order, each
// in one of the hub's states, at desktop and phone width. Codex's plugins are read; its command line has no scheduled
// tasks of its own; Grok Build keeps its scheduled tasks unread, and its plan says when Lillignode last looked.
await test("equaltabs: each program's tab shows the same five sections, in one order, at desktop and phone width", async () => {
  const it = (name, whose, what, more = {}) => ({ name, whose, what, tag: whose === "this project" ? "This project" : "Everywhere", ...more });
  const sec = (id, title, items, more = {}) => ({ id, title, read_from: "its own files", problem: null, count: items.length, state: items.length ? "read" : "none_found", items, ...more });
  const five = (s) => [sec("skills", "Skills", s.skills), sec("plugins", "Plugins", s.plugins), sec("hooks", "Hooks", s.hooks), sec("servers", "Tool servers", s.servers), sec("tasks", "Scheduled tasks", s.tasks, s.tasksMore || {})];
  const stage = { ...HUB_STAGE, hub: { cost_on: true, read_at: Date.now(), projects: [], plans: [
      { vendor: "Anthropic", kind_name: "Claude Code", known: true, tier: "Max", as_of: -60000, read_from: "its status line", windows: [{ name: "5 hours", used_percent: 30, left_percent: 70, resets_at: 120 * 60000 }] },
      { vendor: "OpenAI", kind_name: "Codex", known: true, tier: "plus", as_of: -60000, read_from: "its session record", windows: [{ name: "5 hours", used_percent: 20, left_percent: 80, resets_at: 200 * 60000 }] },
      { vendor: "xAI", kind_name: "Grok Build", known: false, why: "Grok Build 2 does not write its plan's use where Lillignode can read it: /usage in its pane shows it", windows: [] }],
    inventories: [
      ...["tr", "claude-2"].map((agent) => ({ agent, sections: five({ skills: [it("review-pr", "its own folder", "")], plugins: [it("github@claude-plugins", "its own folder", "switched on")], hooks: [it("Stop", "its own folder", "runs 1 command")], servers: [it("files", "user", "on \u00b7 npx")], tasks: [it("nightly", "its own folder", "a scheduled task")] }) })),
      { agent: "st", sections: five({ skills: [it("tidy", "its own folder", "")], plugins: [it("github@curated", "its own folder", "installed"), it("pages@curated", "its own folder", "installed, switched off")], hooks: [it("PermissionRequest", "its own folder", "runs 1 command"), it("Stop", "this project", "runs 2 commands", { waits_for_trust: true })], servers: [it("files", "user", "on \u00b7 npx")], tasks: [],
        tasksMore: { state: "none_of_its_own", count: null, none_of_its_own: "Codex's command line has no scheduled tasks of its own: the ChatGPT app runs them." } }) },
      { agent: "ask", sections: five({ skills: [it("tidy", "its own folder", "")], plugins: [it("deploy-tools", "its own folder", "turned on"), it("team-tools", "this project", "turned on", { waits_for_trust: true })], hooks: [it("PreToolUse", "its own folder", "runs 1 command")], servers: [it("search", "project", "waits for your approval \u00b7 uvx", { waits_for_trust: true })], tasks: [it("ci.yml", "this project", "a GitHub workflow")],
        tasksMore: { kept_unread: "Grok Build keeps its own scheduled tasks (/loop) inside its background service, in no file Lillignode reads: Ctrl+G in its pane lists them." } }) }] } };
  await ev(`localStorage.removeItem('hub-shut'); sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  const out = {};
  for (const w of [1440, 390]) for (const kind of ["Claude Code", "Codex", "Grok Build"]) {
    await hubAt(w, "?tab=" + encodeURIComponent(kind));
    out[w + " " + kind] = await ev(`(() => { const secs = [...document.querySelectorAll('#right section.sec')].filter((s) => s.dataset.section.startsWith('inv-'));
      return { order: secs.map((s) => s.dataset.section).sort(), states: Object.fromEntries(secs.map((s) => [s.dataset.section, [...s.querySelectorAll('[data-state]')].map((x) => x.dataset.state).join('+')])),
        wide: document.documentElement.scrollWidth > innerWidth, looked: [...new Set([...document.querySelectorAll('.ub')].filter((b) => b.querySelector('.looked')).map((b) => b.querySelector('.uh b').textContent))] }; })()`);
    await picture("equal-" + kind.split(" ")[0].toLowerCase() + "-" + w + ".png", { captureBeyondViewport: true });
  }
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const order = JSON.stringify(out["1440 Claude Code"].order);
  const good = Object.values(out).every((r) => JSON.stringify(r.order) === order && r.order.length === 5 && !r.wide)
    && ["1440", "390"].every((w) => out[w + " Codex"].states["inv-tasks"] === "ownless" && out[w + " Grok Build"].states["inv-tasks"] === "cant"
      && out[w + " Codex"].states["inv-plugins"] === "" && out[w + " Grok Build"].states["inv-plugins"] === "trust") && Object.values(out).every((r) => JSON.stringify(r.looked) === '["Grok Build"]');
  return [good, JSON.stringify(out)];
});
// A slow machine's first answer can take longer than any fixed wait: the hub's checks wait for it.
await test("slowhub: the hub is looked at only once it is drawn, however late its first answer", async () => {
  await ev(`sessionStorage.setItem('patch', '{"late": 6000}')`);
  await hubAt(1440); const parts = await ev(`document.querySelectorAll('#right section.sec').length`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  return [parts > 0, "parts drawn: " + parts];
});
// The same for the page, whose first word is held back for 6 seconds here.
await test("slowpage: the page is looked at only once it is drawn, however late its first state", async () => {
  await ev(`sessionStorage.setItem('patch', '{"late": 6000}')`);
  await backToPage(); const rows = await ev(`document.querySelectorAll('#side .arow').length`);
  // Asked while the page has no body yet, as right after a navigation, it waits for one too.
  const waited = await ev(`(async () => { const body = document.body; body.remove(); let back = false;
    setTimeout(() => { document.documentElement.append(body); back = true; }, 200); await ${PAGE_DRAWN}; return back; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  return [rows > 0 && waited === true, "agents in the list: " + rows + ", waited for a body: " + (waited === true)];
});
// Two seats of one kind, one whose hooks and tool servers read none and one whose cannot be read: each
// section shows one state, Can't read, and its words and Unknown do not overlap, narrow or wide.
await test("onestate: a section one seat cannot read shows Can't read alone, with nothing drawn over its words", async () => {
  const sec = (id, title, cant) => cant
    ? { id, title, read_from: "", problem: "Its settings file could not be read.", count: null, items: [], state: "cant_read" }
    : { id, title, read_from: "its settings files", problem: null, count: 0, items: [], state: "none_found" };
  const stage = { agents: { a: { kind_name: "Grok Build" }, b: { kind_name: "Grok Build" } },
    hub: { cost_on: true, plans: [], projects: [], inventories: [
      { agent: "a", sections: [sec("hooks", "Hooks", false), sec("servers", "Tool servers", false)] },
      { agent: "b", sections: [sec("hooks", "Hooks", true), sec("servers", "Tool servers", true)] }] } };
  await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
  const seen = {};
  for (const w of [1440, 420]) {
    await hubAt(w, "?tab=Grok%20Build");
    await until(`!!document.querySelector('[data-section=inv-servers]')`);
    seen[w] = await ev(`(() => { const part = (id) => document.querySelector('[data-section=inv-' + id + ']');
      const over = (x, y) => { const p = x.getBoundingClientRect(), q = y.getBoundingClientRect(); return p.width > 0 && q.width > 0 && p.left < q.right && q.left < p.right && p.top < q.bottom && q.top < p.bottom; };
      const one = (id) => { const s = part(id); if (!s) return null; const st = [...s.querySelectorAll('[data-state]')].map((x) => x.dataset.state);
        const c = s.querySelector('[data-state=cant]'); const b = c && c.querySelector('b'), u = c && c.querySelector('.unkw');
        return { st, overlap: !!(b && u && over(b, u)) }; };
      return { hooks: one('hooks'), servers: one('servers') }; })()`);
    await ev(`(() => { const s = document.querySelector('[data-section=inv-hooks]'); if (s) s.scrollIntoView({ block: 'center' }); })()`);
    await picture("hub-one-state-" + w + ".png");
  }
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const good = Object.values(seen).every((r) => ["hooks", "servers"].every((id) => r[id] && JSON.stringify(r[id].st) === '["cant"]' && !r[id].overlap));
  return [good, JSON.stringify(seen)];
});
// A "?" note is closed on each visit: opened, then the page loaded again, none is open (hub and page).
await test("notes: a \"?\" opened on the hub or the page is closed again on the next visit", async () => {
  await hubAt(1400);
  const opened = await ev(`(async () => { for (const q of document.querySelectorAll('.qmark')) q.click(); await new Promise((d) => setTimeout(d, 300)); return document.querySelectorAll('.qmark[aria-expanded="true"]').length; })()`);
  await send("Page.reload"); await sleep(3500);
  const hubAfter = await ev(`document.querySelectorAll('.qmark[aria-expanded="true"]').length`);
  await backToPage();
  await ev(`document.getElementById('qbtn').click()`); await sleep(400);
  const pageOpen = await ev(`!document.getElementById('help').hidden`);
  await send("Page.reload"); await sleep(4000); await ev(LEAVE);
  const pageAfter = await ev(`!document.getElementById('help').hidden`);
  return [opened > 0 && hubAfter === 0 && pageOpen && !pageAfter, JSON.stringify({ opened, hubAfter, pageOpen, pageAfter })];
});
// Plans report as many windows as they have: one, three. Each is drawn, the strip at the top takes the tightest.
for (const w of [1400, 320]) {
  await test("hubwindows" + w + ": a plan with one window and one with three, each drawn, at " + w + " wide", async () => {
    const stage = { hub: { cost_on: true, projects: [], inventories: [], plans: [
      { vendor: "xAI", kind_name: "Grok Build", known: true, tier: "SuperGrok", as_of: -60000, read_from: "its own log", windows: [{ name: "period", used_percent: 12, left_percent: 88, resets_at: null }] },
      { vendor: "OpenAI", kind_name: "Codex", known: true, tier: "pro", as_of: -60000, read_from: "its own session files",
        windows: [{ name: "5 hours", used_percent: 20, left_percent: 80, resets_at: 200 * 60000 }, { name: "week", used_percent: 55, left_percent: 45, resets_at: 4 * 86400000 }, { name: "month", used_percent: 91, left_percent: 9, resets_at: 20 * 86400000 }] }] } };
    await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(stage))})`);
    await hubAt(w);
    const r = await ev(`(() => { const out = { sw: document.documentElement.scrollWidth, iw: window.innerWidth };
      const blocks = [...document.querySelectorAll('[data-section=usage] .ub')];
      out.wins = blocks.map((b) => b.querySelectorAll('.win').length);
      out.strip = document.querySelectorAll('#glance .one').length;
      out.tightest = [...document.querySelectorAll('#glance .mini i')].map((i) => i.style.width);
      return out; })()`);
    await ev(`sessionStorage.removeItem('patch')`); await backToPage();
    return [r.sw <= r.iw && JSON.stringify(r.wins) === "[1,3]" && r.strip === 2 && JSON.stringify(r.tightest) === '["12%","91%"]', JSON.stringify(r)];
  });
}
for (const w of [1400, 520, 320]) {
  await test("hub" + w + ": the hub at " + w + " wide, no sideways scroll, orange and teal only where they mean", async () => {
    await hubAt(w);
    const r = await ev(`({ sw: document.documentElement.scrollWidth, iw: window.innerWidth, seats: document.querySelectorAll(".seat").length, cards: document.querySelectorAll(".seats > .seat").length, secs: document.querySelectorAll("section.sec").length })`);
    const hues = await ev(HUE_CHECK);
    await picture("hub-" + w + ".png", { captureBeyondViewport: true });
    await backToPage();
    return [r.sw <= r.iw && r.seats > 0 && r.cards === r.seats && r.secs >= 2 && !hues, JSON.stringify(r) + (hues ? " hues: " + hues : "")];
  });
}
// The layout: no width cap; the seats a band of cards, each with its status word; usage a strip, the plans side
// by side and then tokens by agent, never a cost heading; its things in columns. No sideways scroll.
for (const w of [1100, 1440, 2560]) {
  await test("hubB" + w + ": the layout at " + w + " wide: cards with a word each, plans side by side, tokens and no Cost, things in columns", async () => {
    await ev(`sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(HUB_STAGE))})`);
    await hubAt(w, "?tab=Claude%20Code");
    const r = await ev(`(() => { const out = { sw: document.documentElement.scrollWidth, iw: window.innerWidth }; try {
      out.main = Math.round(document.querySelector('main.hub').getBoundingClientRect().width);
      const cards = [...document.querySelectorAll('.seats > .seat')];
      out.cards = cards.length; out.seats = document.querySelectorAll('.seat').length;
      out.wordless = cards.filter((c) => !((c.querySelector('.wd') || c.querySelector('.kd') || {}).textContent || '').trim()).map((c) => (c.querySelector('.nm') || {}).textContent);
      const rows = new Set(cards.map((c) => Math.round(c.getBoundingClientRect().top))); out.cardRows = rows.size;
      const strip = document.querySelector('[data-section=usage] .ustrip'); out.strip = !!strip;
      const ubs = strip ? [...strip.querySelectorAll(':scope > .ub')] : []; out.plans = ubs.length;
      out.sideBySide = ubs.length > 1 && Math.round(ubs[0].getBoundingClientRect().top) === Math.round(ubs[1].getBoundingClientRect().top);
      const use = document.querySelector('[data-section=usage]').innerText; out.tokens = /tokens/.test(use); out.cost = /Cost/.test(use);
      // Its things in fixed columns: as many 380px ones as fit, up to three.
      out.cols = document.querySelectorAll('#right > .mcol').length;
      out.want = Math.max(1, Math.min(3, Math.floor((document.getElementById('right').clientWidth + 28) / 408)));
    } catch (e) { out.error = String(e); } return out; })()`);
    await picture("hubB-" + w + ".png", { captureBeyondViewport: true });
    await ev(`sessionStorage.removeItem('patch')`); await backToPage();
    const good = !r.error && r.sw <= r.iw && r.main >= r.iw - 60 && r.cards === r.seats && r.cards > 0 && !r.wordless.length
      && r.cardRows < r.cards && r.strip && r.plans === 3 && r.sideBySide && r.tokens && !r.cost && r.cols === r.want;
    return [good, JSON.stringify(r)];
  });
}
// One source for a seat's model: a seat whose model is not read says so on its card with the engine's why,
// in place, and the header on the main page says the same words.
await test("mwhy: a model not read says so shortly in the header, with why on the hub card and on the header's hover", async () => {
  await hubAt(1440);
  await sleep(1200);
  const r = await ev(`(() => { const c = [...document.querySelectorAll('.seat')].find((x) => (x.querySelector('.nm') || {}).textContent === 'b');
    return c ? { chip: (c.querySelector('.mchip .m') || {}).textContent, why: (c.querySelector('.mdlc .why') || {}).textContent || '',
      unk: [...document.querySelectorAll('.unkw')].filter((u) => !u.querySelector('.why')).length } : null; })()`);
  await backToPage();
  // The header says it in three words, and the why is on it for whoever points at it.
  const head = await ev(`[...document.querySelectorAll('.dim.model')].map((e) => e.textContent + ' (' + e.title + ')').join(' | ')`);
  const good = r && r.chip === 'model not read' && r.why.length > 10 && /model not read \(/.test(head || '') && (head || '').includes(r.why) && r.unk === 0;
  return [good, JSON.stringify(r) + " head: " + head];
});
// A seat at its program's own start question reads Needs you and says what it waits for, on its card and
// its Agents tile; nothing is answered for the person.
await test("waits: a seat at its program's start question reads Needs you and names the question", async () => {
  await hubAt(1440);
  await sleep(1500);
  const r = await ev(`(() => { const c = [...document.querySelectorAll('.seat')].find((x) => (x.querySelector('.nm') || {}).textContent === 'gt');
    return c ? { word: (c.querySelector('.wd') || {}).textContent, waits: (c.querySelector('.waits') || {}).textContent || '' } : null; })()`);
  await backToPage();
  const good = r && r.word === 'Needs you' && /Do you trust the contents of this directory\?/.test(r.waits);
  return [good, JSON.stringify(r)];
});
// A menu whose heading asks nothing: its own words on the Agents tile, the hub and the Board card, which
// still offers only the agent's pane. "question" alone, or "could not read", says nothing about it.
await test("menu: a menu with no question mark shows its own words on the tile and on its Board card", async () => {
  if (!only.includes("menu")) return [null, "it needs one more agent: run it alone: node checks/page/next-check.mjs <pictures> menu"];
  const wants = /Update available · 0\.175\.0 → 0\.177\.0/;
  await away(); await ev("window.__leaveHome()"); await sleep(300);
  const at = await rowAt("up"); await mouse(at.x, at.y); await sleep(900);
  const card = await ev(`(() => { const c = [...document.querySelectorAll('#board .qcard')].find((x) => /Open up/.test(x.textContent)); return c ? { text: c.textContent, buttons: [...c.querySelectorAll('button')].map((b) => b.textContent.trim()) } : null; })()`);
  // The Agents view is off by default: turned on for this look when it is off, and put back.
  const tile = await ev(`(async () => {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms)), was = !document.querySelector('#side .sidehead').hidden;
    const flip = async () => { document.getElementById('qbtn').click(); await wait(300); document.querySelector('#help .sw[aria-label="Agents view"]').click(); await wait(200); document.getElementById('help').hidden = true; };
    if (!was) await flip();
    const open = [...document.querySelectorAll('#side .sidehead button')].find((b) => b.textContent === 'Agents');
    open.click(); await wait(900);
    const said = [...document.querySelectorAll('#tiles .gtile .word.need')].map((x) => x.textContent);
    open.click(); await wait(200); if (!was) await flip();
    return said;
  })()`);
  const good = (tile || []).some((t) => wants.test(t)) && card && wants.test(card.text) && card.buttons.join("|") === "Open up";
  return [good, JSON.stringify({ tile, card })];
});
// Where every box on the hub is, as one string: a "?" note or a closed section must not change it.
const HUB_BOXES = `[...document.querySelectorAll('section.sec, .seat, .ub, .trow, .tf, .it')].map((e) => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map(Math.round).join(','); }).join(' ')`;
// A "?" opens its note over the page, beside its own "?",
// and nothing on the page moves. One note at a time; Esc puts it away.
for (const w of [1440, 320]) await test("qnote" + w + ": a \"?\" opens its note over the page beside its section, and nothing moves, at " + w + " wide", async () => {
  await ev(`localStorage.removeItem('hub-shut'); sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(HUB_STAGE))})`);
  await hubAt(w);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const boxes = () => ${HUB_BOXES};
    const before = boxes();
    const q = document.querySelector('[data-section=usage] .sh .qmark'), qb = q.getBoundingClientRect();
    q.click(); await wait(300);
    out.moved = boxes() !== before;
    const n = document.querySelector('.note');
    out.note = !!n && n.getClientRects().length > 0 && /Each plan/.test(n.textContent);
    if (n) { const nb = n.getBoundingClientRect(); out.near = nb.top >= qb.bottom - 1 && nb.top - qb.bottom < 24 && nb.left >= 0 && nb.right <= innerWidth; }
    out.expanded = document.querySelector('[data-section=usage] .sh .qmark').getAttribute('aria-expanded');
    // A note put away fades out as a copy of itself: the copy is not a note still open, and is waited out.
    const notes = () => document.querySelectorAll('.note:not(.flow-gone)');
    const until = async (find) => { const end = Date.now() + 3000; while (!find() && Date.now() < end) await wait(50); };
    document.querySelector('[data-section=seats] .sh .qmark').click(); await until(() => /Each agent here/.test((notes()[0] || {}).textContent || ''));
    out.open = notes().length;
    out.seatsNote = /Each agent here/.test((notes()[0] || {}).textContent || '');
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await until(() => !document.querySelector('.note'));
    out.afterEsc = document.querySelectorAll('.note').length;
    out.movedAfter = boxes() !== before;
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  const good = !r.error && !r.moved && r.note && r.near && r.expanded === "true" && r.open === 1 && r.seatsNote && r.afterEsc === 0 && !r.movedAfter;
  return [good, JSON.stringify(r)];
});
// One usage view: no Glance and Detail switch, and every plan
// drawn in full even where this browser had kept Glance.
await test("oneuse: Usage has one view, with no Glance and Detail switch", async () => {
  await ev(`localStorage.setItem('hub-level', 'glance'); sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(HUB_STAGE))})`);
  await hubAt(1440);
  const r = await ev(`({ lvl: !!document.querySelector('.lvl'), words: [...document.querySelectorAll('button')].filter((b) => /^(Glance|Detail)$/.test(b.textContent.trim())).length,
    plans: document.querySelectorAll('[data-section=usage] .ub').length, rows: document.querySelectorAll('.glrow').length })`);
  await ev(`sessionStorage.removeItem('patch'); localStorage.removeItem('hub-level')`); await backToPage();
  return [!r.lvl && r.words === 0 && r.plans === 3 && r.rows === 0, JSON.stringify(r)];
});
// A section keeps its column, and its place,
// when another section closes or opens.
await test("opensnow: what sits under a section goes down as soon as the section opens, and waits only while one closes", async () => {
  await stageTabs(); await hubAt(1440, "?tab=Claude%20Code");
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)), out = {};
    const press = async (what) => { [...document.querySelectorAll('button.tg')].find((b) => b.textContent.startsWith('Seats')).click();
      out[what] = document.getElementById('right').getAnimations().filter((a) => a.id === 'flow-move').map((a) => Number(a.effect.getTiming().delay)); await wait(900); };
    await press('close'); await press('open'); return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  return [r.close.length === 1 && r.close[0] > 0 && r.open.length === 1 && r.open[0] === 0, JSON.stringify(r)];
});
await test("colkeep: a section keeps its column when another closes or opens", async () => {
  await ev(`localStorage.removeItem('hub-shut'); sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(HUB_STAGE))})`);
  await hubAt(1440, "?tab=Claude%20Code");
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const where = () => Object.fromEntries([...document.querySelectorAll('#right section.sec')].map((s) => [s.dataset.section, Math.round(s.getBoundingClientRect().left)]));
    const flip = async (id) => { document.querySelector('[data-section="' + id + '"] .tg').click(); await wait(300); };
    out.before = where();
    const moved = [];
    for (const id of Object.keys(out.before)) {
      await flip(id); const shut = where(); await flip(id); const back = where();
      for (const [k, x] of Object.entries(out.before)) if (shut[k] !== x || back[k] !== x) moved.push(id + ' moved ' + k);
    }
    out.moved = moved;
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch'); localStorage.removeItem('hub-shut')`); await backToPage();
  const cols = new Set(Object.values(r.before || {}));
  return [!r.error && Object.keys(r.before || {}).length >= 3 && cols.size >= 2 && !r.moved.length, JSON.stringify(r)];
});

// The hub reads Lillignode every 3 seconds. A text box being typed in stays the same element through
// that: its text, its selection and the keyboard. b is given Codex's row, so its model is typed.
await test("hubtext: a hub text box keeps its text, its selection and the keyboard across the hub's readings", async () => {
  await ev(`localStorage.removeItem('hub-shut'); sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify({ agents: { b: { kind_name: "Codex" } } }))})`);
  await hubAt(1400, "?tab=Codex");
  try {
    const opened = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
      const seat = [...document.querySelectorAll('.seat')].find((x) => (x.querySelector('.nm') || {}).textContent === 'b');
      const chip = seat && seat.querySelector('button.mchip'); if (!chip) return false; chip.click(); await wait(300);
      const box = document.querySelector('.under input[data-focus]'); if (!box) return false;
      box.value = ''; box.focus(); return document.activeElement === box; })()`);
    if (!opened) return [false, "no model box to type in under b"];
    await send("Input.insertText", { text: "gpt-check" });
    await ev(`(() => { const box = document.activeElement; box.setSelectionRange(2, 5); window.__box = box; })()`);
    // Two readings.
    await sleep(7000);
    const r = await ev(`(() => { const box = document.querySelector('.under input[data-focus]');
      return { same: box === window.__box, text: box && box.value, has: document.activeElement === window.__box, sel: box ? [box.selectionStart, box.selectionEnd] : null }; })()`);
    return [r.same && r.text === "gpt-check" && r.has && JSON.stringify(r.sel) === "[2,5]", JSON.stringify(r)];
  } finally {
    await ev(`sessionStorage.removeItem('patch')`); await backToPage();
  }
});

// One source for a plan: what the hub reads for a vendor is what the Usage popover says for it.
await test("p2: the Usage popover and the hub say the same of a plan, from one source", async () => {
  await patched({ agents: { tr: { vendor: "Anthropic" } }, hub: { cost_on: true, projects: [], inventories: [], plans: [
    { vendor: "Anthropic", kind_name: "Claude Code", known: true, tier: "max", as_of: -60000, read_from: "its status line", windows: [{ name: "5 hours", used_percent: 37, left_percent: 63, resets_at: null }] }] } });
  const r = await ev(`(async () => { const out = {}; try {
    window.__leaveHome(); const b = document.getElementById('plan'); b.click(); await new Promise((d) => setTimeout(d, 300));
    const pop = document.getElementById('planpop'); out.text = pop ? pop.innerText.replace(/\s+/g, ' ') : null; b.click();
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  return [!r.error && /Anthropic[^]*63% left/.test(r.text || "") && !/Anthropic[^]{0,30}not reported/.test(r.text || ""), JSON.stringify(r)];
});

// The popover's tokens are the hub's, agent by agent; an agent not read says why, never 0.
const popText = `(async () => { const out = {}; try {
    window.__leaveHome(); const b = document.getElementById('plan'); b.click(); await new Promise((d) => setTimeout(d, 300));
    const pop = document.getElementById('planpop'); out.text = pop ? pop.innerText.replace(/\\s+/g, ' ') : null; b.click();
  } catch (e) { out.error = String(e); } return out; })()`;
await test("p3: the Usage popover shows each agent's tokens from the hub, and why where none", async () => {
  await patched({ agents: { tr: { vendor: "Anthropic" } }, hub: { cost_on: true, inventories: [], plans: [
    { vendor: "Anthropic", kind_name: "Claude Code", known: true, tier: null, as_of: -60000, read_from: "its status line", windows: [{ name: "5 hours", used_percent: 24, left_percent: 76, resets_at: null }] }],
    projects: [{ folder: "work", agents: [{ agent: "tr", name: "tr", kind_name: "Claude Code", tokens: 111150, why: null, read_from: "its record", dollars: null }] }] } });
  const r = await ev(popText);
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  return [!r.error && /76% left/.test(r.text || "") && /tr 111,150 tokens/.test(r.text || ""), JSON.stringify(r)];
});

// The hub off because the settings file was not used: the popover says so and gives the file's problem, not just "not reported".
await test("p4: with the hub off, the Usage popover says why and what to do", async () => {
  await patched({ hub: null, settings_problem: "Settings not used; to fix: correct line 1, column 143: invalid escape." });
  const r = await ev(popText);
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  return [!r.error && /agent hub is off/.test(r.text || "") && /column 143/.test(r.text || ""), JSON.stringify(r)];
});

// A Done row says what it is (an agent that reported Done, with no result record), never "finished" over
// the word Done again; and the dot on an agent's row has its word beside it, in view.
await test("dn: a Done row says what it was, and a row's dot has its word in view", async () => {
  await patched({ agents: { ask: { state: "done", words: "Done", reported_at: Date.now() - 120000, running: true } } });
  const r = await ev(`(async () => { const out = {}; try {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    window.__leaveHome(); document.body.classList.remove('view-agent'); document.body.classList.add('view-board'); await wait(300);
    const tab = [...document.querySelectorAll('#board .rtabs button, .rtabs button')].find((x) => /^Done/.test(x.textContent)); if (tab) tab.click(); await wait(400);
    const row = [...document.querySelectorAll('.work.done .li')].find((x) => /^ask (finished|reports)/.test(x.textContent));
    out.row = row ? row.textContent : null;
    out.rows = [...document.querySelectorAll('#side .arow')].map((r) => { const sg = r.querySelector('.sg'); const w = r.querySelector('.stw'); return { name: (r.querySelector('.nm') || {}).textContent, title: sg && sg.title, word: w ? w.textContent : null, shown: !!w && w.getBoundingClientRect().width > 0 }; });
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  const fine = !r.error && r.row && !/finished/.test(r.row) && /reports Done/.test(r.row) && /sent no result record/.test(r.row)
    && r.rows.length > 0 && r.rows.every((x) => x.word === x.title && x.shown);
  return [fine, JSON.stringify(r)];
});

// The Done list's marks, text colour only: a solid disc and a bold title while unread, a small disc once
// opened, a tick once accepted, a turned-back arrow once sent back. Which answer a record got comes from
// Lillignode's state, not this browser, so the marks show in any browser. No stopped mark: nothing stopped is
// ever in Done. The header still says "1 new".
await test("mk: Done rows carry their mark, in the text's colour, and the header still says 1 new", async () => {
  const fin = (id, title, st, answer = null) => ({ id, to: "you", from: "a", words: title, state: st, made_at: -60000, check: "x", answer, extra: { finished: { asked: "fix it", waits: true } } });
  await ev(`localStorage.setItem('lillignode.seen', JSON.stringify(['r-seen', 'r-acc', 'r-back'])); localStorage.removeItem('lillignode.answered')`);
  await patched({ handoffs: { cards: [fin("r-new", "Unread work", "waiting"), fin("r-seen", "Opened work", "waiting"), fin("r-acc", "Accepted work", "dismissed", "accept"), fin("r-back", "Returned work", "dismissed", "send-back")] } });
  const r = await ev(`(async () => { const out = {}; try {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    window.__leaveHome(); document.body.classList.remove('view-agent'); document.body.classList.add('view-board'); await wait(300);
    const tab = [...document.querySelectorAll('#board .rtabs button')].find((x) => /^Done/.test(x.textContent)); if (tab) tab.click(); await wait(400);
    out.rows = [...document.querySelectorAll('.work.done .li.rec-line')].map((li) => { const mk = li.querySelector('.mk'), b = li.querySelector('.wk b');
      return { t: b ? b.firstChild.textContent : null, mark: mk ? mk.dataset.mark : null, weight: b ? getComputedStyle(b).fontWeight : null, same: mk ? getComputedStyle(mk).color === getComputedStyle(li).color : false }; });
    out.stopped = !!document.querySelector('.work.done .mk[data-mark=stopped]');
    const f = document.getElementById('fresh'); out.fresh = f && !f.hidden ? f.textContent.replace(/\\s+/g, ' ').trim() : null;
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  const by = (t) => (r.rows || []).find((x) => x.t === t) || {};
  const good = !r.error && by("Unread work").mark === "new" && Number(by("Unread work").weight) >= 600 && by("Opened work").mark === "seen" && Number(by("Opened work").weight) < 600
    && by("Accepted work").mark === "accepted" && by("Returned work").mark === "back" && (r.rows || []).every((x) => x.same) && !r.stopped && /^1\s*new$/.test(r.fresh || "");
  return [good, JSON.stringify(r)];
});

// An agent's name is never cut short by its status: whole at desktop and phone width with every status word, and
// the word stays in view beside its sign. A very long name ends in an ellipsis and is whole in the row's title.
await test("names: an agent's name shows whole in the list with every status word, at desktop and phone width", async () => {
  const LONG = "a-very-long-name-for-an-agent-32";
  const out = {};
  await patched({ agents: { b: { name: LONG, label: LONG + " (w2)" } } }); await openProj(keyOf("w2"));
  for (const [w, high] of [[1400, 900], [375, 812]]) {
    await send("Emulation.setDeviceMetricsOverride", { width: w, height: high, deviceScaleFactor: 1, mobile: w < 768 });
    await ev(LEAVE); await ev(`document.body.classList.remove('view-agent', 'view-board')`); await sleep(600);
    out[w] = await ev(`(() => { const res = { words: [], cut: [] };
      const rows = [...document.querySelectorAll('#side .arow')], long = rows.find((r) => r.querySelector('.nm').textContent === ${JSON.stringify(LONG)}), row = rows.find((r) => r !== long); if (!row || !long) return { error: 'no rows' };
      const ln = long.querySelector('.nm'); res.long = { cut: ln.scrollWidth > ln.clientWidth, title: long.title, word: long.querySelector('.stw').getBoundingClientRect().right <= long.getBoundingClientRect().right };
      const nm = row.querySelector('.nm'), stw = row.querySelector('.stw'), age = row.querySelector('.age'), was = [nm.textContent, stw.textContent, age.textContent];
      age.textContent = '59m';
      for (const word of Object.values(window.LG_SIGNS.WORD)) for (const name of ['codex-2', 'grok-2', 'claude-code-2']) {
        nm.textContent = name; stw.textContent = word; const at = row.getBoundingClientRect();
        if (nm.scrollWidth > nm.clientWidth || stw.getBoundingClientRect().right > at.right || age.getBoundingClientRect().right > at.right || stw.getBoundingClientRect().width < 10) res.cut.push(name + ' / ' + word);
        res.words.push(word); }
      [nm.textContent, stw.textContent, age.textContent] = was;
      res.high = Math.round(row.getBoundingClientRect().height); return res; })()`);
    await picture("names-" + w + ".png");
  }
  await send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  const good = Object.values(out).every((r) => !r.error && r.words.length === 24 && !r.cut.length && r.long.word && r.long.title.startsWith(LONG)) && out[1400].long.cut;
  return [good, JSON.stringify(out)];
});

// An approved hand-off goes at once: its card counts nothing down, and says it was sent. Only one that waits for
// a line the person has not finished offers Undo.
await test("handnow: an approved hand-off shows no countdown, waits only for an unfinished line, with Undo, and says it was sent", async () => {
  const card = (id, words, more) => ({ id, to: "b", to_label: "b (w2)", from: "tr", words, made_at: -60000, check: "x", ...more });
  await patched({ handoffs: { cards: [card("h-go", "Going", { state: "held" }), card("h-wait", "Waiting", { state: "held", waiting_for: "b (w2)" }), card("h-sent", "Sent", { state: "sent", sent_to: "b (w2)", sent_at: -1000 })] } });
  await openProj(keyOf("w2"));
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); document.body.classList.remove('view-agent'); document.body.classList.add('view-board'); await wait(500);
    const rows = [...document.querySelectorAll('#board .note, #board .receipt')], of = (re) => { const x = rows.find((y) => re.test(y.textContent)); return x ? { text: x.querySelector('.grow').textContent, buttons: [...x.querySelectorAll('button')].map((b) => b.textContent) } : null; };
    return { going: of(/Sending to/), waiting: of(/unfinished line/), sent: of(/→/), bars: document.querySelectorAll('#board .receipt .bar').length }; })()`);
  await ev(`sessionStorage.removeItem('patch')`); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  const good = r.going && r.going.text === "Sending to b (w2)" && !r.going.buttons.length && r.waiting && r.waiting.text === "Waiting: you have an unfinished line in b (w2)" && JSON.stringify(r.waiting.buttons) === '["Undo"]'
    && r.sent && r.sent.text === "tr → b (w2) · sent" && r.bars === 0;
  return [good, JSON.stringify(r)];
});

// With "page_can_start" off, a card that asks for agents offers no button that starts one, and says why.
await test("nostart: a card that asks for agents offers only Not now where the page may not start any", async () => {
  const card = { id: "h-start", to: "you", from: "a (w1)", words: "Start 2 more agents\n\nFor the tests.", made_at: -60000, check: "x", state: "waiting", extra: { start: [{ kind: "Codex" }, { kind: "Claude Code" }] } };
  const seen = {};
  for (const no_start of [false, true]) {
    await patched({ no_start, handoffs: { cards: [card] } });
    seen[no_start] = await ev(`(() => { document.body.classList.remove('view-agent'); document.body.classList.add('view-board');
      const c = document.querySelector('#board .card[data-id="h-start"]');
      return c && { acts: [...c.querySelectorAll('.acts button')].map((b) => b.textContent), why: (c.querySelector('.bad') || {}).textContent || '' }; })()`);
  }
  await patched({});
  const good = seen[false] && seen[false].acts.join() === "Add all 2 to crew,Add 1 now,Not now" && !seen[false].why
    && seen[true] && seen[true].acts.join() === "Not now" && /page_can_start/.test(seen[true].why);
  return [good, JSON.stringify(seen)];
});

// The paper crosses from the sender's gnome to the receiver's as an approved hand-off goes, and is gone after.
await test("handpass: in the Agents view, a hand-off that goes sends its paper across once", async () => {
  const card = (state) => ({ handoffs: { cards: [{ id: "h-pass", to: "b", to_label: "b (w2)", from: "tr", words: "Passed", made_at: -60000, check: "x", state, sent_to: "b (w2)", sent_at: -1000 }] } });
  await patched(card("waiting")); await openProj(keyOf("w2"));
  await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    if (document.querySelector('#side .sidehead').hidden) { document.getElementById('qbtn').click(); await wait(300); document.querySelector('#help .sw[aria-label="Agents view"]').click(); await wait(200); document.getElementById('help').hidden = true; }
    [...document.querySelectorAll('#side .sidehead button')].find((b) => b.textContent === 'Agents').click(); await wait(800);
    window.__papers = 0; new MutationObserver((l) => { for (const m of l) for (const n of m.addedNodes) if (n.nodeName === 'CANVAS') window.__papers++; }).observe(document.body, { childList: true });
    sessionStorage.setItem('patch', ${JSON.stringify(JSON.stringify(card("sent")))}); })()`);
  // Something new in the state, so the page reads it again.
  execFileSync(PROGRAM, ["handoff", "--to", "b", "--from", "tr", "--text", "handpass check"], { env: { ...process.env, LILLIGNODE_STATE_DIR: STATE }, stdio: "ignore" });
  await sleep(5000);
  const r = await ev(`({ tiles: document.querySelectorAll('#tiles .gtile').length, papers: window.__papers, left: document.querySelectorAll('body > canvas').length })`);
  await ev(`(() => { const b = [...document.querySelectorAll('#side .sidehead button')].find((x) => x.textContent === 'List'); if (b) b.click(); sessionStorage.removeItem('patch'); })()`);
  await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  return [r.tiles >= 2 && r.papers === 1 && r.left === 0, JSON.stringify(r)];
});

// The status word in a seat row is plain text: no pill or knob behind it, with the Agents view
// switched on and off again. (The word once shared the settings switch's class.)
await test("pill: a seat row's status word has no pill behind it, before and after the Agents view switch", async () => {
  const r = await ev(`(async () => { const out = {}; try {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    window.__leaveHome(); await wait(300);
    const look = () => [...document.querySelectorAll('#side .arow')].map((row) => { const w = row.querySelector('.stw');
      if (!w) return { word: null }; const cs = getComputedStyle(w), after = getComputedStyle(w, '::after');
      return { word: w.textContent, bg: cs.backgroundColor, radius: cs.borderRadius, after: after.content, width: Math.round(w.getBoundingClientRect().width) }; });
    out.before = look();
    document.getElementById('qbtn').click(); await wait(300);
    const sw = document.querySelector('#help .sw[aria-label="Agents view"]'); sw.click(); await wait(200); sw.click(); await wait(200);
    document.getElementById('help').hidden = true; await wait(300);
    out.after = look();
  } catch (e) { out.error = String(e); } return out; })()`);
  const plain = (rows) => rows && rows.length > 0 && rows.every((x) => x.word && /rgba\(0, 0, 0, 0\)|transparent/.test(x.bg) && (x.after === "none" || x.after === "normal") && x.radius === "0px");
  return [!r.error && plain(r.before) && plain(r.after), JSON.stringify(r)];
});

// New project lists an agent that is not on this machine with a Set up button, not dead words; the hub
// reaches the same Set up with #setup=<agent>. The install line is shown in a window, never run here.
await test("su: New project's not-found agents have a Set up that opens the window with the exact command", async () => {
  // It needs Codex not found here, as Set up looks for it: on a machine where Codex is installed it cannot be checked.
  const codex = await ev(`fetch('teams', { cache: 'no-store' }).then((r) => r.json()).then((t) => JSON.stringify((t.agents || []).find((a) => a.name === 'Codex') || null))`);
  if (codex && JSON.parse(codex).found !== false) return [null, "Codex is found on this machine, so a not-found agent's Set up cannot be checked here: " + codex];
  await patched({});
  await ev("location.hash = '#setup=Codex'; location.reload()"); await sleep(3500);
  const r = await ev(`(async () => { const out = {}; try {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const st = document.getElementById('start'); out.start = !st.hidden;
    const box = st.querySelector('.agent-setup'); out.panel = !!box;
    out.window = box ? (box.querySelector('.su-scr') || {}).textContent : null;
    out.runHere = box ? [...box.querySelectorAll('button')].some((b) => b.textContent === 'Run it here') : false;
    out.dead = /Not found/.test((st.querySelector('.f-more') || { textContent: '' }).textContent);
    out.setupButtons = [...st.querySelectorAll('.f-more button')].filter((b) => /^Set up/.test(b.getAttribute('aria-label') || '')).length;
    out.hash = location.hash;
  } catch (e) { out.error = String(e); } return out; })()`);
  await ev("history.replaceState(null, '', location.pathname)"); await send("Page.reload"); await sleep(3500); await ev(LEAVE);
  const fine = !r.error && r.start && r.panel && /codex|irm|npm/.test(r.window || "") && r.runHere && !r.dead && r.setupButtons >= 1 && r.hash === "";
  return [fine, JSON.stringify(r)];
});

// An agent is edited from one place on it: the Edit button in its header opens its name, its standing
// instructions and removing it. A rename shows in the agent list and the crew's file the connector reads;
// the instructions are kept with its saved record; removing it says what it leaves undone, asks, and the
// other agents go on. Last, as it removes an agent.
await test("seat: Edit on an agent renames it, keeps its instructions and removes it, asked first", async () => {
  // Waits for what it looks at, never a fixed time.
  const seen = async (expr) => { for (let i = 0; i < 40 && !(await ev(expr)); i++) await sleep(150); return ev(expr); };
  const editShown = `(() => { const b = document.getElementById('seat-edit'); return !!b && b.getClientRects().length > 0; })()`;
  const wide = async (width, height, scale, mobile) => {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile });
    return seen(`window.innerWidth === ${width}`);
  };
  const at = await rowAt("claude-2");
  if (!at) return [false, "no row for claude-2"];
  await mouse(at.x, at.y);
  if (!(await seen(`(() => { const r = document.querySelector('#side .arow.on .nm'); return !!r && r.firstChild.textContent === 'claude-2'; })() && ${editShown}`))) return [false, "claude-2 did not come to the front with an Edit button"];
  await picture("seat-head-desktop.png");
  await wide(390, 844, 2, true);
  const phoneEdit = await seen(editShown);
  await picture("seat-head-phone.png");
  await wide(1400, 900, 1, false);
  const r = await ev(`(async () => { const out = {}; try {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const until = async (f) => { for (let i = 0; i < 40 && !f(); i++) await wait(150); return f(); };
    const edit = document.getElementById('seat-edit'); out.edit = !!edit && edit.getClientRects().length > 0;
    edit.click(); await until(() => document.getElementById('seat-name'));
    const name = document.getElementById('seat-name'); out.nameShown = name.value;
    name.value = 'reviewer'; [...document.querySelectorAll('#review button')].find((b) => b.textContent === 'Rename').click();
    out.renamed = await until(() => /Renamed claude-2 to reviewer/.test(document.querySelector('#review .why').textContent)) && document.querySelector('#review .why').textContent;
    const words = document.getElementById('seat-words'); words.value = 'Answer briefly.\\nRun the tests first.';
    [...document.querySelectorAll('#review button')].find((b) => b.textContent === 'Save instructions').click();
    out.saved = await until(() => /^Saved\\./.test(document.querySelector('#review .why').textContent)) && document.querySelector('#review .why').textContent;
    out.listed = await until(() => [...document.querySelectorAll('#side .arow .nm')].some((n) => n.firstChild.textContent === 'reviewer'));
    out.sheetNames = [...document.querySelectorAll('#review h2, #review .about-part .d, #review button')].map((e) => e.textContent).filter((t) => /claude-2/.test(t));
  } catch (e) { out.error = String(e); } return out; })()`);
  await picture("seat-edit-desktop.png");
  await wide(390, 844, 2, true);
  await picture("seat-edit-phone.png");
  await wide(1400, 900, 1, false);
  // The crew's file is written at most once a second: read until it names the agent by its new name.
  const crewNames = () => JSON.parse(readFileSync(join(STATE, "crew.json"), "utf8")).agents.map((a) => a.label).filter((l) => /^(reviewer|claude-2) /.test(l));
  for (let i = 0; i < 40 && !crewNames().some((l) => l.startsWith("reviewer (")); i++) await sleep(150);
  r.crew = crewNames();
  const saved = JSON.parse(readFileSync(join(STATE, "workspace.json"), "utf8")).agents.find((a) => a.name === "reviewer");
  r.kept = saved ? saved.instructions : null;
  const rm = await ev(`(async () => { const out = {}; try {
    const wait = (ms) => new Promise((d) => setTimeout(d, ms));
    const until = async (f) => { for (let i = 0; i < 40 && !f(); i++) await wait(150); return f(); };
    document.getElementById('seat-remove').click();
    out.asked = await until(() => !!document.getElementById('seat-remove-yes')) && document.querySelector('#review .about-part:last-of-type .d').textContent;
    out.goneBefore = ![...document.querySelectorAll('#side .arow .nm')].some((n) => n.firstChild.textContent === 'reviewer');
    document.getElementById('seat-remove-yes').click();
    out.gone = await until(() => ![...document.querySelectorAll('#side .arow .nm')].some((n) => n.firstChild.textContent === 'reviewer'));
    out.left = [...document.querySelectorAll('#side .arow .nm')].map((n) => n.firstChild.textContent);
  } catch (e) { out.error = String(e); } return out; })()`);
  r.remove = rm; r.phoneEdit = phoneEdit;
  const fine = !r.error && r.edit && phoneEdit && r.sheetNames.length === 0 && r.nameShown === "claude-2" && r.renamed && r.saved && r.listed
    && r.crew.length === 1 && r.crew[0].startsWith("reviewer (") && r.kept === "Answer briefly.\nRun the tests first."
    && !rm.error && /^Close reviewer \(w3\)\?/.test(rm.asked || "") && /The other agents go on\./.test(rm.asked) && rm.goneBefore === false && rm.gone && rm.left.includes("d");
  return [fine, JSON.stringify(r)];
});

// Last, as it ends the Lillignode under test. The button is at the top right; it asks first, saying what stops; Keep it
// running and Escape stop nothing; Turn off ends the agents and Lillignode, and the page says so.
await test("off: the button at the top turns everything off, after asking, and the page says it is off", async () => {
  await send("Page.reload"); await sleep(4000); await ev(LEAVE);
  const r = await ev(`(async () => { const wait = (ms) => new Promise((d) => setTimeout(d, ms)); const out = {}; try {
    const b = document.getElementById('offbtn'), help = document.getElementById('help'), press = (t) => [...help.querySelectorAll('button')].find((x) => x.textContent === t).click();
    const box = b.getBoundingClientRect(); out.shown = !b.hidden && box.width >= 20 && box.right <= innerWidth && box.top < 80;
    b.click(); await wait(200); out.asks = help.innerText; out.focus = document.activeElement.textContent;
    press('Keep it running'); await wait(200); out.kept = help.hidden && document.activeElement === b;
    b.click(); await wait(200); document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await wait(200); out.escaped = help.hidden;
    out.still = (await fetch('state', { cache: 'no-store' })).ok;
    b.click(); await wait(200); } catch (e) { out.error = String(e); } return out; })()`);
  await picture("off-asks.png");
  // The answer is held back, so the page loses contact before it hears that Lillignode is off.
  await ev(`{ const ask = window.fetch; window.fetch = (path, how) => ask(path, how).then((r) => path === 'off' ? new Promise((d) => setTimeout(() => d(r), 1500)) : r); }`);
  await ev(`[...document.querySelectorAll('#help button')].find((x) => x.textContent === 'Turn off').click()`);
  for (let i = 0; i < 80 && !(r.bar = await ev(`(() => { const l = document.getElementById('lost'); return l.hidden ? '' : l.textContent; })()`)); i++) await sleep(250);
  for (let i = 0; i < 80 && !r.gone; i++) { r.gone = await fetch(await ev("location.origin")).then(() => false, () => true); if (!r.gone) await sleep(250); }
  r.button = await ev(`document.getElementById('offbtn').hidden`);
  await picture("off.png");
  return [!r.error && r.shown && /agents? stops?, in every project/.test(r.asks) && r.focus === "Keep it running" && r.kept && r.escaped && r.still && /^Lillignode is off/.test(r.bar || "") && r.gone && r.button, JSON.stringify(r)];
});

const failed = results.filter((r) => r[0] === false).length, notRun = results.filter((r) => r[0] === null), ran = results.length - notRun.length;
console.log((failed ? `${failed} of ${ran} failed.` : `All ${ran} passed.`) + (notRun.length ? ` ${notRun.length} not run: ${notRun.map((r) => r[1].split(":")[0]).join(", ")}.` : ""));
if (failed) console.log(`Failed: ${results.filter((r) => r[0] === false).map((r) => r[1].split(":")[0]).join(", ")}. Each one's log is in ${FAILED}.`);
await finish(failed || !ran ? 1 : 0);

// Closes what this run opened. The browser is asked to close, so its helper processes go with it.
async function finish(code) {
  holder.stdin.end();
  await Promise.race([send("Browser.close").catch(() => {}), sleep(5000)]);
  await Promise.race([ended, sleep(25000)]);
  holder.kill();
  browser.kill();
  // The browser's helpers hold its folder for some seconds after it has closed.
  for (let i = 0; ; i++) {
    try { for (const dir of [ROOT, OWN]) rmSync(dir, { recursive: true, force: true }); break; }
    catch (e) { if (i === 60) { console.log("left behind: " + e.message); break; } await sleep(250); }
  }
  process.exit(code);
}
