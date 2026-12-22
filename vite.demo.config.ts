// Bouwt een losse HTML-demo (zonder Tauri) om de schermen te bekijken.
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { viteSingleFile } from "vite-plugin-singlefile";
import pkg from "./package.json";
export default defineConfig({
  plugins: [react(), viteSingleFile()],
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  build: { outDir: "dist-demo", assetsInlineLimit: 100_000_000 },
});
