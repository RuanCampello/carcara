import { Money } from "@/components/money";
import { formatReais, formatThousands, formatWholeReais } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import type { Snapshot } from "./api";
import { periodsBy, quarterOf } from "./returns";

const QUARTERS = 12;

/** the value at the end of each quarter, split into what was paid for it and what it gained */
export function Evolution({ history }: { history: Snapshot[] }) {
  const quarters = periodsBy(history, quarterOf)
    .slice(-QUARTERS)
    .map(({ last }) => last);
  const highest = Math.max(...quarters.map(({ value, cost }) => Math.max(value, cost)));
  const height = (amount: number) => `${highest > 0 ? (amount / highest) * 88 : 0}%`;

  // decimals only fit, and only matter, while the numbers are small
  const format = highest < 100_000 ? formatThousands : (value: number) => formatWholeReais(value / 1000);

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Evolução do patrimônio</h2>
        <ul className="flex gap-4 text-caption text-secondary">
          <LegendItem className="bg-class-fixed-inflation">aportado</LegendItem>
          <LegendItem className="bg-accent">valorização</LegendItem>
          {quarters.some(({ value, cost }) => value < cost) && (
            <LegendItem className="border border-dashed border-strong">perda</LegendItem>
          )}
        </ul>
      </header>
      <ol className="flex h-60 gap-1.5 text-center text-micro font-normal tabular-nums">
        {quarters.map(({ on, value, cost }, index) => (
          <li
            key={on}
            title={quarterLabel(on, true)}
            style={appearsAfter(index)}
            className="flex min-w-0 flex-1 flex-col motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]"
          >
            <span className="sr-only">
              <Money>{`${formatReais(cost)} aportados`}</Money>
            </span>
            <div className="flex min-h-0 flex-1 flex-col justify-end gap-0.5">
              <span className="pb-0.5 text-secondary">
                <Money mask="••">{format(value)}</Money>
              </span>
              {value >= cost ? (
                <div style={{ height: height(value - cost) }} className="rounded-t-3 bg-accent" />
              ) : (
                <div
                  style={{ height: height(cost - value) }}
                  className="rounded-t-3 border border-dashed border-strong"
                />
              )}
              <div
                style={{ height: height(Math.min(value, cost)) }}
                className="bg-class-fixed-inflation"
              />
            </div>
            <span className="flex justify-center pt-1.5 whitespace-nowrap text-secondary">{quarterLabel(on, index === 0)}</span>
          </li>
        ))}
      </ol>
      <p className="text-caption text-secondary">Em milhares de reais, no fim de cada trimestre</p>
    </section>
  );
}

/** the year only shows where it changes */
function quarterLabel(date: string, withYear: boolean) {
  const quarter = quarterOf(date).slice(-1);
  return quarter === "1" || withYear ? `T${quarter} ${date.slice(2, 4)}` : `T${quarter}`;
}

function LegendItem({ className, children }: { className: string; children: string }) {
  return (
    <li className="flex items-center gap-2">
      <span className={`size-3 rounded-3 ${className}`} />
      {children}
    </li>
  );
}
