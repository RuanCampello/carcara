import { useState } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Choices } from "@/components/fields";
import { formatExactChange, formatDate, formatWholeShare } from "@/lib/format";
import { nearestPoint } from "@/lib/pointer";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Benchmark, Snapshot } from "./api";
import { changeOf } from "./returns";
import { sliceSpan, spanLabel, spans, type Span } from "./span";

type Series = "growth" | Benchmark;

type Point = { on: string; cdiPublished: boolean } & Record<Series, number>;

const lines: Record<Series, { label: string; stroke: string; fill: string; border: string }> = {
  growth: {
    label: "Carteira",
    stroke: "stroke-accent",
    fill: "bg-accent",
    border: "border-accent",
  },
  cdi: {
    label: "CDI",
    stroke: "stroke-series-cdi",
    fill: "bg-series-cdi",
    border: "border-series-cdi",
  },
  ibovespa: {
    label: "Ibovespa",
    stroke: "stroke-series-ibov",
    fill: "bg-series-ibov",
    border: "border-series-ibov",
  },
  idiv: {
    label: "IDIV",
    stroke: "stroke-series-idiv",
    fill: "bg-series-idiv",
    border: "border-series-idiv",
  },
  ifix: {
    label: "IFIX",
    stroke: "stroke-series-ifix",
    fill: "bg-series-ifix",
    border: "border-series-ifix",
  },
};

/** what the portfolio returned next to the CDI or to the `choices` of the user, all starting from zero */
export function Performance({
  history,
  choices = [],
}: {
  history: Snapshot[];
  choices?: Benchmark[];
}) {
  const [span, setSpan] = useState<Span>("all");
  const [compared, setCompared] = useState<Benchmark[]>(["cdi"]);
  const [hovered, setHovered] = useState<number | null>(null);

  const points = rebase(history, span);
  const shown: Series[] = ["growth", ...compared];
  const values = points.flatMap((point) => shown.map((series) => point[series]));
  const ticks = ticksFor(Math.min(0, ...values), Math.max(0, ...values), 0.01);
  const x = (index: number) => (index / Math.max(points.length - 1, 1)) * 100;
  const y = depthOn(ticks);
  const isKnown = (series: Series, point: Point) => series !== "cdi" || point.cdiPublished;
  const line = (series: Series) =>
    points
      .flatMap((point, index) =>
        isKnown(series, point) ? `${x(index)},${y(point[series])}` : [],
      )
      .join(" ");
  const latest = points[points.length - 1];
  const pointed = hovered === null ? undefined : points[hovered];

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex flex-wrap items-center justify-between gap-y-2">
        <h2 className="text-section">Rentabilidade</h2>
        <Choices
          legend="Período"
          options={spans}
          value={span}
          onChange={(span) => {
            setSpan(span);
            setHovered(null);
          }}
        />
      </header>
      {choices.length > 0 && (
        <div role="group" aria-label="Comparar com" className="flex flex-wrap gap-1.5">
          {choices.map((choice) => (
            <button
              key={choice}
              type="button"
              aria-pressed={compared.includes(choice)}
              onClick={() =>
                setCompared(choices.filter((other) => compared.includes(other) !== (other === choice)))
              }
              className="group flex h-8 cursor-pointer items-center gap-2 rounded-6 border border-default px-2.5 text-caption text-secondary transition-colors hover:text-primary aria-pressed:border-strong aria-pressed:text-primary"
            >
              <span
                className={`h-0.75 w-3 rounded-3 opacity-40 transition-opacity group-aria-pressed:opacity-100 ${lines[choice].fill}`}
              />
              {lines[choice].label}
            </button>
          ))}
        </div>
      )}
      <div className="flex min-h-85 flex-1 gap-3 pl-13 max-sm:flex-col max-sm:gap-10 sm:pb-6 text-caption text-secondary tabular-nums">
        <div
          className="relative flex-1 cursor-crosshair"
          onPointerMove={(event) => setHovered(nearestPoint(event, points.length))}
          onPointerLeave={() => setHovered(null)}
        >
          <Gridlines ticks={ticks}>{formatWholeShare}</Gridlines>
          <svg
            key={span}
            role="img"
            aria-label={shown
              .map((series) => `${lines[series].label} ${formatExactChange(latest[series])}`)
              .join(", ")}
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="absolute inset-0 size-full overflow-visible motion-safe:animate-draw"
          >
            <polygon
              points={`0,${y(0)} ${line("growth")} 100,${y(0)}`}
              className="fill-accent-20 opacity-80"
            />
            {compared.map((series) => (
              <polyline
                key={series}
                points={line(series)}
                vectorEffect="non-scaling-stroke"
                className={`fill-none stroke-2 [stroke-linejoin:round] ${lines[series].stroke}`}
              />
            ))}
            <polyline
              points={line("growth")}
              vectorEffect="non-scaling-stroke"
              className="fill-none stroke-accent stroke-3 [stroke-linejoin:round]"
            />
          </svg>
          {hovered !== null && pointed && (
            <>
              <div
                style={{ left: `${x(hovered)}%` }}
                className="pointer-events-none absolute inset-y-0 border-l border-strong"
              />
              {shown
                .filter((series) => isKnown(series, pointed))
                .toReversed()
                .map((series) => (
                  <ChartDot
                    key={series}
                    left={x(hovered)}
                    top={y(pointed[series])}
                    colour={lines[series].fill}
                  />
                ))}
              <ChartTooltip title={formatDate(pointed.on)} start={x(hovered)}>
                {shown.map((series) => (
                  <TooltipRow
                    key={series}
                    colour={lines[series].fill}
                    label={lines[series].label}
                  >
                    {isKnown(series, pointed) ? formatExactChange(pointed[series]) : "–"}
                  </TooltipRow>
                ))}
              </ChartTooltip>
            </>
          )}
          {[0, 0.25, 0.5, 0.75, 1].map((place) => (
            <span
              key={place}
              style={{ left: `${place * 100}%`, translate: `${place * -100}%` }}
              className="absolute top-full pt-2 whitespace-nowrap"
            >
              {spanLabel(points[Math.round(place * (points.length - 1))].on, span)}
            </span>
          ))}
        </div>
        <dl className="-ml-13 flex shrink-0 flex-wrap gap-6 sm:ml-0 sm:w-24 sm:flex-col sm:justify-center">
          {shown.map((series) => (
            <div key={series} className={`border-l-2 pl-2 ${lines[series].border}`}>
              <dt>{lines[series].label}</dt>
              <dd className="text-body font-bold text-primary">{formatExactChange(latest[series])}</dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  );
}

/** starts at the last day before the span, whose close is what the span grew from */
function rebase(history: Snapshot[], span: Span): Point[] {
  const { before, days } = sliceSpan(history, span);
  // the first day already grew, since something was bought during it
  const base = before ?? { ...history[0], growth: 1, cdi: 1 };
  const since = (day: Snapshot, series: Series) => changeOf(base[series] ?? 1, day[series] ?? 1);
  return (before ? [before, ...days] : days).map((day) => ({
    on: day.on,
    // the day a span grows from is always drawn, so that a line has where to start
    cdiPublished: day.cdi_published || day === before,
    growth: since(day, "growth"),
    cdi: since(day, "cdi"),
    ibovespa: since(day, "ibovespa"),
    idiv: since(day, "idiv"),
    ifix: since(day, "ifix"),
  }));
}
