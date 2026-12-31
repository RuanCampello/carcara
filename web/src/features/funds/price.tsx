import { useState } from "react";
import { TooltipRow } from "@/components/chart";
import { Choices } from "@/components/fields";
import { Money } from "@/components/money";
import { Card, Legend } from "@/features/stocks/card";
import { Lines } from "@/features/stocks/lines";
import { marksOn } from "@/features/stocks/price";
import { axisOf, daysOf, placesOf, spans, type Span } from "@/features/stocks/span";
import type { Trade } from "@/features/transactions/api";
import { formatDate, formatFactor, formatQuantity, formatReais } from "@/lib/format";
import type { Fund } from "./api";

/** the price against what the assets of the fund are worth, with what the user traded on it */
export function FundPrice({ fund, trades }: { fund: Fund; trades: Trade[] }) {
  const [span, setSpan] = useState<Span>("5");
  const shown = daysOf(fund.days, span);
  const books = shown.map(
    ({ on }) => fund.months.findLast(({ starts_on }) => starts_on <= on)?.book_per_unit ?? null,
  );
  const marks = marksOn(shown, trades, fund.splits);

  return (
    <Card
      title="Preço e valor patrimonial"
      className="xl:col-span-8"
      aside={<Choices legend="Período do preço" options={spans} value={span} onChange={setSpan} />}
    >
      <Lines
        id={span}
        label="Preço e valor patrimonial da cota"
        className="ml-16 h-64"
        series={[
          {
            label: "Preço",
            stroke: "stroke-accent",
            colour: "bg-accent",
            area: true,
            values: shown.map(({ price }) => price),
          },
          {
            label: "Valor patrimonial",
            stroke: "stroke-(--surface-inverse)",
            colour: "bg-inverse",
            dashed: true,
            values: books,
          },
        ]}
        places={placesOf(shown)}
        labels={axisOf(shown, span)}
        title={(index) => formatDate(shown[index].on)}
        format={formatReais}
        marks={marks.map(({ index }) => index)}
        details={(index) => {
          const book = books[index];
          return (
            <>
              {book !== null && (
                <TooltipRow label="P/VP">{formatFactor(shown[index].price / book)}</TooltipRow>
              )}
              {marks
                .filter((mark) => mark.index === index)
                .map(({ side, price, quantity }) => (
                  <TooltipRow key={side} label={side === "buy" ? "Sua compra" : "Sua venda"}>
                    <Money mask="••••">{formatQuantity(quantity)}</Money> a {formatReais(price)}
                  </TooltipRow>
                ))}
            </>
          );
        }}
      >
        {(x, y, hovered) =>
          marks.map(({ index, side }) => (
            <span
              key={`${index} ${side}`}
              style={{ left: `${x(index)}%`, top: `${y(shown[index].price)}%` }}
              data-sale={side === "sell" || undefined}
              data-hovered={index === hovered || undefined}
              className="pointer-events-none absolute z-1 size-3 -translate-1/2 rounded-full bg-inverse outline-2 outline-(--bg-card) transition-[scale] duration-150 data-hovered:scale-150 data-sale:bg-sale"
            />
          ))
        }
      </Lines>
      <Legend
        items={[
          { label: "Preço", colour: "bg-accent" },
          {
            label: marks.length > 0 ? "Valor patrimonial e suas compras" : "Valor patrimonial",
            colour: "bg-inverse",
          },
          ...(marks.some(({ side }) => side === "sell")
            ? [{ label: "Suas vendas", colour: "bg-sale" }]
            : []),
        ]}
      />
    </Card>
  );
}
