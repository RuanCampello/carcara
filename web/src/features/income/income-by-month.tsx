import { useState, type ReactNode } from "react";
import { Money } from "@/components/money";
import { localToday } from "@/lib/day";
import { formatReais, formatWholeReais, monthNames, months } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import type { IncomeKind } from "./api";
import { byMonth, paidIn, sumNet, type Payment } from "./income";

const kindNames: Record<IncomeKind, string> = {
  jcp: "JCP",
  dividend: "Dividendos",
  fii_income: "Rendimentos",
  capital_return: "Restituições",
  interest: "Juros",
  installment: "Parcelas",
  lending: "Aluguéis",
};

/** from the kind that paid the most to the least */
const colours = [
  "bg-accent",
  "bg-accent-70",
  "bg-accent-45",
  "bg-accent-20",
  "bg-raised",
  "bg-raised",
  "bg-raised",
];

/** each month split by kind, with the amounts of the month or kind being pointed at */
export function IncomeByMonth({
  payments,
  year,
  chosen,
  onChoose,
  onPoint,
  children,
}: {
  payments: Payment[];
  year: number;
  chosen?: number;
  onChoose?: (month: number) => void;
  onPoint?: (month: number | null) => void;
  /** what goes beside the title */
  children?: ReactNode;
}) {
  const [month, setMonth] = useState<number | null>(null);
  const [kind, setKind] = useState<IncomeKind | null>(null);

  const point = (month: number | null) => {
    setMonth(month);
    onPoint?.(month);
  };

  const kinds = (Object.keys(kindNames) as IncomeKind[])
    .map((kind) => {
      const ofKind = payments.filter((payment) => payment.kind === kind);
      const total = sumNet(paidIn(ofKind, String(year)));
      return { kind, total, amounts: byMonth(ofKind, year) };
    })
    .filter(({ total }) => total > 0)
    .sort((a, b) => b.total - a.total)
    .map((row, rank) => ({ ...row, colour: colours[rank] }));
  const totals = byMonth(payments, year);
  const total = totals.reduce((sum, amount) => sum + amount, 0);
  const largest = Math.max(...totals);
  const average = averageOf(totals, year);
  const height = (amount: number) => `${(amount / largest) * 88}%`;

  return (
    <section className="@container flex flex-col gap-5 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Proventos por mês</h2>
        {children}
      </header>
      {total === 0 ? (
        <p className="flex min-h-65 flex-1 items-center justify-center text-secondary">
          Nenhum provento encontrado.
        </p>
      ) : (
        <div className="flex flex-1 flex-col gap-5 @3xl:flex-row">
          <div className="flex flex-col rounded-6 bg-app p-4 tabular-nums @3xl:w-60">
            <p className="flex items-baseline justify-between gap-3 pb-3 @3xl:flex-col @3xl:gap-0">
              <span className="text-caption text-secondary">
                {month === null ? year : monthNames[month]}
              </span>
              <span className="text-number">
                <Money>{formatReais(month === null ? total : totals[month])}</Money>
              </span>
            </p>
            <ul
              onPointerLeave={() => setKind(null)}
              className="grid grid-cols-2 gap-x-6 @3xl:grid-cols-1"
            >
              {kinds.map((row) => (
                <li
                  key={row.kind}
                  data-dimmed={(kind !== null && kind !== row.kind) || undefined}
                  onPointerEnter={() => setKind(row.kind)}
                  className="flex h-8 items-center gap-2.5 border-t border-default transition-opacity data-dimmed:opacity-40"
                >
                  <span className={`size-3 rounded-3 ${row.colour}`} />
                  <span className="flex-1 text-secondary">{kindNames[row.kind]}</span>
                  <Money>{formatReais(month === null ? row.total : row.amounts[month])}</Money>
                </li>
              ))}
              {average !== null && (
                <li
                  onPointerEnter={() => setKind(null)}
                  className="flex h-8 items-center gap-2.5 border-t border-default"
                >
                  <span className="w-3 border-t-2 border-primary" />
                  <span className="flex-1 text-secondary">Média mensal</span>
                  <Money>{formatReais(average)}</Money>
                </li>
              )}
            </ul>
          </div>
          <ol
            key={year}
            onPointerLeave={() => point(null)}
            className="relative flex min-h-56 flex-1 pr-11 text-center text-micro font-normal tabular-nums"
          >
            {average !== null && (
              <li aria-hidden className="pointer-events-none absolute inset-x-0 top-0 bottom-[21px]">
                <div
                  style={{ bottom: height(average) }}
                  className="absolute inset-x-0 z-10 flex translate-y-1/2 items-center motion-safe:animate-unfold"
                >
                  <span className="h-0 flex-1 border-t-2 border-primary outline outline-(--bg-card)" />
                  <span className="min-w-10 rounded-3 bg-inverse px-1.5 py-0.5 font-bold text-on-accent">
                    <Money mask="••">{formatWholeReais(average)}</Money>
                  </span>
                </div>
              </li>
            )}
            {totals.map((amount, index) => (
              <li key={index} className="relative min-w-0 flex-1">
                <button
                  type="button"
                  aria-label={`${monthNames[index]}: ${formatReais(amount)}`}
                  aria-current={index === chosen || undefined}
                  data-dimmed={(month !== null && month !== index) || undefined}
                  onPointerEnter={() => point(index)}
                  onFocus={() => point(index)}
                  onBlur={() => point(null)}
                  onClick={() => onChoose?.(index)}
                  data-clickable={onChoose !== undefined || undefined}
                  className="group/month flex size-full flex-col px-0.5 data-clickable:cursor-pointer"
                >
                  <span className="flex min-h-0 w-full flex-1 flex-col justify-end gap-1 border-b border-strong">
                    {amount > 0 && (
                      <span className="relative z-20 self-center rounded-3 bg-card px-1 transition-colors group-data-dimmed/month:text-secondary">
                        <Money mask="••">{formatWholeReais(amount)}</Money>
                      </span>
                    )}
                    <span
                      style={{ height: height(amount), ...appearsAfter(index) }}
                      className="flex flex-col-reverse transition-opacity group-data-dimmed/month:opacity-40 motion-safe:animate-rise motion-safe:[animation-delay:var(--delay)]"
                    >
                      {kinds
                        .filter(({ amounts }) => amounts[index] > 0)
                        .map((row) => (
                          // a border keeps the same width on every screen scale, unlike a gap
                          <span
                            key={row.kind}
                            data-dimmed={(kind !== null && kind !== row.kind) || undefined}
                            style={{ flexGrow: row.amounts[index] }}
                            className="flex min-h-1 basis-0 border-transparent transition-opacity not-first:border-b-2 data-dimmed:opacity-20"
                          >
                            <span className={`flex-1 rounded-3 ${row.colour}`} />
                          </span>
                        ))}
                    </span>
                  </span>
                  <span className="pt-1.5 text-secondary group-hover/month:text-primary group-aria-[current=true]/month:font-bold group-aria-[current=true]/month:text-primary">
                    {months[index]}
                  </span>
                </button>
              </li>
            ))}
          </ol>
        </div>
      )}
    </section>
  );
}

/** over the months until now, or null for a year that has not started */
function averageOf(totals: number[], year: number) {
  const [thisYear, thisMonth] = localToday().split("-").map(Number);
  if (year > thisYear) return null;
  const over = totals.slice(0, year === thisYear ? thisMonth : 12);
  return over.reduce((sum, amount) => sum + amount, 0) / over.length;
}
