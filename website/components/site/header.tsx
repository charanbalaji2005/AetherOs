"use client";
import * as N from "@radix-ui/react-navigation-menu";
import * as D from "@radix-ui/react-dialog";
import { ChevronDown, Download, GitBranch, Menu, Search, X } from "lucide-react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { NAV, REPO } from "@/lib/site";
import { cn } from "@/lib/utils";
import { Mark } from "./logo";
import { openSearch } from "./command";

/** Full-width paper bar at the top of a page; shrinks to a floating dark bar once you scroll. */
export function Header() {
  const path = usePathname().replace(/(.)\/$/, "$1");
  const [small, setSmall] = useState(false);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const f = () => setSmall(scrollY > 60);
    f(); addEventListener("scroll", f, { passive: true });
    return () => removeEventListener("scroll", f);
  }, []);
  useEffect(() => setOpen(false), [path]);
  // A page listed in a menu lights that menu only; other pages light the item whose address they start with.
  const owner = NAV.find((n) => n.items?.some((i) => i.href === path)) ?? NAV.find((n) => (n.href === "/" ? path === "/" : path.startsWith(n.href)));
  const on = (href: string) => owner?.href === href;

  return (
    <header className="sticky top-0 z-50 h-[72px]">
      <div className={cn("relative mx-auto transition-all duration-300 ease-out", small ? "max-w-[1180px] translate-y-2.5 px-3" : "max-w-[100vw]")}>
        <div className={cn("flex items-center justify-between gap-3 transition-all duration-300", small ? "h-14 rounded-lg bg-[#111]/90 pl-4 pr-2 text-white shadow-[0_12px_40px_rgb(0_0_0/.55),inset_0_0_0_1px_#333] backdrop-blur-xl" : "h-[72px] bg-paper px-[clamp(18px,4.6vw,64px)] text-ink")}>
          <Link href="/" className="flex shrink-0 items-center gap-3 font-head text-[1.35rem] font-bold tracking-[-0.04em]">
            <Mark className="h-8" /><span className="whitespace-nowrap">BlackBox OS</span>
          </Link>

          <N.Root delayDuration={80} className="relative hidden lg:block">
            <N.List className="flex items-center">
              {NAV.map((n) => (
                <N.Item key={n.label} className="relative">
                  {n.items ? (
                    <>
                      <N.Trigger className={cn("group flex h-11 items-center gap-1 px-3 text-[15px] font-medium xl:px-3.5", on(n.href) && "font-semibold")}>
                        {n.label}<ChevronDown size={14} className="transition-transform group-data-[state=open]:rotate-180" />
                      </N.Trigger>
                      <N.Content className="absolute left-1/2 top-full z-10 w-[540px] -translate-x-1/2 pt-3">
                        <ul className="grid grid-cols-2 gap-1 rounded-lg border border-line bg-coal p-2.5 text-white shadow-2xl">
                          {n.items.map((i) => (
                            <li key={i.href + i.label}><N.Link asChild><Link href={i.href} className="block rounded-md p-3 hover:bg-white/10"><span className="block font-head font-semibold tracking-tight">{i.label}</span><span className="text-sm leading-snug text-[#a1a1aa]">{i.note}</span></Link></N.Link></li>
                          ))}
                          <li className="col-span-2 border-t border-line pt-1"><N.Link asChild><Link href={n.href} className="block rounded-md p-3 font-head font-semibold tracking-tight hover:bg-white/10">Open {n.label.toLowerCase()}</Link></N.Link></li>
                        </ul>
                      </N.Content>
                    </>
                  ) : (
                    <N.Link asChild active={on(n.href)}><Link href={n.href} className={cn("flex h-11 items-center px-3 text-[15px] font-medium xl:px-3.5", on(n.href) && "font-semibold")}>{n.label}</Link></N.Link>
                  )}
                  {on(n.href) && <span className="pointer-events-none absolute inset-x-3 -bottom-1 h-[3px] bg-current" />}
                </N.Item>
              ))}
            </N.List>
          </N.Root>

          <div className="flex items-center gap-0.5">
            <button type="button" onClick={openSearch} aria-label="Search the site" className="grid size-11 place-items-center rounded-md hover:bg-current/10"><Search size={20} /></button>
            <a href={REPO} aria-label="Source code on GitHub" className="hidden size-11 place-items-center rounded-md hover:bg-current/10 sm:grid"><GitBranch size={20} /></a>
            <Link href="/download" className={cn("ml-1.5 hidden h-10 items-center gap-2 rounded-md px-4 font-head text-[15px] font-semibold sm:flex", small ? "bg-white text-black hover:bg-[#d9d9d9]" : "bg-black text-white hover:bg-[#2a2a2a]")}><Download size={16} />Download ISO</Link>
            <D.Root open={open} onOpenChange={setOpen}>
              <D.Trigger aria-label="Open menu" className="grid size-11 place-items-center rounded-md hover:bg-current/10 lg:hidden"><Menu size={23} /></D.Trigger>
              <D.Portal>
                <D.Content aria-describedby={undefined} className="fixed inset-0 z-[70] overflow-y-auto bg-void px-5 pb-10 text-white">
                  <div className="flex h-[72px] items-center justify-between"><D.Title className="flex items-center gap-3 text-xl"><Mark className="h-8" />BlackBox OS</D.Title><D.Close aria-label="Close menu" className="grid size-11 place-items-center"><X size={24} /></D.Close></div>
                  <nav className="mt-2 grid gap-x-8 sm:grid-cols-2">
                    {NAV.map((n) => (
                      <div key={n.label} className="border-t border-line py-4">
                        <Link href={n.href} onClick={() => setOpen(false)} className="font-head text-2xl font-semibold tracking-tight">{n.label}</Link>
                        {n.items && <ul className="mt-2 grid grid-cols-2 gap-x-4">{n.items.map((i) => <li key={i.label}><Link href={i.href} onClick={() => setOpen(false)} className="block py-2.5 text-mute">{i.label}</Link></li>)}</ul>}
                      </div>
                    ))}
                  </nav>
                  <Link href="/download" onClick={() => setOpen(false)} className="btn btn-solid mt-4 w-full"><Download size={18} />Download ISO</Link>
                </D.Content>
              </D.Portal>
            </D.Root>
          </div>
        </div>
        {/* the cut tab under the logo */}
        <div aria-hidden className={cn("absolute left-0 top-full h-[22px] w-[clamp(210px,21vw,330px)] bg-paper transition-opacity duration-200 [clip-path:polygon(0_0,100%_0,calc(100%_-_22px)_100%,0_100%)]", small && "opacity-0")} />
      </div>
    </header>
  );
}
