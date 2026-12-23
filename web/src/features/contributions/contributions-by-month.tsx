import { Money } from "@/components/money";
import { MonthBars } from "@/components/month-bars";
import type { Trade } from "@/features/transactions/api";
import { localToday } from "@/features/transactions/fields";
import { tradeTotal } from "@/features/transactions/trade";
import { formatReais, formatThousands } from "@/lib/format";

/** new money put in each month: what was bought, minus what was sold and could pay for it */
export function ContributionsByMonth({ trades }: { trades: Trade[] }) {
  const [year, month] = localToday().split("-").map(Number);
  const byMonth = new Map<number, number>();
  for (const { side, traded_on, quantity, price, fees } of trades) {
    const [year, month] = traded_on.split("-").map(Number);
    const total = tradeTotal(side, quantity, price, fees);
    const key = year * 12 + month - 1;
    byMonth.set(key, (byMonth.get(key) ?? 0) + (side === "buy" ? total : -total));
  }
  const amounts = Array.from({ length: 12 }, (_, month) => byMonth.get(year * 12 + month) ?? 0);
  const total = amounts.reduce((sum, amount) => sum + amount, 0);
  const streak = streakUntil(year * 12 + month - 1, byMonth);

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header>
        <h2 className="text-section">Seus aportes em {year}</h2>
        {streak > 1 && (
          <p className="pt-0.5 text-caption text-secondary">{streak} meses seguidos aportando</p>
        )}
      </header>
      <dl className="flex gap-6 tabular-nums">
        <div>
          <dt className="text-caption text-secondary">No ano</dt>
          <dd className="text-number">
            <Money>{formatReais(total)}</Money>
          </dd>
        </div>
        <div>
          <dt className="text-caption text-secondary">Média por mês</dt>
          <dd className="text-number">
            <Money>{formatReais(total / month)}</Money>
          </dd>
        </div>
      </dl>
      <MonthBars amounts={amounts} highlighted={month - 1} format={formatThousands} />
      <p className="text-caption text-secondary">Em milhares de reais</p>
    </section>
  );
}

/** a month still without a contribution does not break the streak until it is over */
function streakUntil(current: number, byMonth: Map<number, number>) {
  const contributed = (month: number) => (byMonth.get(month) ?? 0) > 0;
  const last = contributed(current) ? current : current - 1;
  let first = last;
  while (contributed(first)) first -= 1;
  return last - first;
}
