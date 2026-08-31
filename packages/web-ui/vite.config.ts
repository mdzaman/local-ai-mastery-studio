import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Served statically by aimasteryd from packages/web-ui/dist at "/".
// HashRouter + relative base means no server-side routing is required.
export default defineConfig({
  plugins: [react()],
  base: "./",
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
  server: {
    proxy: {
      "/api": {
        target: "http://127.0.0.1:4640",
        changeOrigin: true,
        ws: true,
      },
    },
  },
});
