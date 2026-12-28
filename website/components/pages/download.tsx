"use client";
import { sha256 } from "@noble/hashes/sha2.js";
import { Check, Download, FileCheck2, X } from "lucide-react";
import Link from "next/link";
import { useRef, useState } from "react";
import map from "@/data/map.json";
import { ISO_URL, ISSUES_URL, NOTES_URL, RELEASE, REPO, SUM_URL } from "@/lib/site";
import { cn } from "@/lib/utils";
import { PageHero, Rows, Section } from "../site/parts";
import { Accordion, CodeBlock, CopyButton, Tabs } from "../ui/basics";

/** Stateful button: a normal link to the ISO that says what happened after you press it. */
function GetIso() {
  const [on, setOn] = useState(false);
  return (
    <div>
      <a href={ISO_URL} onClick={() => setOn(true)} className="btn btn-solid min-h-16 w-full text-lg">{on ? <Check size={22} /> : <Download size={22} />}{on ? "Download requested" : `Download ISO (${RELEASE.size})`}</a>
      <p aria-live="polite" className="mt-3 min-h-6 text-sm text-mute">{on ? "Look in your browser’s downloads. If nothing started, press the button again." : "Comes straight from GitHub Releases."}</p>
    </div>
  );
}

/** Computes the SHA-256 of a chosen file in the browser, a piece at a time. */
function Verify() {
  const [s, setS] = useState<{ n: string; p: number; sum?: string; err?: string } | null>(null), job = useRef(0), pick = useRef<HTMLInputElement>(null);
  const run = async (f?: File) => {
    if (!f) return; const id = ++job.current;
    try {
      const h = sha256.create(), size = 4 << 20; setS({ n: f.name, p: 0 });
      for (let i = 0; i < f.size; i += size) { h.update(new Uint8Array(await f.slice(i, i + size).arrayBuffer())); if (id !== job.current) return; setS({ n: f.name, p: Math.min(1, (i + size) / f.size) }); }
      setS({ n: f.name, p: 1, sum: [...h.digest()].map((b) => b.toString(16).padStart(2, "0")).join("") });
    } catch { if (id === job.current) setS({ n: f.name, p: 0, err: "The file could not be read. Check that the download has finished, then choose it again." }); }
  };
  const ok = s?.sum === RELEASE.sha256;
  return (
    <div onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); run(e.dataTransfer.files[0]); }} className="rounded-lg border-2 border-dashed border-[#9b9892]! p-6 sm:p-8">
      <input ref={pick} id="iso-file" type="file" className="sr-only" aria-label="ISO file to check" onChange={(e) => { run(e.target.files?.[0]); e.target.value = ""; }} />
      {!s ? <><p className="h3 font-head">Check it here</p><p className="mt-2 max-w-[60ch] text-mute">Drop the ISO on this box, or choose it. Your browser calculates the checksum on your computer. Nothing is uploaded.</p></>
        : s.err ? <p role="alert" className="font-semibold">{s.err}</p>
        : !s.sum ? <><p className="h3 break-all font-head">Checking {s.n}</p><div role="progressbar" aria-label="Checking" aria-valuenow={Math.round(s.p * 100)} aria-valuemin={0} aria-valuemax={100} className="mt-4 h-3 bg-black/10"><div className="h-full bg-black" style={{ width: `${s.p * 100}%` }} /></div><p className="mt-2 tabular-nums text-mute">{Math.round(s.p * 100)}%</p></>
        : <div role="status"><p className="flex items-center gap-3 font-head text-2xl font-semibold tracking-tight">{ok ? <Check /> : <X />}{ok ? "This is the genuine ISO" : "This file does not match"}</p><p className="mt-2 max-w-[62ch] text-mute">{ok ? "The checksum is identical to the published one. You can write it to a USB drive." : `Do not use it as ${RELEASE.name}. The download may have stopped early, or this may be another file.`}</p><p className="mt-3 break-all font-mono text-[13px]">{s.sum}</p></div>}
      <button type="button" onClick={() => pick.current?.click()} className="btn btn-line mt-6"><FileCheck2 size={19} />{s ? "Choose another file" : "Choose the ISO"}</button>
    </div>
  );
}

const usb = `sha256sum -c ${RELEASE.file}.sha256`;
export function DownloadPage() {
  return (
    <>
      <PageHero title="Your next operating system." lead={<p>Get BlackBox OS and try the whole desktop from a USB drive or a virtual machine. One ISO works for both.</p>} side={
        <div className="rounded-lg border border-line bg-coal p-6 sm:p-8">
          <div className="flex items-start justify-between gap-4"><div><h2 className="text-2xl">{RELEASE.name}</h2><p className="mt-1 text-mute">64-bit, GNOME on Wayland</p></div><span className="rounded-md bg-white px-3 py-1 font-head font-semibold text-black">Beta</span></div>
          <dl className="my-6 border-t border-line">{[["Architecture", "x86_64 (Intel and AMD)"], ["ISO size", `${RELEASE.size} (${RELEASE.bytes.toLocaleString("en")} bytes)`], ["Published", RELEASE.date], ["Starts with", "UEFI and older BIOS"]].map(([a, b]) => <div key={a} className="flex flex-wrap justify-between gap-x-4 border-b border-line py-3"><dt className="text-mute">{a}</dt><dd className="font-medium">{b}</dd></div>)}</dl>
          <GetIso />
          <p className="mt-3 flex flex-wrap gap-x-5 gap-y-2"><a href="#on-verify" className="link">Verify download</a><a href={NOTES_URL} className="link">Release notes</a><Link href="/install" className="link">Installation guide</Link></p>
        </div>
      } />
      <Section tone="paper" split title="Read this before you install">
        <p className="lead">This is a beta. It passes its automated tests in virtual machines, but it has not been run on a physical computer yet.</p>
        <p className="mt-4 max-w-[68ch] text-mute">Do not install it on a computer with files you need unless you have a backup.</p>
      </Section>
      <Section title="Choose your release" tone="coal">
        <Tabs label="Release" tabs={[
          { name: "USB drive", body: <div className="grid gap-8 lg:grid-cols-2"><p className="lead">Use a drive of 4 GB or more. Everything on it is erased. Write the ISO with balenaEtcher, or with Rufus in <em>DD image</em> mode.</p><CodeBlock title="On Linux" code={`lsblk    # find the USB drive\nsudo dd if=${RELEASE.file} of=/dev/sdX bs=4M status=progress oflag=sync`} /></div> },
          { name: "Virtual machine", body: <Rows items={[{ t: "Machine", d: "Linux, Other 64-bit. 4 GB of memory, 2 processors and a 30 GB disk." }, { t: "Firmware", d: "UEFI on, Secure Boot off." }, { t: "VMware", d: "Any disk type works: NVMe, SATA or LSI Logic." }, { t: "VirtualBox", d: "Use the VMSVGA graphics controller. The desktop follows the window size. There is no shared clipboard." }]} /> },
          { name: "Source code", body: <div className="grid gap-8 lg:grid-cols-2"><div><p className="lead">Compile every package yourself and sign the result with your own key.</p><p className="mt-5"><Link href="/docs/build-from-source" className="link font-semibold">Read the build guide</Link></p></div><CodeBlock code={`git clone ${REPO}`} /></div> },
        ]} />
      </Section>
      <Section id="on-verify" tone="paper" title="Verify your download" lead={<p>A checksum shows that the file arrived complete and unchanged.</p>}>
        <div className="flex items-center gap-2 rounded-lg bg-ink py-2 pl-5 pr-2 text-white"><code className="flex-1 break-all py-2 font-mono text-sm">{RELEASE.sha256}</code><CopyButton text={RELEASE.sha256} /></div>
        <div className="mt-6 grid gap-6 lg:grid-cols-2 [&>*]:min-w-0">
          <Verify />
          <div className="grid content-start gap-4"><CodeBlock title="Linux, with the .sha256 file beside the ISO" code={usb} /><CodeBlock title="Windows" lang="PowerShell" code={`Get-FileHash ${RELEASE.file}`} /><CodeBlock title="macOS" code={`shasum -a 256 ${RELEASE.file}`} /><p><a href={SUM_URL} className="link">Download the .sha256 file</a></p></div>
        </div>
      </Section>
      <Section title="Minimum system requirements">
        <table className="tbl stack"><thead><tr><th>Part</th><th>Minimum</th><th>Better</th></tr></thead><tbody>
          {[["Processor", "64-bit Intel or AMD", "More than 4 threads"], ["Memory", "4 GB", "8 GB or more"], ["Disk", "20 GB", "30 GB or more, on an SSD"], ["USB drive", "4 GB, erased when you write the ISO", "A USB 3 drive"], ["Firmware", "UEFI or BIOS", "UEFI, needed to install beside another system"]].map((r) => <tr key={r[0]}>{r.map((c) => <td key={c}>{c}</td>)}</tr>)}
        </tbody></table>
        <p className="mt-6 text-mute">See <Link href="/hardware" className="link text-white">Hardware</Link> for graphics cards, Wi-Fi and what is untested.</p>
      </Section>
      <Section tone="coal" title="Download mirrors" lead={<p>GitHub Releases is the only download source today. There are no community mirrors yet.</p>}>
        <div className="relative">
          <svg viewBox={`0 0 ${map.w} ${map.h}`} className="w-full" aria-hidden="true">{map.p.map(([x, y], i) => <circle key={i} cx={x} cy={y} r=".24" fill="#6a6a6e" />)}</svg>
          <div className="mt-6 rounded-lg border border-line bg-void p-6 md:absolute md:bottom-0 md:left-0 md:mt-0 md:max-w-sm"><p className="h3 font-head">Host a mirror</p><p className="mt-2 text-mute">If you run a server with spare bandwidth, open an issue and say where it is.</p><p className="mt-4"><a href={ISSUES_URL} className="link font-semibold">Offer a mirror on GitHub</a></p></div>
        </div>
      </Section>
      <Section tone="paper" split title="Previous releases">
        <Accordion items={[
          { q: "AetherOS 2.1 Beta 1", a: <p>The last version under the earlier name, replaced by BlackBox OS 1.0. <a href={`${REPO}/releases/tag/2.1-beta.1`}>It is still on GitHub.</a></p> },
          { q: "AetherOS 2.0", a: <p>The first version built from source. It was tested on 27 December 2026 and replaced by 2.1 the same day, so there is no separate download.</p> },
          { q: "AetherOS 1.0", a: <p>A Fedora 40 remix, now retired. It had security problems that cannot be fixed by an update. Do not use it. <Link href="/changelog">Read what was wrong.</Link></p> },
        ]} />
      </Section>
    </>
  );
}
