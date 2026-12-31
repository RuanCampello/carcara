import { EyeIcon, EyeSlashIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { TooltipRow } from "@/components/chart";
import { Choices } from "@/components/fields";
import { Money } from "@/components/money";
import type { Trade } from "@/features/transactions/api";
import { formatChange, formatDate, formatQuantity, formatReais } from "@/lib/format";
import type { Day, Stock } from "./api";
import { Card, Legend } from "./card";
import { Lines } from "./lines";
import { axisOf, daysOf, placesOf, spans, type Span } from "./span";

/** the price over the years with what the user bought and sold on it, and their average price */
export function Price({
  stock: { days, splits },
  trades,
  averagePrice,
}: {
  stock: Stock;
  trades: Trade[];
  averagePrice: number | null;
}) {
  const [span, setSpan] = useState<Span>("10");
  const [withTrades, setWithTrades] = useState(true);

  const shown = daysOf(days, span);
  const last = shown[shown.length - 1];
  const traded = marksOn(shown, trades, splits);
  const marks = withTrades ? traded : [];
  const average = marks.length > 0 ? averagePrice : null;
  const sold = marks.some(({ side }) => side === "sell");

  return (
    <Card
      title="Preço"
      className="xl:col-span-8"
      aside={
        <div className="flex flex-wrap items-center gap-2">
          {traded.length > 0 && (
            <button
              type="button"
              aria-pressed={withTrades}
              onClick={() => setWithTrades(!withTrades)}
              className="flex h-10 cursor-pointer items-center gap-2 rounded-6 border border-strong px-3 text-secondary transition-colors hover:text-primary aria-pressed:border-transparent aria-pressed:bg-raised/60 aria-pressed:text-primary"
            >
              {withTrades ? <EyeIcon size={16} /> : <EyeSlashIcon size={16} />}
              Lançamentos
            </button>
          )}
          <Choices legend="Período do preço" options={spans} value={span} onChange={setSpan} />
        </div>
      }
    >
      <Lines
        id={span}
        label={`De ${formatReais(shown[0].price)} em ${formatDate(shown[0].on)} a ${formatReais(last.price)}`}
        className="ml-16 h-64"
        series={[
          {
            label: "Preço",
            stroke: "stroke-accent",
            colour: "bg-accent",
            area: true,
            values: shown.map(({ price }) => price),
          },
        ]}
        places={placesOf(shown)}
        labels={axisOf(shown, span)}
        title={(index) => formatDate(shown[index].on)}
        format={formatReais}
        fromZero={span !== "1"}
        marks={marks.map(({ index }) => index)}
        details={(index) => (
          <>
            {marks
              .filter((mark) => mark.index === index)
              .map(({ side, price, quantity }) => (
                <TooltipRow
                  key={side}
                  colour={side === "buy" ? "bg-inverse" : "bg-sale"}
                  label={side === "buy" ? "Sua compra" : "Sua venda"}
                >
                  <Money mask="••••">{formatQuantity(quantity)}</Money> a {formatReais(price)}
                </TooltipRow>
              ))}
            <TooltipRow label="Desde então">
              {formatChange(last.price / shown[index].price - 1)}
            </TooltipRow>
          </>
        )}
      >
        {(x, y, hovered) => (
          <>
            {average !== null && (
              <div
                style={{ top: `${y(average)}%`, left: `${x(marks[0].index)}%` }}
                className="pointer-events-none absolute right-0 border-t-2 border-dashed border-inverse/70"
              />
            )}
            {marks.map(({ index, side }) => (
              <span
                key={`${index} ${side}`}
                style={{ left: `${x(index)}%`, top: `${y(shown[index].price)}%` }}
                data-sale={side === "sell" || undefined}
                data-hovered={index === hovered || undefined}
                className="pointer-events-none absolute z-1 size-3 -translate-1/2 rounded-full bg-inverse outline-2 outline-(--bg-card) transition-[scale] duration-150 data-hovered:scale-150 data-sale:bg-sale motion-safe:animate-unfold motion-safe:[animation-delay:500ms]"
              />
            ))}
          </>
        )}
      </Lines>
      <Legend
        items={[
          { label: "Preço", colour: "bg-accent" },
          ...(marks.length > 0 ? [{ label: "Suas compras", colour: "bg-inverse" }] : []),
          ...(sold ? [{ label: "Suas vendas", colour: "bg-sale" }] : []),
        ]}
      />
    </Card>
  );
}

type Mark = { index: number; side: Trade["side"]; price: number; quantity: number };

/** one for the purchases and one for the sales of each point, at their average price in the shares of today */
export function marksOn(days: Day[], trades: Trade[], splits: Stock["splits"]): Mark[] {
  const became = (trade: Trade) =>
    splits
      .filter(({ ex_date }) => ex_date > trade.traded_on)
      .reduce((shares, { ratio }) => shares * ratio, 1);

  const groups = new Map<string, { index: number; side: Trade["side"]; of: Trade[] }>();
  for (const trade of trades) {
    if (trade.traded_on < days[0].on) continue;
    const next = days.findIndex(({ on }) => on >= trade.traded_on);
    const index = next === -1 ? days.length - 1 : next;
    const key = `${index} ${trade.side}`;
    const group = groups.get(key) ?? { index, side: trade.side, of: [] };
    group.of.push(trade);
    groups.set(key, group);
  }

  return [...groups.values()]
    .map(({ index, side, of }) => {
      const quantity = of.reduce((sum, trade) => sum + Number(trade.quantity) * became(trade), 0);
      const total = of.reduce((sum, trade) => sum + Number(trade.quantity) * Number(trade.price), 0);
      return { index, side, price: total / quantity, quantity };
    })
    .sort((a, b) => a.index - b.index);
}
