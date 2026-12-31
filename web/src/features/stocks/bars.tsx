import { useState } from "react";
import { ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { appearsAfter } from "@/lib/sliding-rows";
import { depthOn, ticksFor } from "@/lib/ticks";

export type BarSeries = {
  label: string;
  colour: string;
  /** of the last bar, when it is of now and not of a year */
  now?: string;
  /** of the tallest bar */
  highest?: string;
  values: (number | null)[];
};

/** the bars of each period side by side, with what they are worth when hovered */
export function Bars({
  label,
  periods,
  axis = periods,
  series,
  format,
  formatTick = format,
  average,
  written,
  className = "h-52 ml-14",
}: {
  label: string;
  periods: string[];
  /** what is written below the bars, when it is not the name of each period */
  axis?: string[];
  series: BarSeries[];
  format: (value: number) => string;
  formatTick?: (tick: number) => string;
  /** a dashed line across the bars */
  average?: number | null;
  /** writes each value over its bar */
  written?: (value: number) => string;
  /** with the height and the room for the values of the lines */
  className?: string;
}) {
  const [hovered, setHovered] = useState<number | null>(null);

  const values = series.flatMap(({ values }) => values).filter((value) => value !== null);
  const highest = Math.max(...values, 0);
  const ticks = ticksFor(Math.min(...values, 0), highest, highest / 4 || 0.01);
  const y = depthOn(ticks);
  const zero = y(0);
  const width = 100 / periods.length;

  return (
    <div className={`relative mb-6 text-caption tabular-nums ${className}`}>
      <Gridlines ticks={ticks}>{formatTick}</Gridlines>
      <ol
        aria-label={label}
        onPointerLeave={() => setHovered(null)}
        className="relative flex h-full text-micro font-normal"
      >
        {periods.map((period, index) => (
          <li
            key={period}
            data-dimmed={(hovered !== null && hovered !== index) || undefined}
            onPointerEnter={() => setHovered(index)}
            className="group/period relative min-w-0 flex-1"
          >
            <span className="sr-only">
              {period}:{" "}
              {series
                .map(({ label, values }) => `${label} ${show(values[index], format)}`)
                .join(", ")}
            </span>
            <div className="absolute inset-x-[12%] inset-y-0 flex gap-0.5">
              {series.map((one) => {
                const { label, values } = one;
                const value = values[index];
                if (value === null) return <span key={label} className="flex-1" />;
                const height = Math.abs(y(value) - zero);
                return (
                  <div key={label} className="relative flex-1">
                    <div
                      style={{
                        [value < 0 ? "top" : "bottom"]: `${value < 0 ? zero : 100 - zero}%`,
                        height: `${height}%`,
                        ...appearsAfter(index),
                      }}
                      className={`absolute inset-x-0 min-h-px rounded-3 transition-opacity group-data-dimmed/period:opacity-40 motion-safe:animate-rise motion-safe:[animation-delay:var(--delay)] ${colourOf(one, index)}`}
                    />
                    {written && value > 0 && (
                      <span
                        style={{ bottom: `${100 - y(value)}%` }}
                        className="absolute left-1/2 -translate-x-1/2 pb-0.5 whitespace-nowrap max-sm:hidden"
                      >
                        {written(value)}
                      </span>
                    )}
                  </div>
                );
              })}
            </div>
            <span className="absolute inset-x-0 top-full pt-2 text-center whitespace-nowrap text-secondary max-sm:group-even/period:hidden">
              {axis[index]}
            </span>
          </li>
        ))}
      </ol>
      {average != null && (
        <div
          style={{ top: `${y(average)}%` }}
          className="pointer-events-none absolute inset-x-0 border-t-2 border-dashed border-inverse/70"
        />
      )}
      {hovered !== null && hovered < periods.length && (
        <ChartTooltip
          title={periods[hovered]}
          start={hovered * width}
          end={(hovered + 1) * width}
        >
          {series.map((one) => (
            <TooltipRow key={one.label} colour={colourOf(one, hovered)} label={one.label}>
              {show(one.values[hovered], format)}
            </TooltipRow>
          ))}
          {average != null && <TooltipRow label="Média">{format(average)}</TooltipRow>}
        </ChartTooltip>
      )}
    </div>
  );
}

function colourOf({ colour, now, highest, values }: BarSeries, index: number) {
  if (now && index === values.length - 1) return now;
  const most = Math.max(...values.map((value) => value ?? -Infinity));
  return highest && values.indexOf(most) === index ? highest : colour;
}

function show(value: number | null, format: (value: number) => string) {
  return value === null ? "–" : format(value);
}

/** the shape of a history, without its values */
export function Sparkbars({ values, className }: { values: (number | null)[]; className: string }) {
  const known = values.filter((value) => value !== null);
  const [lowest, highest] = [Math.min(...known, 0), Math.max(...known, 0)];
  const span = highest - lowest || 1;
  const zero = (-lowest / span) * 100;

  return (
    <span aria-hidden className={`flex shrink-0 gap-0.5 ${className}`}>
      {values.map((value, index) => (
        <span key={index} className="relative flex-1">
          {value !== null && (
            <span
              style={{
                [value < 0 ? "top" : "bottom"]: `${value < 0 ? 100 - zero : zero}%`,
                height: `${(Math.abs(value) / span) * 100}%`,
              }}
              data-now={index === values.length - 1 || undefined}
              className="absolute inset-x-0 min-h-px rounded-[1px] bg-accent-45 data-now:bg-accent"
            />
          )}
        </span>
      ))}
    </span>
  );
}
