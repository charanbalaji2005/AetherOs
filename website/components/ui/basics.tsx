"use client";
import * as A from "@radix-ui/react-accordion";
import * as T from "@radix-ui/react-tabs";
import { Check, Copy, Plus } from "lucide-react";
import { useRef, useState, type ReactNode } from "react";
import { cn } from "@/lib/utils";

export function Accordion({ items }: { items: { q: string; a: ReactNode }[] }) {
  return (
    <A.Root type="multiple" className="border-t border-line">
      {items.map((x) => (
        <A.Item key={x.q} value={x.q} className="border-b border-line">
          <A.Header className="m-0 tracking-normal">
            <A.Trigger className="group flex w-full items-center justify-between gap-6 py-5 text-left font-head text-lg font-semibold tracking-tight">
              {x.q}<Plus size={20} className="shrink-0 transition-transform duration-200 group-data-[state=open]:rotate-45" />
            </A.Trigger>
          </A.Header>
          <A.Content className="max-w-[72ch] pb-6 text-mute [&_a]:underline [&_a]:underline-offset-4 [&_p+p]:mt-3">{x.a}</A.Content>
        </A.Item>
      ))}
    </A.Root>
  );
}

export function Tabs({ tabs, label }: { tabs: { name: string; body: ReactNode }[]; label: string }) {
  return (
    <T.Root defaultValue={tabs[0].name}>
      <T.List aria-label={label} className="noscroll flex gap-1 overflow-x-auto border-b border-line">
        {tabs.map((t) => (
          <T.Trigger key={t.name} value={t.name} className="-mb-px min-h-11 shrink-0 border-b-2 border-transparent! px-4 font-head font-semibold text-mute transition-colors hover:text-current data-[state=active]:border-current! data-[state=active]:text-inherit">{t.name}</T.Trigger>
        ))}
      </T.List>
      {tabs.map((t) => <T.Content key={t.name} value={t.name} className="pt-7 focus-visible:outline-none">{t.body}</T.Content>)}
    </T.Root>
  );
}

export function CopyButton({ text, className }: { text: string; className?: string }) {
  const [done, setDone] = useState(false);
  return (
    <button type="button" aria-label={done ? "Copied" : "Copy"} className={cn("grid size-10 shrink-0 place-items-center rounded-md text-mute transition-colors hover:bg-white/10 hover:text-white", className)}
      onClick={async () => { try { await navigator.clipboard.writeText(text); setDone(true); setTimeout(() => setDone(false), 1600); } catch { /* clipboard blocked: the text can still be selected */ } }}>
      {done ? <Check size={17} /> : <Copy size={17} />}
    </button>
  );
}

function shellLine(line: string, i: number) {
  const hash = line.search(/(^|\s)#/);
  const code = hash < 0 ? line : line.slice(0, hash), note = hash < 0 ? "" : line.slice(hash);
  const [, lead, cmd, rest] = /^(\s*(?:sudo\s+)?)(\S*)(.*)$/.exec(code) ?? [, "", "", code];
  return <span key={i} className="block min-h-[1.7em]"><span className="text-white/45">{lead}</span><span className="font-semibold text-white">{cmd}</span><span className="text-white/75">{rest}</span><span className="text-white/45">{note}</span></span>;
}

export function CodeBlock({ code, title, lang = "bash" }: { code: string; title?: string; lang?: string }) {
  const text = code.replace(/\n$/, "");
  return (
    <figure className="overflow-hidden rounded-lg border border-[#272727]! bg-coal text-white">
      <figcaption className="flex items-center justify-between border-b border-[#272727]! py-0.5 pl-4 pr-1 text-sm text-[#a1a1aa]">{title ?? (lang === "bash" ? "Terminal" : lang)}<CopyButton text={text} /></figcaption>
      <pre className="overflow-x-auto p-4 font-mono text-[13.5px] leading-[1.7]"><code>{lang === "bash" ? text.split("\n").map(shellLine) : text}</code></pre>
    </figure>
  );
}

/** Card whose edge lights up near the pointer. */
export function GlowCard({ children, className }: { children: ReactNode; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  return (
    <div ref={ref} className={cn("glow p-6", className)}
      onPointerMove={(e) => { const r = ref.current!.getBoundingClientRect(); ref.current!.style.setProperty("--mx", `${e.clientX - r.left}px`); ref.current!.style.setProperty("--my", `${e.clientY - r.top}px`); }}
      onPointerLeave={() => { ref.current!.style.setProperty("--mx", "-300px"); ref.current!.style.setProperty("--my", "-300px"); }}>
      {children}
    </div>
  );
}

export function Notice({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div role="note" className="rounded-lg border-2 border-current! p-5 sm:p-6">
      <p className="font-head text-lg font-semibold tracking-tight">{title}</p>
      <div className="mt-1.5 max-w-[75ch] text-mute [&_a]:underline [&_a]:underline-offset-4">{children}</div>
    </div>
  );
}
