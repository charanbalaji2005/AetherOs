"use client";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { useRef } from "react";
import { asset } from "@/lib/utils";
import { Modal } from "./overlay";

export const SHOTS = [
  { f: "control", t: "See what the system is doing", d: "Control shows processor, memory and the profile in force." },
  { f: "files", t: "Files, the GNOME way", d: "Nautilus, with disks mounted when you ask for them." },
  { f: "console", t: "One command for the system", d: "The blackbox tool reports hardware, heat and profile." },
  { f: "security", t: "Protection you can check", d: "Firewall, AppArmor and Secure Boot on one page." },
  { f: "desktop", t: "Try it before you install", d: "The live session changes nothing on your disk." },
  { f: "installer-confirm", t: "No accidental erasing", d: "You confirm a disk by name before anything is written." },
];
const EDGE = "max(clamp(18px,4.6vw,64px),calc((100vw - 1320px)/2 + 64px))";

/** Cards that scroll sideways and open to the full screenshot. */
export function Shots() {
  const ref = useRef<HTMLDivElement>(null);
  const move = (d: number) => ref.current?.scrollBy({ left: d * (ref.current.firstElementChild!.clientWidth + 20), behavior: "smooth" });
  const nav = "grid size-12 place-items-center rounded-md border-[1.5px] border-current! transition-colors hover:bg-ink hover:text-white";
  return (
    <div>
      <div ref={ref} role="region" aria-label="Screenshots" tabIndex={0} style={{ paddingInline: EDGE, scrollPaddingInline: EDGE }}
        onKeyDown={(e) => { if (e.key === "ArrowRight") { e.preventDefault(); move(1); } if (e.key === "ArrowLeft") { e.preventDefault(); move(-1); } }} className="noscroll flex snap-x snap-mandatory gap-5 overflow-x-auto">
        {SHOTS.map((s) => (
          <Modal key={s.f} wide title={s.t} trigger={
            <button type="button" className="group w-[min(82vw,520px)] shrink-0 snap-start overflow-hidden rounded-lg bg-[#121212] text-left text-white">
              <span className="block p-6 pb-0"><span className="block font-head text-2xl font-semibold leading-tight tracking-[-0.03em]">{s.t}</span><span className="mt-2 block min-h-12 text-[#a1a1aa]">{s.d}</span></span>
              <span className="mt-6 block overflow-hidden pl-6"><img src={asset(`/img/screen-${s.f}.webp`)} alt="" loading="lazy" className="shot block w-full rounded-tl-md transition-transform duration-500 group-hover:scale-[1.03]" /></span>
            </button>
          }><img src={asset(`/img/screen-${s.f}.webp`)} alt={`Screenshot: ${s.t}. ${s.d}`} className="w-full rounded-md" /></Modal>
        ))}
      </div>
      <div className="wrap mt-7 flex items-center justify-between gap-6">
        <p className="max-w-[60ch] text-sm text-mute">Real screenshots of the 2.0 and 2.1 test images, made under the earlier name AetherOS. Point at one for colour, or open it.</p>
        <div className="flex shrink-0 gap-2">
          <button type="button" aria-label="Previous screenshot" onClick={() => move(-1)} className={nav}><ArrowLeft size={20} /></button>
          <button type="button" aria-label="Next screenshot" onClick={() => move(1)} className={nav}><ArrowRight size={20} /></button>
        </div>
      </div>
    </div>
  );
}
