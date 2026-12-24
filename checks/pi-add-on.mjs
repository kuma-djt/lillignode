// What Pi is made to ask about: src/pi-add-on.js, the add-on Lillignode
// starts every Pi with, given commands and answers. No Pi, no build and no
// browser: `node checks/pi-add-on.mjs`.
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../src/pi-add-on.js", import.meta.url), "utf8");
const load = (crew) => import("data:text/javascript," + encodeURIComponent(`const CREW = ${JSON.stringify(crew)};\n${source}`));
const { default: addOn, risk, shown } = await load(null);
let wrong = 0;
const is = (what, got, want) => {
  if (JSON.stringify(got) === JSON.stringify(want)) return;
  wrong++;
  console.log(`WRONG  ${what}: got ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
};

const ASKED = {
  push: [
    "git push", "git push --force origin main", "git -C ../site push", "git add . && git commit -m x && git push",
    "GIT_SSH_COMMAND='ssh -i k' git push origin HEAD", "docker push me/app", "cd web\ngit push",
  ],
  "delete something": [
    "rm old.txt", "rm -rf build", "sudo rm -r /srv", "/bin/rm x", "ls; rm x", "ls | xargs rm", "$(rm x)", "true &&rm x",
    "find . -name '*.log' -delete", "rsync -a --delete a/ b/", "rmdir out", "unlink a", "shred -u key", "bash -c 'rm x'",
    "Remove-Item -Recurse out", "del /q *.tmp", "cmd /c rd /s out", "gh repo delete me/old --yes", "git rm a.txt",
    "curl -X DELETE https://x.test/a", "curl --request=DELETE https://x.test/a", "Invoke-RestMethod -Method Delete https://x.test/a",
  ],
  "throw changes away": [
    "git clean -fd", "git reset --hard", "git reset --hard HEAD~3", "git checkout -- src", "git checkout .", "git checkout -f main",
    "git restore src/app.rs", "git branch -D old", "git stash drop", "git stash clear",
  ],
};
const NOT_ASKED = [
  "ls -la", "cat rm.txt", "npm run build", "cargo test", "git status", "git pull", "git log --oneline", "git commit -m 'tidy'",
  "git checkout -b push-notes", "git checkout main", "git reset HEAD a.txt", "git stash", "git stash push", "git branch", "echo form", "ls norm/",
  "grep -rn delete_user src", "node scripts/push.js", "curl https://x.test/deleted", "npm run format", "python -m pytest -k alarm",
];
for (const [does, commands] of Object.entries(ASKED)) for (const c of commands) is(c, risk(c)?.does ?? null, does);
for (const c of NOT_ASKED) is(c, risk(c), null);

// A long command shows the part it is asked about, on one line.
const long = "echo " + "word ".repeat(200) + "\nrm old.txt\n" + "echo done; ".repeat(60);
is("a long command, cut", shown(long, risk(long).at).includes("rm old.txt") && shown(long, risk(long).at).length < 400, true);
is("a line break and an escape", shown("rm a\n\u001b[2Jb", 0), "rm a [2Jb");

// Loaded as Pi loads it: what runs, what is asked, and what is refused.
const started = (make, more = {}) => {
  const pi = { on: (name, f) => (pi[name] = f), servers: [], registerMcpServer: (...s) => pi.servers.push(s), ...more };
  make(pi);
  return pi;
};
const pi = started(addOn);
is("no connector", pi.servers, []);
const asks = [];
const run = (command, answer, hasUI = true) =>
  pi.tool_call({ toolName: "bash", input: { command } }, { hasUI, ui: { select: async (...q) => (asks.push(q), answer) } });
is("a command that is not asked about", [await run("ls", "No"), asks.length], [undefined, 0]);
is("Yes", await run("rm a", "Yes"), undefined);
is("the question", asks[0], ["rm a\n\nThis would delete something. Run it?", ["No", "Yes"]]);
is("No", (await run("rm a", "No"))?.block, true);
is("the question closed", (await run("rm a", undefined))?.block, true);
is("nobody to ask", [(await run("git push", "Yes", false))?.block, asks.length], [true, 3]);
is("a tool with no command", await pi.tool_call({ toolName: "read", input: { path: "rm" } }, {}), undefined);

const crew = { command: "lillignode", args: ["connector"] };
const { default: withCrew } = await load(crew);
is("the connector", started(withCrew).servers, [["lillignode", { ...crew, exposure: "direct" }]]);
is("a Pi that takes no servers still asks", typeof started(withCrew, { registerMcpServer: undefined }).tool_call, "function");

const count = Object.values(ASKED).flat().length + NOT_ASKED.length;
console.log(wrong ? `${wrong} wrong` : `${count} commands and 10 answers, 0 wrong`);
process.exit(wrong ? 1 : 0);
