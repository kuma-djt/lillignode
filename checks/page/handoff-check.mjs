// In a real browser with no window: the lead and hand-offs on the page.
// The real Lillignode with three stand-in agents; a hand-off proposed with
// the command an agent runs; approved, undone, approved, sent; one proposed
// on the page and dismissed. No real agent.
//
//   node checks/page/handoff-check.mjs [folder for pictures]
//
// Needs: Node 22 or later, Edge or Chrome.
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:net";

const here = dirname(fileURLToPath(import.meta.url));
const engine = resolve(here, "../..");
const pictures = resolve(process.argv[2] ?? join(here, "handoff-out"));
mkdirSync(join(pictures, "frames"), { recursive: true });

const browserPath = [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
].find(existsSync);
if (!browserPath) throw new Error("No Edge or Chrome found.");

let failed = 0;
function check(step, ok, detail = "") {
  console.log(`  ${ok ? "ok  " : "FAIL"}  ${step}${ok || !detail ? "" : "\n        " + detail}`);
  if (!ok) failed += 1;
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const freePort = () =>
  new Promise((done) => {
    const s = createServer();
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => done(port));
    });
  });

// --- the real Lillignode, serving the page, with the adapter named ------
const ext = process.platform === "win32" ? ".exe" : "";
let out = "";
const waiters = [];
const serving = spawn(join(engine, (process.env.CARGO_TARGET_DIR || "target") + "/release/examples/page_check" + ext), ["--serve", "--type"], {
  stdio: ["pipe", "pipe", "inherit"],
  env: { ...process.env, PAGE_CHECK_SETTINGS: '"handoffs": true', PAGE_CHECK_THIRD: "whole" },
});
serving.stdout.on("data", (d) => {
  out += d;
  for (const w of [...waiters]) w();
});
const tell = async (command, done) => {
  serving.stdin.write(command + "\n");
  await line(done, 30000);
};
function line(pattern, limit = 60000) {
  return new Promise((done, fail) => {
    const timer = setTimeout(() => fail(new Error("no " + pattern + " from the page check:\n" + out)), limit);
    const look = () => {
      const m = out.match(pattern);
      if (m) {
        clearTimeout(timer);
        waiters.splice(waiters.indexOf(look), 1);
        done(m);
      }
    };
    waiters.push(look);
    look();
  });
}

// --- the browser -------------------------------------------------------
const profile = mkdtempSync(join(tmpdir(), "lillignode-adapter-browser-"));
const debugPort = await freePort();
const browser = spawn(
  browserPath,
  ["--headless=new", `--remote-debugging-port=${debugPort}`, `--user-data-dir=${profile}`, "--no-first-run",
    "--no-default-browser-check", "--disable-extensions", "--disable-gpu", "--window-size=1400,900",
    // GitHub's Linux machines cannot give Chrome its sandbox; only there.
    ...(process.env.CI && process.platform === "linux" ? ["--no-sandbox"] : []),
    "about:blank"],
  { stdio: "ignore" },
);
let ws;
let nextId = 0;
const pending = new Map();
function send(method, params = {}) {
  const id = ++nextId;
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((done, fail) => pending.set(id, { done, fail }));
}
async function evaluate(expression) {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
  return r.result.value;
}
async function picture(name) {
  const shot = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
  writeFileSync(join(pictures, name + ".png"), Buffer.from(shot.data, "base64"));
}
async function width(w, h) {
  await send("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 1, mobile: w < 600 });
  await sleep(600);
}
async function until(what, test, limit = 20000) {
  const end = Date.now() + limit;
  let seen;
  while (Date.now() < end) {
    seen = await evaluate(what);
    if (test(seen)) return seen;
    await sleep(250);
  }
  return seen;
}
let frame = 0;
let filming = false;
async function film(ms) {
  filming = true;
  const end = Date.now() + ms;
  while (Date.now() < end && filming) {
    const shot = await send("Page.captureScreenshot", { format: "png" });
    frame += 1;
    writeFileSync(join(pictures, "frames", String(frame).padStart(4, "0") + ".png"), Buffer.from(shot.data, "base64"));
    await sleep(400);
  }
}
const text = (sel) => `(() => { const e = document.querySelector(${JSON.stringify(sel)}); return e && !e.closest("[hidden]") ? e.innerText : null; })()`;
const cardText = (id) => `(() => { const li = document.querySelector('#board li[data-id="${id}"]'); return li ? li.innerText : null; })()`;

async function cleanup() {
  try {
    serving.stdin.write("quit\n");
    await Promise.race([line(/DONE quit/, 20000), sleep(20000)]);
  } catch {}
  serving.kill();
  browser.kill();
  await sleep(500);
  try {
    rmSync(profile, { recursive: true, force: true });
  } catch {}
}

try {
  const ready = await line(/READY (http:\/\/127\.0\.0\.1:\d+\/[a-z0-9]{16}\/)/);
  const address = ready[1];
  let target;
  for (let i = 0; i < 300 && !target; i += 1) {
    try {
      target = (await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json()).find((t) => t.type === "page");
    } catch {}
    if (!target) await sleep(100);
  }
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => ((ws.onopen = done), (ws.onerror = fail)));
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) {
      const p = pending.get(m.id);
      pending.delete(m.id);
      m.error ? p.fail(new Error(JSON.stringify(m.error))) : p.done(m.result);
    }
  };
  await send("Page.enable");
  await send("Runtime.enable");
  await width(1400, 900);
  await send("Page.navigate", { url: address });

  await until(text("#agents"), (t) => t !== null && t.includes("whole"), 30000);
  const card = (words) => `(() => { const li = [...document.querySelectorAll("#handoffs-list li")].find((l) => l.innerText.includes(${JSON.stringify(words)})); return li ? li.innerText : null; })()`;
  const press = (words, label) => evaluate(`[...document.querySelectorAll("#handoffs-list li")].find((l) => l.innerText.includes(${JSON.stringify(words)})).querySelector("button.${label}").click()`);

  console.log("A. The lead");
  const leadButton = await until(text("#make-lead"), (t) => t !== null, 10000);
  check("an agent's view offers Make lead", (leadButton || "").includes("Make lead"), leadButton);
  await evaluate(`document.querySelector("#make-lead").click()`);
  const badge = await until(text("#agents"), (t) => (t || "").toLowerCase().includes("lead"), 5000);
  check("made lead, its row has a Lead badge", (badge || "").toLowerCase().includes("lead"), badge);

  console.log("B. Proposed by an agent's command: a card, nothing typed");
  await tell("handoff whole (work)|plain (work)|Write the tests for parse.rs, then run them.", /DONE handoff (\w+)/);
  const waiting = await until(card("Write the tests"), (t) => t !== null, 10000);
  check("the card says to whom, who it says it is from, and the words whole", (waiting || "").includes("To whole (work)") && (waiting || "").includes("says it is from plain (work)") && (waiting || "").includes("Write the tests for parse.rs, then run them."), waiting);
  check("and that nothing has been typed", (waiting || "").includes("Nothing has been typed"), waiting);
  await picture("01-desktop-waiting");
  const filmed = film(26000);
  await sleep(2500);

  console.log("C. Approve, Undo, Approve: sent");
  await press("Write the tests", "approve");
  const held = await until(card("Write the tests"), (t) => (t || "").includes("Sending in"), 5000);
  check("approved: it counts down, with Undo", (held || "").includes("Sending in") && (held || "").includes("Undo"), held);
  await picture("02-desktop-held");
  await sleep(2000);
  await press("Write the tests", "undo");
  const undone = await until(card("Write the tests"), (t) => (t || "").includes("Waiting for you"), 5000);
  check("undone: waiting again, nothing typed", (undone || "").includes("Nothing has been typed"), undone);
  await sleep(1500);
  await press("Write the tests", "approve");
  const sent = await until(card("Write the tests"), (t) => (t || "").includes("Typed into"), 20000);
  check("ten seconds later: typed into the agent it named", (sent || "").includes("Typed into whole (work)"), sent);
  await picture("03-desktop-sent");
  await filmed;

  console.log("D. Proposed on the page, dismissed");
  await evaluate(`document.querySelector("#handoff-new").open = true`);
  await evaluate(`document.querySelector("#handoff-words").value = "Review the change."`);
  await evaluate(`document.querySelector("#handoff-add").click()`);
  const mine = await until(card("Review the change."), (t) => t !== null, 5000);
  check("a card proposed on the page, from you", (mine || "").includes("says it is from you, on the page"), mine);
  await picture("04-desktop-proposed");
  await press("Review the change.", "dismiss");
  const gone = await until(card("Review the change."), (t) => (t || "").includes("Dismissed"), 5000);
  check("dismissed: nothing typed", (gone || "").includes("Nothing was typed"), gone);

  console.log("E. At phone width");
  await width(390, 844);
  await evaluate(`document.querySelector("#tab-board") && document.querySelector("#tab-board").click()`);
  await sleep(500);
  await evaluate(`document.querySelector("#handoffs").scrollIntoView()`);
  await sleep(300);
  await picture("05-phone-handoffs");
  check("nothing is wider than the phone", !(await evaluate("document.documentElement.scrollWidth > window.innerWidth + 1")));
} catch (e) {
  console.log("  FAIL  " + e.message);
  failed += 1;
} finally {
  await cleanup();
}
console.log(failed ? `\n${failed} checks failed.` : "\nAll hand-off checks passed.");
process.exit(failed ? 1 : 0);
