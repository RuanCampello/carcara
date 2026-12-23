import { useState } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Money } from "@/components/money";
import { formatReais, formatRoundReais, monthNames, months } from "@/lib/format";
import { nearestPoint } from "@/lib/pointer";
import { depthOn, ticksFor } from "@/lib/ticks";

const x = (month: number) => (month / 11) * 100;

/** the income of a year adding up month by month, dashed where it is still to be paid */
export function Accumulated({
  amounts,
  currentMonth,
}: {
  amounts: number[];
  /** how many months are over or running, 12 for a past year */
  currentMonth: number;
}) {
  const [hovered, setHovered] = useState<number | null>(null);

  let sum = 0;
  const totals = amounts.map((amount) => (sum += amount));
  const ticks = ticksFor(0, sum, 1);
  const y = depthOn(ticks);
  const latest = Math.max(currentMonth - 1, 0);
  const line = (from: number, to: number) =>
    totals
      .slice(from, to + 1)
      .map((total, index) => `${x(from + index)},${y(total)}`)
      .join(" ");

  return (
    <>
      <h2 className="text-section">Proventos acumulados</h2>
      <p className="text-number tabular-nums">
        <Money>{formatReais(sum)}</Money>
      </p>
      <div
        className="relative mt-2 mb-6 ml-18 min-h-44 flex-1 cursor-crosshair"
        onPointerMove={(event) => setHovered(nearestPoint(event, 12))}
        onPointerLeave={() => setHovered(null)}
      >
        <Gridlines ticks={ticks}>{(tick) => <Money>{formatRoundReais(tick)}</Money>}</Gridlines>
        <svg
          aria-hidden
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          className="absolute inset-0 size-full overflow-visible motion-safe:animate-unfold"
        >
          <polygon points={`0,100 ${line(0, 11)} 100,100`} className="fill-accent-20 opacity-80" />
          <polyline
            points={line(0, latest)}
            vectorEffect="non-scaling-stroke"
            className="fill-none stroke-accent stroke-3 [stroke-linejoin:round]"
          />
          <polyline
            points={line(latest, 11)}
            vectorEffect="non-scaling-stroke"
            className="fill-none stroke-accent stroke-2 [stroke-dasharray:5_5]"
          />
        </svg>
        {months.map((name, month) => (
          <span
            key={name}
            data-hovered={month === hovered || undefined}
            style={{ left: `${x(month)}%` }}
            className="absolute top-full -translate-x-1/2 pt-2 text-micro font-normal text-secondary data-hovered:text-primary"
          >
            {name}
          </span>
        ))}
        {hovered !== null && (
          <>
            <div
              style={{ left: `${x(hovered)}%` }}
              className="pointer-events-none absolute inset-y-0 border-l border-strong"
            />
            <ChartDot left={x(hovered)} top={y(totals[hovered])} colour="bg-accent" />
            <ChartTooltip title={monthNames[hovered]} start={x(hovered)}>
              <TooltipRow label="No mês">
                <Money>{formatReais(amounts[hovered])}</Money>
              </TooltipRow>
              <TooltipRow label="Acumulado">
                <Money>{formatReais(totals[hovered])}</Money>
              </TooltipRow>
            </ChartTooltip>
          </>
        )}
      </div>
    </>
  );
}
