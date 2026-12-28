import type { Metadata } from "next";
import { page } from "./site";
export const meta = (href: string): Metadata => { const p = page(href); return { title: href === "/" ? { absolute: "BlackBox OS, an independent Linux distribution" } : p.title, description: p.description, alternates: { canonical: href } }; };
