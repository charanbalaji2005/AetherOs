import type { NextConfig } from "next";

// `npm run build` writes a fully static site to out/.
// Set BASE_PATH=/BlackBox-Os when it is served from GitHub Pages under that folder.
const basePath = process.env.BASE_PATH ?? "";

export default {
  output: "export",
  trailingSlash: true,
  basePath,
  images: { unoptimized: true },
  env: { NEXT_PUBLIC_BASE_PATH: basePath },
} satisfies NextConfig;
