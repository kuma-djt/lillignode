// docs/page-interface.md lists every name the page, the window's door and the connector read or send. This
// check reads the same names out of the source and fails on one the list lacks, or lists and the source lacks.
//
//   node checks/interface.mjs            the check
//   node checks/interface.mjs --names    print the names read from the source, for filling in the list
//
// A list in the document follows a line naming where its names come from:
//   <!-- names: keys src/page.rs fn agent_json -->
//   keys: the JSON names a function writes      asks: the JSON names it reads
//   fields: a struct's fields                   words: the words it matches on
//   says: the fixed words it answers with
//   gets, posts: the addresses `answer` serves  args: the connector's tools and what each takes
// Several sources are joined with "+". The names are what stands in backticks in each row's first cell.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (f) => readFileSync(join(root, f), "utf8").replace(/\r\n/g, "\n");

// The text of `fn name`, `struct name` or `impl Name`, from its line to its closing brace: rustfmt puts that brace alone
// at the indent the item began at. Comments go, so a name only spoken of is not a name sent.
function item(file, what) {
  const lines = read(file).split("\n");
  const head = new RegExp(`^(\\s*)(pub(\\(crate\\))? )?${what}\\b`);
  const from = lines.findIndex((l) => head.test(l));
  if (from < 0) throw new Error(`${file} has no ${what}`);
  const indent = lines[from].match(/^\s*/)[0];
  const to = lines.findIndex((l, i) => i > from && l === indent + "}");
  return lines.slice(from, to + 1).filter((l) => !/^\s*\/\//.test(l)).join("\n");
}
const all = (text, ...patterns) => patterns.flatMap((p) => [...text.matchAll(p)].map((m) => m[1]));
const route = /^\s*"([a-z.\/-]*)"(?: if [^=]*(?:==[^=]*)*)? =>/gm;
const readers = {
  keys: (t) => all(t, /"(\w+)":/g, /\["(\w+)"\]\s*=[^=]/g, /insert\("(\w+)"/g, /\.ask\("(\w+)"/g, /\("(\w+)", drawn\./g),
  asks: (t) => all(t, /\["(\w+)"\]/g, /\.get\("(\w+)"\)/g, /(?:text|yes|id|id_of|part)\((?:v, )?"(\w+)"\)/g),
  // A field the program keeps to itself is not sent.
  fields: (t) => all(t.replace(/#\[serde\(skip\)\]\n.*/g, ""), /^\s+(?:pub )?(\w+): /gm),
  // Every word of an arm: "a" | "b" =>, ("a", x) => and Some("a") =>.
  words: (t) => t.replace(/\n\s*\|/g, " |").split("\n").filter((l) => l.includes("=>")).flatMap((l) => all(l.split("=>")[0], /"([a-z_-]+)"/g))
    .concat(all(t, /action == "([a-z-]+)"/g)),
  says: (t) => all(t, /=> "([a-z-]+)"/g, /\(\s*"([a-z-]+)", (?:Some|None)/g),
  gets: (t) => all(t.slice(t.indexOf("match rest {")), route).concat(all(t, /starts_with\("(\w+\/)"\)/g)).map((n) => n || "./"),
  posts: (t) => all(t.slice(0, t.indexOf("let Some(rest) = rest else")), /Some\((?:\w+ @ \()?("[\w-]+"(?: \| "[\w-]+")*)\)/g).flatMap((l) => all(l, /"([\w-]+)"/g)),
  args: (t) => all(t, /"name": "(\w+)"/g, /^\s+"(\w+)": \{ ?"type"/gm, /"(\w+)": \{ "type"/g, /^\s+"(\w+)": \{$/gm, /^\s+"(\w+)": \1,?$/gm)
    .filter((n) => !["inputSchema", "properties", "items"].includes(n)),
};
function inSource(from) {
  const names = from.split("+").flatMap((one) => {
    const [, how, file, what] = one.trim().match(/^(\w+) (\S+) (.+)$/);
    const got = readers[how](item(file, what));
    if (!got.length) throw new Error(`nothing read for: ${one.trim()}`);
    return got;
  });
  return new Set(names);
}

const doc = read("docs/page-interface.md");
let wrong = 0, lists = 0, count = 0;
for (const [, from, after] of doc.matchAll(/<!-- names: (.+?) -->\n([\s\S]*?)(?=\n<!-- names: |\n## |$)/g)) {
  const source = inSource(from);
  if (process.argv.includes("--names")) { console.log(from + "\n  " + [...source].join(" ")); continue; }
  const listed = new Set(after.split("| --- | --- |\n")[1]?.split("\n").filter((l) => l.startsWith("| `")).flatMap((l) => all(l.split("|")[1], /`([^`]*)`/g)));
  const missing = [...source].filter((n) => !listed.has(n)), gone = [...listed].filter((n) => !source.has(n));
  if (missing.length) console.log(`FAIL  ${from}: sent or read, and not listed: ${missing.join(", ")}`);
  if (gone.length) console.log(`FAIL  ${from}: listed, and not in the source: ${gone.join(", ")}`);
  wrong += missing.length + gone.length; lists++; count += source.size;
}
if (!process.argv.includes("--names")) {
  if (!lists) { console.log("FAIL  docs/page-interface.md has no lists"); wrong = 1; }
  console.log(`${lists} lists, ${count} names read from the source, ${wrong} wrong`);
}
process.exit(wrong ? 1 : 0);
