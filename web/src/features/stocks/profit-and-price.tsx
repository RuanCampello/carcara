import { useState } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { formatReais, formatRoundReais } from "@/lib/format";
import { smoothLine } from "@/lib/smooth-line";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Stock } from "./api";
import { Card, Legend } from "./card";
import { reported } from "./indicators";
import { yearLabels } from "./results";

/** the profit of each year against what a share was worth at the end of it, each on its own axis */
export function ProfitAndPrice({ stock }: { stock: Stock }) {
  const [hovered, setHovered] = useState<number | null>(null);

  const { days } = stock;
  const periods = reported(stock).filter(({ ends_on }) => ends_on >= days[0].on);
  if (periods.length < 2) return null;

  const labels = yearLabels(periods);
  const profits = periods.map(({ profit }) => profit);
  const prices = periods.map(
    ({ year, ends_on }) =>
      (year === null ? days[days.length - 1] : days.findLast(({ on }) => on <= ends_on)!).price,
  );

  const highest = Math.max(...profits, 0);
  const lowest = Math.min(...profits, 0);
  const profitTicks = ticksFor(lowest, highest, (highest - lowest) / 5 || 1);
  const priceTicks = evenTicks(Math.max(...prices), profitTicks.length - 1);

  const x = (index: number) => ((index + 0.5) / periods.length) * 100;
  const series = [
    {
      label: "Lucro líquido",
      stroke: "stroke-accent",
      colour: "bg-accent",
      values: profits,
      y: depthOn(profitTicks),
      format: formatRoundReais,
    },
    {
      label: "Cotação",
      stroke: "stroke-series-cdi",
      colour: "bg-series-cdi",
      values: prices,
      y: depthOn(priceTicks),
      format: formatReais,
    },
  ];

  return (
    <Card title="Lucro e cotação">
      <div className="relative mr-16 mb-6 ml-16 h-56 text-caption text-secondary tabular-nums">
        <Gridlines ticks={profitTicks}>{formatRoundReais}</Gridlines>
        {priceTicks.map((tick) => (
          <span
            key={tick}
            style={{ top: `${depthOn(priceTicks)(tick)}%` }}
            className="absolute left-full -translate-y-1/2 pl-3 whitespace-nowrap"
          >
            {formatReais(tick)}
          </span>
        ))}
        <svg
          aria-hidden
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          className="absolute inset-0 size-full overflow-visible motion-safe:animate-draw"
        >
          {series.map(({ label, stroke, values, y }) => (
            <path
              key={label}
              d={smoothLine(values.map((value, index) => ({ x: x(index), y: y(value) })))}
              vectorEffect="non-scaling-stroke"
              className={`fill-none stroke-2 ${stroke}`}
            />
          ))}
        </svg>
        {series.map(({ label, colour, values, y }) =>
          values.map((value, index) => (
            <ChartDot key={`${label} ${index}`} left={x(index)} top={y(value)} colour={colour} />
          )),
        )}
        <ol
          aria-label="Lucro líquido e cotação de cada ano"
          onPointerLeave={() => setHovered(null)}
          className="absolute inset-0 flex"
        >
          {labels.map((label, index) => (
            <li
              key={label}
              onPointerEnter={() => setHovered(index)}
              className="group/year relative min-w-0 flex-1"
            >
              <span className="sr-only">
                {label}: lucro de {formatRoundReais(profits[index])}, cotação de{" "}
                {formatReais(prices[index])}
              </span>
              <span className="absolute inset-y-0 left-1/2 border-l border-strong opacity-0 group-hover/year:opacity-100" />
              <span
                aria-hidden
                className="absolute inset-x-0 top-full pt-2 text-center max-sm:group-even/year:hidden"
              >
                {label}
              </span>
            </li>
          ))}
        </ol>
        {hovered !== null && hovered < periods.length && (
          <ChartTooltip title={labels[hovered]} start={x(hovered)}>
            {series.map(({ label, colour, values, format }) => (
              <TooltipRow key={label} colour={colour} label={label}>
                {format(values[hovered])}
              </TooltipRow>
            ))}
          </ChartTooltip>
        )}
      </div>
      <Legend items={series} />
    </Card>
  );
}

/** from zero, as many steps as those of the other axis, so both share the same lines */
function evenTicks(highest: number, steps: number) {
  const rough = highest / steps;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].find((nice) => nice * power >= rough)! * power;
  return Array.from({ length: steps + 1 }, (_, index) => index * step);
}
