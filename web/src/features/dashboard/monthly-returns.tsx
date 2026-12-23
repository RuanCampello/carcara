import { formatChange, months } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import type { Snapshot } from "./api";
import { monthOf, periodsBy, type Period } from "./returns";

const MONTHS = 36;

export function MonthlyReturns({ history }: { history: Snapshot[] }) {
  const shown = periodsBy(history, monthOf).slice(-MONTHS);
  const changes = shown.map(({ change }) => change);
  const best = Math.max(...changes, 0);
  const worst = Math.min(...changes, 0);
  const span = best - worst || 1;
  const labelled = [changes.indexOf(best), changes.indexOf(worst)];

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Retorno mês a mês</h2>
        <p className="text-caption text-secondary">
          {changes.filter((change) => change > 0).length} de {shown.length} meses positivos
        </p>
      </header>
      <ol className="flex h-60 gap-0.75 py-4 text-micro font-normal tabular-nums">
        {shown.map(({ last, change }, index) => (
          <li
            key={last.on}
            title={`${monthLabel(last.on)}: ${formatChange(change)}`}
            style={appearsAfter(index / 3)}
            className="group/month relative min-w-0 flex-1 motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]"
          >
            <div
              style={{ top: `${(best / span) * 100}%` }}
              className="absolute -inset-x-0.5 border-t border-strong"
            />
            <div
              data-negative={change < 0 || undefined}
              style={{
                top: `${((best - Math.max(change, 0)) / span) * 100}%`,
                height: `${(Math.abs(change) / span) * 100}%`,
              }}
              className="absolute inset-x-0 min-h-px rounded-3 bg-accent transition-opacity group-hover/month:opacity-70 data-negative:bg-chart-neutral"
            />
            {labelled.includes(index) && change !== 0 && (
              <Extreme change={change} place={(best - change) / span} nearEnd={index > shown.length / 2} />
            )}
            {startsYear(shown, index) && (
              <span className="absolute top-full pt-2 text-secondary">{last.on.slice(0, 4)}</span>
            )}
          </li>
        ))}
      </ol>
    </section>
  );
}

function Extreme({ change, place, nearEnd }: { change: number; place: number; nearEnd: boolean }) {
  return (
    <span
      data-near-end={nearEnd || undefined}
      style={{ top: `${place * 100}%` }}
      className="absolute left-full z-10 -translate-y-1/2 px-1.5 font-semibold data-near-end:right-full data-near-end:left-auto"
    >
      {formatChange(change)}
    </span>
  );
}

function startsYear(shown: Period[], index: number) {
  return index === 0 || shown[index].last.on.slice(0, 4) !== shown[index - 1].last.on.slice(0, 4);
}

function monthLabel(date: string) {
  return `${months[Number(date.slice(5, 7)) - 1]} ${date.slice(0, 4)}`;
}
