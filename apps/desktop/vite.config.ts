import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwind from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwind()],
  publicDir: "../../assets",
  clearScreen: false,
  server: { host: "localhost", port: 1420, strictPort: true },
  build: { target: "chrome109" },
});
