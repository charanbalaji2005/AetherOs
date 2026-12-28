"use client";
import { BatteryMedium, Volume2, Wifi } from "lucide-react";
import { motion, useMotionValue, useReducedMotion, useSpring, useTransform } from "motion/react";
import { useEffect, useState } from "react";
import { asset, cn } from "@/lib/utils";

/** Illustrated laptop showing the BlackBox wallpaper. Tilts a little towards the pointer; the clock is real. */
export function Laptop({ className }: { className?: string }) {
  const still = useReducedMotion();
  const [now, setNow] = useState("");
  useEffect(() => {
    const f = () => setNow(new Date().toLocaleDateString("en", { month: "short", day: "numeric" }) + "   " + new Date().toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }));
    f(); const t = setInterval(f, 10_000); return () => clearInterval(t);
  }, []);
  const px = useMotionValue(0), py = useMotionValue(0);
  const rx = useSpring(useTransform(py, [-0.5, 0.5], [5, -5]), { stiffness: 90, damping: 18 });
  const ry = useSpring(useTransform(px, [-0.5, 0.5], [-7, 7]), { stiffness: 90, damping: 18 });
  const wx = useSpring(useTransform(px, [-0.5, 0.5], [10, -10]), { stiffness: 70, damping: 20 });
  return (
    <div className={cn("[perspective:1500px]", className)}
      onPointerMove={(e) => { if (still || e.pointerType === "touch") return; const r = e.currentTarget.getBoundingClientRect(); px.set((e.clientX - r.left) / r.width - 0.5); py.set((e.clientY - r.top) / r.height - 0.5); }}
      onPointerLeave={() => { px.set(0); py.set(0); }}>
      <motion.div style={{ rotateX: rx, rotateY: ry }} className="[transform-style:preserve-3d]">
        <div className="mx-[6%] rounded-t-[14px] bg-[#050505] p-[1.4%] pb-[2.4%] shadow-[inset_0_0_0_1.5px_#8d8d8d,inset_0_0_0_4px_#1b1b1b,0_-20px_80px_rgb(0_0_0/.5)]">
          <div className="relative aspect-[16/10] overflow-hidden rounded-[5px] bg-black">
            <motion.img src={asset("/img/mountain.webp")} alt="BlackBox OS desktop with a black and white mountain wallpaper" style={{ x: wx, scale: 1.06 }} className="absolute inset-0 size-full object-cover" />
            <div className="absolute inset-x-0 top-0 flex h-[6.5%] min-h-5 items-center justify-between bg-black/80 px-3 text-[clamp(9px,.8vw,12px)] font-medium">
              <span>Activities</span><span className="absolute left-1/2 -translate-x-1/2 whitespace-pre tabular-nums">{now}</span>
              <span className="flex gap-2 [&_svg]:size-[1.15em]"><Wifi /><Volume2 /><BatteryMedium /></span>
            </div>
          </div>
        </div>
        <div className="relative h-[clamp(9px,1.1vw,17px)] rounded-b-[14px] rounded-t-[3px] bg-[linear-gradient(#e9e9ea,#8e8e92_28%,#4b4b4e_70%,#1d1d1f)] shadow-[0_30px_50px_-10px_#000]"><div className="mx-auto h-[45%] w-[14%] rounded-b-md bg-[linear-gradient(#6b6b6e,#a7a7aa)]" /></div>
      </motion.div>
    </div>
  );
}
