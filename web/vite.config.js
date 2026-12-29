import { defineConfig } from "vite";

// Relative paths, so that the site works at any address, also in a subfolder.
export default defineConfig({
  base: "./",
  build: { target: "es2022", assetsInlineLimit: 0 },
  worker: { format: "es" },
});
