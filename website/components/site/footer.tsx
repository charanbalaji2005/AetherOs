import Link from "next/link";
import { FOOTER } from "@/lib/site";
import { Mark } from "./logo";

export function Footer() {
  return (
    <footer className="relative overflow-hidden border-t border-line bg-void">
      <Mark className="pointer-events-none absolute -bottom-24 -right-10 h-[420px] text-white/[.045]" />
      <div className="wrap relative grid gap-12 py-16 lg:grid-cols-[1.3fr_2fr]">
        <div>
          <Link href="/" className="inline-flex items-center gap-4 font-head text-4xl font-bold tracking-[-0.045em]"><Mark metal className="h-14" />BlackBox OS</Link>
          <p className="mt-4 text-lg text-mute">Independent by design. Open by nature.</p>
        </div>
        <nav aria-label="Footer" className="grid grid-cols-2 gap-8 sm:grid-cols-4">
          {FOOTER.map((g) => (
            <div key={g.title}>
              <p className="font-head font-semibold">{g.title}</p>
              <ul className="mt-2">{g.links.map((l) => <li key={l.label}><Link href={l.href} className="block py-1.5 text-mute hover:text-white">{l.label}</Link></li>)}</ul>
            </div>
          ))}
        </nav>
      </div>
      <div className="wrap relative flex flex-wrap justify-between gap-x-8 gap-y-2 border-t border-line py-6 text-sm text-mute">
        <p>© 2026 BlackBox OS Project. Code under GPL-3.0-or-later, artwork under CC BY-SA 4.0.</p>
        <p>An independent project, not affiliated with GNOME or the Linux Foundation.</p>
      </div>
    </footer>
  );
}
