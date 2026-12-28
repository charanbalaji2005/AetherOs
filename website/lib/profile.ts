/** The rules from blackbox/core/src/profile.rs in the operating system, rewritten in TypeScript for the demo. */
export type Level = "Lite" | "Balanced" | "Performance";
export type Machine = { memory: number; threads: number; disk: "NVMe" | "SSD" | "HDD"; vm: boolean; mains: boolean; battery: number; heat: number };

export const TUNING: Record<Level, { power: string; zram: number; swappiness: number; animations: boolean; background: string; weight: number }> = {
  Lite: { power: "power-saver", zram: 100, swappiness: 150, animations: false, background: "Low priority", weight: 20 },
  Balanced: { power: "balanced", zram: 50, swappiness: 100, animations: true, background: "Medium", weight: 50 },
  Performance: { power: "performance", zram: 25, swappiness: 60, animations: true, background: "Normal", weight: 100 },
};
/** Compressed swap in GiB: a share of memory, never above 8 GiB. */
export const zram = (level: Level, gib: number) => Math.min((gib * TUNING[level].zram) / 100, 8);

const ORDER: Level[] = ["Lite", "Balanced", "Performance"];
const down = (l: Level): Level => (l === "Performance" ? "Balanced" : "Lite");

export function decide(m: Machine): { base: Level; level: Level; reason: string; why: string[] } {
  let base: Level = m.memory < 7 ? "Lite" : m.memory < 14.5 ? "Balanced" : "Performance";
  const why = [`${m.memory} GiB of usable memory`];
  const cap = (to: Level, text: string) => { if (ORDER.indexOf(base) > ORDER.indexOf(to)) { base = to; why.push(text); } };
  if (m.threads <= 2) cap("Lite", `only ${m.threads} CPU threads`);
  else if (m.threads <= 4) cap("Balanced", `${m.threads} CPU threads`);
  if (m.disk === "HDD") cap("Balanced", "a mechanical hard disk");
  if (m.vm) cap("Balanced", "running in a virtual machine");

  let level = base, reason = "Best fit for this computer";
  if (!m.mains) {
    if (m.battery <= 20) { level = "Lite"; reason = "Battery is low"; }
    else if (level === "Performance") { level = "Balanced"; reason = "Running on battery"; }
  }
  if (m.heat >= 90 && level !== "Lite") { level = down(level); reason = "Cooling down"; }
  return { base, level, reason, why };
}
