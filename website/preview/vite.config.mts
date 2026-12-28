// Builds the whole site as one small folder with relative paths (npm run preview:build).
import path from "node:path";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
const root = import.meta.dirname, at = (p: string) => path.resolve(root, p);
export default defineConfig({
  root, base: "./", publicDir: at("../public"), plugins: [react()],
  define: { "process.env.NEXT_PUBLIC_BASE_PATH": '"."' },
  resolve: { alias: [{ find: /^next\/(link|navigation)$/, replacement: at("router.tsx") }, { find: /^@\//, replacement: at("..") + "/" }] },
  build: { outDir: at("dist"), emptyOutDir: true, assetsInlineLimit: 0, chunkSizeWarningLimit: 2000 },
});
