"use client";
import { Command } from "cmdk";
import * as D from "@radix-ui/react-dialog";
import { BookOpen, FileText, Package, Search } from "lucide-react";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import docs from "@/data/docs-index.json";
import packages from "@/data/packages.json";
import { PAGES } from "@/lib/site";

/** Every word must appear. Titles rank above descriptions and body text. */
const rank = (value: string, search: string, keywords: string[] = []) => {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean), title = value.toLowerCase(), all = `${title} ${keywords.join(" ").toLowerCase()}`;
  if (!words.every((w) => all.includes(w))) return 0;
  return title.split(" ")[1]?.startsWith(words[0]) ? 1 : words.every((w) => title.includes(w)) ? 0.8 : 0.3;
};

export const openSearch = () => dispatchEvent(new Event("open-search"));

/** Site search: Ctrl K, Cmd K or / */
export function CommandMenu() {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const router = useRouter();
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = /INPUT|TEXTAREA|SELECT/.test((e.target as HTMLElement).tagName);
      if ((e.key.toLowerCase() === "k" && (e.metaKey || e.ctrlKey)) || (e.key === "/" && !typing)) { e.preventDefault(); setOpen((o) => !o); }
    };
    const show = () => setOpen(true);
    addEventListener("keydown", key); addEventListener("open-search", show);
    return () => { removeEventListener("keydown", key); removeEventListener("open-search", show); };
  }, []);
  const go = (href: string) => { setOpen(false); setQ(""); router.push(href); };
  const item = "flex cursor-pointer items-center gap-3 rounded-md px-3 py-2.5 data-[selected=true]:bg-white data-[selected=true]:text-black [&_small]:ml-auto [&_small]:truncate [&_small]:pl-4 [&_small]:text-[13px] [&_small]:opacity-60";
  const group = "[&_[cmdk-group-heading]]:px-3 [&_[cmdk-group-heading]]:pb-1 [&_[cmdk-group-heading]]:pt-3 [&_[cmdk-group-heading]]:text-sm [&_[cmdk-group-heading]]:text-mute";
  const hits = q.length > 1 ? packages.filter((p) => p.n.includes(q.toLowerCase()) || p.s.toLowerCase().includes(q.toLowerCase())).slice(0, 8) : [];
  return (
    <D.Root open={open} onOpenChange={setOpen}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-[80] bg-black/70 backdrop-blur-sm" />
        <D.Content aria-describedby={undefined} className="fixed left-1/2 top-[12vh] z-[81] w-[calc(100vw-32px)] max-w-2xl -translate-x-1/2 overflow-hidden rounded-lg border border-line bg-coal text-white shadow-2xl">
          <D.Title className="sr-only">Search BlackBox OS</D.Title>
          <Command loop filter={rank}>
            <div className="flex items-center gap-3 border-b border-line px-4"><Search size={19} className="text-mute" /><Command.Input value={q} onValueChange={setQ} placeholder="Search pages, docs and packages" className="h-14 w-full bg-transparent text-base outline-none placeholder:text-[#777]" /></div>
            <Command.List className="max-h-[56vh] overflow-y-auto p-2">
              <Command.Empty className="px-3 py-8 text-center text-mute">Nothing matches “{q}”. Try a package name or a word like “encryption”.</Command.Empty>
              <Command.Group heading="Documentation" className={group}>
                {docs.map((d) => <Command.Item key={d.slug} value={`doc ${d.title}`} keywords={[d.summary, d.text]} onSelect={() => go(d.slug ? `/docs/${d.slug}` : "/docs")} className={item}><BookOpen size={17} className="shrink-0" />{d.title}<small>{d.summary}</small></Command.Item>)}
              </Command.Group>
              <Command.Group heading="Pages" className={group}>
                {PAGES.filter((p) => p.href !== "/docs").map((p) => <Command.Item key={p.href} value={`page ${p.title} ${p.href}`} keywords={[p.description]} onSelect={() => go(p.href)} className={item}><FileText size={17} className="shrink-0" />{p.title}<small>{p.href}</small></Command.Item>)}
              </Command.Group>
              {hits.length > 0 && <Command.Group heading="Packages" className={group}>
                {hits.map((p) => <Command.Item key={p.n} value={`pkg ${p.n} ${p.s}`} onSelect={() => { try { sessionStorage.setItem("pkg", p.n); } catch {} dispatchEvent(new CustomEvent("pkg", { detail: p.n })); go("/packages"); }} className={item}><Package size={17} className="shrink-0" />{p.n}<small>{p.s}</small></Command.Item>)}
              </Command.Group>}
            </Command.List>
          </Command>
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}
