import { Money } from "@/components/money";
import { formatReais, monthNames } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import { nameOf, sumNet, type Payment } from "./income";

export function ByAsset({ payments }: { payments: Payment[] }) {
  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <h2 className="pb-4 text-section">Proventos por ativo</h2>
      <AssetBars payments={payments} limit={7} />
    </section>
  );
}

/** what each asset paid in the month being pointed at */
export function MonthByAsset({ month, payments }: { month: number; payments: Payment[] }) {
  return (
    <>
      <h2 className="text-section">Proventos de {monthNames[month].toLowerCase()}</h2>
      <p className="text-number tabular-nums">
        <Money>{formatReais(sumNet(payments))}</Money>
      </p>
      <AssetBars payments={payments} limit={6} />
    </>
  );
}

/** the assets that paid the most, with the ones past the limit added together */
function AssetBars({ payments, limit }: { payments: Payment[]; limit: number }) {
  const totals = new Map<string, number>();
  for (const payment of payments) {
    const name = nameOf(payment);
    totals.set(name, (totals.get(name) ?? 0) + payment.net);
  }
  const ranked = [...totals].sort(([, a], [, b]) => b - a);
  const others = ranked.slice(limit).reduce((sum, [, total]) => sum + total, 0);
  const rows = [
    ...ranked.slice(0, limit).map(([name, total]) => ({ name, total, colour: "bg-accent" })),
    ...(others > 0 ? [{ name: "Outros", total: others, colour: "bg-chart-neutral" }] : []),
  ];
  const largest = Math.max(...rows.map(({ total }) => total));

  return (
    <ul className="flex flex-col gap-2 tabular-nums">
      {rows.map(({ name, total, colour }, index) => (
        <li key={name} style={appearsAfter(index)} className="flex items-center gap-3">
          <span className="w-18 truncate">{name}</span>
          <span className="flex-1">
            <span
              style={{ width: `${(total / largest) * 100}%` }}
              className={`block h-5 rounded-3 ${colour} motion-safe:animate-grow motion-safe:[animation-delay:var(--delay)] motion-safe:transition-[width] motion-safe:duration-300`}
            />
          </span>
          <span className="w-25 text-right">
            <Money>{formatReais(total)}</Money>
          </span>
        </li>
      ))}
    </ul>
  );
}
