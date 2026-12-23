import { useState, type PointerEvent } from "react";
import { Choices } from "@/components/fields";
import { formatChange, formatDate, formatWholeShare, months } from "@/lib/format";
import type { Snapshot } from "./api";

const periods = { "1": "1M", "3": "3M", "6": "6M", "12": "1A", "24": "2A", all: "Tudo" };

type Span = keyof typeof periods;

type Point = { on: string; portfolio: number; cdi: number };

/** what the portfolio returned next to the CDI, both starting from zero */
export function Performance({ history }: { history: Snapshot[] }) {
  const [span, setSpan] = useState<Span>("all");
  const [hovered, setHovered] = useState<number | null>(null);

  const points = rebase(history, span);
  const values = points.flatMap(({ portfolio, cdi }) => [portfolio, cdi]);
  const ticks = ticksFor(Math.min(0, ...values), Math.max(0, ...values));
  const [bottom, top] = [ticks[0], ticks[ticks.length - 1]];
  const x = (index: number) => (index / Math.max(points.length - 1, 1)) * 100;
  const y = (value: number) => 100 - ((value - bottom) / (top - bottom)) * 100;
  const line = (key: "portfolio" | "cdi") =>
    points.map((point, index) => `${x(index)},${y(point[key])}`).join(" ");
  const shown = points[hovered ?? points.length - 1] ?? points[points.length - 1];

  const follow = ({ currentTarget, clientX }: PointerEvent<HTMLElement>) => {
    const { left, width } = currentTarget.getBoundingClientRect();
    const place = Math.min(Math.max((clientX - left) / width, 0), 1);
    setHovered(Math.round(place * (points.length - 1)));
  };

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Rentabilidade</h2>
        <Choices
          legend="Período"
          options={periods}
          value={span}
          onChange={(span) => {
            setSpan(span);
            setHovered(null);
          }}
        />
      </header>
      <div className="flex min-h-85 flex-1 gap-3 pb-6 text-caption text-secondary tabular-nums">
        <div className="relative w-10 shrink-0">
          {ticks.map((tick) => (
            <span key={tick} style={{ top: `${y(tick)}%` }} className="absolute -translate-y-1/2">
              {formatWholeShare(tick)}
            </span>
          ))}
        </div>
        <div
          className="relative flex-1 cursor-crosshair"
          onPointerMove={follow}
          onPointerLeave={() => setHovered(null)}
        >
          {ticks.map((tick) => (
            <div
              key={tick}
              style={{ top: `${y(tick)}%` }}
              data-zero={tick === 0 || undefined}
              className="absolute inset-x-0 border-t border-default data-zero:border-strong"
            />
          ))}
          <svg
            key={span}
            role="img"
            aria-label={`Carteira ${formatChange(points[points.length - 1].portfolio)}, CDI ${formatChange(points[points.length - 1].cdi)}`}
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="absolute inset-0 size-full overflow-visible motion-safe:animate-unfold"
          >
            <polygon
              points={`0,${y(0)} ${line("portfolio")} 100,${y(0)}`}
              className="fill-accent-20 opacity-80"
            />
            <polyline
              points={line("cdi")}
              vectorEffect="non-scaling-stroke"
              className="fill-none stroke-series-cdi stroke-2"
            />
            <polyline
              points={line("portfolio")}
              vectorEffect="non-scaling-stroke"
              className="fill-none stroke-accent stroke-3 [stroke-linejoin:round]"
            />
          </svg>
          {hovered !== null && (
            <div
              style={{ left: `${x(hovered)}%` }}
              className="pointer-events-none absolute inset-y-0 border-l border-strong"
            />
          )}
          {[0, 0.25, 0.5, 0.75, 1].map((place) => (
            <span
              key={place}
              style={{ left: `${place * 100}%`, translate: `${place * -100}%` }}
              className="absolute top-full pt-2 whitespace-nowrap"
            >
              {dateLabel(points[Math.round(place * (points.length - 1))].on, span)}
            </span>
          ))}
        </div>
        <dl className="flex w-24 shrink-0 flex-col justify-center gap-6">
          <div className="border-l border-accent pl-2">
            <dt>Carteira</dt>
            <dd className="text-body font-bold text-primary">{formatChange(shown.portfolio)}</dd>
          </div>
          <div className="border-l border-series-cdi pl-2">
            <dt>CDI</dt>
            <dd className="text-body font-bold text-primary">{formatChange(shown.cdi)}</dd>
          </div>
          <div className="pl-2">
            <dt className="sr-only">Até</dt>
            <dd>{formatDate(shown.on)}</dd>
          </div>
        </dl>
      </div>
    </section>
  );
}

/** starts at the last day before the span, whose close is what the span grew from */
function rebase(history: Snapshot[], span: Span): Point[] {
  let first = 0;
  if (span !== "all") {
    const start = monthsBefore(history[history.length - 1].on, Number(span));
    first = Math.max(history.findLastIndex(({ on }) => on <= start), 0);
  }
  const base = first === 0 ? { growth: 1, cdi: 1 } : history[first];
  return history.slice(first).map(({ on, growth, cdi }) => ({
    on,
    portfolio: growth / base.growth - 1,
    cdi: cdi / base.cdi - 1,
  }));
}

function monthsBefore(date: string, count: number) {
  const [year, month, day] = date.split("-").map(Number);
  const lastDay = new Date(Date.UTC(year, month - count, 0)).getUTCDate();
  return new Date(Date.UTC(year, month - 1 - count, Math.min(day, lastDay)))
    .toISOString()
    .slice(0, 10);
}

/** round steps that cover everything, the first at or below the lowest and the last above the highest */
function ticksFor(lowest: number, highest: number) {
  const rough = Math.max(highest - lowest, 0.01) / 4;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = Math.max([1, 2, 5, 10].find((nice) => nice * power >= rough)! * power, 0.01);
  const first = Math.floor(lowest / step + 1e-9);
  const last = Math.max(Math.ceil(highest / step - 1e-9), first + 1);
  return Array.from({ length: last - first + 1 }, (_, index) => (first + index) * step);
}

function dateLabel(date: string, span: Span) {
  const [year, month, day] = date.split("-");
  const name = months[Number(month) - 1];
  return span === "1" || span === "3" ? `${Number(day)} ${name}` : `${name} ${year.slice(2)}`;
}
