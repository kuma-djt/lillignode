// Loaded as modules, by Pi, OpenCode and Node.
const MODULES = ["src/opencode-add-on.js", "src/pi-add-on.js", "src/risk.js"];

export default [
  { files: ["**/*.js"], ignores: MODULES, languageOptions: { ecmaVersion: 2024, sourceType: "script" }, rules: { "no-undef": "off", "no-unused-vars": ["error", { args: "none", caughtErrors: "none" }], "no-dupe-keys": "error", "no-unreachable": "error", "no-const-assign": "error", "no-redeclare": "error", "no-self-assign": "error", "no-dupe-args": "error", "no-dupe-else-if": "error", "no-duplicate-case": "error", "use-isnan": "error", "valid-typeof": "error" } },
  { files: ["**/*.mjs", ...MODULES], languageOptions: { ecmaVersion: 2024, sourceType: "module" }, rules: { "no-unused-vars": ["error", { args: "none", caughtErrors: "none" }], "no-dupe-keys": "error", "no-unreachable": "error", "no-const-assign": "error", "no-redeclare": "error", "no-dupe-else-if": "error", "no-duplicate-case": "error", "use-isnan": "error", "valid-typeof": "error" } },
];
