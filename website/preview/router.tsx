// Stand-ins for next/link and next/navigation, so the same pages run as one file with #page addresses.
import { useSyncExternalStore, type AnchorHTMLAttributes, forwardRef } from "react";
import docs from "@/data/docs-index.json";
import { PAGES } from "@/lib/site";

const paths = [...PAGES.map((p) => p.href), ...docs.filter((d) => d.slug).map((d) => `/docs/${d.slug}`)];
const key = (p: string) => p.replace(/^\/|\/$/g, "").replace(/\//g, "-") || "home";
const byKey = new Map(paths.map((p) => [key(p), p]));
let now = byKey.get(location.hash.slice(1)) ?? "/";
const subs = new Set<() => void>();
const jump = (id: string) => requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView());
addEventListener("hashchange", () => {
  const h = location.hash.slice(1), p = h ? byKey.get(h) : "/";
  if (!p) return jump(h);
  if (p !== now) { now = p; subs.forEach((f) => f()); scrollTo(0, 0); }
});
export const usePathname = () => useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, () => now);
const go = (href: string) => { location.hash = key(href); };
export const useRouter = () => ({ push: go });
export const notFound = () => null;

type P = AnchorHTMLAttributes<HTMLAnchorElement> & { href: string };
export default forwardRef<HTMLAnchorElement, P>(function Link({ href, ...p }, ref) {
  const inside = href.startsWith("/");
  return <a ref={ref} href={inside ? `#${key(href)}` : href} {...p} onClick={(e) => { p.onClick?.(e); if (inside && byKey.get(key(href)) === now) scrollTo({ top: 0, behavior: "smooth" }); }} />;
});
