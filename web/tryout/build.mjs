// Puts the page, with a made-up crew, in one file that opens in any browser: node tryout/build.mjs <file>
import react from "@vitejs/plugin-react";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";

const here = dirname(fileURLToPath(import.meta.url));
const { output } = await build({
  root: join(here, ".."), configFile: false, logLevel: "warn", plugins: [react()],
  build: { write: false, cssCodeSplit: false, rollupOptions: { input: join(here, "main.jsx") } },
});
const part = (end) => output.filter((o) => o.fileName.endsWith(end)).map((o) => o.code || o.source).join("\n");
const signs = readFileSync(join(here, "..", "..", "src", "signs.js"), "utf8");
const script = (code) => code.replace(/<\/script/g, "<\\/script");
writeFileSync(resolve(process.argv[2]), `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Lillignode page try-out</title>
<style>${part(".css")}</style>
</head>
<body>
<div id="root"></div>
<script>${script(signs)}</script>
<script type="module">${script(part(".js"))}</script>
</body>
</html>
`);
