// The parts of the gate that decide on a merge or a release, each shown to refuse what it must.
//   node --test checks/gate.test.mjs

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { releaseWrong, share, wordsWrong } from "./gate.mjs";
import { neverStarted, newest, refusal as refuse } from "./merge.mjs";

const SAFE = '[kitchen]\nversion = 1\nautonomy = "merge-safe"\n';
const ours = { full_name: "kuma-djt/lillignode" };
const pr = (change) => ({ head: { repo: ours, sha: "a" }, base: { repo: ours, ref: "next-0.5" }, ...change });
// Most of these are about a pull request that stayed as it was while the gate looked at it.
const refusal = (one, gate, settings, agreed) => refuse(one, one, gate, settings, agreed);

test("a pull request that changed while it was being checked does not merge", () => {
  assert.match(refuse(pr(), pr({ head: { repo: ours, sha: "b" } }), 0, SAFE, true), /changed while/);
});

test("a ready pull request with nothing for the owner merges", () => assert.equal(refusal(pr(), 0, SAFE, false), ""));

test("a red pull request never merges, whoever agreed", () => {
  for (const gate of [1, null, 127]) for (const agreed of [false, true]) assert.match(refusal(pr(), gate, SAFE, agreed), /not ready/);
});

test("what waits for the owner merges only once the owner agreed", () => {
  assert.match(refusal(pr(), 2, SAFE, false), /waits for the owner/);
  assert.equal(refusal(pr(), 2, SAFE, true), "");
});

test("main waits for the owner, however green", () => {
  const main = pr({ base: { repo: ours, ref: "main" } });
  assert.match(refusal(main, 0, SAFE, false), /goes into main/);
  assert.equal(refusal(main, 0, SAFE, true), "");
});

test("a pull request from another repository, or a deleted one, never merges here", () => {
  for (const repo of [{ full_name: "someone/lillignode" }, null]) assert.match(refusal(pr({ head: { repo } }), 0, SAFE, true), /another repository/);
});

test("nothing merges by itself when gate.toml leaves it to the owner", () => {
  assert.match(refusal(pr(), 0, SAFE.replace("merge-safe", "drive"), false), /owner merges everything/);
});

test("a check GitHub had no machine for is told apart from one that failed or was stopped", () => {
  const jobs = [
    { id: 1, conclusion: "cancelled", steps: [] },
    { id: 2, conclusion: "cancelled", steps: [{ name: "Build everything" }] },
    { id: 3, conclusion: "failure", steps: [{ name: "Build everything" }] },
  ];
  assert.deepEqual(neverStarted(jobs).map((job) => job.id), [1]);
});

test("a cancelled check that a newer run replaced is not named", () => {
  const runs = [{ id: 2, name: "Gate", conclusion: "success" }, { id: 1, name: "Gate", conclusion: "cancelled" }, { id: 3, name: "Mac", conclusion: "cancelled" }];
  assert.deepEqual(newest(runs).map((r) => r.id), [2, 3]);
});

const signed = "Fix it\n\nSigned-off-by: A Person <a@example.com>";

test("a commit that is not signed off is refused", () => {
  assert.deepEqual(wordsWrong([{ id: "abc", message: signed }], "## Claims"), []);
  assert.match(wordsWrong([{ id: "abc", message: "Fix it" }], "")[0], /not signed off/);
});

test("a merge needs no sign-off, and its words are still read", () => {
  assert.deepEqual(wordsWrong([{ id: "abc", message: "Merge pull request #5", merge: true }], ""), []);
  assert.match(wordsWrong([{ id: "abc", message: "Merge /mnt/work/x", merge: true }], "")[0], /not for the public/);
});

test("a private link or a path on the machine it was made on is refused", () => {
  for (const bad of ["https://claude.ai/code/session_1", "C:\\Users\\someone\\x", "/home/user/x", "/mnt/work/x"]) {
    assert.equal(wordsWrong([{ id: "abc", message: `${bad}\n${signed}` }], "").length, 1, bad);
    assert.equal(wordsWrong([], bad).length, 1, bad);
  }
  assert.deepEqual(wordsWrong([], "Made with https://claude.com/claude-code; finds C:\\tools\\agent.cmd"), []);
});

test("a release needs a new version and finished notes", () => {
  assert.deepEqual(releaseWrong("0.5.1", ["v0.5.0", ""], "What changed."), []);
  assert.match(releaseWrong("0.5.0", ["v0.5.0"], "What changed.")[0], /already published/);
  assert.match(releaseWrong("0.5.1", [], "")[0], /missing/);
  assert.match(releaseWrong("0.5.1", [], "SHA: [FILL IN]")[0], /blank/);
  assert.match(releaseWrong(undefined, [], "x")[0], /names no version/);
});

const beside = (file) => readFileSync(new URL(file, import.meta.url), "utf8");

test("the parts of breaks.json hold every entry once, and share the slow builds", () => {
  const all = JSON.parse(beside("breaks.json")), slow = (entries) => entries.filter((b) => b.build.includes("--release")).length;
  const parts = ["1/3", "2/3", "3/3"].map((part) => share(all, part));
  assert.equal(parts.flat().length, all.length);
  assert.equal(new Set(parts.flat()).size, all.length);
  assert.ok(Math.max(...parts.map(slow)) - Math.min(...parts.map(slow)) <= 1);
});

test("a check that is not built on Windows is not one of those run there", () => {
  const unbuilt = JSON.parse(beside("breaks.json")).filter((b) => {
    const named = /^cargo test .* (\w+)$/.exec(b.run), text = beside("../" + b.file).replaceAll("\r\n", "\n");
    return named && !b.system && new RegExp(`#\\[cfg\\(unix\\)\\]\\n\\s*#\\[test\\]\\n\\s*fn ${named[1]}\\(`).test(text);
  });
  assert.deepEqual(unbuilt.map((b) => b.proves), []);
});

test("the job a merge waits for runs even when a part of breaks.json failed", () => {
  const job = /\n  breaks:\r?\n[^]*?steps:/.exec(beside("../.github/workflows/browser-checks.yml"))[0];
  assert.match(job, /needs: breaks-part/);
  assert.match(job, /if: always\(\)/);
});

test("no run of the gate is cancelled by another, since a cancelled one holds the merge", () => {
  assert.doesNotMatch(beside("../.github/workflows/pr-gate.yml"), /^\s*concurrency:/m);
});

// The step runs in bash, and so does this: on Windows, "bash" from here can be another program.
test("the release check reads the version as Windows PowerShell writes it", () => {
  const line = beside("../.github/workflows/release-check.yml").match(/^ *(tr -d .*) < said\.txt (\| grep .*?)\r?$/m);
  const finds = (said, latest) => { try { execFileSync("bash", ["-c", `${line[1]} ${line[2]}`], { input: said, env: { ...process.env, latest } }); return true; } catch { return false; } };
  const windows = Buffer.from("\ufeffLillignode 0.5.1\r\n", "utf16le");
  for (const said of [windows, "Lillignode 0.5.1\n"]) {
    assert.equal(finds(said, "releases/tag/v0.5.1"), true);
    assert.equal(finds(said, "releases/tag/v0.5.2"), false);
  }
});
