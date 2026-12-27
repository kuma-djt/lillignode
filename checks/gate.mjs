// The gate every merge goes through, beside the checks themselves. It checks the checks.
//
//   node checks/gate.mjs waits            no check has gained a fixed wait
//   node checks/gate.mjs stale            no check names a part of the page that is gone
//   node checks/gate.mjs rust             one file names the Rust used, by its exact version
//   node checks/gate.mjs changed <base>   the browser checks added or changed since <base>, as a list
//   node checks/gate.mjs breaks [name]    each check in breaks.json fails when its fix is taken out;
//                                         2/3 in place of a name runs the second of three parts
//   node checks/gate.mjs words <base> [file]  what a pull request says in public: its commits since <base>, and its text
//   node checks/gate.mjs release          the version in Cargo.toml is new, and has its release notes
//
// waits.json and breaks.json sit beside this file.

import { execSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "..");
const read = (file) => readFileSync(join(ROOT, file), "utf8");
const json = (name) => JSON.parse(readFileSync(join(HERE, name), "utf8"));

// A fixed wait is a guess at how long the machine takes. A slow machine proves the guess wrong, and the
// check fails with nothing wrong in the program. So the count in each file may fall and may never rise:
// a new check waits for the words or the state it needs.
function waits() {
  const files = [
    ...readdirSync(join(ROOT, "checks/page")).filter((f) => f.endsWith(".mjs")).map((f) => "checks/page/" + f),
    ...readdirSync(join(ROOT, "examples")).filter((f) => f.endsWith(".rs")).map((f) => "examples/" + f),
  ];
  const allowed = json("waits.json");
  const wrong = [];
  for (const file of files) {
    const now = (read(file).match(/\bsleep\(/g) || []).length, was = allowed[file] ?? 0;
    if (now > was) wrong.push(`${file} has ${now} fixed waits, and ${was} are allowed. Wait for the words or the state instead.`);
    if (now < was) wrong.push(`${file} is down to ${now} fixed waits. Lower its number in checks/waits.json from ${was}, so it stays down.`);
  }
  return wrong;
}

// A check that looks for a part of the page the page no longer has checks nothing, and passes or fails
// for no reason. Every part a browser check names by its id must still be in the page's own files.
// So must the line each entry of breaks.json takes out.
function stale() {
  const page = readdirSync(join(ROOT, "src")).filter((f) => /\.(js|html|css|rs)$/.test(f)).map((f) => read("src/" + f)).join("\n");
  const wrong = json("breaks.json").filter((b) => !once(b, unix(read(b.file)))).map(outOfDate);
  for (const file of readdirSync(join(ROOT, "checks/page")).filter((f) => f.endsWith(".mjs"))) {
    const text = read("checks/page/" + file);
    const ids = new Set([...text.matchAll(/getElementById\(['"]([\w-]+)['"]\)|querySelector(?:All)?\(['"`]#([\w-]+)/g)].map((m) => m[1] || m[2]));
    for (const id of ids) {
      if (!new RegExp(`["'\`#]${id}["'\`\\s.:>\\[,)]`).test(page)) wrong.push(`checks/page/${file} looks for "${id}", which the page no longer has.`);
    }
  }
  return wrong;
}

// "The current stable Rust" changes under a commit that did not: its new lints turn a green commit red.
// So rust-toolchain.toml names an exact version, and no workflow names another.
function rust() {
  const wrong = [];
  if (!/^channel = "\d+\.\d+\.\d+"$/m.test(unix(read("rust-toolchain.toml")))) wrong.push("rust-toolchain.toml does not name an exact version of Rust, such as 1.101.0.");
  for (const file of readdirSync(join(ROOT, ".github/workflows"))) {
    if (/rustup default|toolchain install [^-\s]|cargo \+/.test(read(".github/workflows/" + file))) wrong.push(`.github/workflows/${file} names a Rust of its own. rust-toolchain.toml names the one to use.`);
  }
  return wrong;
}

// The names of the checks in next-check.mjs that a change since `base` touched. A new or changed check
// is run several times before it is trusted, since one that passes once may fail the next time.
function changed(base) {
  const file = "checks/page/next-check.mjs";
  const diff = execSync(`git diff -U0 ${base} -- ${file}`, { cwd: ROOT, encoding: "utf8" });
  const lines = read(file).split("\n"), names = new Set();
  for (const [, start, count = "1"] of diff.matchAll(/^@@ -\S+ \+(\d+)(?:,(\d+))? @@/gm)) {
    for (let at = Number(start); at < Number(start) + Math.max(Number(count), 1); at++) {
      // The check a line belongs to is the nearest one that starts at or above it, unless one ends
      // between: such a line is in no check, and names none.
      for (let up = at - 1; up >= 0 && (up === at - 1 || !/^\}\);/.test(lines[up] || "")); up--) {
        // With its colon where it has one, so that "open:" does not also run "openphone".
        const name = /^\s*await test\("([\w-]+:?)/.exec(lines[up] || "");
        if (name) { names.add(name[1]); break; }
      }
    }
  }
  return [...names];
}

// Windows checks files out with its own line endings, and a line to take out may be more than one.
const unix = (text) => text.replaceAll("\r\n", "\n");
const once = (b, text) => text.split(b.find).length === 2;
const outOfDate = (b) => `${b.proves}: its line is not in ${b.file} exactly once, so breaks.json is out of date.`;

// The entries in one part of several, such as "2/3", so that several machines share the work. They are
// sorted by how they build, so each part gets as many of the slow release builds as the others.
export function share(entries, part) {
  const [which, of] = part.split("/").map(Number);
  return entries.toSorted((a, b) => a.build.localeCompare(b.build)).filter((_, at) => at % of === which - 1);
}

// A check that cannot fail proves nothing. Each entry names a check, the one line its fix lives on, and
// that line broken. The line is broken, the program is built, the check is run, and it must fail.
// All are run on Windows, but for one with a "system" of its own, whose check exists only there.
function breaks(only) {
  const wrong = [], part = /^\d+\/\d+$/.test(only) && only;
  let entries = json("breaks.json").filter((x) => (only && !part ? x.proves === only : (x.system ?? "win32") === process.platform));
  if (part) entries = share(entries, part);
  if (!entries.length) return [`nothing in breaks.json to run for ${only || process.platform}.`];
  for (const b of entries) {
    const whole = read(b.file), text = unix(whole);
    if (!once(b, text)) { wrong.push(outOfDate(b)); continue; }
    writeFileSync(join(ROOT, b.file), text.replace(b.find, () => b.with));
    // It must still build: a check that fails because nothing compiled has shown nothing.
    const ran = (command) => spawnSync(command, { cwd: ROOT, shell: true, stdio: "ignore" }).status === 0;
    let built, passed;
    try { built = ran(b.build); passed = built && ran(b.run); }
    finally { writeFileSync(join(ROOT, b.file), whole); }
    if (!built) { wrong.push(`${b.proves}: with its line broken, ${b.file} no longer builds, so breaks.json is out of date.`); continue; }
    console.log((passed ? "  FAIL  " : "  ok    ") + b.proves + (passed ? ": passed with its fix taken out" : ": fails with its fix taken out"));
    if (passed) wrong.push(`${b.proves} passed with its fix taken out of ${b.file}, so it does not check that fix.`);
  }
  return wrong;
}

// Commit messages and a pull request's text are public and kept for good. Every commit is signed off
// (CONTRIBUTING.md), and none of it holds a link to a private chat or a path on the machine it was made on.
export function wordsWrong(commits, text) {
  const wrong = [];
  for (const { id, message, merge } of commits) {
    // GitHub's own merge button signs nothing off. The commits it brings in are each asked.
    if (!merge && !/^Signed-off-by: .+ <.+@.+>$/m.test(message)) wrong.push(`commit ${id} is not signed off. "git commit -s" does it.`);
  }
  for (const [where, said] of [...commits.map((c) => [`commit ${c.id}`, c.message]), ["the pull request's text", text]]) {
    for (const [found] of said.matchAll(/claude\.ai\/(?:code|chat)\/\S+|\b[A-Za-z]:\\Users\\\S+|\/home\/user\/\S*|\/mnt\/\S+/g)) wrong.push(`${where} holds "${found}", which is not for the public.`);
  }
  return wrong;
}

function words(base, file) {
  const log = execSync(`git log --format=%h%x00%p%x00%B%x01 ${base}..HEAD`, { cwd: ROOT, encoding: "utf8" });
  const commits = log.split("\x01").map((c) => c.trim()).filter(Boolean).map((c) => { const [id, parents, message] = c.split("\0"); return { id, message, merge: parents.includes(" ") }; });
  return wordsWrong(commits, file ? readFileSync(file, "utf8") : "");
}

// A version is published once. Its tag is made when the owner presses Publish, so a version with a tag
// is out, and a change to main under it would never reach anyone.
export function releaseWrong(version, tags, notes) {
  if (!/^\d+\.\d+\.\d+$/.test(version || "")) return ["Cargo.toml names no version such as 0.5.1."];
  if (tags.includes("v" + version)) return [`${version} is already published. Give Cargo.toml the next version.`];
  if (!notes?.trim()) return [`docs/releases/${version}.md is missing: the notes for this release.`];
  if (/\[FILL|\bTBD\b/i.test(notes)) return [`docs/releases/${version}.md still has a blank to fill in.`];
  return [];
}

function release() {
  const version = /^version = "(.*)"/m.exec(read("Cargo.toml"))?.[1], file = `docs/releases/${version}.md`;
  const tags = execSync("git tag", { cwd: ROOT, encoding: "utf8" }).split(/\r?\n/);
  return releaseWrong(version, tags, existsSync(join(ROOT, file)) ? read(file) : "");
}

function main([what, arg, file]) {
  if (what === "changed") { console.log(changed(arg).join(",")); return 0; }
  const parts = { waits, stale, rust, breaks, words, release };
  const wrong = Object.hasOwn(parts, what) ? parts[what](arg, file) : [`not a part of the gate: ${what}`];
  for (const line of wrong) console.error(line);
  return wrong.length ? 1 : 0;
}

if (basename(process.argv[1]) === "gate.mjs") process.exit(main(process.argv.slice(2)));
