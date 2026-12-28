import { useId } from "react";

const MARK = "M560 319 694 395 686 400V452L560 380ZM686 400 862 304.500Q881 294 899 304.500L951 335Q973 348 973 374V412Q973 455 931 492L950 505Q975 522 975 548V582Q975 615 938 633L686 747ZM701 488V575L904 466Q914 460 914 447V373ZM701 645V718L904 607Q914 601 914 592V529Z";

/** The BlackBox mark. `metal` adds the brushed gradient used on dark backgrounds. */
export function Mark({ className, metal = false }: { className?: string; metal?: boolean }) {
  const id = useId();
  return (
    <svg viewBox="556 296 423 455" className={className} aria-hidden="true">
      {metal && (
        <linearGradient id={id} x1="560" y1="330" x2="980" y2="640" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#fff" /><stop offset=".22" stopColor="#c9c9c9" /><stop offset=".34" stopColor="#fff" /><stop offset=".62" stopColor="#e6e6e6" /><stop offset=".84" stopColor="#a5a5aa" /><stop offset="1" stopColor="#f2f2f2" />
        </linearGradient>
      )}
      <path d={MARK} fillRule="evenodd" fill={metal ? `url(#${id})` : "currentColor"} />
    </svg>
  );
}
