import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({
  plugins: [canoa()],
  worker: { plugins: () => [canoa()] },
});
