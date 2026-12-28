"use client";
import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";

/* Output follows blackbox/cli/src/main.rs and the screenshots in docs/. The machine is an example. */
const HW = `  Processor      12 cores, 16 threads
  Memory         15.4 GiB
  Storage        NVMe 512 GB
  Firmware       UEFI, Secure Boot off
  Best profile   BlackBox Performance (15.4 GiB of usable memory)`;
const status = (p: string, r: string) => `BlackBox OS 1.0
  Profile        ${p} - ${r}
  CPU heat       52 °C
  Memory         2.1 of 15.4 GiB in use
  Memory wait    0.0% of the last 10 s`;
const HELP = `  blackbox                      status of this computer
  blackbox hardware             what is in this computer
  blackbox profile balanced     or auto, lite, performance
  blackbox snapshot list        saved system states
  blackbox setup                developer environments
  blackbox doctor               check for common problems
  blackbox undo                 go back one package change
  clear                       empty the screen`;
const SETUP = `  aiml             AI and machine learning
                   Python with PyTorch and JupyterLab in ~/.venvs/aiml
  devops           DevOps
                   Podman, kubectl, Git, Go and Python
  systems          Systems programming
                   GCC, Make, CMake, Meson, Ninja and headers
  virtualization   Virtual machines
                   GNOME Boxes, using the built-in KVM support
  web              Web development
                   Git, SQLite and Python, plus VS Code

Install one with: blackbox setup <name>`;
const DOCTOR = `ok  No services have failed
ok  BlackBox engine is running
ok  Network manager is running
ok  Login screen is running
ok  Firewall is on
ok  AppArmor is on
ok  Every device has a driver

No problems found.`;
const SNAPS = `  12  2026-12-27 18:02  Before installing podman
  11  2026-12-27 09:41  Before upgrade
  10  2026-12-26 21:15  Fresh install  (kept)`;

type Line = { c?: string; o: string };
export function LiveTerminal({ className }: { className?: string }) {
  const [log, setLog] = useState<Line[]>([{ c: "blackbox", o: status("performance", "Best fit for this computer") }]);
  const [val, setVal] = useState(""), [mode, setMode] = useState("auto"), hist = useRef<string[]>([]), at = useRef(0);
  const box = useRef<HTMLDivElement>(null), input = useRef<HTMLInputElement>(null);
  useEffect(() => { box.current!.scrollTop = box.current!.scrollHeight; }, [log]);

  const run = (raw: string) => {
    const c = raw.trim(); if (!c) return;
    hist.current.push(c); at.current = hist.current.length; setVal("");
    if (c === "clear") return setLog([]);
    const [a0, cmd = "status", x] = c.replace(/^sudo\s+/, "").split(/\s+/);
    const cur = mode === "auto" ? "performance" : mode;
    let o = "";
    if (a0 === "help") o = HELP;
    else if (a0 !== "blackbox") o = `${a0}: not part of this demo. Type help to see what is.`;
    else if (cmd === "status") o = status(cur, mode === "auto" ? "Best fit for this computer" : "Chosen by you");
    else if (cmd === "hardware") o = HW;
    else if (cmd === "help" || cmd === "--help") o = HELP;
    else if (cmd === "profile") {
      if (!x) o = `  Choice         ${mode}\n  In force       ${cur}`;
      else if (["auto", "lite", "balanced", "performance"].includes(x)) { setMode(x); o = `Profile set to ${x}.`; }
      else o = `blackbox: unknown profile "${x}"`;
    } else if (cmd === "snapshot") o = !x || x === "list" ? SNAPS : x === "rollback" ? "Snapshot 11 will be used from the next restart. Your home folder is not affected." : "Snapshot 13 created.";
    else if (cmd === "setup") o = SETUP;
    else if (cmd === "doctor") o = DOCTOR;
    else if (["install", "upgrade", "undo", "remove", "search"].includes(cmd)) o = `This demo has no packages. On a real computer, blackbox ${cmd} ${cmd === "undo" ? "goes back to the versions before the last change" : cmd === "search" ? "looks through the repository" : "asks before it changes anything"}.`;
    else o = `blackbox: unknown command "${cmd}" (see blackbox --help)`;
    setLog((l) => [...l, { c, o }]);
  };
  const prompt = <span className="select-none text-white/50">you@blackbox ~ $ </span>;
  return (
    <div className={cn("overflow-hidden rounded-lg border border-[#333]! bg-[#0c0c0c] text-left text-white shadow-[0_40px_90px_-30px_#000]", className)}>
      <div className="flex h-11 items-center justify-between border-b border-[#272727]! bg-[#161616] px-4 text-sm text-[#a1a1aa]"><span>Terminal demo</span><span>Example computer</span></div>
      <div ref={box} onClick={() => { if (!getSelection()?.toString()) input.current?.focus({ preventScroll: true }); }} className="h-[380px] overflow-auto p-4 font-mono text-[13px] leading-[1.65] sm:p-5 sm:text-sm">
        {log.map((l, i) => <div key={i} className="mb-3"><div>{prompt}<span className="font-semibold">{l.c}</span></div><pre className="font-mono text-white/75">{l.o}</pre></div>)}
        <form onSubmit={(e) => { e.preventDefault(); run(val); }} className="flex items-baseline">{prompt}
          <input ref={input} id="terminal-input" aria-label="Type a command" autoComplete="off" autoCapitalize="off" spellCheck={false} value={val} onChange={(e) => setVal(e.target.value)}
            onKeyDown={(e) => { const d = e.key === "ArrowUp" ? -1 : e.key === "ArrowDown" ? 1 : 0; if (d) { e.preventDefault(); at.current = Math.max(0, Math.min(hist.current.length, at.current + d)); setVal(hist.current[at.current] ?? ""); } }}
            className="ml-2 min-w-0 flex-1 bg-transparent text-base font-semibold caret-white outline-none focus-visible:outline-none sm:text-sm" />
        </form>
      </div>
      <div className="noscroll flex gap-2 overflow-x-auto border-t border-[#272727]! p-3">
        {["blackbox profile lite", "blackbox hardware", "blackbox setup", "blackbox doctor", "help"].map((c) => <button key={c} type="button" onClick={() => run(c)} className="min-h-10 shrink-0 rounded-md border border-[#3a3a3a]! px-3 font-mono text-[13px] text-white/80 hover:bg-white hover:text-black">{c}</button>)}
      </div>
    </div>
  );
}
