"use client";
import { AppWindow, BookOpen, Box, CodeXml, Cpu, Download, Layers, Undo2 } from "lucide-react";
import Link from "next/link";
import packages from "@/data/packages.json";
import { asset } from "@/lib/utils";
import { Mark } from "../site/logo";
import { GlowCard } from "../ui/basics";
import { Shots } from "../ui/carousel";
import { Dither } from "../ui/dither";
import { CipherCard } from "../ui/evervault";
import { Laptop } from "../ui/laptop";
import { ContainerScroll, StickyScroll } from "../ui/scroll";
import { LiveTerminal } from "../ui/terminal";

const facts = [[AppWindow, "GNOME"], [Layers, "Wayland"], [CodeXml, "Source-built"], [Box, "Native packages"]] as const;
const core = [
  [CodeXml, "Independent and source-built", "Not based on Fedora, Ubuntu, Debian or Arch. The system is compiled from upstream source, one recipe per package."],
  [AppWindow, "GNOME on Wayland", "GNOME 50 with Files, Settings, Software and Console, plus XWayland for older apps."],
  [Cpu, "Adaptive profiles", "The system tunes itself for battery life, everyday use or full speed, and steps down when it gets hot."],
  [Layers, "Native package manager", "Signed repositories, changes you can undo, and a snapshot before each one on Btrfs."],
] as const;

const Panel = ({ children }: { children: React.ReactNode }) => <div className="rounded-lg border border-line bg-[#0c0c0c] p-6 sm:p-8">{children}</div>;
const Bar = ({ l, v, on }: { l: string; v: number; on?: boolean }) => (
  <div className="py-2.5"><div className="flex justify-between text-[15px]"><span className={on ? "font-semibold" : "text-mute"}>{l}</span>{on && <span className="font-semibold">In force</span>}</div>
    <div className="mt-2 h-3 bg-[#1f1f1f]"><div className={on ? "h-full bg-white" : "h-full bg-[#4a4a4a]"} style={{ width: `${v}%` }} /></div></div>
);

export function Home() {
  const names = packages.filter((p) => p.i).map((p) => p.n);
  return (
    <>
      {/* Hero */}
      <section className="relative overflow-hidden bg-void">
        <svg aria-hidden className="absolute inset-y-0 right-0 h-full w-[62%] max-lg:opacity-15" viewBox="0 0 860 560" preserveAspectRatio="xMaxYMid slice">
          <defs><linearGradient id="sl" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#f3f3f2" /><stop offset="1" stopColor="#9c9ca0" /></linearGradient></defs>
          <path fill="url(#sl)" d="M790 -20 920 -20 330 580 200 580Z" /><path fill="#1b1b1c" d="M940 90 990 90 560 580 505 580Z" />
        </svg>
        <div className="wrap relative grid items-center gap-x-10 gap-y-14 pb-16 pt-20 lg:min-h-[min(720px,calc(100svh-72px))] lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)] xl:grid-cols-[minmax(0,1fr)_minmax(0,1.42fr)] lg:py-16">
          <div className="relative z-10">
            <h1 className="text-[clamp(3rem,5.6vw,5.1rem)] font-[750] leading-[.92] tracking-[-0.055em]">BlackBox OS</h1>
            <p className="mt-5 max-w-[17ch] font-head text-[clamp(1.6rem,3.1vw,2.6rem)] leading-[1.12] tracking-[-0.035em] text-[#e4e4e6]">A modern, independent Linux distribution.</p>
            <p className="lead mt-5 max-w-[42ch]">Built from source, designed for performance, control and a clean GNOME experience.</p>
            <div className="mt-8 flex flex-wrap gap-3">
              <Link href="/download" className="btn btn-solid"><Download size={20} />Download ISO</Link>
              <Link href="/install" className="btn btn-line bg-void"><BookOpen size={20} />Installation guide</Link>
            </div>
            <ul className="mt-9 flex flex-wrap gap-x-[18px] gap-y-3 text-[14.5px] text-[#dcdce0]">{facts.map(([I, t]) => <li key={t} className="flex items-center gap-2"><I size={18} />{t}</li>)}</ul>
          </div>
          <div className="relative">
            <Mark metal className="absolute left-0 top-[12%] hidden h-[54%] drop-shadow-[0_20px_40px_#000] xl:block" />
            <Laptop className="relative xl:ml-[25%] xl:-mr-[4%]" />
          </div>
        </div>
      </section>

      {/* Core capabilities */}
      <section className="paper">
        <div className="wrap py-16 md:py-20">
          <h2 className="flex items-center gap-5 text-2xl font-semibold tracking-tight">Core capabilities<span className="h-px flex-1 bg-ink" /></h2>
          <div className="mt-10 grid gap-x-10 gap-y-10 sm:grid-cols-2 lg:grid-cols-4">
            {core.map(([I, t, d], i) => (
              <div key={t} className={i ? "lg:border-l lg:pl-8" : ""}><I size={38} strokeWidth={1.8} /><h3 className="mt-5 text-[1.4rem] leading-tight">{t}</h3><p className="mt-3 text-mute">{d}</p></div>
            ))}
          </div>
        </div>
        <div className="grid items-stretch border-t lg:grid-cols-[1.25fr_1fr]">
          <div className="grid content-center gap-8 px-[clamp(18px,4.6vw,64px)] py-16 lg:pl-[max(clamp(18px,4.6vw,64px),calc((100vw-1320px)/2+64px))]">
            <h2 className="h2">More control.<br />A flexible foundation.</h2>
            <p className="lead max-w-[52ch]">BlackBox OS gives you a clean, developer-friendly Linux foundation. It is minimal by design, powerful when you need it and fully open for customization.</p>
            <p><Link href="/features" className="link font-semibold">See all features</Link></p>
          </div>
          <Dither src={asset("/img/mountain.webp")} className="min-h-[340px] lg:min-h-[460px] lg:[clip-path:polygon(24%_0,100%_0,100%_100%,0_100%)]" />
        </div>
      </section>

      {/* Container scroll */}
      <section className="overflow-hidden bg-void pt-[clamp(72px,10vw,140px)]">
        <div className="wrap">
          <ContainerScroll title={<div className="mx-auto max-w-3xl text-center"><h2 className="h1">Linux. Without compromise.</h2><p className="lead mx-auto mt-6">A new independent distribution designed around your hardware, your workflow and your freedom.</p></div>}>
            <img src={asset("/img/screen-control.webp")} alt="The settings app showing processor and memory use and the choice of performance profile" className="shot w-full rounded-[10px]" />
          </ContainerScroll>
          <p className="mx-auto mt-6 max-w-[1080px] pb-24 text-sm text-mute">The settings app on the 2.0 test image, made under the earlier name AetherOS. Point at the picture for its colours.</p>
        </div>
      </section>

      {/* Bento */}
      <section className="band bg-coal">
        <div className="wrap">
          <h2 className="h2">Built differently.</h2>
          <div className="mt-12 grid gap-4 md:grid-cols-6 md:auto-rows-[minmax(290px,auto)]">
            <GlowCard className="flex flex-col justify-between gap-8 md:col-span-4">
              <div><h3 className="h3">Adaptive engine</h3><p className="mt-2 max-w-[50ch] text-mute">Performance that adapts to your hardware. It reads memory, processor, disk and graphics, then picks a profile the computer can sustain.</p></div>
              <div className="grid grid-cols-[4fr_6fr_9fr] items-end gap-1.5">{([["Lite", "4 GB+", 44, "#4a4a4a"], ["Balanced", "8 GB+", 76, "#9d9da1"], ["Performance", "16 GB+", 116, "#fff"]] as const).map(([n, m, h, c]) => <div key={n}><div style={{ height: h, background: c }} className="[clip-path:polygon(18px_0,100%_0,100%_100%,0_100%,0_18px)]" /><p className="mt-3 font-head font-semibold">{n}</p><p className="text-sm text-mute">{m}</p></div>)}</div>
            </GlowCard>
            <GlowCard className="flex flex-col justify-between gap-8 md:col-span-2">
              <div><h3 className="h3">Undo a change</h3><p className="mt-2 text-mute">Each change can be reversed. If the power fails halfway, the next start puts things back.</p></div>
              <p className="flex items-center gap-3 font-mono text-xl"><Undo2 />blackbox undo</p>
            </GlowCard>
            <GlowCard className="flex flex-col justify-between gap-8 md:col-span-2">
              <div><h3 className="h3">Secure by design</h3><p className="mt-2 text-mute">Firewall and AppArmor are on from the first start. There is no default account or password.</p></div>
              <ul>{[["Firewall", "On"], ["AppArmor", "On"], ["Root login", "Locked"]].map(([a, b]) => <li key={a} className="flex justify-between border-t border-line py-2.5"><span className="text-mute">{a}</span><strong className="font-head font-semibold">{b}</strong></li>)}</ul>
            </GlowCard>
            <GlowCard className="flex flex-col justify-between gap-8 overflow-hidden md:col-span-4">
              <div><h3 className="h3">Native packages</h3><p className="mt-2 max-w-[54ch] text-mute">An independent package ecosystem with {packages.length} recipes you can read. Desktop apps come from Flathub through BlackBox Store.</p></div>
              <div className="-mx-6 grid gap-2.5 overflow-hidden" aria-hidden>
                {[0, 1].map((r) => <div key={r} className="flex w-max gap-2.5 animate-[marquee_90s_linear_infinite] hover:[animation-play-state:paused]" style={{ animationDirection: r ? "reverse" : undefined }}>{[0, 1].flatMap((k) => names.slice(r * 30, r * 30 + 30).map((n) => <span key={k + n} className="rounded-md border border-line px-3.5 py-2 font-mono text-sm text-[#d5d5d9]">{n}</span>))}</div>)}
              </div>
            </GlowCard>
          </div>
        </div>
      </section>

      {/* Sticky scroll */}
      <section className="band bg-void">
        <div className="wrap">
          <h2 className="h2 max-w-[16ch]">Performance meets intelligence.</h2>
          <div className="mt-8"><StickyScroll items={[
            { title: "It starts with your computer", text: <p>At each start, the engine looks at memory, processor threads, disk type and graphics driver, and whether it runs in a virtual machine. A computer with 16 GB or more usually gets Performance.</p>,
              panel: <Panel><Bar l="Lite, for 4 to 8 GB" v={34} /><Bar l="Balanced, for 8 to 16 GB" v={67} /><Bar l="Performance, for 16 GB and up" v={100} on /></Panel> },
            { title: "It follows your day", text: <p>Unplug a laptop and Performance becomes Balanced. At 20% charge it moves to Lite. Plug in again and it returns. You can also choose a profile and it stays chosen.</p>,
              panel: <Panel><div className="grid grid-cols-3 gap-3 text-center">{[["Plugged in", "Performance", 100], ["On battery", "Balanced", 64], ["20% or less", "Lite", 20]].map(([a, b, h]) => <div key={a}><div className="flex h-44 items-end border border-line p-1.5"><div className="w-full bg-white" style={{ height: `${h}%` }} /></div><p className="mt-3 font-head font-semibold">{b}</p><p className="text-sm text-mute">{a}</p></div>)}</div></Panel> },
            { title: "It respects the heat", text: <p>At 90 °C it steps down one profile and waits until the processor has cooled to 75 °C. There is no constant polling: it wakes on power events and memory pressure.</p>,
              panel: <Panel><svg viewBox="0 0 420 220" className="w-full" role="img" aria-label="Temperature rises to 90 degrees, the profile steps down, and it returns at 75 degrees"><path d="M0 50H420M0 118H420" stroke="#555" strokeDasharray="4 5" /><path d="M0 180C60 168 100 92 148 50C190 22 214 70 262 104C290 122 330 150 420 158" fill="none" stroke="#fff" strokeWidth="4" /><path d="M148 50V214M284 118V214" stroke="#fff" /><g fill="#a1a1aa" fontSize="14" fontFamily="var(--font-sans)"><text x="372" y="42">90 °C</text><text x="372" y="110">75 °C</text><text x="8" y="212">Performance</text><text x="160" y="212">Balanced</text><text x="296" y="212">Performance</text></g></svg></Panel> },
          ]} /></div>
          <p className="mt-8"><Link href="/performance" className="link font-semibold">Try the rules on your own computer’s numbers</Link></p>
        </div>
      </section>

      {/* Carousel */}
      <section className="paper band">
        <div className="wrap mb-12"><h2 className="h2">Your desktop, your rules.</h2></div>
        <Shots />
      </section>

      {/* Terminal */}
      <section className="band relative overflow-hidden bg-void">
        <div className="wrap grid items-center gap-12 lg:grid-cols-[1fr_1.25fr] [&>*]:min-w-0">
          <div>
            <h2 className="h2">Meet Zephyr.</h2>
            <p className="lead mt-5">Zephyr is a terminal made for developers. It is built into BlackBox OS 1.0, beside Ptyxis, the default terminal.</p>
            <p className="mt-4 max-w-[52ch] text-mute">The <code className="font-mono text-white">blackbox</code> command is ready today and will work in both. This demo behaves like the real tool. Type a command or pick one below the screen.</p>
            <p className="mt-6"><Link href="/docs/commands" className="link font-semibold">Read the command reference</Link></p>
          </div>
          <LiveTerminal />
        </div>
      </section>

      {/* Security */}
      <section className="band bg-coal">
        <div className="wrap grid items-center gap-12 lg:grid-cols-2 [&>*]:min-w-0">
          <CipherCard className="h-[380px] sm:h-[460px]"><Mark metal className="h-44 drop-shadow-[0_0_30px_#000]" /></CipherCard>
          <div>
            <h2 className="h2">Security without complexity.</h2>
            <p className="lead mt-5">Protection is on before you open Settings, and administrator tasks always ask.</p>
            <ul className="mt-8 border-t border-line">
              {[["Signed packages", "The package list is signed with Ed25519, and each package is checked with SHA-256."], ["Encrypted disks", "Choose LUKS2 while installing."], ["Secure Boot with your keys", "One command signs the start-up files with keys made on your computer."]].map(([t, d]) => <li key={t} className="border-b border-line py-4"><strong className="font-head text-lg font-semibold tracking-tight">{t}</strong><p className="text-mute">{d}</p></li>)}
            </ul>
            <p className="mt-6"><Link href="/security" className="link font-semibold">How BlackBox protects you</Link></p>
          </div>
        </div>
      </section>

      {/* Start */}
      <section className="relative overflow-hidden bg-void">
        <Dither src={asset("/img/mountain.webp")} focus={0.3} className="absolute! inset-0 opacity-25 sm:opacity-55" />
        <div aria-hidden className="absolute inset-0 bg-[linear-gradient(90deg,#080808_18%,transparent_90%)]" />
        <div className="wrap band pointer-events-none relative">
          <h2 className="h1 max-w-[9ch]">Start your journey.</h2>
          <p className="lead mt-6 max-w-[44ch] text-[#d4d4d8]">Write the ISO to a USB drive and try the whole desktop. Nothing on your computer changes until you confirm the last page of the installer.</p>
          <div className="pointer-events-auto mt-9 flex flex-wrap items-center gap-4">
            <span className="orbit"><Link href="/download" className="btn min-h-[52px] bg-black text-white hover:bg-[#1c1c1c]"><Download size={20} />Download ISO</Link></span>
            <Link href="/docs/getting-started" className="link px-2 font-semibold">Read the first steps</Link>
          </div>
        </div>
      </section>
    </>
  );
}
