"use client";
import { ArrowLeft, ArrowRight, ChevronDown, ChevronRight, Search } from "lucide-react";
import Link from "next/link";
import { isValidElement, useEffect, useState, type ReactNode } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import index from "@/data/docs-index.json";
import { REPO } from "@/lib/site";
import { cn } from "@/lib/utils";
import { openSearch } from "../site/command";
import { CodeBlock } from "../ui/basics";

export type Doc = { slug: string; title: string; nav: string; summary: string; group: string; headings: { text: string; id: string }[]; body: string };
const href = (s: string) => (s ? `/docs/${s}` : "/docs");
const groups = [...new Set(index.map((d) => d.group))];
const words = (n: ReactNode): string => (typeof n === "string" ? n : Array.isArray(n) ? n.map(words).join("") : isValidElement<{ children?: ReactNode }>(n) ? words(n.props.children) : "");

function Nav({ slug }: { slug: string }) {
  return groups.map((g) => (
    <div key={g} className="mb-7"><p className="mb-1.5 px-3 font-head font-semibold">{g}</p>
      <ul>{index.filter((d) => d.group === g).map((d) => <li key={d.slug}><Link href={href(d.slug)} aria-current={d.slug === slug ? "page" : undefined} className={cn("block rounded-md px-3 py-2 text-[15px]", d.slug === slug ? "bg-white font-semibold text-black" : "text-mute hover:text-white")}>{d.nav}</Link></li>)}</ul></div>
  ));
}

export function DocsPage({ doc }: { doc: Doc }) {
  const at = index.findIndex((d) => d.slug === doc.slug), prev = index[at - 1], next = index[at + 1];
  const [menu, setMenu] = useState(false), [seen, setSeen] = useState(doc.headings[0]?.id);
  useEffect(() => {
    const f = () => { let id = doc.headings[0]?.id; for (const h of doc.headings) if ((document.getElementById(h.id)?.getBoundingClientRect().top ?? 9e9) < 140) id = h.id; setSeen(id); };
    f(); addEventListener("scroll", f, { passive: true }); return () => removeEventListener("scroll", f);
  }, [doc]);
  return (
    <div className="wrap grid grid-cols-[minmax(0,1fr)] gap-x-12 pb-24 pt-14 lg:grid-cols-[230px_minmax(0,1fr)] xl:grid-cols-[230px_minmax(0,1fr)_200px]">
      <aside className="max-lg:mb-8">
        <div className="lg:sticky lg:top-24 lg:max-h-[calc(100vh-110px)] lg:overflow-y-auto lg:pr-2">
          <button type="button" onClick={openSearch} className="mb-6 flex h-11 w-full items-center gap-2.5 rounded-md border border-line bg-coal px-3 text-mute hover:border-[#666]!"><Search size={17} />Search docs<kbd className="ml-auto font-sans text-[13px]">Ctrl K</kbd></button>
          <button type="button" aria-expanded={menu} onClick={() => setMenu(!menu)} className="flex h-12 w-full items-center justify-between rounded-md border border-line px-3 font-semibold lg:hidden">{doc.nav}<ChevronDown size={18} className={cn("transition-transform", menu && "rotate-180")} /></button>
          <nav aria-label="Documentation" className={cn("max-lg:mt-5", !menu && "max-lg:hidden")}><Nav slug={doc.slug} /></nav>
        </div>
      </aside>
      <article>
        <nav aria-label="Breadcrumb" className="mb-5 flex items-center gap-1.5 text-sm text-mute"><Link href="/docs" className="hover:text-white">Docs</Link><ChevronRight size={14} /><span>{doc.group}</span></nav>
        <h1 className="text-[clamp(2.2rem,4.6vw,3.4rem)]">{doc.title}</h1>
        <div className="prose mt-8">
          <Markdown remarkPlugins={[remarkGfm]} components={{
            h2: ({ children }) => { const id = doc.headings.find((h) => h.text === words(children))?.id; return <h2 id={id}>{children}</h2>; },
            a: ({ href: h = "", children }) => (h.startsWith("/") ? <Link href={h}>{children}</Link> : <a href={h}>{children}</a>),
            table: ({ children }) => <div className="overflow-x-auto"><table className="tbl min-w-[480px]">{children}</table></div>,
            pre: ({ children }) => { const c = isValidElement<{ className?: string; children?: ReactNode }>(children) ? children.props : { children }; return <CodeBlock code={words(c.children)} lang={/language-(\w+)/.exec(("className" in c && c.className) || "")?.[1]?.replace("text", "Diagram") ?? "bash"} />; },
          }}>{doc.body}</Markdown>
        </div>
        <div className="mt-16 grid gap-4 border-t border-line pt-8 sm:grid-cols-2">
          {prev ? <Link href={href(prev.slug)} className="group rounded-lg border border-line p-5 hover:bg-white hover:text-black"><span className="flex items-center gap-2 text-sm text-mute group-hover:text-[#444]"><ArrowLeft size={15} />Previous</span><span className="font-head text-xl font-semibold tracking-tight">{prev.nav}</span></Link> : <span />}
          {next && <Link href={href(next.slug)} className="group rounded-lg border border-line p-5 text-right hover:bg-white hover:text-black"><span className="flex items-center justify-end gap-2 text-sm text-mute group-hover:text-[#444]">Next<ArrowRight size={15} /></span><span className="font-head text-xl font-semibold tracking-tight">{next.nav}</span></Link>}
        </div>
        <p className="mt-8 text-sm text-mute">Found a mistake? <a className="link" href={`${REPO}/issues/new`}>Report it on GitHub</a></p>
      </article>
      <aside className="hidden xl:block">{doc.headings.length > 1 && <nav aria-label="On this page" className="sticky top-28 text-[15px]"><p className="mb-2 font-head font-semibold">On this page</p><ul className="border-l border-line">{doc.headings.map((h) => <li key={h.id}><a href={`#${h.id}`} className={cn("-ml-px block border-l-2 border-transparent! py-1.5 pl-4 leading-snug", seen === h.id ? "border-white! text-white" : "text-mute hover:text-white")}>{h.text}</a></li>)}</ul></nav>}</aside>
    </div>
  );
}
