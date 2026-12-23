import type { Portfolio } from "@/features/positions/portfolio";
import { formatShare, formatWholeShare } from "@/lib/format";
import type { Line } from "./purchases";
import { WeightBar } from "./weight-bar";

/** the share of each class once the purchases are made, next to its target */
export function ClassesAfter({ portfolio, lines }: { portfolio: Portfolio; lines: Line[] }) {
  const whole = portfolio.value + lines.reduce((sum, { total }) => sum + total, 0);
  const classes = portfolio.categories
    .flatMap((category) => category.subclasses)
    .map(({ class: assetClass, label, value, ideal }) => {
      const added = lines
        .filter(({ subclass }) => subclass.class === assetClass)
        .reduce((sum, { total }) => sum + total, 0);
      return { label, today: value / whole, added: added / whole, ideal: ideal ?? 0 };
    });
  const scale = 1.1 * Math.max(...classes.map(({ today, added, ideal }) => Math.max(today + added, ideal)));

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <h2 className="text-section">Como ficam as classes</h2>
      <ul className="flex flex-col gap-3 tabular-nums">
        {classes.map(({ label, ...shares }) => (
          <li key={label} className="flex flex-col gap-2 pb-1">
            <p className="flex gap-2">
              <span className="flex-1">{label}</span>
              <span className="font-semibold">{formatShare(shares.today + shares.added)}</span>
              <span className="text-secondary">alvo {formatWholeShare(shares.ideal)}</span>
            </p>
            <WeightBar {...shares} scale={scale} />
          </li>
        ))}
      </ul>
    </section>
  );
}
