import Link from "next/link";
import type { ReactNode } from "react";
import { asset, cn } from "@/lib/utils";

const CROPS = ["scale(1)", "scale(-1.35,1.35) translateY(4%)", "scale(1.7) translate(9%,6%)", "scale(-1,1)", "scale(1.5) translate(-12%,2%)"];

/** Opening band of an inner page. `side` replaces the cut mountain picture. */
export function PageHero({ title, lead, children, side }: { title: string; lead: ReactNode; children?: ReactNode; side?: ReactNode }) {
  const crop = CROPS[title.length % CROPS.length]; // the same picture, cut differently per page
  return (
    <section className="relative overflow-hidden bg-void">
      {!side && (
        <>
          <div aria-hidden className="absolute inset-0 hidden [clip-path:polygon(68%_0,100%_0,100%_100%,50%_100%)] md:block"><img src={asset("/img/mountain.webp")} alt="" style={{ transform: crop }} className="absolute inset-y-0 right-0 h-full w-1/2 object-cover object-[50%_40%]" /></div>
          <div aria-hidden className="absolute inset-0 hidden bg-paper [clip-path:polygon(64.6%_0,67.3%_0,49.3%_100%,46.6%_100%)] md:block" />
        </>
      )}
      <div className={cn("wrap relative grid items-center gap-12 pb-20 pt-24 md:pb-28 md:pt-32", side ? "lg:grid-cols-[1.05fr_1fr]" : "min-h-[440px]")}>
        <div className={cn(!side && "md:max-w-[45%]")}>
          <h1 className="h1">{title}</h1>
          <div className="lead mt-6">{lead}</div>
          {children && <div className="mt-8 flex flex-wrap gap-3">{children}</div>}
        </div>
        {side}
      </div>
    </section>
  );
}

export function Section({ title, lead, children, tone = "void", id, split }: { title?: ReactNode; lead?: ReactNode; children?: ReactNode; tone?: "void" | "coal" | "paper"; id?: string; split?: boolean }) {
  const head = title && (
    <div className={split ? "lg:sticky lg:top-28 lg:self-start" : "mb-10 md:mb-14"}>
      <h2 className="h2">{title}</h2>
      {lead && <div className="lead mt-5">{lead}</div>}
    </div>
  );
  return (
    <section id={id} className={cn("band", { void: "bg-void", coal: "bg-coal", paper: "paper" }[tone])}>
      <div className={cn("wrap", split && "grid gap-10 lg:grid-cols-[1fr_1.7fr] lg:gap-20 [&>*]:min-w-0")}>{head}{split ? <div>{children}</div> : children}</div>
    </section>
  );
}

/** Cut black band that closes most pages. */
export function NextStep({ title, lead, href, label, more }: { title: string; lead: string; href: string; label: string; more?: { href: string; label: string } }) {
  return (
    <section className="relative overflow-hidden bg-coal">
      <div aria-hidden className="absolute inset-y-0 right-0 w-[46%] bg-paper [clip-path:polygon(70%_0,84%_0,34%_100%,20%_100%)] max-md:hidden" />
      <div className="wrap band relative">
        <h2 className="h2 max-w-[14ch]">{title}</h2>
        <p className="lead mt-5 max-w-[46ch]">{lead}</p>
        <div className="mt-8 flex flex-wrap gap-3"><Link href={href} className="btn btn-solid">{label}</Link>{more && <Link href={more.href} className="btn btn-line">{more.label}</Link>}</div>
      </div>
    </section>
  );
}

/** Rows of heading and text divided by rules. */
export function Rows({ items }: { items: { t: ReactNode; d: ReactNode; aside?: ReactNode }[] }) {
  return (
    <dl className="border-t border-line">
      {items.map((x, i) => (
        <div key={i} className={cn("grid gap-x-10 gap-y-2 border-b border-line py-6", x.aside ? "md:grid-cols-[1fr_1.6fr_auto]" : "md:grid-cols-[1fr_1.6fr]")}>
          <dt className="h3 font-head">{x.t}</dt><dd className="max-w-[68ch] text-mute [&_a]:underline [&_a]:underline-offset-4">{x.d}</dd>{x.aside && <dd className="text-sm md:text-right">{x.aside}</dd>}
        </div>
      ))}
    </dl>
  );
}
