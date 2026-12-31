// What Pi and OpenCode are made to ask about: the add-ons Lillignode starts
// each of them with (src/risk.js, then src/pi-add-on.js or
// src/opencode-add-on.js), given commands and answers. No agent, no build and
// no browser: `node checks/add-ons.mjs`. The mod a new one starts as is tried here too.
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const source = (name) => readFileSync(new URL(`../src/${name}`, import.meta.url), "utf8");
const load = (crew, addOn = "pi-add-on.js") =>
  import("data:text/javascript," + encodeURIComponent(`const CREW = ${JSON.stringify(crew)};\n${source("risk.js")}${source(addOn)}`));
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
  "publish something": [
    "npm publish", "npm publish --access public", "pnpm -r publish", "yarn npm publish", "npm --prefix web run publish", "npx jsr publish",
    "cargo publish -p core", "uv publish", "twine upload dist/*", "gem push a.gem", "gh release create v1.0", "npm test && npm publish",
  ],
  "deploy something": [
    "vercel", "vercel --yes", "vercel --cwd web --yes", "vercel --token x", "vercel ./out", "npx vercel --prod", "vercel --token x --prod", "cd web && vercel", "vercel deploy", "netlify deploy --prod",
    "npx wrangler deploy", "fly deploy", "firebase deploy --only hosting", "gcloud app deploy", "npm run deploy", "npm run deploy:prod",
    "make deploy", "kubectl apply -f a.yaml", "terraform apply", "railway up",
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
  "npm run build:publisher", "npm install deploy-tools", "cat deploy.md", "grep -rn publish src", "git commit -m 'publish'", "gh release list",
  "vercel ls", "vercel --cwd web ls", "vercel --version", "vercel env pull", "cat vercel.json", "cd vercel", "terraform plan", "kubectl get pods", "docker compose up",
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

// Loaded as OpenCode loads it: what it asks about, and the figures it keeps.
const { default: openCode } = await load(null, "opencode-add-on.js");
const kept = mkdtempSync(join(tmpdir(), "lillignode-add-ons-"));
const figures = join(kept, "figures.json");
let decide;
const happened = [];
let wake;
const say = (event) => (happened.push(event), wake?.());
const tokens = { input: 1 };
const end = await openCode.setup({
  options: { conversation: "ses_mine", figures },
  permission: { hook: async (name, f) => name === "evaluate" && (decide = f) },
  session: { get: async ({ sessionID }) => ({ id: sessionID, title: "words", model: { id: "m" }, tokens }) },
  event: {
    async *subscribe({ signal }) {
      while (!signal.aborted) {
        while (happened.length) yield happened.shift();
        await new Promise((r) => (wake = r));
      }
    },
  },
});
const decided = (effect, action, ...resources) => {
  const event = { action, resources, effect };
  decide(event);
  return [event.effect, event.message ?? null];
};
is("OpenCode: ls", decided("allow", "shell", "ls"), ["allow", null]);
is("OpenCode: rm", decided("allow", "shell", "ls", "rm a"), ["ask", "This would delete something."]);
is("OpenCode: what its settings refuse", decided("deny", "shell", "rm a"), ["deny", null]);
is("OpenCode: a file named rm", decided("allow", "read", "rm"), ["allow", null]);
const file = async () => (await new Promise((r) => setTimeout(r, 50)), JSON.parse(readFileSync(figures, "utf8")));
say({ data: { sessionID: "ses_mine" } });
is("OpenCode: its figures and no words", await file(), { conversation: "ses_mine", model: { id: "m" }, tokens: { input: 1 } });
tokens.input = 2;
say({ data: { sessionID: "ses_other" } });
is("OpenCode: another conversation", (await file()).tokens.input, 1);
say({ data: { sessionID: "ses_mine" } });
is("OpenCode: figures again", (await file()).tokens.input, 2);
end();
rmSync(kept, { recursive: true });

// The mod every new one starts as counts one agent and more in their own words.
const counted = (...states) => {
  let tell;
  const said = [], el = (tag, more, inside) => typeof inside === "string" && said.push(inside);
  const page = { getElementById: () => ({ replaceChildren() {} }) };
  new Function("lillignode", "document", source("mod-first.js"))({ on: (f) => (tell = f), el }, page);
  tell({ agents: states.map((state) => ({ state })) });
  return said;
};
is("one that needs you", counted("need"), ["1 agent", "1 needs you"]);
is("two that need you", counted("need", "need", "done"), ["3 agents", "2 need you", "1 done"]);

const count = Object.values(ASKED).flat().length + NOT_ASKED.length;
console.log(wrong ? `${wrong} wrong` : `${count} commands and 19 answers, 0 wrong`);
process.exit(wrong ? 1 : 0);
