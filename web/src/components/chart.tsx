import type { ReactNode } from "react";
import { depthOn } from "@/lib/ticks";

/** the lines behind a chart, with their values to the left of it */
export function Gridlines({
  ticks,
  children: label,
}: {
  ticks: number[];
  children: (tick: number) => ReactNode;
}) {
  const depth = depthOn(ticks);

  return ticks.map((tick) => (
    <div
      key={tick}
      style={{ top: `${depth(tick)}%` }}
      data-zero={tick === 0 || undefined}
      className="absolute inset-x-0 border-t border-default data-zero:border-strong"
    >
      <span className="absolute right-full -translate-y-1/2 pr-3 text-caption whitespace-nowrap text-secondary tabular-nums">
        {label(tick)}
      </span>
    </div>
  ));
}

/** beside what is hovered, which goes from `start` to `end` percent of the chart, on the side with more room */
export function ChartTooltip({
  title,
  start,
  end = start,
  children,
}: {
  title: string;
  start: number;
  end?: number;
  children: ReactNode;
}) {
  const before = start + end > 100;

  return (
    <div
      role="tooltip"
      style={{
        left: `${before ? start : end}%`,
        translate: before ? "calc(-100% - 10px)" : "10px",
      }}
      className="pointer-events-none absolute top-0 z-10 min-w-44 rounded-6 border border-strong bg-raised px-3 py-2.5 text-caption whitespace-nowrap tabular-nums motion-safe:transition-[left,translate] motion-safe:duration-150"
    >
      <p className="pb-1.5 font-semibold text-primary">{title}</p>
      <dl className="flex flex-col gap-1">{children}</dl>
    </div>
  );
}

export function TooltipRow({
  colour,
  label,
  children,
}: {
  colour?: string;
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="flex items-center gap-2">
      {colour && <span className={`size-2.5 rounded-3 ${colour}`} />}
      <dt className="flex-1 pr-4 text-secondary">{label}</dt>
      <dd className="font-semibold text-primary">{children}</dd>
    </div>
  );
}

/** marks a point of a line, placed in percent of the chart */
export function ChartDot({ left, top, colour }: { left: number; top: number; colour: string }) {
  return (
    <span
      style={{ left: `${left}%`, top: `${top}%` }}
      className={`pointer-events-none absolute size-2.5 -translate-1/2 rounded-full outline-2 outline-(--bg-card) ${colour}`}
    />
  );
}
