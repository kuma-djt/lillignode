// In a real browser with no window: Claude Code's own background sessions
// on the page. The real Lillignode, one stand-in agent, and a stand-in for
// `claude agents --json --all` that prints what this check tells it to.
// No real Claude Code.
//
//   node checks/page/background-check.mjs [folder for pictures]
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
const pictures = resolve(process.argv[2] ?? join(here, "background-out"));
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
const serving = spawn(join(engine, "target/release/examples/page_check" + ext), ["--serve", "--background"], {
  stdio: ["pipe", "pipe", "inherit"],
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
  await until(text("#agents"), (t) => t !== null && t.includes("reporter"), 30000);

  console.log("A. None running");
  const none = await until(text("#background"), (t) => (t || "").includes("None"), 10000);
  check("with the setting on and an empty list, the section says None", (none || "").toLowerCase().includes("claude code sessions") && (none || "").includes("None"), none);

  console.log("B. Two running, one needs you");
  await tell("bglist two", /DONE bglist two/);
  const two = await until(text("#background"), (t) => (t || "").includes("Needs you: permission"), 10000);
  check("each by its name, with what Claude Code's list says", (two || "").includes("tests") && (two || "").includes("Working") && (two || "").includes("docs") && (two || "").includes("Needs you: permission"), two);
  check("the interactive session is not shown", !(two || "").includes("talk"), two);
  check("the one that needs you is marked as needing you", await evaluate(`[...document.querySelectorAll("#background-list li")].some((li) => li.classList.contains("needs-you") && li.innerText.includes("docs"))`));
  check("it says what these are, and where to answer one", (two || "").includes("Sessions Claude Code runs on its own") && (two || "").includes("Answer it in Claude Code: claude attach b431a6e9"), two);
  await picture("01-desktop-two");
  const filmed = film(24000);
  await sleep(3000);

  console.log("C. The list changes, then cannot be read");
  await tell("bglist done", /DONE bglist done/);
  const done = await until(text("#background"), (t) => (t || "").includes("Failed"), 10000);
  check("Done and Failed, as the list says", (done || "").includes("Done") && (done || "").includes("Failed"), done);
  await picture("02-desktop-done");
  await sleep(3000);
  await tell("bglist broken", /DONE bglist broken/);
  const broken = await until(text("#background"), (t) => (t || "").includes("Unknown"), 10000);
  check("a list that cannot be read: Unknown, with why, for each one seen before", (broken || "").includes("Unknown: Claude Code's list could not be read") && (broken.match(/Unknown/g) || []).length >= 3, broken);
  check("never their last state as if still known", !(broken || "").includes("Failed"), broken);
  await picture("03-desktop-unknown");
  await sleep(3000);
  await tell("bglist two", /DONE bglist two/);
  await until(text("#background"), (t) => (t || "").includes("Needs you: permission"), 10000);
  await sleep(6000);
  await filmed;

  console.log("D. At phone width");
  await width(390, 844);
  const phone = await until(text("#background"), (t) => (t || "").includes("Needs you"), 5000);
  check("the phone's list shows them too", (phone || "").includes("docs") && (phone || "").includes("Needs you: permission"), phone);
  await evaluate(`document.querySelector("#background").scrollIntoView()`);
  await sleep(300);
  await picture("04-phone-two");
  check("nothing is wider than the phone", !(await evaluate("document.documentElement.scrollWidth > window.innerWidth + 1")));
} catch (e) {
  console.log("  FAIL  " + e.message);
  failed += 1;
} finally {
  await cleanup();
}
console.log(failed ? `\n${failed} checks failed.` : "\nAll background checks passed.");
process.exit(failed ? 1 : 0);
