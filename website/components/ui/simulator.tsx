"use client";
import { useState } from "react";
import { decide, TUNING, zram, type Level, type Machine } from "@/lib/profile";
import { cn } from "@/lib/utils";

const LEVELS: Level[] = ["Lite", "Balanced", "Performance"];
const PRESETS: [string, Partial<Machine>][] = [
  ["Older laptop", { memory: 4, threads: 4, disk: "SSD", mains: true, battery: 80, heat: 60, vm: false }],
  ["Laptop on the train", { memory: 16, threads: 12, disk: "NVMe", mains: false, battery: 64, heat: 58, vm: false }],
  ["Desktop, long compile", { memory: 32, threads: 16, disk: "NVMe", mains: true, battery: 100, heat: 93, vm: false }],
  ["Virtual machine", { memory: 16, threads: 8, disk: "SSD", mains: true, battery: 100, heat: 50, vm: true }],
];

function Slider({ id, label, value, min, max, unit, on, off }: { id: string; label: string; value: number; min: number; max: number; unit: string; on: (n: number) => void; off?: boolean }) {
  return (
    <label htmlFor={id} className={cn("block", off && "opacity-40")}>
      <span className="flex justify-between"><span>{label}</span><span className="font-semibold tabular-nums">{value} {unit}</span></span>
      <input id={id} type="range" disabled={off} min={min} max={max} value={value} onChange={(e) => on(+e.target.value)} className="mt-1 h-8 w-full accent-black" />
    </label>
  );
}
function Pick<T extends string | boolean>({ label, value, options, on }: { label: string; value: T; options: [T, string][]; on: (v: T) => void }) {
  return (
    <fieldset><legend>{label}</legend>
      <div className="mt-2 flex rounded-md border border-line p-1">{options.map(([v, t]) => <button key={t} type="button" aria-pressed={v === value} onClick={() => on(v)} className={cn("min-h-10 flex-1 rounded px-2 text-[15px] font-medium", v === value ? "bg-ink text-white" : "hover:bg-black/5")}>{t}</button>)}</div>
    </fieldset>
  );
}

/** Runs the real profile rules on a computer you describe. */
export function Simulator() {
  const [m, setM] = useState<Machine>({ memory: 16, threads: 12, disk: "NVMe", vm: false, mains: true, battery: 80, heat: 55 });
  const set = (p: Partial<Machine>) => setM((x) => ({ ...x, ...p }));
  const r = decide(m), t = TUNING[r.level], i = LEVELS.indexOf(r.level);
  const out: [string, string][] = [["Power profile", t.power], ["Compressed swap", `${+zram(r.level, m.memory).toFixed(1)} GiB`], ["Animations", t.animations ? "On" : "Off"], ["Background work", t.background]];
  return (
    <div className="grid overflow-hidden rounded-lg border border-line bg-white lg:grid-cols-[1fr_1.15fr]">
      <div className="grid content-start gap-6 p-6 sm:p-8">
        <div className="flex flex-wrap gap-2">{PRESETS.map(([n, p]) => <button key={n} type="button" onClick={() => set(p)} className="min-h-10 rounded-md border border-line px-3 text-sm font-medium hover:bg-ink hover:text-white">{n}</button>)}</div>
        <Slider id="sim-memory" label="Usable memory" unit="GiB" value={m.memory} min={2} max={64} on={(memory) => set({ memory })} />
        <Slider id="sim-threads" label="CPU threads" unit="" value={m.threads} min={1} max={32} on={(threads) => set({ threads })} />
        <Slider id="sim-heat" label="CPU temperature" unit="°C" value={m.heat} min={35} max={100} on={(heat) => set({ heat })} />
        <div className="grid gap-6 sm:grid-cols-2">
          <Pick label="Disk" value={m.disk} options={[["NVMe", "NVMe"], ["SSD", "SSD"], ["HDD", "HDD"]]} on={(disk) => set({ disk })} />
          <Pick label="Runs on" value={m.vm} options={[[false, "Computer"], [true, "VM"]]} on={(vm) => set({ vm })} />
          <Pick label="Power" value={m.mains} options={[[true, "Plugged in"], [false, "Battery"]]} on={(mains) => set({ mains })} />
          <Slider id="sim-battery" label="Battery charge" unit="%" value={m.battery} min={1} max={100} off={m.mains} on={(battery) => set({ battery })} />
        </div>
      </div>
      <div className="flex flex-col bg-ink p-6 text-white sm:p-8" aria-live="polite">
        <div className="flex h-24 items-end gap-2" aria-hidden>{LEVELS.map((l, k) => <div key={l} className={cn("flex-1 transition-all duration-300 [clip-path:polygon(16px_0,100%_0,100%_100%,0_100%,0_16px)]", k <= i ? "bg-white" : "bg-[#2b2b2b]")} style={{ height: `${36 + k * 32}%` }} />)}</div>
        <p className="mt-6 font-head text-[clamp(2.4rem,5vw,3.8rem)] font-bold leading-none tracking-[-0.045em]">{r.level}</p>
        <p className="mt-2 text-lg text-[#c9c9cf]">{r.reason}</p>
        <p className="mt-1 text-[#a1a1aa]">{r.base === r.level ? "Based on " : `Would be ${r.base}, based on `}{r.why.join(", ")}.</p>
        <dl className="mt-auto pt-7 text-[15px]">
          {out.map(([a, b]) => <div key={a} className="flex justify-between border-t border-[#2b2b2b]! py-2.5"><dt className="text-[#a1a1aa]">{a}</dt><dd className="font-semibold">{b}</dd></div>)}
        </dl>
      </div>
    </div>
  );
}
