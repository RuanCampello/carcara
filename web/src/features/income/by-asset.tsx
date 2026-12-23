import { Money } from "@/components/money";
import { formatReais } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import { nameOf, type Payment } from "./income";

const PAYERS = 7;

export function ByAsset({ payments }: { payments: Payment[] }) {
  const totals = new Map<string, number>();
  for (const payment of payments) {
    const name = nameOf(payment);
    totals.set(name, (totals.get(name) ?? 0) + payment.net);
  }
  const ranked = [...totals].sort(([, a], [, b]) => b - a);
  const others = ranked.slice(PAYERS).reduce((sum, [, total]) => sum + total, 0);
  const rows = [
    ...ranked.slice(0, PAYERS).map(([name, total]) => ({ name, total, colour: "bg-accent" })),
    ...(others > 0 ? [{ name: "Outros", total: others, colour: "bg-chart-neutral" }] : []),
  ];
  const largest = Math.max(...rows.map(({ total }) => total));

  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <h2 className="pb-4 text-section">Proventos por ativo</h2>
      <ul className="flex flex-col gap-2 tabular-nums">
        {rows.map(({ name, total, colour }, index) => (
          <li key={name} style={appearsAfter(index)} className="flex items-center gap-3">
            <span className="w-18 truncate">{name}</span>
            <span className="flex-1">
              <span
                style={{ width: `${(total / largest) * 100}%` }}
                className={`block h-5 rounded-3 ${colour} motion-safe:animate-grow motion-safe:[animation-delay:var(--delay)]`}
              />
            </span>
            <span className="w-25 text-right">
              <Money>{formatReais(total)}</Money>
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
