import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Two files with fixed names, which src/page.rs puts in the program. Tokens, signs and the page itself
// are served by Lillignode beside them.
export default defineConfig({
  plugins: [react()],
  build: {
    outDir: "dist",
    cssCodeSplit: false,
    rollupOptions: {
      input: "src/main.jsx",
      output: { entryFileNames: "react.js", assetFileNames: "react[extname]" },
    },
  },
});
