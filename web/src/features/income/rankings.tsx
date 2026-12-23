import { Money } from "@/components/money";
import { formatReais, formatWholeShare } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import type { IncomeKind } from "./api";
import { nameOf, sumNet, type Payment } from "./income";

const PAYERS = 7;

export function TopPayers({ payments, year }: { payments: Payment[]; year: number }) {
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
      <h2 className="text-section">Quem mais pagou</h2>
      <p className="pt-0.5 pb-4 text-caption text-secondary">Proventos de {year}</p>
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

const kinds: Record<IncomeKind, string> = {
  jcp: "JCP",
  dividend: "Dividendos",
  fii_income: "Rendimentos de FII",
};

const colours = ["bg-accent", "bg-accent-70", "bg-accent-45"];

export function ByKind({ payments }: { payments: Payment[] }) {
  const total = sumNet(payments);
  const rows = (Object.keys(kinds) as IncomeKind[])
    .map((kind) => ({ kind, net: sumNet(payments.filter((payment) => payment.kind === kind)) }))
    .filter(({ net }) => net > 0)
    .sort((a, b) => b.net - a.net)
    .map((row, rank) => ({ ...row, colour: colours[rank] }));

  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <h2 className="text-section">Por tipo</h2>
      <p className="pt-0.5 pb-4 text-caption text-secondary">JCP já com o imposto retido descontado</p>
      <div className="flex h-11 gap-0.75">
        {rows.map(({ kind, net, colour }) => (
          <div
            key={kind}
            style={{ flexGrow: net }}
            className={`basis-0 rounded-3 ${colour} motion-safe:animate-unfold`}
          />
        ))}
      </div>
      <ul className="pt-4 tabular-nums">
        {rows.map(({ kind, net, colour }) => (
          <li key={kind} className="flex h-11.5 items-center gap-3 border-t border-default">
            <span className={`size-3 rounded-3 ${colour}`} />
            <span className="flex-1">{kinds[kind]}</span>
            <span className="text-secondary">{formatWholeShare(net / total)}</span>
            <span className="w-25 text-right font-semibold">
              <Money>{formatReais(net)}</Money>
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
