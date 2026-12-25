import { formatPoints } from "@/lib/format";
import type { Contribution } from "./api";

/** where the return came from, with the losses to the left of the line */
export function Contributions({ contributions }: { contributions: Contribution[] }) {
  const points = contributions.map(({ points }) => points);
  const gain = Math.max(0, ...points);
  const loss = Math.max(0, ...points.map((points) => -points));
  const share = (points: number) => (Math.abs(points) / (gain + loss || 1)) * 100;

  return (
    <section className="relative min-h-90 rounded-10 border border-default bg-card">
      <div className="absolute inset-0 flex flex-col gap-4 p-5 pr-2">
        <h2 className="text-section">Quem puxou o resultado</h2>
        <ul className="flex flex-col overflow-y-auto pr-3 tabular-nums">
          {contributions.map(({ asset, points }, index) => (
            <li
              key={asset.id}
              className="flex h-8 shrink-0 items-center gap-3 rounded-6 px-2 transition-colors hover:bg-raised"
            >
              <span className="w-32 shrink-0 truncate" data-tip={asset.name}>
                {asset.ticker ?? asset.name}
              </span>
              <span className="relative h-4 flex-1">
                <span
                  data-negative={points < 0 || undefined}
                  style={{
                    [points < 0 ? "right" : "left"]: `${share(points < 0 ? gain : loss)}%`,
                    width: `${share(points)}%`,
                    animationDelay: `${Math.min(index, 12) * 35}ms`,
                  }}
                  className="absolute inset-y-0 rounded-3 bg-accent data-negative:bg-hatched motion-safe:animate-grow"
                />
                <span
                  style={{ left: `${share(loss)}%` }}
                  className="absolute -inset-y-2 border-l border-strong"
                />
              </span>
              <span className="w-18 shrink-0 text-right font-semibold">{formatPoints(points)}</span>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
