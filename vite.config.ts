import tailwind from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwind()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/engine/**", "**/target/**"] } },
  // Macは13以降（Safari 16）、WindowsはWebView2
  build: { target: ["es2022", "safari16", "chrome110"], sourcemap: false },
});
