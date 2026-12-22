// Losse demo van het echte bootmenu van de stick (zelfde thema-bestanden).
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { viteSingleFile } from "vite-plugin-singlefile";
import pkg from "./package.json";
export default defineConfig({
  plugins: [react(), viteSingleFile()],
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  build: { outDir: "dist-bootdemo", assetsInlineLimit: 100_000_000, rollupOptions: { input: "bootdemo.html" } },
});
