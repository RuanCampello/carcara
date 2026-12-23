import { useState } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import type { Snapshot } from "@/features/dashboard/api";
import { formatDate, formatShare, formatWholeShare, months } from "@/lib/format";
import { nearestPoint } from "@/lib/pointer";
import { depthOn, ticksFor } from "@/lib/ticks";
import { fallsOf } from "./risk";

/** how far below its highest value the portfolio was, pointing at the worst day until another is hovered */
export function Falls({ history }: { history: Snapshot[] }) {
  const [hovered, setHovered] = useState<number | null>(null);

  const falls = fallsOf(history.map(({ growth }) => growth));
  const worst = falls.indexOf(Math.min(...falls));
  const pointed = hovered ?? worst;
  const ticks = ticksFor(Math.min(...falls), 0, 0.01);
  const x = (index: number) => (index / Math.max(falls.length - 1, 1)) * 100;
  const y = depthOn(ticks);
  const line = falls.map((fall, index) => `${x(index)},${y(fall)}`).join(" ");

  return (
    <section className="flex flex-col gap-5 rounded-10 border border-default bg-card p-5">
      <h2 className="text-section">Queda desde o topo</h2>
      <div className="flex min-h-70 flex-1 pb-6 pl-13 text-caption text-secondary tabular-nums">
        <div
          className="relative flex-1 cursor-crosshair"
          onPointerMove={(event) => setHovered(nearestPoint(event, falls.length))}
          onPointerLeave={() => setHovered(null)}
        >
          <Gridlines ticks={ticks}>{formatWholeShare}</Gridlines>
          <svg
            role="img"
            aria-label={`Pior queda ${formatShare(falls[worst])} em ${formatDate(history[worst].on)}`}
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="absolute inset-0 size-full overflow-visible motion-safe:animate-draw"
          >
            <polygon points={`0,${y(0)} ${line} 100,${y(0)}`} className="fill-accent-20" />
            <polyline
              points={line}
              vectorEffect="non-scaling-stroke"
              className="fill-none stroke-accent stroke-2 [stroke-linejoin:round]"
            />
          </svg>
          <ChartDot left={x(pointed)} top={y(falls[pointed])} colour="bg-accent" />
          {hovered !== null && (
            <ChartTooltip title={formatDate(history[pointed].on)} start={x(pointed)}>
              <TooltipRow colour="bg-accent" label="Abaixo do topo">
                {formatShare(falls[pointed])}
              </TooltipRow>
            </ChartTooltip>
          )}
          {[0, 0.5, 1].map((place) => (
            <span
              key={place}
              style={{ left: `${place * 100}%`, translate: `${place * -100}%` }}
              className="absolute top-full pt-2 whitespace-nowrap"
            >
              {monthLabel(history[Math.round(place * (falls.length - 1))].on)}
            </span>
          ))}
        </div>
      </div>
    </section>
  );
}

function monthLabel(date: string) {
  return `${months[Number(date.slice(5, 7)) - 1]} ${date.slice(2, 4)}`;
}
