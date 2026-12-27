// Merges a pull request that has passed everything, by moving its branch forward to the very commit
// that was checked. No new commit is made, so nothing unchecked gets in.
//
//   node checks/merge.mjs <number>                 merges into next-0.5 if nothing in it waits for the owner
//   node checks/merge.mjs <number> --owner-agreed  also merges what waits for the owner, and into main
//
// --owner-agreed is for a pull request the owner has said yes to, by its number.

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = "kuma-djt/lillignode";
const WORK = "next-0.5";

// Why this pull request may not merge, or nothing. `later` is the same pull request, read again after
// the gate looked at it. `gate` is what kitchen.sh --ready answered:
// 0 ready, 2 ready but it holds something that waits for the owner, anything else not ready.
export function refusal(pr, later, gate, settings, agreed) {
  if (pr.head.repo?.full_name !== pr.base.repo.full_name) return "It comes from another repository. The owner merges those.";
  if (later.head.sha !== pr.head.sha) return "It changed while it was being checked. Run this again.";
  if (gate !== 0 && gate !== 2) return "It is not ready; the lines above say why.";
  if (agreed) return "";
  if (pr.base.ref !== WORK) return `It goes into ${pr.base.ref}, which waits for the owner.`;
  if (gate === 2) return "It holds something that waits for the owner, named above.";
  if (!/^autonomy = "(merge-safe|auto)"$/m.test(settings)) return "gate.toml says the owner merges everything.";
  return "";
}

// Checks that never began: GitHub gives up when it has no machine free, most often a Mac, and calls
// the check cancelled. That says nothing about the change, and only running it again will.
export function neverStarted(jobs) {
  return jobs.filter((job) => job.conclusion === "cancelled" && !job.steps.length);
}

// The newest run of each check: an older one that a newer replaced says nothing any more.
export const newest = (runs) => runs.filter((r) => !runs.some((other) => other.name === r.name && other.id > r.id));

function cancelledJobs(sha) {
  const runs = JSON.parse(run("gh", ["api", `repos/${REPO}/commits/${sha}/check-runs?per_page=100`]).stdout).check_runs;
  return newest(runs).filter((r) => r.conclusion === "cancelled" && r.app.slug === "github-actions")
    .map((r) => JSON.parse(run("gh", ["api", `repos/${REPO}/actions/jobs/${r.id}`]).stdout));
}

function run(command, args, options = {}) {
  const ran = spawnSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], ...options });
  if (ran.error) throw ran.error;
  return ran;
}

function read(number) {
  const asked = run("gh", ["api", `repos/${REPO}/pulls/${number}`]);
  if (asked.status !== 0) throw new Error("GitHub did not answer. Nothing was merged.");
  return JSON.parse(asked.stdout);
}

function main([number, flag]) {
  if (!/^\d+$/.test(number || "") || (flag && flag !== "--owner-agreed")) {
    console.error("Say which pull request: node checks/merge.mjs <number> [--owner-agreed]");
    return 1;
  }
  const pr = read(number);
  const gate = run("sh", [fileURLToPath(new URL("kitchen.sh", import.meta.url)), "--ready", number, "--repo", REPO], { stdio: "inherit" }).status;
  const settings = readFileSync(new URL("../gate.toml", import.meta.url), "utf8").replaceAll("\r\n", "\n");
  const why = refusal(pr, read(number), gate, settings, flag === "--owner-agreed");
  if (why) {
    console.error(`Pull request ${number} was not merged. ${why}`);
    if (gate === 1) {
      for (const job of neverStarted(cancelledJobs(pr.head.sha))) {
        console.error(`"${job.name}" never started: GitHub had no machine for it. Nothing is wrong in the change. Run it again, signed in as the owner:\n  gh api -X POST repos/${REPO}/actions/jobs/${job.id}/rerun`);
      }
    }
    return 1;
  }
  // Refused by git itself if the branch has moved on since: then the pull request takes it in first.
  if (run("git", ["push", "origin", `${pr.head.sha}:refs/heads/${pr.base.ref}`]).status !== 0) {
    console.error(`Pull request ${number} was not merged: ${pr.base.ref} did not take the commit. Merge ${pr.base.ref} into its branch and let the checks run again.`);
    return 1;
  }
  console.log(`Pull request ${number} is merged: ${pr.base.ref} is at ${pr.head.sha.slice(0, 7)}, the commit that was checked.`);
  return 0;
}

if (basename(process.argv[1]) === "merge.mjs") process.exit(main(process.argv.slice(2)));
