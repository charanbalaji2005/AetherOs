"use client";
import { motion, useMotionTemplate, useMotionValue } from "motion/react";
import { useState, type ReactNode } from "react";
import { RELEASE } from "@/lib/site";
import { cn } from "@/lib/utils";

const HEX = RELEASE.sha256;
const shuffled = () => Array.from({ length: 48 }, () => { const k = Math.floor(Math.random() * 64); return HEX.slice(k) + HEX.slice(0, k); }).join("");

/** Moving the pointer uncovers the characters of the ISO's real checksum. */
export function CipherCard({ children, className }: { children: ReactNode; className?: string }) {
  const x = useMotionValue(200), y = useMotionValue(160), [text, setText] = useState(HEX.repeat(48));
  const mask = useMotionTemplate`radial-gradient(230px circle at ${x}px ${y}px, #000 10%, transparent)`;
  return (
    <div className={cn("relative overflow-hidden rounded-lg border border-line bg-black", className)} onPointerMove={(e) => { const r = e.currentTarget.getBoundingClientRect(); x.set(e.clientX - r.left); y.set(e.clientY - r.top); setText(shuffled()); }}>
      <motion.p aria-hidden style={{ maskImage: mask, WebkitMaskImage: mask }} className="absolute inset-0 select-none break-all p-2 font-mono text-[13px] leading-[1.35] text-white/80">{text}</motion.p>
      <div className="relative grid h-full place-items-center p-8">{children}</div>
    </div>
  );
}
