// Which commands are asked about first, for the add-ons Lillignode gives an
// agent that runs every command its model asks for (pi-add-on.js and
// opencode-add-on.js). It goes by the words of the command: what a script
// does once it runs is not seen here.

const word = (names) => new RegExp(`(?<=^|[\\s;&|(){}"'\`\\\\/])(${names})(\\.exe)?(?=$|[\\s;&|(){}"'\`])`, "i");
// The first sign found names what is asked, so pushing comes before the rest.
const SIGNS = [
  ["push", /\b(git|hg|docker|podman)\b[^;&|\n]*(?<!\bstash)\spush(?=$|[\s;&|)"'`])/i],
  ["delete something", word("rm|rmdir|unlink|shred|del|erase|rd|ri|remove-item")],
  ["delete something", /\s--?delete\b/i],
  ["delete something", /\s(-X|--request|-Method)[\s=]*["']?delete\b/i],
  ["delete something", /\bgh\s[^;&|\n]*\bdelete\b/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\s(clean|restore)\b/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\sreset\b[^;&|\n]*\s--hard\b/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\scheckout\b[^;&|\n]*\s(--|\.|-f|--force)(?=\s|$)/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\sbranch\b[^;&|\n]*\s-[a-z]*d/i],
  ["throw changes away", /\bgit\b[^;&|\n]*\sstash\s+(drop|clear)\b/i],
];

/** What a command would do that is asked about first, and where in it; null for any other. */
export function risk(command) {
  for (const [does, sign] of SIGNS) {
    const found = sign.exec(command);
    if (found) return { does, at: found.index };
  }
  return null;
}
