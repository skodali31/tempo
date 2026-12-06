import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  // Relative paths, so the built page works from any folder.
  base: "./",
  // The example games live in ../examples.
  server: { fs: { allow: [".."] } },
  // The engine worker imports the WebAssembly module, which needs ES module workers.
  worker: { format: "es" },
});
