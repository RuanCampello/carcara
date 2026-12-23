import { Money } from "@/components/money";
import { formatReais, months } from "@/lib/format";

/** the income of a year adding up month by month, dashed where it is still to be paid */
export function Accumulated({
  amounts,
  year,
  currentMonth,
}: {
  amounts: number[];
  year: number;
  /** how many months are over or running, 12 for a past year */
  currentMonth: number;
}) {
  let sum = 0;
  const totals = [0, ...amounts.map((amount) => (sum += amount))];
  const point = (index: number) => `${(index / 12) * 100},${100 - (sum > 0 ? (totals[index] / sum) * 100 : 0)}`;
  const line = (from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, index) => point(from + index)).join(" ");

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Proventos acumulados</h2>
        <p className="text-caption text-secondary">{year}</p>
      </header>
      <p className="text-number tabular-nums">
        <Money>{formatReais(sum)}</Money>
      </p>
      <div className="flex min-h-52 flex-1 flex-col">
        <div className="relative flex-1">
          <svg
            aria-hidden
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="absolute inset-0 size-full overflow-visible border-b border-strong motion-safe:animate-unfold"
          >
            <polygon points={`0,100 ${line(0, 12)} 100,100`} className="fill-accent-20" />
            <polyline
              points={line(0, currentMonth)}
              vectorEffect="non-scaling-stroke"
              className="fill-none stroke-accent stroke-3 [stroke-linejoin:round]"
            />
            {currentMonth < 12 && (
              <polyline
                points={line(currentMonth, 12)}
                vectorEffect="non-scaling-stroke"
                className="fill-none stroke-accent stroke-2 [stroke-dasharray:5_5]"
              />
            )}
          </svg>
        </div>
        <p className="flex justify-between pt-1.5 text-micro font-normal text-secondary">
          {[0, 5, 11].map((month) => (
            <span key={month}>{months[month]}</span>
          ))}
        </p>
      </div>
    </section>
  );
}
