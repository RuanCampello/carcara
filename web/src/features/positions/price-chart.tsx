import { useState } from "react";
import { ChartDot, ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Money } from "@/components/money";
import type { Trade } from "@/features/transactions/api";
import { sideLabels } from "@/features/transactions/trade";
import { formatDate, formatQuantity, formatReais, months } from "@/lib/format";
import { markNear, nearestPoint } from "@/lib/pointer";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Close } from "./api";

/** more marks than these would cover the line, so they become dots */
const LETTERED_MARKS = 8;

/** the closes of the last 12 months with the trades of the user on them, and their average price as a dashed line */
export function PriceChart({
  closes,
  trades,
  averagePrice,
}: {
  closes: Close[];
  trades: Trade[];
  averagePrice: number | null;
}) {
  const [hovered, setHovered] = useState<number | null>(null);

  const values = closes.map(({ price }) => price).concat(averagePrice ?? []);
  const [lowest, highest] = [Math.min(...values), Math.max(...values)];
  const ticks = ticksFor(lowest, highest, (highest - lowest) / 3 || highest / 10);
  const x = (index: number) => (index / (closes.length - 1)) * 100;
  const y = depthOn(ticks);
  const line = closes.map(({ price }, index) => `${x(index)},${y(price)}`).join(" ");
  const marks = marksOn(closes, trades);
  const pointed = hovered === null ? undefined : closes[hovered];

  return (
    <div
      className="relative mb-6 ml-16 h-48 cursor-crosshair text-caption text-secondary tabular-nums"
      onPointerMove={(event) =>
        setHovered(
          markNear(event, marks.map(({ index }) => ({ index, place: x(index) }))) ??
            nearestPoint(event, closes.length),
        )
      }
      onPointerLeave={() => setHovered(null)}
    >
      <Gridlines ticks={ticks}>{formatReais}</Gridlines>
      <svg
        role="img"
        aria-label={`De ${formatReais(closes[0].price)} em ${formatDate(closes[0].on)} a ${formatReais(closes[closes.length - 1].price)}`}
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        className="absolute inset-0 size-full overflow-visible motion-safe:animate-draw"
      >
        <polygon points={`0,100 ${line} 100,100`} className="fill-accent-20 opacity-80" />
        <polyline
          points={line}
          vectorEffect="non-scaling-stroke"
          className="fill-none stroke-accent stroke-3 [stroke-linejoin:round]"
        />
      </svg>
      {averagePrice !== null && (
        <div
          style={{ top: `${y(averagePrice)}%` }}
          className="pointer-events-none absolute inset-x-0 border-t-2 border-dashed border-inverse/70"
        />
      )}
      {marks.map(({ index, side }) => (
        <span
          key={`${index} ${side}`}
          style={{ left: `${x(index)}%`, top: `${y(closes[index].price)}%` }}
          data-sale={side === "sell" || undefined}
          data-hovered={index === hovered || undefined}
          data-dot={marks.length > LETTERED_MARKS || undefined}
          className="pointer-events-none absolute flex size-6 -translate-1/2 items-center justify-center rounded-full border-2 border-(--bg-card) bg-accent text-micro text-on-accent transition-[scale] duration-150 data-hovered:z-1 data-hovered:scale-125 data-dot:size-3 data-dot:text-[0px] data-sale:bg-inverse motion-safe:animate-unfold motion-safe:[animation-delay:500ms]"
        >
          {side === "buy" ? "C" : "V"}
        </span>
      ))}
      {hovered !== null && pointed && (
        <>
          <div
            style={{ left: `${x(hovered)}%` }}
            className="pointer-events-none absolute inset-y-0 border-l border-strong"
          />
          {marks.every(({ index }) => index !== hovered) && (
            <ChartDot left={x(hovered)} top={y(pointed.price)} colour="bg-accent" />
          )}
          <ChartTooltip title={formatDate(pointed.on)} start={x(hovered)}>
            <TooltipRow label="Preço">{formatReais(pointed.price)}</TooltipRow>
            {marks
              .filter(({ index }) => index === hovered)
              .flatMap(({ trades }) => trades)
              .map(({ id, side, quantity, price }) => (
                <TooltipRow
                  key={id}
                  colour={side === "buy" ? "bg-accent" : "bg-inverse"}
                  label={sideLabels(true)[side]}
                >
                  <Money mask="••••">{formatQuantity(Number(quantity))}</Money> a{" "}
                  {formatReais(Number(price))}
                </TooltipRow>
              ))}
          </ChartTooltip>
        </>
      )}
      {monthsOf(closes).map(({ index, month }) => (
        <span
          key={index}
          style={{ left: `${x(index)}%` }}
          className="absolute top-full -translate-x-1/2 pt-2"
        >
          {months[month]}
        </span>
      ))}
    </div>
  );
}

/** the first day of every other month, leaving out the ones at the very ends */
function monthsOf(closes: Close[]) {
  const monthAt = (index: number) => Number(closes[index].on.slice(5, 7)) - 1;
  return closes
    .map((_, index) => ({ index, month: monthAt(index) }))
    .filter(({ index, month }) => index > 0 && month !== monthAt(index - 1) && month % 2 === 1)
    .filter(({ index }) => index > closes.length * 0.03 && index < closes.length * 0.97);
}

type Mark = { index: number; side: Trade["side"]; trades: Trade[] };

/** one for the purchases and one for the sales of each day, on the last close up to then */
function marksOn(closes: Close[], trades: Trade[]) {
  const marks: Mark[] = [];
  for (const trade of trades) {
    const index = closes.findLastIndex(({ on }) => on <= trade.traded_on);
    if (index === -1) continue;
    const mark = marks.find((mark) => mark.index === index && mark.side === trade.side);
    if (mark) mark.trades.push(trade);
    else marks.push({ index, side: trade.side, trades: [trade] });
  }
  return marks;
}
