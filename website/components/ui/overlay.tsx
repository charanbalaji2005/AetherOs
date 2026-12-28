"use client";
import * as D from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** Dialog with a trigger, title and close button. */
export function Modal({ trigger, title, children, wide }: { trigger: ReactNode; title: string; children: ReactNode; wide?: boolean }) {
  return (
    <D.Root>
      <D.Trigger asChild>{trigger}</D.Trigger>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-[60] bg-black/75 backdrop-blur-sm" />
        <D.Content aria-describedby={undefined} className={cn("fixed left-1/2 top-1/2 z-[61] max-h-[88dvh] w-[calc(100vw-32px)] -translate-x-1/2 -translate-y-1/2 overflow-auto rounded-lg border border-line bg-coal p-5 text-white shadow-2xl sm:p-7", wide ? "max-w-6xl" : "max-w-xl")}>
          <div className="mb-4 flex items-start justify-between gap-4">
            <D.Title className="h3 pt-2">{title}</D.Title>
            <D.Close aria-label="Close" className="grid size-10 shrink-0 place-items-center rounded-md hover:bg-white/10"><X size={20} /></D.Close>
          </div>
          {children}
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}
