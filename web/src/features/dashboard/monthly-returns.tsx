import { useState } from "react";
import { ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { formatChange, formatWholeShare, monthNames } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Snapshot } from "./api";
import { monthOf, periodsBy, type Period } from "./returns";

const MONTHS = 36;

export function MonthlyReturns({ history }: { history: Snapshot[] }) {
  const [hovered, setHovered] = useState<number | null>(null);

  const shown = periodsBy(history, monthOf).slice(-MONTHS);
  const changes = shown.map(({ change }) => change);
  const ticks = ticksFor(Math.min(...changes, 0), Math.max(...changes, 0), 0.01);
  const zero = depthOn(ticks)(0);
  const span = ticks[ticks.length - 1] - ticks[0];
  const width = 100 / shown.length;

  return (
    <section className="flex flex-col gap-6 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Retorno mês a mês</h2>
        <p className="text-caption text-secondary">
          {changes.filter((change) => change > 0).length} de {shown.length} meses positivos
        </p>
      </header>
      <div className="relative mb-6 ml-11 h-60">
        <Gridlines ticks={ticks}>{formatWholeShare}</Gridlines>
        <ol
          onPointerLeave={() => setHovered(null)}
          className="relative flex h-full text-micro font-normal"
        >
          {shown.map(({ last, change }, index) => (
            <li
              key={last.on}
              data-dimmed={(hovered !== null && hovered !== index) || undefined}
              onPointerEnter={() => setHovered(index)}
              className="group/month relative min-w-0 flex-1"
            >
              <span className="sr-only">
                {monthName(last.on)}: {formatChange(change)}
              </span>
              <div
                data-negative={change < 0 || undefined}
                style={{
                  [change < 0 ? "top" : "bottom"]: `${change < 0 ? zero : 100 - zero}%`,
                  height: `${(Math.abs(change) / span) * 100}%`,
                  ...appearsAfter(index / 3),
                }}
                className="absolute inset-x-[10%] min-h-px rounded-3 transition-opacity group-data-dimmed/month:opacity-40 data-negative:bg-hatched not-data-negative:bg-accent motion-safe:animate-rise motion-safe:[animation-delay:var(--delay)]"
              />
              {startsYear(shown, index) && (
                <span className="absolute top-full pt-2 text-secondary">{last.on.slice(0, 4)}</span>
              )}
            </li>
          ))}
        </ol>
        {hovered !== null && (
          <ChartTooltip
            title={monthName(shown[hovered].last.on)}
            start={hovered * width}
            end={(hovered + 1) * width}
          >
            <TooltipRow
              colour={shown[hovered].change < 0 ? "bg-hatched" : "bg-accent"}
              label="Carteira"
            >
              {formatChange(shown[hovered].change)}
            </TooltipRow>
            <TooltipRow colour="bg-series-cdi" label="CDI">
              {formatChange(shown[hovered].cdi)}
            </TooltipRow>
          </ChartTooltip>
        )}
      </div>
    </section>
  );
}

function startsYear(shown: Period[], index: number) {
  return index === 0 || shown[index].last.on.slice(0, 4) !== shown[index - 1].last.on.slice(0, 4);
}

function monthName(date: string) {
  return `${monthNames[Number(date.slice(5, 7)) - 1]} de ${date.slice(0, 4)}`;
}
