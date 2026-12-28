// Turns content/docs/*.md into data/docs.json, and draws the dotted world map.
// Runs by itself before `npm run dev` and `npm run build`.
import fs from "node:fs";
import DottedMap from "dotted-map";

export const slug = (s) => "on-" + s.toLowerCase().replace(/[`'’]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
const docs = fs.readdirSync("content/docs").filter((f) => f.endsWith(".md")).map((f) => {
  const raw = fs.readFileSync(`content/docs/${f}`, "utf8").replace(/\r/g, "");
  const [, head, body] = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(raw) ?? (() => { throw new Error(`${f}: missing title block`); })();
  const meta = Object.fromEntries(head.split("\n").map((l) => { const i = l.indexOf(":"); return [l.slice(0, i).trim(), l.slice(i + 1).trim()]; }));
  const headings = [...body.replace(/```[\s\S]*?```/g, "").matchAll(/^(##) (.+)$/gm)].map((m) => ({ text: m[2].replace(/`/g, ""), id: slug(m[2]) }));
  return { slug: f === "index.md" ? "" : f.slice(0, -3), title: meta.title, nav: meta.nav ?? meta.title, summary: meta.summary, group: meta.group, order: +meta.order, headings, body };
}).sort((a, b) => a.order - b.order);
fs.writeFileSync("data/docs.json", JSON.stringify(docs));
fs.writeFileSync("data/docs-index.json", JSON.stringify(docs.map(({ body, order, headings, ...d }) => ({ ...d, text: body.replace(/[`*|#>\[\]()-]+/g, " ").replace(/\s+/g, " ").trim() }))));

const map = new (DottedMap.default ?? DottedMap)({ height: 60, grid: "diagonal" });
const pts = map.getPoints();
fs.writeFileSync("data/map.json", JSON.stringify({ w: map.image?.width ?? Math.ceil(Math.max(...pts.map((p) => p.x)) + 1), h: map.image?.height ?? Math.ceil(Math.max(...pts.map((p) => p.y)) + 1), p: pts.map((p) => [+p.x.toFixed(2), +p.y.toFixed(2)]) }));
console.log(`${docs.length} documentation pages, ${pts.length} map points`);
