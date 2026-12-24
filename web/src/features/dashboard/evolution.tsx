import { useState } from "react";
import { ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Money } from "@/components/money";
import { formatReais, formatRoundReais } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import { ticksFor } from "@/lib/ticks";
import type { Snapshot } from "./api";
import { periodsBy, quarterOf } from "./returns";

const QUARTERS = 12;

const colours = {
  cost: "bg-class-fixed-inflation",
  gain: "bg-accent",
  loss: "border border-dashed border-strong",
};

/** the value at the end of each quarter, split into what was paid for it and what it gained */
export function Evolution({ history }: { history: Snapshot[] }) {
  const [hovered, setHovered] = useState<number | null>(null);

  const quarters = periodsBy(history, quarterOf)
    .slice(-QUARTERS)
    .map(({ last }) => last);
  const ticks = ticksFor(0, Math.max(...quarters.map(({ value, cost }) => Math.max(value, cost))), 1);
  const top = ticks[ticks.length - 1];
  const width = 100 / quarters.length;

  return (
    <section className="flex flex-col gap-6 rounded-10 border border-default bg-card p-5">
      <header className="flex flex-wrap items-center justify-between gap-y-2">
        <h2 className="text-section">Evolução do patrimônio</h2>
        <ul className="flex gap-4 text-caption text-secondary">
          <LegendItem className={colours.cost}>aportado</LegendItem>
          <LegendItem className={colours.gain}>valorização</LegendItem>
          {quarters.some(({ value, cost }) => value < cost) && (
            <LegendItem className={colours.loss}>perda</LegendItem>
          )}
        </ul>
      </header>
      <div className="relative mb-6 ml-18 h-60">
        <Gridlines ticks={ticks}>
          {(tick) => <Money>{formatRoundReais(tick)}</Money>}
        </Gridlines>
        <ol
          onPointerLeave={() => setHovered(null)}
          className="relative flex h-full text-center text-micro font-normal"
        >
          {quarters.map(({ on, value, cost }, index) => (
            <li
              key={on}
              data-dimmed={(hovered !== null && hovered !== index) || undefined}
              onPointerEnter={() => setHovered(index)}
              className="group/quarter relative flex min-w-0 flex-1 flex-col justify-end px-0.75"
            >
              <span className="sr-only">
                {quarterName(on)}:{" "}
                <Money>{`${formatReais(value)}, ${formatReais(cost)} aportados`}</Money>
              </span>
              <div
                style={{ height: `${(Math.max(value, cost) / top) * 100}%`, ...appearsAfter(index) }}
                className="flex flex-col transition-opacity group-data-dimmed/quarter:opacity-40 motion-safe:animate-rise motion-safe:[animation-delay:var(--delay)]"
              >
                <div
                  style={{ flexGrow: Math.abs(value - cost) }}
                  className={`min-h-px basis-0 rounded-t-3 ${value >= cost ? colours.gain : colours.loss}`}
                />
                <div
                  style={{ flexGrow: Math.min(value, cost) }}
                  className={`basis-0 border-t-2 border-transparent bg-clip-padding ${colours.cost}`}
                />
              </div>
              <span className="absolute inset-x-0 top-full flex justify-center pt-2 whitespace-nowrap text-secondary">
                {quarterLabel(on, index === 0)}
              </span>
            </li>
          ))}
        </ol>
        {hovered !== null && (
          <QuarterTooltip
            snapshot={quarters[hovered]}
            start={hovered * width}
            end={(hovered + 1) * width}
          />
        )}
      </div>
    </section>
  );
}

function QuarterTooltip({
  snapshot: { on, value, cost },
  ...place
}: {
  snapshot: Snapshot;
  start: number;
  end: number;
}) {
  return (
    <ChartTooltip title={quarterName(on)} {...place}>
      <TooltipRow colour={colours.cost} label="Aportado">
        <Money>{formatReais(cost)}</Money>
      </TooltipRow>
      {value >= cost ? (
        <TooltipRow colour={colours.gain} label="Valorização">
          <Money>{formatReais(value - cost)}</Money>
        </TooltipRow>
      ) : (
        <TooltipRow colour={colours.loss} label="Perda">
          <Money>{formatReais(value - cost)}</Money>
        </TooltipRow>
      )}
      <div className="mt-1 border-t border-strong pt-1.5">
        <TooltipRow label="Total">
          <Money>{formatReais(value)}</Money>
        </TooltipRow>
      </div>
    </ChartTooltip>
  );
}

/** the year only shows where it changes */
function quarterLabel(date: string, withYear: boolean) {
  const quarter = quarterOf(date).slice(-1);
  return quarter === "1" || withYear ? `T${quarter} ${date.slice(2, 4)}` : `T${quarter}`;
}

function quarterName(date: string) {
  return `${quarterOf(date).slice(-1)}º trimestre de ${date.slice(0, 4)}`;
}

function LegendItem({ className, children }: { className: string; children: string }) {
  return (
    <li className="flex items-center gap-2">
      <span className={`size-3 rounded-3 ${className}`} />
      {children}
    </li>
  );
}
