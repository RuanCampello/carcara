import { useState } from "react";
import { Choices } from "@/components/fields";
import { Sparkbars } from "@/features/stocks/bars";
import { Card } from "@/features/stocks/card";
import { formatFactor, formatQuantity, formatReais, formatShare } from "@/lib/format";
import type { Fund } from "./api";
import { yearsOf, type Year } from "./numbers";
import { formatCount, headClass, rowClass } from "./parts";

const views = { now: "Hoje", history: "Histórico" };

const indicators: {
  label: string;
  hint: string;
  value: (year: Year) => number | null;
  format: (value: number) => string;
}[] = [
  {
    label: "P/VP",
    hint: "Preço sobre o valor patrimonial da cota",
    value: ({ priceToBook }) => priceToBook,
    format: formatFactor,
  },
  {
    label: "Dividend yield",
    hint: "O que a cota pagou em 12 meses sobre o preço no fim deles",
    value: ({ dividendYield }) => dividendYield,
    format: formatShare,
  },
  {
    label: "Rendimento por cota",
    hint: "A soma do que a cota pagou em 12 meses",
    value: ({ paid }) => paid,
    format: formatReais,
  },
  {
    label: "Valor patrimonial",
    hint: "O patrimônio do fundo dividido pelas cotas",
    value: ({ book }) => book,
    format: formatReais,
  },
  {
    label: "Magic number, média 12 m",
    hint: "Quantas cotas pagam uma cota nova por mês, pela média dos rendimentos de 12 meses",
    value: ({ magic }) => magic,
    format: formatQuantity,
  },
  {
    label: "Cotistas",
    hint: "Quantas pessoas e empresas têm cotas do fundo",
    value: ({ holders }) => holders,
    format: formatCount,
  },
];

export function FundIndicators({ fund }: { fund: Fund }) {
  const [view, setView] = useState<keyof typeof views>("history");
  const years = yearsOf(fund).filter((year) => indicators.some(({ value }) => value(year) !== null));
  const shown = indicators.filter(({ value }) => years.some((year) => value(year) !== null));
  if (shown.length === 0) return null;

  return (
    <Card
      title="Indicadores"
      aside={<Choices legend="Indicadores" options={views} value={view} onChange={setView} />}
    >
      {view === "now" ? (
        <dl className="grid grid-cols-2 gap-2 md:grid-cols-3 xl:grid-cols-6">
          {shown.map(({ label, hint, value, format }) => (
            <div
              key={label}
              data-tip={hint}
              className="flex items-end justify-between gap-2 rounded-6 bg-app px-3 py-2.5 tabular-nums"
            >
              <div className="min-w-0">
                <dt className="truncate text-caption text-secondary">{label}</dt>
                <dd className="text-section">{show(value(years[0]), format)}</dd>
              </div>
              <Sparkbars
                values={years.slice(0, 7).map(value).toReversed()}
                className="h-6 w-13 max-sm:hidden"
              />
            </div>
          ))}
        </dl>
      ) : (
        <div className="-my-2 overflow-x-auto scheme-dark">
          <table className="w-full min-w-150 text-right whitespace-nowrap tabular-nums">
            <thead>
              <tr className={headClass}>
                <th />
                {years.map(({ year }, index) => (
                  <th key={index}>{year ?? "Hoje"}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shown.map(({ label, hint, value, format }) => (
                <tr key={label} className={`${rowClass} hover:bg-raised`}>
                  <th
                    data-tip={hint}
                    className="cursor-help text-left font-semibold text-primary"
                  >
                    {label}
                  </th>
                  {years.map((year, index) => (
                    <td key={index}>{show(value(year), format)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}

function show(value: number | null, format: (value: number) => string) {
  return value === null ? "–" : format(value);
}
