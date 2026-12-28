import docs from "@/data/docs.json";
import { PAGES } from "@/lib/site";
export const dynamic = "force-static";
export default function sitemap() {
  const base = (process.env.SITE_URL ?? "http://localhost:3000").replace(/\/$/, "");
  return [...PAGES.map((p) => p.href), ...docs.filter((d) => d.slug).map((d) => `/docs/${d.slug}`)].map((p) => ({ url: `${base}${p === "/" ? "/" : p + "/"}` }));
}
