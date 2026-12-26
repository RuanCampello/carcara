import { useState, type ReactNode } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { markNear, nearestPlace, nearestPoint } from "@/lib/pointer";
import { depthOn, ticksFor } from "@/lib/ticks";

export type LineSeries = {
  label: string;
  /** classes of the line and of what stands for it in the tooltip */
  stroke: string;
  colour: string;
  dashed?: boolean;
  /** fills what is below the line */
  area?: boolean;
  values: (number | null)[];
};

/** lines over the points of a period, with the values of the closest one when hovered */
export function Lines({
  label,
  id,
  series,
  places,
  labels,
  title,
  format,
  formatTick = format,
  fromZero,
  details,
  marks = [],
  children,
  className = "h-52 ml-14",
}: {
  label: string;
  /** the lines are drawn again once it changes */
  id: string;
  series: LineSeries[];
  /** how far along each point is, in percent, when they are not evenly spaced */
  places?: number[];
  /** of the axis, by the index of their points */
  labels: { index: number; label: string }[];
  title: (index: number) => string;
  format: (value: number) => string;
  formatTick?: (tick: number) => string;
  fromZero?: boolean;
  /** more rows for the tooltip */
  details?: (index: number) => ReactNode;
  /** points that are easier to hover than the others */
  marks?: number[];
  /** over the lines, placed in percent */
  children?: (
    x: (index: number) => number,
    y: (value: number) => number,
    hovered: number | null,
  ) => ReactNode;
  className?: string;
}) {
  const [hovered, setHovered] = useState<number | null>(null);

  const count = Math.max(...series.map(({ values }) => values.length));
  const values = series.flatMap(({ values }) => values).filter((value) => value !== null);
  const highest = Math.max(...values);
  const lowest = fromZero ? Math.min(...values, 0) : Math.min(...values);
  const ticks = ticksFor(lowest, highest, (highest - lowest) / 4 || Math.abs(highest) / 10 || 1);
  const x = (index: number) => places?.[index] ?? (index / Math.max(count - 1, 1)) * 100;
  const y = depthOn(ticks);

  return (
    <div
      className={`relative mb-6 cursor-crosshair text-caption text-secondary tabular-nums ${className}`}
      onPointerMove={(event) =>
        setHovered(
          markNear(event, marks.map((index) => ({ index, place: x(index) }))) ??
            (places ? nearestPlace(event, places) : nearestPoint(event, count)),
        )
      }
      onPointerLeave={() => setHovered(null)}
    >
      <Gridlines ticks={ticks}>{formatTick}</Gridlines>
      <svg
        key={id}
        role="img"
        aria-label={label}
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        className="absolute inset-0 size-full overflow-visible motion-safe:animate-draw"
      >
        {series.map(({ label, stroke, dashed, area, values }) => {
          const points = values.flatMap((value, index) =>
            value === null ? [] : [`${x(index).toFixed(3)},${y(value).toFixed(3)}`],
          );
          return (
            <g key={label}>
              {area && (
                <polygon
                  points={`0,100 ${points.join(" ")} 100,100`}
                  className="fill-accent-20 opacity-80"
                />
              )}
              <polyline
                points={points.join(" ")}
                vectorEffect="non-scaling-stroke"
                strokeDasharray={dashed ? "5 4" : undefined}
                className={`fill-none stroke-2 [stroke-linejoin:round] ${stroke}`}
              />
            </g>
          );
        })}
      </svg>
      {hovered !== null && hovered < count && (
        <>
          <div
            style={{ left: `${x(hovered)}%` }}
            className="pointer-events-none absolute inset-y-0 border-l border-strong"
          />
          {series.map(({ label, colour, values }) => {
            const value = values[hovered];
            return (
              value != null && (
                <ChartDot key={label} left={x(hovered)} top={y(value)} colour={colour} />
              )
            );
          })}
          <ChartTooltip title={title(hovered)} start={x(hovered)}>
            {series.map(({ label, colour, values }) => (
              <TooltipRow key={label} colour={colour} label={label}>
                {values[hovered] == null ? "–" : format(values[hovered])}
              </TooltipRow>
            ))}
            {details?.(hovered)}
          </ChartTooltip>
        </>
      )}
      {children?.(x, y, hovered)}
      {labels.map(({ index, label }) => (
        <span
          key={index}
          style={{ left: `${x(index)}%` }}
          className="absolute top-full -translate-x-1/2 pt-2 whitespace-nowrap"
        >
          {label}
        </span>
      ))}
    </div>
  );
}
