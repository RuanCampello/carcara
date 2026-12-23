import { useState } from "react";
import { Money } from "@/components/money";
import { MonthBars } from "@/components/month-bars";
import { YearPicker } from "@/components/year-picker";
import type { Trade } from "@/features/transactions/api";
import { localToday } from "@/features/transactions/fields";
import { tradeTotal } from "@/features/transactions/trade";
import { formatReais, formatThousands } from "@/lib/format";

/** new money put in each month: what was bought, minus what was sold and could pay for it */
export function ContributionsByMonth({ trades }: { trades: Trade[] }) {
  const [thisYear, thisMonth] = localToday().split("-").map(Number);
  const [year, setYear] = useState(thisYear);
  const byMonth = new Map<number, number>();
  for (const { side, traded_on, quantity, price, fees } of trades) {
    const [year, month] = traded_on.split("-").map(Number);
    const total = tradeTotal(side, quantity, price, fees);
    const key = year * 12 + month - 1;
    byMonth.set(key, (byMonth.get(key) ?? 0) + (side === "buy" ? total : -total));
  }
  const amounts = Array.from({ length: 12 }, (_, month) => byMonth.get(year * 12 + month) ?? 0);
  const total = amounts.reduce((sum, amount) => sum + amount, 0);
  const current = thisYear * 12 + thisMonth - 1;
  const first = Math.min(current, ...byMonth.keys());
  // from the first contribution on, so that the months before it do not lower the average
  const months = Math.min(current, year * 12 + 11) - Math.max(first, year * 12) + 1;
  const streak = streakUntil(current, byMonth);

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex items-start justify-between">
        <div>
          <h2 className="text-section">
            Seus aportes{" "}
            <span className="text-caption font-normal text-secondary">R$ mil</span>
          </h2>
          {year === thisYear && streak > 1 && (
            <p className="pt-0.5 text-caption text-secondary">{streak} meses seguidos aportando</p>
          )}
        </div>
        <YearPicker
          first={Math.floor(first / 12)}
          last={thisYear}
          value={year}
          onChange={setYear}
        />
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
            <Money>{formatReais(total / months)}</Money>
          </dd>
        </div>
      </dl>
      <MonthBars
        key={year}
        amounts={amounts}
        highlighted={year === thisYear ? thisMonth - 1 : null}
        format={formatThousands}
      />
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
