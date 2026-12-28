"use client";
import * as D from "@radix-ui/react-dialog";
import { Search, X } from "lucide-react";
import Link from "next/link";
import { useEffect, useMemo, useState } from "react";
import packages from "@/data/packages.json";
import { zram, type Level } from "@/lib/profile";
import { REPO } from "@/lib/site";
import { asset, cn } from "@/lib/utils";
import { NextStep, PageHero, Rows, Section } from "../site/parts";
import { Accordion, CodeBlock, GlowCard, Notice } from "../ui/basics";
import { CipherCard } from "../ui/evervault";
import { Simulator } from "../ui/simulator";
import { LiveTerminal } from "../ui/terminal";
import { Mark } from "../site/logo";

/* ---------- Features ---------- */
export function FeaturesPage() {
  return (
    <>
      <PageHero title="Engineered for performance." lead={<p>A complete GNOME system with an engine that adapts, packages you can inspect and changes you can take back.</p>}><Link href="/download" className="btn btn-solid">Download ISO</Link></PageHero>
      <Section tone="paper" title="Desktop experience" lead={<p>One desktop, maintained and tested, instead of several half-finished ones.</p>}>
        <div className="grid items-start gap-10 lg:grid-cols-[1.4fr_1fr] [&>*]:min-w-0">
          <img src={asset("/img/screen-files.webp")} alt="GNOME Files on the BlackBox OS test image" className="shot w-full rounded-lg" />
          <Rows items={[{ t: "Built in", d: "Files, Settings, BlackBox Store, the Floorp browser, two terminals, text editor, calculator, image viewer, PDF viewer, disk tools and logs." }, { t: "Add the rest", d: "BlackBox Store installs apps from Flathub, including more web browsers." }, { t: "Works offline", d: "Welcome, settings and recovery need no internet connection." }]} />
        </div>
      </Section>
      <Section title="Adaptive engine" lead={<p>Lite, Balanced and Performance change power, compressed swap, animations and background work together.</p>}>
        <div className="grid gap-4 md:grid-cols-3">{[["Event driven", "It wakes on power events and memory pressure instead of checking all the time."], ["Heat aware", "It steps down at 90 °C and returns at 75 °C."], ["Yours to override", "Pick a profile and it stays, unless the processor overheats."]].map(([t, d]) => <GlowCard key={t} className="min-h-52"><h3 className="h3">{t}</h3><p className="mt-3 text-mute">{d}</p></GlowCard>)}</div>
        <p className="mt-8"><Link href="/performance" className="link font-semibold">See how a profile is chosen</Link></p>
      </Section>
      <Section tone="coal" title="Native packages">
        <div className="grid gap-12 lg:grid-cols-2 [&>*]:min-w-0">
          <div><p className="lead">Each package is described by one readable file. Packages contain no install scripts, so nothing hidden runs as administrator.</p><p className="mt-6"><Link href="/packages" className="link font-semibold">Browse all {packages.length} packages</Link></p></div>
          <CodeBlock title="packages/recipes/bash.toml, shortened" lang="toml" code={`name = "bash"\nversion = "5.3"\nrelease = 1\nsummary = "The GNU Bourne-Again shell"\nlicense = "GPL-3.0-or-later"\nbuild = "autotools"\nmakedepends = ["readline"]`} />
        </div>
      </Section>
      <Section tone="paper" split title="Recovery" lead={<p>An update that goes wrong should cost you a restart, not a weekend.</p>}>
        <Rows items={[{ t: "Before each change", d: "On Btrfs, the system saves a snapshot first and keeps the last ten." }, { t: "From the start-up menu", d: "If the desktop does not start, open a snapshot from before the problem." }, { t: "Your files stay", d: "Going back replaces the system and leaves your home folder alone." }, { t: "After a power cut", d: "A journal records each change. In testing, power was cut in the middle of a 6,000-file change and it was undone afterwards." }]} />
      </Section>
      <Section title="For developers" lead={<p>Five ready-made environments, each installed with one command.</p>}><LiveTerminal /></Section>
      <NextStep title="See it for yourself" lead="The live session runs from a USB drive or a virtual machine." href="/download" label="Download ISO" more={{ href: "/install", label: "Installation guide" }} />
    </>
  );
}

/* ---------- Packages ---------- */
type Pkg = (typeof packages)[number];
const cats = [...new Set(packages.map((p) => p.c))].sort((a, b) => packages.filter((p) => p.c === b).length - packages.filter((p) => p.c === a).length);
const byName = new Map(packages.map((p) => [p.n, p]));
function Detail({ p, go }: { p: Pkg; go: (n: string) => void }) {
  const needs = [...new Set([...p.d, ...p.m])], users = packages.filter((q) => q.d.includes(p.n) || q.m.includes(p.n)).map((q) => q.n);
  const chips = (l: string[]) => l.length ? <div className="mt-2 flex flex-wrap gap-2">{l.map((n) => byName.has(n) ? <button key={n} type="button" onClick={() => go(n)} className="min-h-9 rounded-md border border-line px-2.5 font-mono text-[13px] hover:bg-white hover:text-black">{n}</button> : <span key={n} className="flex min-h-9 items-center rounded-md px-2.5 font-mono text-[13px] text-mute">{n}</span>)}</div> : <p className="mt-1 text-mute">None listed.</p>;
  return (
    <div className="grid gap-6">
      <p className="text-lg">{p.s}</p>
      <dl className="border-t border-line">{[["Version", p.v], ["Licence", p.l], ["Category", p.c], ["Build system", p.b]].map(([a, b]) => <div key={a} className="flex justify-between gap-6 border-b border-line py-2.5"><dt className="text-mute">{a}</dt><dd className="break-words text-right">{b}</dd></div>)}</dl>
      <div><h3 className="h3">Needed to build or run</h3>{chips(needs)}</div>
      <div><h3 className="h3">Used by</h3>{chips(users)}</div>
      <CodeBlock code={`blackbox install ${p.n}`} title="Install, once the online repository is open" />
      <p className="flex flex-wrap gap-5"><a className="link" href={`${REPO}/blob/main/packages/recipes/${p.n}.toml`}>Read the recipe</a>{p.u && <a className="link" href={p.u}>Project website</a>}</p>
    </div>
  );
}
export function PackagesPage() {
  const [q, setQ] = useState(""), [c, setC] = useState(""), [img, setImg] = useState(false), [n, setN] = useState(25), [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    try { const p = sessionStorage.getItem("pkg"); if (p) { setOpen(p); sessionStorage.removeItem("pkg"); } } catch {}
    const f = (e: Event) => setOpen((e as CustomEvent).detail); addEventListener("pkg", f); return () => removeEventListener("pkg", f);
  }, []);
  const hits = useMemo(() => { const t = q.trim().toLowerCase(); return packages.filter((p) => (!c || p.c === c) && (!img || p.i) && (!t || p.n.includes(t) || p.s.toLowerCase().includes(t))).sort((a, b) => t ? Number(b.n.startsWith(t)) - Number(a.n.startsWith(t)) : 0); }, [q, c, img]);
  const cur = open ? byName.get(open) : undefined;
  return (
    <>
      <PageHero title="Explore the package repository." lead={<p>{packages.length} packages, each built from a recipe you can read. Search by name or by what it does.</p>} />
      <section className="paper">
        <div className="wrap py-14 md:py-20">
          <h2 className="sr-only">Search packages</h2>
          <label htmlFor="pkg-search" className="flex items-center gap-4 border-b-2 border-ink! pb-2"><Search size={26} /><span className="sr-only">Search packages</span><input id="pkg-search" type="search" value={q} onChange={(e) => { setQ(e.target.value); setN(25); }} placeholder="Search packages" className="h-14 w-full bg-transparent font-head text-2xl tracking-tight outline-none placeholder:text-[#8a8781] focus-visible:outline-none sm:text-3xl" /></label>
          <div className="mt-6 flex flex-wrap items-center gap-2" role="group" aria-label="Categories">
            {["", ...cats].map((x) => <button key={x} type="button" aria-pressed={c === x} onClick={() => { setC(x); setN(25); }} className={cn("min-h-10 rounded-md border px-3 text-[15px]", c === x ? "border-ink! bg-ink text-white" : "hover:border-ink!")}>{x || "All categories"}</button>)}
          </div>
          <div className="mt-8 flex flex-wrap items-center justify-between gap-4"><p aria-live="polite" className="font-head text-lg font-semibold">{hits.length} {hits.length === 1 ? "package" : "packages"}</p>
            <label htmlFor="pkg-img" className="flex min-h-11 items-center gap-2.5"><input id="pkg-img" type="checkbox" checked={img} onChange={(e) => { setImg(e.target.checked); setN(25); }} className="size-5 accent-black" />Chosen for the ISO</label></div>
          {hits.length ? (
            <table className="tbl stack mt-3 table-fixed"><colgroup><col className="w-[24%]" /><col className="w-[17%]" /><col /><col className="w-[17%]" /></colgroup><thead><tr><th>Name</th><th>Version</th><th>What it is</th><th>Category</th></tr></thead>
              <tbody>{hits.slice(0, n).map((p) => <tr key={p.n} className="hover:bg-black/[.035]"><td><button type="button" onClick={() => setOpen(p.n)} className="link break-all text-left font-mono text-[15px] font-semibold">{p.n}</button></td><td className="break-words font-mono text-[14px]">{p.v}</td><td>{p.s}</td><td>{p.c}</td></tr>)}</tbody></table>
          ) : <div className="py-16 text-center"><p className="h3 font-head">No package matches “{q}”</p><p className="mt-2 text-mute">Try a shorter word, or clear the filters. Desktop apps are on Flathub.</p><button type="button" className="btn btn-line mt-6" onClick={() => { setQ(""); setC(""); setImg(false); }}>Clear search and filters</button></div>}
          {n < hits.length && <button type="button" onClick={() => setN(n + 50)} className="btn btn-line mt-8 w-full">Show more ({hits.length - n} left)</button>}
        </div>
      </section>
      <PkgModal p={cur} close={() => setOpen(null)} go={setOpen} />
      <Section split title="Dependencies" lead={<p>You rarely need to think about them.</p>}>
        <Rows items={[{ t: "Found automatically", d: <>A program that needs <code className="font-mono text-white">libz.so.1</code> depends on that library, and the <code className="font-mono text-white">zlib</code> package provides it.</> }, { t: "Split for you", d: "Headers go to a package ending in -dev, manuals to one ending in -doc." }, { t: "Not open yet", d: <>The online repository has not been published, so <code className="font-mono text-white">blackbox install</code> has nothing to download today. <Link href="/status" className="text-white">Check the status.</Link></> }]} />
      </Section>
      <NextStep title="Missing a package?" lead="Write a recipe. It is one short TOML file." href="/docs/package-recipes" label="Learn to write a recipe" more={{ href: REPO, label: "Open the source" }} />
    </>
  );
}
function PkgModal({ p, close, go }: { p?: Pkg; close: () => void; go: (n: string) => void }) {
  return (
    <D.Root open={!!p} onOpenChange={(o) => !o && close()}><D.Portal><D.Overlay className="fixed inset-0 z-[60] bg-black/70 backdrop-blur-sm" />
      <D.Content aria-describedby={undefined} className="fixed inset-y-0 right-0 z-[61] w-full max-w-xl overflow-y-auto border-l border-line bg-coal p-6 text-white sm:p-8"><div className="mb-4 flex items-start justify-between gap-4"><D.Title className="break-all pt-1 font-mono text-3xl tracking-tight">{p?.n}</D.Title><D.Close aria-label="Close" className="grid size-11 shrink-0 place-items-center rounded-md hover:bg-white/10"><X /></D.Close></div>{p && <Detail p={p} go={go} />}</D.Content>
    </D.Portal></D.Root>
  );
}

/* ---------- Hardware ---------- */
export function HardwarePage() {
  const st = { tested: "Tested in a VM", inc: "Included, untested", no: "Not supported" };
  const rows: [string, string, string][] = [["64-bit Intel and AMD processors", st.tested, "The only supported architecture. There is no ARM version."], ["UEFI and BIOS start-up", st.tested, "Both start from the same ISO."], ["Software and virtual graphics", st.tested, "The desktop has been seen working with software rendering."], ["Intel and AMD graphics", st.inc, "Open drivers from Mesa and the kernel."], ["NVIDIA RTX, GTX 16 and newer", st.inc, "NVIDIA’s driver is packaged and its modules match the kernel. No card was available to test."], ["Older NVIDIA cards", st.inc, "The open nouveau driver."], ["Wi-Fi and Bluetooth", st.inc, "Common drivers and firmware are on the image."], ["Laptop keys, sensors, touchpads", st.inc, "Drivers for Samsung, LG, Sony and Surface laptops are included."], ["Network printers", st.tested, "Printers with AirPrint or IPP Everywhere are found by themselves."], ["Fingerprint login", st.inc, "The service is on the image. No reader was available to test."], ["AMD ROCm", st.no, "Not packaged yet."]];
  return (
    <>
      <PageHero title="Built for your hardware." lead={<p>What BlackBox OS needs, which drivers it includes, and what nobody has tried yet.</p>}><Link href="/docs/contributing" className="btn btn-solid">Test your computer</Link></PageHero>
      <Section tone="paper" title="Supported devices" lead={<p>No physical computer has been tested yet. “Included” means that the driver is there, not that someone has seen it work.</p>}>
        <table className="tbl stack"><thead><tr><th>Device</th><th>State</th><th>Details</th></tr></thead><tbody>{rows.map(([a, b, c]) => <tr key={a}><td>{a}</td><td className="whitespace-nowrap"><span className="inline-flex items-center gap-2 text-ink"><i className={cn("size-3 border-[1.5px] border-ink!", b === st.tested && "bg-ink", b === st.inc && "bg-[linear-gradient(90deg,#0b0b0b_50%,transparent_50%)]")} />{b}</span></td><td>{c}</td></tr>)}</tbody></table>
      </Section>
      <Section split title="Drivers" lead={<p>Most are part of the kernel and need nothing from you.</p>}>
        <CodeBlock code={"blackbox drivers                      # state of each device\nsudo blackbox install nvidia-driver   # RTX, GTX 16 and newer"} />
        <p className="mt-5 max-w-[68ch] text-mute">Restart after installing the NVIDIA driver. If the screen stays black, choose a snapshot from before the change in the start-up menu. The driver comes from the online repository, which is not open yet.</p>
      </Section>
      <Section tone="coal" split title="Compatibility">
        <Accordion items={[
          { q: "Is my laptop supported?", a: <p>If it has a 64-bit Intel or AMD processor and 4 GB of memory, it should start. Try the live session and check Wi-Fi, sound, brightness and suspend before installing.</p> },
          { q: "Can I use Secure Boot?", a: <p>Turn it off to start the USB drive. After installing, <Link href="/docs/security">turn it on with your own keys</Link>.</p> },
          { q: "Which virtual machines work?", a: <p>QEMU is tested. VMware and VirtualBox have setup instructions, but their guest tools are not included.</p> },
          { q: "Will my printer work?", a: <p>Printers that support AirPrint or IPP Everywhere should. Older ones that need a driver from their maker may not.</p> },
        ]} />
      </Section>
      <NextStep title="Be the first to test it" lead="A report from a real laptop is the most useful contribution right now." href="/docs/contributing" label="See what to report" />
    </>
  );
}

/* ---------- Performance ---------- */
function ZramChart() {
  const W = 640, H = 300, L = 30, R = 26, B = 34, x = (g: number) => L + ((g - 2) / 62) * (W - L - R), y = (v: number) => 14 + (1 - v / 9) * (H - 14 - B);
  const [at, setAt] = useState(16), lv: [Level, string][] = [["Lite", "1 0"], ["Balanced", "9 5"], ["Performance", "2 5"]];
  const path = (l: Level) => Array.from({ length: 63 }, (_, i) => `${i ? "L" : "M"}${x(i + 2).toFixed(1)} ${y(zram(l, i + 2)).toFixed(1)}`).join("");
  return (
    <div>
      <svg viewBox={`0 0 ${W} ${H}`} className="w-full touch-pan-y" role="img" aria-label="Compressed swap by memory for each profile. All stop at 8 GiB." onPointerMove={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(Math.round(Math.max(2, Math.min(64, 2 + (((e.clientX - r.left) / r.width) * W - L) / (W - L - R) * 62)))); }}>
        {[0, 4, 8].map((v) => <g key={v}><path d={`M${L} ${y(v)}H${W - R}`} stroke="#d9d7d2" /><text x={L - 8} y={y(v) + 5} textAnchor="end" fontSize="14" fill="#55534f">{v}</text></g>)}
        {[8, 16, 32, 64].map((g) => <text key={g} x={x(g)} y={H - 8} textAnchor="middle" fontSize="14" fill="#55534f">{g} GiB</text>)}
        {lv.map(([l, d]) => <path key={l} d={path(l)} fill="none" stroke="#0b0b0b" strokeWidth="3" strokeDasharray={d === "1 0" ? undefined : d} />)}
        <path d={`M${x(at)} 14V${H - B}`} stroke="#0b0b0b" />{lv.map(([l]) => <circle key={l} cx={x(at)} cy={y(zram(l, at))} r="5" fill="#fff" stroke="#0b0b0b" strokeWidth="2.5" />)}
      </svg>
      <div className="mt-4 flex flex-wrap items-center gap-x-8 gap-y-2"><p className="font-head font-semibold">With {at} GiB of memory</p>{lv.map(([l, d]) => <p key={l} className="flex items-center gap-2 text-mute"><svg width="30" height="4"><path d="M0 2H30" stroke="#0b0b0b" strokeWidth="3" strokeDasharray={d === "1 0" ? undefined : d} /></svg>{l} <strong className="tabular-nums text-ink">{+zram(l, at).toFixed(1)} GiB</strong></p>)}</div>
    </div>
  );
}
export function PerformancePage() {
  const boot = [["Kernel", 2.8], ["Start-up image", 31.6], ["Services and desktop", 134.9]] as const;
  return (
    <>
      <PageHero title="Performance without limits." lead={<p>Most systems run the same way on every computer. BlackBox OS reads yours and picks settings it can sustain.</p>}><a href="#on-try" className="btn btn-solid">Try the engine</a></PageHero>
      <Section id="on-try" tone="paper" title="Which profile would you get?" lead={<p>These are the engine’s own rules. Describe a computer and see what it decides.</p>}><Simulator /></Section>
      <Section title="CPU">
        <Rows items={[{ t: "Profile sets the power mode", d: "power-saver, balanced or performance, through power-profiles-daemon." }, { t: "Background work gives way", d: "Under Lite, background services get a fifth of the normal processor and disk weight, so the app in front stays responsive." }, { t: "Heat has the last word", d: "Down one profile at 90 °C, back up at 75 °C." }]} />
      </Section>
      <Section tone="coal" split title="GPU">
        <p className="lead">Intel, AMD and NVIDIA drivers are included or packaged, but only software rendering has been tested. There are no graphics results to publish yet.</p>
        <p className="mt-6"><Link href="/hardware" className="link font-semibold">See graphics card support</Link></p>
      </Section>
      <Section tone="paper" title="Memory" lead={<p>Compressed swap lets a small computer hold more open apps. Lite gives it the most room.</p>}>
        <div className="grid items-start gap-12 lg:grid-cols-[1.7fr_1fr] [&>*]:min-w-0"><div><h3 className="mb-4 text-lg font-semibold tracking-tight">Size of compressed swap, in GiB</h3><ZramChart /></div>
          <div className="border-t-2 border-ink! pt-5"><p className="font-head text-6xl font-bold tracking-[-0.05em]">868 MiB</p><p className="mt-3 text-mute">in use on the live desktop, on a virtual machine with 3.8 GiB of memory, before opening any apps.</p></div></div>
      </Section>
      <Section title="Boot time" lead={<p>There is no result from a real computer yet, so we make no claim. This is the only measurement so far.</p>}>
        <div className="flex h-20 gap-1" role="img" aria-label="Kernel 2.8 seconds, start-up image 31.6 seconds, services and desktop 134.9 seconds">{boot.map(([t, v], i) => <div key={t} style={{ flexGrow: v }} className={["bg-[#6b6b6f]", "bg-[#b5b5ba]", "bg-white"][i]} />)}</div>
        <dl className="mt-5 flex flex-wrap gap-x-12 gap-y-3">{boot.map(([t, v], i) => <div key={t}><dt className="flex items-center gap-2 text-mute"><i className={cn("size-3", ["bg-[#6b6b6f]", "bg-[#b5b5ba]", "bg-white"][i])} />{t}</dt><dd className="font-head text-3xl font-bold tracking-tight">{v} s</dd></div>)}</dl>
        <p className="mt-6 max-w-[70ch] text-mute">Measured in QEMU with software emulation, where every processor instruction is simulated. That is many times slower than a real processor. Use it to compare builds, not to judge your own computer.</p>
      </Section>
      <NextStep title="Measure it with us" lead="Start the live session, run systemd-analyze and send the result with your computer’s model." href="/docs/contributing" label="How to report" />
    </>
  );
}

/* ---------- Security ---------- */
export function SecurityPage() {
  return (
    <>
      <PageHero title="Security by design." lead={<p>Sensible protection from the first start, and clear words about what it does not cover.</p>} side={<CipherCard className="h-[320px] md:h-[400px]"><Mark metal className="h-36 drop-shadow-[0_0_30px_#000]" /></CipherCard>} />
      <Section title="System protection" tone="coal">
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">{[["Firewall on", "nftables blocks incoming connections you did not ask for."], ["AppArmor on", "Confines programs from the first start."], ["No default account", "Passwords need 8 characters, and common ones are refused."], ["Administrator tasks ask", "Each privileged action is checked with polkit. Nothing is passwordless."], ["Signed packages", "Ed25519 on the package list, SHA-256 on each package. Signature checks cannot be turned off."], ["No scripts in packages", "Installing a package never runs code from it."]].map(([t, d]) => <GlowCard key={t} className="min-h-44"><h3 className="h3">{t}</h3><p className="mt-3 text-mute">{d}</p></GlowCard>)}</div>
      </Section>
      <Section tone="paper" split title="Encryption" lead={<p>Two protections that work best together.</p>}>
        <Rows items={[{ t: "Disk encryption", d: "Choose LUKS2 while installing. You type a passphrase at each start. It cannot be added later, and a forgotten passphrase cannot be recovered." }, { t: "Secure Boot", d: <>One command signs the boot loader and kernel with keys made on your computer. It does not cover the initramfs. <Link href="/docs/security">Set it up</Link></> }]} />
        <div className="mt-6"><CodeBlock code="sudo blackbox secureboot setup" /></div>
      </Section>
      <Section split title="Security advisories">
        <Notice title="No advisories for 1.0">None have been published. Watch the <a href={`${REPO}/security/advisories`}>advisories page on GitHub</a> for new ones.</Notice>
        <div className="mt-8"><Accordion items={[
          { q: "Do not use version 1.0", a: <><p>The old Fedora remix had serious faults. Any local user could become administrator without a password, it accepted unsigned packages, and it had a default account that anyone could log in to.</p><p><Link href="/changelog">All of them were removed in the rewrite.</Link></p></> },
          { q: "How do I report a vulnerability?", a: <p>Do not open a public issue. Use <em>Report a vulnerability</em> on the repository’s Security page if it is offered, or contact the maintainer privately through GitHub.</p> },
          { q: "What does the system send?", a: <p>A connectivity check to GNOME, the time from Cloudflare, update checks and a one-time Flathub setup. Diagnostics are off, and no server exists to receive them. <Link href="/docs/networking">See the addresses.</Link></p> },
        ]} /></div>
      </Section>
      <NextStep title="Read the details" lead="Secure Boot steps, home snapshots and how to go back." href="/docs/security" label="Open the security guide" />
    </>
  );
}
