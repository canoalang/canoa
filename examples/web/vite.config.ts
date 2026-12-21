import { defineConfig } from "vite";
import canoa from "canoa/vite";

// The dev server and the preview send the requests of the API to `api/` (`cargo run`).
const proxy = { "/api": "http://127.0.0.1:8080" };

export default defineConfig({
  plugins: [canoa()],
  worker: { plugins: () => [canoa()] },
  server: { proxy },
  preview: { proxy },
});
