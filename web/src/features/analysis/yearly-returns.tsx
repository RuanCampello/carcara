import type { Snapshot } from "@/features/dashboard/api";
import { changeOf, periodsBy, startOf, yearlyGrowth } from "@/features/dashboard/returns";
import { formatChange } from "@/lib/format";

type Row = { label: string; change: number };

/** the time weighted return per year, over the last years and in each of them */
export function YearlyReturns({ history }: { history: Snapshot[] }) {
  const latest = history[history.length - 1];
  const lastYears = (years: number) => {
    const start = startOf(history, years * 12);
    return start === -1 ? null : (1 + changeOf(history[start].growth, latest.growth)) ** (1 / years) - 1;
  };
  const spans = [
    { label: "Desde o início", change: yearlyGrowth(history) },
    { label: "Últimos 2 anos", change: lastYears(2) },
    { label: "Último ano", change: lastYears(1) },
  ].filter((row): row is Row => row.change !== null);
  const years = periodsBy(history, (date) => date.slice(0, 4))
    .map(({ last, change }) => ({ label: last.on.slice(0, 4), change }))
    .toReversed();
  const largest = Math.max(...[...spans, ...years].map(({ change }) => Math.abs(change)));

  return (
    <section className="relative rounded-10 border border-default bg-card">
      <div className="flex flex-col gap-4 p-5 xl:absolute xl:inset-0 xl:overflow-y-auto">
        <h2 className="text-section">Retorno ao ano</h2>
        <Bars rows={spans} largest={largest} />
        <h3 className="font-semibold">Em cada ano</h3>
        <Bars rows={years} largest={largest} />
      </div>
    </section>
  );
}

function Bars({ rows, largest }: { rows: Row[]; largest: number }) {
  return (
    <dl className="flex flex-col gap-3 tabular-nums">
      {rows.map(({ label, change }, index) => (
        <div key={label} className="flex flex-wrap justify-between gap-y-1.5">
          <dt className="text-secondary">{label}</dt>
          <dd className="font-semibold">{formatChange(change)}</dd>
          <div className="h-2 w-full">
            <div
              data-negative={change < 0 || undefined}
              style={{
                width: `${(Math.abs(change) / largest) * 100}%`,
                animationDelay: `${index * 50}ms`,
              }}
              className="h-full rounded-3 bg-accent data-negative:bg-hatched motion-safe:animate-grow"
            />
          </div>
        </div>
      ))}
    </dl>
  );
}
