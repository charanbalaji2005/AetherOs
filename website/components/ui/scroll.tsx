"use client";
import { motion, useMotionValueEvent, useReducedMotion, useScroll, useTransform } from "motion/react";
import { useRef, useState, type ReactNode } from "react";
import { cn } from "@/lib/utils";

/** Container scroll: a screen that starts leaning back and stands up as it is scrolled into view. */
export function ContainerScroll({ title, children }: { title: ReactNode; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null), still = useReducedMotion();
  const { scrollYProgress: p } = useScroll({ target: ref, offset: ["start end", "center center"] });
  const rotateX = useTransform(p, [0.15, 1], still ? [0, 0] : [38, 0]);
  const scale = useTransform(p, [0.15, 1], still ? [1, 1] : [0.86, 1]);
  return (
    <div ref={ref}>
      {title}
      <div className="mt-12 [perspective:1400px]">
        <motion.div style={{ rotateX, scale, transformOrigin: "50% 100%" }} className="mx-auto max-w-[1080px] rounded-[18px] border border-[#3a3a3a]! bg-[#0d0d0d] p-2 shadow-[0_60px_120px_-30px_#000,0_0_0_1px_#000] sm:p-3">{children}</motion.div>
      </div>
    </div>
  );
}

/** Sticky scroll reveal: text on the left moves, the panel on the right stays and changes. */
export function StickyScroll({ items }: { items: { title: string; text: ReactNode; panel: ReactNode }[] }) {
  const ref = useRef<HTMLDivElement>(null), [at, setAt] = useState(0);
  const { scrollYProgress } = useScroll({ target: ref, offset: ["start 45%", "end 55%"] });
  useMotionValueEvent(scrollYProgress, "change", (v) => setAt(Math.max(0, Math.min(items.length - 1, Math.floor(v * items.length)))));
  return (
    <div ref={ref} className="grid gap-x-20 lg:grid-cols-2">
      <div>
        {items.map((x, i) => (
          <div key={x.title} className={cn("flex flex-col justify-center py-8 transition-opacity duration-300 lg:min-h-[48vh] lg:py-0", i !== at && "lg:opacity-45")}>
            <h3 className="text-[clamp(1.5rem,2.6vw,2.1rem)]">{x.title}</h3>
            <div className="mt-4 max-w-[48ch] text-lg text-mute">{x.text}</div>
            <div className="mt-6 lg:hidden">{x.panel}</div>
          </div>
        ))}
      </div>
      <div className="hidden lg:block">
        <div className="sticky top-[26vh] grid h-[48vh] max-h-[560px] items-center">
          {items.map((x, i) => (
            <motion.div key={x.title} aria-hidden={i !== at} initial={false} animate={{ opacity: i === at ? 1 : 0, y: i === at ? 0 : i < at ? -24 : 24 }} transition={{ duration: 0.35 }} className="col-start-1 row-start-1" style={{ pointerEvents: i === at ? "auto" : "none" }}>{x.panel}</motion.div>
          ))}
        </div>
      </div>
    </div>
  );
}

/** Timeline with a beam that fills as you read. */
export function Timeline({ items }: { items: { label: ReactNode; title: string; body: ReactNode; id?: string }[] }) {
  const ref = useRef<HTMLOListElement>(null);
  const { scrollYProgress } = useScroll({ target: ref, offset: ["start 60%", "end 60%"] });
  return (
    <ol ref={ref} className="relative">
      <div aria-hidden className="absolute bottom-2 left-[17px] top-3 w-0.5 bg-line md:left-[217px]" />
      <motion.div aria-hidden style={{ scaleY: scrollYProgress }} className="absolute bottom-2 left-[17px] top-3 w-0.5 origin-top bg-current md:left-[217px]" />
      {items.map((x) => (
        <li key={x.title} id={x.id} className="relative grid gap-x-16 pb-14 pl-14 last:pb-0 md:grid-cols-[180px_minmax(0,1fr)] md:pl-0">
          <span aria-hidden className="absolute left-[9px] top-2 size-[18px] rotate-45 border-2 border-current! bg-(--dot,#080808) md:left-[209px]" />
          <div className="pt-1 text-mute md:text-right">{x.label}</div>
          <div className="min-w-0 md:pl-3"><h3 className="text-2xl md:text-[1.75rem]">{x.title}</h3><div className="mt-4 text-mute [&_a]:underline [&_a]:underline-offset-4">{x.body}</div></div>
        </li>
      ))}
    </ol>
  );
}

/** Words brighten one after another as the text scrolls past. Always readable. */
export function TextGenerate({ text }: { text: string }) {
  const ref = useRef<HTMLParagraphElement>(null), words = text.split(" "), [n, setN] = useState(0);
  const { scrollYProgress } = useScroll({ target: ref, offset: ["start 85%", "end 50%"] });
  useMotionValueEvent(scrollYProgress, "change", (v) => setN(Math.round(v * words.length)));
  return <p ref={ref} className="max-w-[24ch] font-head text-[clamp(1.8rem,4.2vw,3.4rem)] font-semibold leading-[1.12] tracking-[-0.035em] sm:max-w-[30ch]">{words.map((w, i) => <span key={i} className={cn("transition-opacity duration-300", i >= n && "opacity-50")}>{w} </span>)}</p>;
}
