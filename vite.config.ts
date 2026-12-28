import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1430, strictPort: true },
  build: {
    target: "chrome120",
    rollupOptions: { input: ["index.html", "island.html"] },
  },
});
