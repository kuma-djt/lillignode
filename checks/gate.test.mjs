// The parts of the gate that decide on a merge or a release, each shown to refuse what it must.
//   node --test checks/gate.test.mjs

import assert from "node:assert/strict";
import test from "node:test";
import { releaseWrong, wordsWrong } from "./gate.mjs";

const signed = "Fix it\n\nSigned-off-by: A Person <a@example.com>";

test("a commit that is not signed off is refused", () => {
  assert.deepEqual(wordsWrong([{ id: "abc", message: signed }], "## Claims"), []);
  assert.match(wordsWrong([{ id: "abc", message: "Fix it" }], "")[0], /not signed off/);
});

test("a private link or a path on the machine it was made on is refused", () => {
  for (const bad of ["https://claude.ai/code/session_1", "C:\\Users\\someone\\x", "D:\\work\\x", "/home/user/x", "/mnt/work/x"]) {
    assert.equal(wordsWrong([{ id: "abc", message: `${bad}\n${signed}` }], "").length, 1, bad);
    assert.equal(wordsWrong([], bad).length, 1, bad);
  }
  assert.deepEqual(wordsWrong([], "Made with https://claude.com/claude-code; see https://lillignode.com/home"), []);
});

test("a release needs a new version and finished notes", () => {
  assert.deepEqual(releaseWrong("0.5.1", ["v0.5.0", ""], "What changed."), []);
  assert.match(releaseWrong("0.5.0", ["v0.5.0"], "What changed.")[0], /already published/);
  assert.match(releaseWrong("0.5.1", [], "")[0], /missing/);
  assert.match(releaseWrong("0.5.1", [], "SHA: [FILL IN]")[0], /blank/);
  assert.match(releaseWrong(undefined, [], "x")[0], /names no version/);
});
