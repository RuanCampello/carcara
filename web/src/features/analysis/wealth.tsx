import { useState, type ReactNode } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Choices } from "@/components/fields";
import { Money } from "@/components/money";
import type { Snapshot } from "@/features/dashboard/api";
import { sliceSpan, spanLabel, spans, type Span } from "@/features/dashboard/span";
import { formatChange, formatDate, formatReais, formatRoundReais } from "@/lib/format";
import { nearestPoint } from "@/lib/pointer";
import { depthOn, ticksFor } from "@/lib/ticks";

/** less than a cent is a rounding error of the floats */
const CENT = 0.005;

/** what the portfolio was worth on each day next to what was paid for it, and what moved it */
export function Wealth({ history }: { history: Snapshot[] }) {
  const [span, setSpan] = useState<Span>("all");
  const [hovered, setHovered] = useState<number | null>(null);

  const { before, days } = sliceSpan(history, span);
  const points = before ? [before, ...days] : days;
  const last = points[points.length - 1];
  const start = before?.value ?? 0;
  const flow = days.reduce((sum, day) => sum + day.flow, 0);

  const ticks = ticksFor(0, Math.max(...points.map(({ value, cost }) => Math.max(value, cost))), 1);
  const x = (index: number) => (index / Math.max(points.length - 1, 1)) * 100;
  const y = depthOn(ticks);
  const value = points.map((day, index) => `${x(index)},${y(day.value)}`).join(" ");
  // what was paid only changes on the day of a trade
  const cost = points
    .map(({ cost }, index) => (index === 0 ? `M0,${y(cost)}` : `H${x(index)}V${y(cost)}`))
    .join("");
  const pointed = hovered === null ? undefined : points[hovered];

  return (
    <section className="col-span-full flex flex-col gap-5 rounded-10 border border-default bg-card p-5">
      <header className="flex flex-wrap items-center justify-between gap-y-2">
        <h2 className="text-section">Evolução do patrimônio</h2>
        <Choices
          legend="Período da evolução"
          options={spans}
          value={span}
          onChange={(span) => {
            setSpan(span);
            setHovered(null);
          }}
        />
      </header>
      <dl className="grid grid-cols-2 gap-x-6 gap-y-3 tabular-nums sm:grid-cols-4">
        <Part label={before ? `Em ${formatDate(before.on)}` : "No início"}>{formatReais(start)}</Part>
        <Part
          label="Entradas e saídas"
          hint="O que você aportou, menos o que vendeu, resgatou ou recebeu de proventos"
        >
          {signed(flow)}
        </Part>
        <Part label="Rendimento" hint="Valorização, juros e proventos do período">
          {signed(last.value - start - flow)}
        </Part>
        <Part label={`Em ${formatDate(last.on)}`}>{formatReais(last.value)}</Part>
      </dl>
      <div className="flex h-80 pb-6 pl-18 text-caption text-secondary tabular-nums">
        <div
          className="relative flex-1 cursor-crosshair"
          onPointerMove={(event) => setHovered(nearestPoint(event, points.length))}
          onPointerLeave={() => setHovered(null)}
        >
          <Gridlines ticks={ticks}>{(tick) => <Money>{formatRoundReais(tick)}</Money>}</Gridlines>
          <svg
            key={span}
            role="img"
            aria-label="Patrimônio e valor aportado em cada dia"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="absolute inset-0 size-full overflow-visible motion-safe:animate-draw"
          >
            <polygon points={`0,${y(0)} ${value} 100,${y(0)}`} className="fill-accent-20 opacity-80" />
            <path
              d={cost}
              vectorEffect="non-scaling-stroke"
              className="fill-none stroke-class-fixed-inflation stroke-2 [stroke-linejoin:round]"
            />
            <polyline
              points={value}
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
              <ChartDot left={x(hovered)} top={y(pointed.cost)} colour="bg-class-fixed-inflation" />
              <ChartDot left={x(hovered)} top={y(pointed.value)} colour="bg-accent" />
              <DayTooltip day={pointed} start={x(hovered)} />
            </>
          )}
          {[0, 0.25, 0.5, 0.75, 1].map((place) => (
            <span
              key={place}
              style={{ left: `${place * 100}%`, translate: `${place * -100}%` }}
              className="absolute top-full pt-2 whitespace-nowrap max-sm:nth-last-2:hidden max-sm:nth-last-4:hidden"
            >
              {spanLabel(points[Math.round(place * (points.length - 1))].on, span)}
            </span>
          ))}
        </div>
      </div>
      <ul className="flex gap-4 text-caption text-secondary">
        <LegendItem colour="bg-accent">Patrimônio</LegendItem>
        <LegendItem colour="bg-class-fixed-inflation">Aportado</LegendItem>
      </ul>
    </section>
  );
}

function DayTooltip({ day: { on, value, cost, flow }, start }: { day: Snapshot; start: number }) {
  const gain = value - cost;

  return (
    <ChartTooltip title={formatDate(on)} start={start}>
      <TooltipRow colour="bg-accent" label="Patrimônio">
        <Money>{formatReais(value)}</Money>
      </TooltipRow>
      <TooltipRow colour="bg-class-fixed-inflation" label="Aportado">
        <Money>{formatReais(cost)}</Money>
      </TooltipRow>
      <TooltipRow label={gain < 0 ? "Perda" : "Valorização"}>
        <Money>{signed(gain)}</Money>
        {cost > 0 && ` (${formatChange(gain / cost)})`}
      </TooltipRow>
      {Math.abs(flow) >= CENT && (
        <TooltipRow label={flow > 0 ? "Entrou no dia" : "Saiu no dia"}>
          <Money>{formatReais(Math.abs(flow))}</Money>
        </TooltipRow>
      )}
    </ChartTooltip>
  );
}

function Part({ label, hint, children }: { label: string; hint?: string; children: string }) {
  return (
    <div data-tip={hint} tabIndex={hint ? 0 : undefined} className="min-w-0">
      <dt className="text-caption text-secondary">{label}</dt>
      <dd className="truncate text-section">
        <Money>{children}</Money>
      </dd>
    </div>
  );
}

function LegendItem({ colour, children }: { colour: string; children: ReactNode }) {
  return (
    <li className="flex items-center gap-2">
      <span className={`h-0.75 w-3 rounded-3 ${colour}`} />
      {children}
    </li>
  );
}

function signed(amount: number) {
  const rounded = Math.abs(amount) < CENT ? 0 : amount;
  return `${rounded > 0 ? "+" : ""}${formatReais(rounded)}`;
}
