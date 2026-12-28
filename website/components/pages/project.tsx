"use client";
import { Check, RefreshCw } from "lucide-react";
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { ISO_URL, ISSUES_URL, NOTES_URL, RELEASE, REPO, REPO_API } from "@/lib/site";
import { cn } from "@/lib/utils";
import { NextStep, PageHero, Rows, Section } from "../site/parts";
import { Accordion, CodeBlock, Notice, Tabs } from "../ui/basics";
import { TextGenerate, Timeline } from "../ui/scroll";
import { Mark } from "../site/logo";

const List = ({ items }: { items: string[] }) => <ul className="space-y-2.5">{items.map((x) => <li key={x} className="flex gap-3"><Check size={18} className="mt-1 shrink-0" />{x}</li>)}</ul>;

/* ---------- Releases ---------- */
export function ReleasesPage() {
  return (
    <>
      <PageHero title="What’s new in BlackBox." lead={<p>Update 4 adds the new BlackBox Store, bpm for all package sources, and programs from Fedora through DNF.</p>}><Link href="/download" className="btn btn-solid">Download 1.0 Update 4</Link><a href={NOTES_URL} className="btn btn-line bg-void">Notes on GitHub</a></PageHero>
      <Section tone="paper" title="Latest release">
        <div className="grid gap-12 lg:grid-cols-[1fr_1.5fr]">
          <div><p className="font-head text-[clamp(5rem,14vw,11rem)] font-bold leading-[.8] tracking-[-0.07em]">1.0</p><p className="mt-6 text-lg">Update 4 (beta), {RELEASE.date}</p><p className="mt-1 text-mute">{RELEASE.size}, x86_64</p></div>
          <Tabs label="Release details" tabs={[
            { name: "New", body: <List items={["The new BlackBox Store, with search, categories, install progress and updates", "bpm works with all package sources", "DNF support, to install programs from Fedora", "The Floorp browser is built in", "The installer can make room beside Windows", "Secure Boot with your own keys, set up by one command", "Podman, kubectl and Go as packages. Containers run without administrator rights", "Network printers are found by themselves, and PDF files print", "NVIDIA’s driver as a package, for RTX, GTX 16 and newer", "OpenVPN files can be imported in Settings, and hotspots pass the firewall", "Papers, GNOME’s PDF viewer", "About 90 more kernel options for laptops, Wi-Fi cards and game controllers"]} /> },
            { name: "Tested", body: <><p className="text-lg">The live session passed 21 of 21 checks on update 4, in a virtual machine.</p><div className="mt-5"><Rows items={[{ t: "21 live session checks", d: "Services, firewall, AppArmor, sound and what a second user may not do." }, { t: "Store, bpm and DNF", d: "Tried by hand with a small stand-in catalogue and package files. Fedora’s servers and Flathub could not be tried." }]} /></div><p className="mt-5 text-mute">The first build of 1.0 passed 81 of 82 checks. The one failure was the NVIDIA driver package, which is not on the ISO. <a href={`${REPO}/blob/main/docs/STATUS.md`}>See everything that was tested.</a></p></> },
            { name: "Known limits", body: <List items={["Not tested on a physical computer", "The online package repository is not open, so there are no updates to download", "Fedora’s servers, Flathub and firmware updates could not be tried during testing", "No shared clipboard in VMware and VirtualBox"]} /> },
          ]} />
        </div>
      </Section>
      <Section title="Previous versions"><Timeline items={[
        { label: "December 2026", title: "AetherOS 2.1 Beta 1", body: <p>Added Secure Boot, containers, printing and an NVIDIA driver package. Replaced by BlackBox OS 1.0.</p> },
        { label: "December 2026", title: "AetherOS 2.0", body: <p>A new system, built from source. GNOME became the only desktop, and the package manager, installer and adaptive engine were written in Rust. Replaced by 2.1 before a public download was made.</p> },
        { label: "August 2026", title: "AetherOS 1.0", body: <p>A Fedora 40 remix with Hyprland and GNOME. It is retired and should not be used. There is no upgrade from it: install BlackBox OS and copy your own files back.</p> },
      ]} /></Section>
      <NextStep title="Every change, in detail" lead="What was wrong, what was done, and how it was checked." href="/changelog" label="Read the changelog" more={{ href: "/roadmap", label: "See what is next" }} />
    </>
  );
}

/* ---------- Changelog ---------- */
const LOG: { v: string; note: string; g: [string, [string, string][]][] }[] = [
  { v: "1.0 Update 4", note: "BlackBox OS, compared with update 3", g: [
    ["Added", [["The new BlackBox Store", "VM, by hand with a stand-in catalogue"], ["bpm for all package sources", "VM, by hand"], ["DNF, to install programs from Fedora", "VM, with package files; Fedora’s servers not tried"]]],
  ] },
  { v: "AetherOS 2.1 Beta 1", note: "Compared with AetherOS 2.0", g: [
    ["Added", [["Secure Boot with your own keys", "9 checks in a VM"], ["Podman, kubectl, Go and manual pages as packages", "VM"], ["NVIDIA driver package", "Modules match the kernel; no card to test"], ["Home folder snapshots", "VM"]]],
    ["Fixed", [["Network printers were never found and PDF files could not be printed", "VM, simulated printer"], ["Hotspots and containers were blocked by the firewall", "VM"], ["There was no PDF viewer", "VM"], ["Laptop keys, rotation sensors, Wi-Fi cards and controllers had no driver", "Not tested on that hardware"]]],
  ] },
  { v: "AetherOS 2.0", note: "Compared with AetherOS 1.0", g: [
    ["Security", [["Any local user could become administrator without a password", "VM"], ["Administrators’ programs could change anything silently", "VM"], ["Unsigned packages could replace signed ones", "Automated test"], ["A default account with a known password existed", "VM and automated test"], ["Password hashes were written to other drives, including Windows partitions", "VM"], ["Wi-Fi passwords were visible to all users", "Built; no Wi-Fi card to test"], ["A file manager web server had no authentication", "VM"]]],
    ["Reliability", [["Going back to a snapshot could leave a computer unable to start", "VM"], ["Snapshots and the package list could disagree", "VM"], ["Updates were reported as successful when they had failed", "Automated test"], ["Missing sensors showed made-up readings", "Automated test"]]],
    ["Replaced", [["Fedora base, by a system compiled from source", "Built and VM"], ["Several competing desktops, by GNOME alone", "VM"], ["Seven web-based apps, by two native GTK 4 apps and an installer", "VM"], ["A power service that checked every 5 seconds, by one that waits for events", "Automated test"], ["Wallpapers copyrighted by others, by original artwork", "Built"]]],
  ] },
];
export function ChangelogPage() {
  return (
    <>
      <PageHero title="Every improvement matters." lead={<p>What changed, and how each change was checked. Nothing here has been checked on a physical computer yet.</p>} />
      {LOG.map((r, i) => (
        <Section key={r.v} tone={i ? "void" : "paper"} split title={r.v} lead={<p>{r.note}</p>}>
          {r.g.map(([t, l]) => <div key={t} className="mb-12 last:mb-0"><h3 className="text-2xl">{t}</h3><table className="tbl stack mt-3"><thead className="sr-only"><tr><th>Change</th><th>Checked by</th></tr></thead><tbody>{l.map(([a, b]) => <tr key={a}><td>{a}</td><td className="sm:w-[34%]">{b}</td></tr>)}</tbody></table></div>)}
        </Section>
      ))}
      <Section tone="coal" split title="The full audit"><p className="lead">AetherOS 1.0 was read file by file before the rewrite. The report lists 33 problems with their cause, fix and check.</p><p className="mt-6"><a href={`${REPO}/blob/main/ISSUE_REPORT.md`} className="link font-semibold">Read the audit on GitHub</a></p></Section>
    </>
  );
}

/* ---------- Developers ---------- */
export function DevelopersPage() {
  const layers = [["Apps", "Welcome, Control, the installer and GNOME apps. None of them runs as administrator."], ["D-Bus and polkit", "Every change goes through one service, and each call is checked."], ["blackboxd and blackbox-pkg", "Profiles, packages and snapshots, written in Rust."], ["System services", "systemd, NetworkManager, PipeWire, UPower and UDisks."], ["Linux 6.18 LTS", "On Btrfs or ext4."]];
  return (
    <>
      <PageHero title="Build with BlackBox." lead={<p>One Rust workspace, one TOML file per package and scripts that build the whole ISO.</p>}><a href={REPO} className="btn btn-solid">Open the source</a><Link href="/docs/build-from-source" className="btn btn-line bg-void">Build guide</Link></PageHero>
      <Section tone="paper" split title="Architecture" lead={<p>Interfaces ask, the service decides. <Link href="/docs/architecture" className="link text-ink">Read the full description</Link></p>}>
        <ol>{layers.map(([t, d], i) => <li key={t} style={{ marginLeft: `${i * 3}%`, marginRight: `${(4 - i) * 3}%`, background: `hsl(0 0% ${4 + i * 6}%)` }} className="mb-1.5 p-5 text-white [clip-path:polygon(0_0,100%_0,calc(100%_-_20px)_100%,20px_100%)] sm:px-9"><h3 className="text-xl font-semibold">{t}</h3><p className="mt-1 text-[#c9c9cf]">{d}</p></li>)}</ol>
      </Section>
      <Section title="Build system" lead={<p>Three commands take the source to a signed repository and an ISO. The first build needs most of a day on 2 cores, or a few hours on 16.</p>}>
        <Timeline items={[
          { label: "Many hours", title: "Compile everything", body: <CodeBlock code="sudo build/build-all.sh" /> },
          { label: "Your key", title: "Sign the repository", body: <CodeBlock code="sudo build/mkrepo.sh ~/keys/blackbox.key" /> },
          { label: "Final step", title: "Make the ISO", body: <CodeBlock code="sudo build/mkiso.sh" /> },
        ]} />
      </Section>
      <Section tone="coal" title="Developer environments" lead={<p>Set up a toolchain with one command. Each one lists what it installs and asks first.</p>}>
        <Tabs label="Environment" tabs={[["systems", "GCC, Make, CMake, Meson, Ninja and the C library headers. Rust is best installed with rustup."], ["devops", "Podman, kubectl, Git, Go and Python. Containers run without administrator rights."], ["aiml", "Python with PyTorch and JupyterLab, using the CPU build. CUDA needs the NVIDIA driver."], ["web", "Git, SQLite, Python and VS Code. Node.js and PostgreSQL run in containers or your home folder."], ["virtualization", "GNOME Boxes, using the KVM support in the kernel."]].map(([n, d]) => ({ name: n, body: <div className="grid gap-8 lg:grid-cols-2"><p className="lead">{d}</p><CodeBlock code={`blackbox setup ${n}`} /></div> }))} />
      </Section>
      <Section tone="paper" split title="Contributing"><Rows items={[{ t: "Package something", d: <Link href="/docs/package-recipes">Write a recipe and build it</Link> }, { t: "Change the tools", d: "Run cargo test in blackbox/ and testing/check-files.sh before a pull request." }, { t: "Test hardware", d: <Link href="/docs/contributing">See what to include in a report</Link> }]} /></Section>
    </>
  );
}

/* ---------- Roadmap ---------- */
export function RoadmapPage() {
  const cols: [string, string, [string, string][]][] = [
    ["Completed", "In BlackBox OS 1.0", [["Independent base", "Every package compiled from source"], ["Package manager", "Signed, with undo and snapshots"], ["Adaptive engine", "Three profiles, chosen automatically"], ["Graphical installer", "Encryption and installing beside another system"], ["Secure Boot", "With keys made on your computer"], ["Automated tests", "Run in a virtual machine"]]],
    ["In progress", "Being worked on", [["Online repository", "The scripts are ready. The packages have not been published"], ["Real computers", "The first tests outside a virtual machine"]]],
    ["Planned", "No dates yet", [["Benchmarks", "Boot time, memory and battery on real hardware"], ["One-run build", "From an empty folder to an ISO, tested"], ["More packages", "Helm and GNOME Help"], ["Mirrors", "More than one place to download from"]]],
  ];
  return (
    <>
      <PageHero title="The future of BlackBox." lead={<p>What is done, what is being worked on and what comes later. Dates are added when they are certain.</p>} />
      <Section tone="paper"><h2 className="sr-only">Roadmap</h2><div className="grid gap-10 lg:grid-cols-3">{cols.map(([t, n, l], i) => <div key={t}><div className="h-3 border-2 border-ink!" style={{ background: ["#0b0b0b", "linear-gradient(90deg,#0b0b0b 50%,transparent 50%)", "transparent"][i] }} /><h3 className="mt-5 text-[2rem]">{t}</h3><p className="mt-1 text-mute">{n}</p><ul className="mt-5 border-t">{l.map(([a, b]) => <li key={a} className="border-b py-4"><strong className="font-head text-lg font-semibold tracking-tight">{a}</strong><p className="text-mute">{b}</p></li>)}</ul></div>)}</div></Section>
      <NextStep title="Move something forward" lead="Testing on a real computer helps most right now." href="/docs/contributing" label="Start contributing" more={{ href: ISSUES_URL, label: "Suggest an idea" }} />
    </>
  );
}

/* ---------- Community ---------- */
export function CommunityPage() {
  return (
    <>
      <PageHero title="Built together." lead={<p>BlackBox OS is young, and one person maintains it. That means your first contribution will be noticed.</p>}><a href={REPO} className="btn btn-solid">Join on GitHub</a></PageHero>
      <Section tone="paper" split title="GitHub" lead={<p>Code, recipes, documentation and this conversation live in one place.</p>}>
        <Rows items={[{ t: "Source code", d: "Read it, clone it, change it.", aside: <a href={REPO} className="link">Open the repository</a> }, { t: "Issues", d: "Report a problem or suggest an idea.", aside: <a href={ISSUES_URL} className="link">Open issues</a> }, { t: "Pull requests", d: "Send a fix, a recipe or better words.", aside: <a href={`${REPO}/pulls`} className="link">Open pull requests</a> }]} />
      </Section>
      <Section split title="Contributors" lead={<p>Everyone with a merged change is listed here.</p>}>
        <div className="flex flex-wrap items-center gap-6">
          <a href="https://github.com/charanbalaji2005" className="group relative flex items-center gap-5 rounded-lg border border-line p-5 pr-8 transition-colors hover:bg-white hover:text-black"><span className="grid size-16 place-items-center rounded-md bg-white font-head text-xl font-bold text-black group-hover:bg-black group-hover:text-white">CB</span><span><strong className="block font-head text-xl font-semibold tracking-tight">Charan Balaji</strong><span className="text-mute group-hover:text-[#444]">Founder and maintainer</span></span></a>
          <Link href="/docs/contributing" className="group flex items-center gap-5 rounded-lg border border-dashed border-[#555]! p-5 pr-8 hover:border-white!"><span className="grid size-16 place-items-center rounded-md border border-dashed border-[#555]! font-head text-2xl">?</span><span><strong className="block font-head text-xl font-semibold tracking-tight">You could be next</strong><span className="text-mute">See how to contribute</span></span></Link>
        </div>
      </Section>
      <Section tone="coal" split title="Discussions"><p className="lead">Questions and ideas go to GitHub issues for now. A separate place to talk will open when there are enough people to use it.</p><p className="mt-6"><a href={ISSUES_URL} className="link font-semibold">Start a discussion on GitHub</a></p></Section>
      <Section tone="paper" title="Ways to help"><div className="grid gap-x-12 gap-y-10 sm:grid-cols-2 lg:grid-cols-4">{[["Test", "Run the live session on your computer and say what works."], ["Write", "Improve a guide, or explain something that confused you."], ["Package", "Add software with a short recipe."], ["Fix", "Pick an issue and send a pull request."]].map(([t, d]) => <div key={t} className="border-t-2 border-ink! pt-4"><h3 className="text-3xl">{t}</h3><p className="mt-2 text-mute">{d}</p></div>)}</div></Section>
    </>
  );
}

/* ---------- Support ---------- */
export function SupportPage() {
  return (
    <>
      <PageHero title="How can we help?" lead={<p>Start with the built-in check. It finds the most common problems and says how to fix them.</p>} side={<CodeBlock title="Run this first" code={"blackbox doctor"} />} />
      <Section tone="paper" split title="Troubleshooting">
        <Accordion items={[
          { q: "An update broke something", a: <p>Open BlackBox Settings → Recovery and go back, or run <code>blackbox undo</code>. <Link href="/docs/system-updates">More about going back</Link></p> },
          { q: "The computer does not reach the login screen", a: <p>In the start-up menu, open <em>BlackBox OS snapshots</em> and pick one from before the problem. Then run <code>sudo blackbox snapshot rollback</code> with its number.</p> },
          { q: "The screen is black after installing the NVIDIA driver", a: <p>Restart and choose a snapshot from before the change. Cards older than RTX and GTX 16 need the open nouveau driver instead.</p> },
          { q: "blackbox upgrade cannot fetch the package list", a: <p>The online repository is not open yet, so this is expected. <Link href="/status">Check the status page.</Link></p> },
          { q: "The USB drive does not start", a: <p>Turn Secure Boot off and write the drive again in DD image mode. <Link href="/install">See the installation guide.</Link></p> },
          { q: "My printer is not found", a: <p>Printers need AirPrint or IPP Everywhere. Older ones that need a driver from their maker may not work.</p> },
        ]} />
      </Section>
      <Section split title="Frequently asked questions">
        <Accordion items={[
          { q: "Is it ready for my main computer?", a: <p>Not yet. It is a beta and has only been run in virtual machines. Try it from a USB drive, and keep a backup.</p> },
          { q: "What is it based on?", a: <p>Nothing. It is compiled from upstream source with its own package format. AetherOS 1.0, an earlier project version, was based on Fedora, but it was replaced completely.</p> },
          { q: "What was AetherOS?", a: <p>That was the project’s name until December 2026. Old AetherOS images use the <code>aether</code> command; BlackBox OS uses <code>blackbox</code> and <code>bpm</code>.</p> },
          { q: "How do I get a web browser?", a: <p>Floorp is built in. BlackBox Store offers Firefox and others from Flathub.</p> },
          { q: "Does it collect data?", a: <p>No. Diagnostics are off, and there is no server to receive them. <Link href="/docs/networking">See what connects by itself.</Link></p> },
          { q: "What does it cost?", a: <p>Nothing. The code is under GPL-3.0-or-later and the artwork is under CC BY-SA 4.0.</p> },
        ]} />
      </Section>
      <Section tone="coal" split title="Report an issue">
        <p className="lead">Say what you did, what you expected and what happened. Add the output of these two commands.</p>
        <div className="mt-6"><CodeBlock code={"blackbox doctor\nblackbox hardware"} /></div>
        <a href={`${ISSUES_URL}/new`} className="btn btn-solid mt-6">Report on GitHub</a>
      </Section>
    </>
  );
}

/* ---------- About ---------- */
export function AboutPage() {
  return (
    <>
      <PageHero title="An independent Linux distribution." lead={<p>Compiled from source, with its own packages, installer and tools. Made in the open under free licences.</p>} side={<Mark metal className="mx-auto h-[280px] md:h-[380px]" />} />
      <section className="paper band"><div className="wrap"><h2 className="mb-8 text-2xl">Our philosophy</h2><TextGenerate text="A computer should do what its owner decides. So the system explains itself, asks before it changes anything, and always leaves a way back." /></div></section>
      <Section split title="Architecture" lead={<p>Few parts, each with one job.</p>}><Rows items={[{ t: "One desktop", d: "GNOME, maintained and tested, instead of several at once." }, { t: "One service", d: "Every privileged change goes through it, with polkit checking each request." }, { t: "One way to describe software", d: "A short recipe per package, with a pinned checksum." }, { t: "Honest status", d: "What has not been tested is listed next to what has." }]} /><p className="mt-6"><Link href="/docs/architecture" className="link font-semibold">Read about the architecture</Link></p></Section>
      <Section tone="coal" split title="From AetherOS to BlackBox"><p className="lead">The project began in 2026 as AetherOS, a remix of Fedora. An audit of that version found problems too deep to patch, so it was replaced by a system built from source.</p><p className="mt-4 max-w-[68ch] text-mute">In December 2026 it became BlackBox OS. A black box is usually something you cannot look inside. This one you can.</p></Section>
      <Section tone="paper" split title="Open source"><Rows items={[{ t: "Code", d: "GPL-3.0-or-later" }, { t: "Artwork", d: "CC BY-SA 4.0" }, { t: "Packages", d: "Each keeps its own licence, recorded in its recipe." }, { t: "Not compiled here", d: "Device firmware, processor microcode and NVIDIA’s driver come ready-made from their makers." }]} /></Section>
      <NextStep title="Look inside" lead="Every recipe, script and test is public." href={REPO} label="Open the source" more={{ href: "/download", label: "Download ISO" }} />
    </>
  );
}

/* ---------- Status ---------- */
type State = "up" | "off" | "unknown";
export function StatusPage() {
  const [s, setS] = useState<{ iso: State; repo: State; src: State; at?: string; busy?: boolean; failed?: boolean }>({ iso: "up", repo: "off", src: "up" });
  const check = useCallback(async () => {
    setS((x) => ({ ...x, busy: true }));
    const get = async (p: string) => { const r = await fetch(REPO_API + p, { headers: { accept: "application/vnd.github+json" } }); if (r.status === 404) return null; if (!r.ok) throw new Error(String(r.status)); return r.json(); };
    try {
      const [src, rel, repo] = await Promise.all([get(""), get(`/releases/tags/${RELEASE.tag}`), get("/releases/tags/packages")]);
      const has = (r: { assets?: { name: string }[] } | null, n: string) => !!r?.assets?.some((a) => a.name === n);
      setS({ src: src ? "up" : "off", iso: has(rel, RELEASE.file) ? "up" : "off", repo: has(repo, "index.json") ? "up" : "off", at: new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) });
    } catch { setS({ iso: "up", repo: "off", src: "up", failed: true }); }
  }, []);
  useEffect(() => { check(); }, [check]);
  const rows: [string, string, State, string][] = [["ISO download", `${RELEASE.name}, from GitHub Releases`, s.iso, "Available"], ["Source code", "Repository, issues and pull requests", s.src, "Available"], ["Package repository", "Used by blackbox install and blackbox upgrade", s.repo, "Available"]];
  return (
    <>
      <PageHero title="BlackBox infrastructure status." lead={<p aria-live="polite">{s.busy ? "Checking with GitHub now." : s.at ? `Checked with GitHub at ${s.at}.` : s.failed ? "The live check could not reach GitHub. This is the state on 29 December 2026." : "State on 29 December 2026."}</p>}><button type="button" onClick={check} disabled={s.busy} className="btn btn-solid disabled:opacity-60"><RefreshCw size={18} className={cn(s.busy && "animate-spin")} />Check again</button></PageHero>
      <Section tone="paper"><h2 className="sr-only">Services</h2>
        <ul className="border-t-2 border-ink!">{rows.map(([t, d, v, ok]) => <li key={t} className="flex flex-wrap items-center justify-between gap-4 border-b py-7"><div><h3 className="text-[1.7rem]">{t}</h3><p className="mt-1 text-mute">{d}</p></div><p className="flex items-center gap-3 font-head text-lg font-semibold"><i className={cn("size-4 border-2 border-ink!", v === "up" && "bg-ink")} />{v === "up" ? ok : t === "Package repository" ? "Not open yet" : "Not reachable"}</p></li>)}</ul>
        <p className="mt-8 max-w-[70ch] text-mute">When the package repository opens, computers with BlackBox OS will start receiving updates without any change on your side. Until then, new versions arrive as a new ISO.</p>
        <p className="mt-6 flex flex-wrap gap-6"><a href={ISO_URL} className="link">Download the ISO</a><a href="https://www.githubstatus.com" className="link">GitHub’s own status page</a></p>
      </Section>
    </>
  );
}

export function NotFoundPage() {
  return <PageHero title="This page is not in the box." lead={<p>The address may have changed, or it was typed wrong. Search the site with Ctrl K, or start again from the homepage.</p>}><Link href="/" className="btn btn-solid">Go to the homepage</Link><Link href="/docs" className="btn btn-line bg-void">Open the documentation</Link></PageHero>;
}
