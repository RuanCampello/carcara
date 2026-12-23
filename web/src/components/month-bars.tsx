import { Money } from "@/components/money";
import { months } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";

/** a bar for each month of a year, the highlighted one in the bright colour */
export function MonthBars({
  amounts,
  highlighted,
  format,
}: {
  amounts: number[];
  highlighted: number | null;
  format: (amount: number) => string;
}) {
  const largest = Math.max(...amounts);

  return (
    <ol className="flex min-h-52 flex-1 gap-1 text-center text-micro font-normal tabular-nums">
      {amounts.map((amount, month) => (
        <li key={month} className="flex min-w-0 flex-1 flex-col">
          <div className="flex min-h-0 flex-1 flex-col justify-end gap-1">
            {amount !== 0 && <Money mask="••">{format(amount)}</Money>}
            <div
              data-highlighted={month === highlighted || undefined}
              style={{
                height: `${largest > 0 ? (Math.max(amount, 0) / largest) * 85 : 0}%`,
                ...appearsAfter(month),
              }}
              className="min-h-px rounded-3 bg-accent-45 data-highlighted:bg-accent motion-safe:animate-rise motion-safe:[animation-delay:var(--delay)] motion-safe:transition-[height] motion-safe:duration-500"
            />
          </div>
          <span className="pt-1.5 text-secondary">{months[month]}</span>
        </li>
      ))}
    </ol>
  );
}
