import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  resolve: { alias: { "@": new URL("./src", import.meta.url).pathname } },
  build: {
    rollupOptions: {
      output: { manualChunks: { dockview: ["dockview-react"] } },
    },
  },
  server: {
    proxy: { "/api": { target: process.env.BRIDGE_URL ?? "http://127.0.0.1:3030", changeOrigin: false } },
  },
});
