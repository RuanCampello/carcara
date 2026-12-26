import type { ReactNode } from "react";
import { formatReais } from "@/lib/format";
import type { Stock } from "./api";
import { Card, Legend } from "./card";
import { averageOf, lately } from "./indicators";
import { daysOf } from "./span";

/** what Graham took as the most to pay: 15 times the profit and 1.5 times the equity */
const GRAHAM = 22.5;
/** the least yield that Bazin took */
const BAZIN = 0.06;
const BAZIN_YEARS = 5;

/** what the stock should cost by each method, next to what it does */
export function Methods({ stock }: { stock: Stock }) {
  const { days, periods } = stock;
  const price = days[days.length - 1].price;
  const lastYear = daysOf(days, "1").map(({ price }) => price);
  const [lowest, highest] = [Math.min(...lastYear), Math.max(...lastYear)];

  const { earnings_per_unit: earnings = null, book_per_unit: book = null } =
    periods[0]?.indicators ?? {};
  const multiple = averageOf("price_to_earnings", lately(periods));
  const paid = periods
    .filter(({ year }) => year !== null)
    .slice(0, BAZIN_YEARS)
    .map(({ paid }) => paid)
    .filter((paid) => paid !== null);
  const averagePaid = paid.reduce((sum, paid) => sum + paid, 0) / paid.length;

  const methods = [
    {
      label: "Graham",
      hint: "Raiz de 22,5 × LPA × VPA",
      value: earnings && book && earnings > 0 ? Math.sqrt(GRAHAM * earnings * book) : null,
    },
    {
      label: "Bazin",
      hint: "Média dos proventos dos últimos 5 anos, a um yield de 6%",
      value: paid.length > 0 ? averagePaid / BAZIN : null,
    },
    {
      label: "P/L médio",
      hint: "LPA × P/L médio dos últimos 10 anos",
      value: earnings && multiple && earnings > 0 ? earnings * multiple : null,
    },
  ];
  const top = Math.max(price, highest, ...methods.map(({ value }) => value ?? 0)) * 1.08;
  const place = (value: number) => `${(value / top) * 100}%`;

  return (
    <Card title="Preço por método" className="xl:col-span-4">
      <dl className="flex flex-1 flex-col justify-between gap-5">
        {methods.map(({ label, hint, value }) => (
          <Method
            key={label}
            label={label}
            hint={hint}
            value={value === null ? "–" : formatReais(value)}
            current={place(price)}
          >
            {value !== null && (
              <span
                style={{ width: place(value) }}
                className="absolute inset-y-0 left-0 rounded-3 bg-accent-45 motion-safe:animate-grow"
              />
            )}
          </Method>
        ))}
        <Method
          label="52 semanas"
          hint="Menor e maior fechamento"
          value={`${formatReais(lowest)} a ${formatReais(highest)}`}
          current={place(price)}
        >
          <span
            style={{ left: place(lowest), width: place(highest - lowest) }}
            className="absolute inset-y-0 rounded-3 bg-chart-neutral"
          />
        </Method>
      </dl>
      <Legend items={[{ label: `Preço atual ${formatReais(price)}`, colour: "bg-accent" }]} />
    </Card>
  );
}

function Method({
  label,
  hint,
  value,
  current,
  children: bar,
}: {
  label: string;
  hint: string;
  value: string;
  /** where the price of today is on the track */
  current: string;
  children: ReactNode;
}) {
  return (
    <div data-tip={hint} tabIndex={0} className="flex flex-col gap-2.5">
      <div className="flex justify-between gap-4 tabular-nums">
        <dt className="text-secondary">{label}</dt>
        <dd className="font-semibold">{value}</dd>
      </div>
      <div aria-hidden className="relative h-2 rounded-3 bg-app">
        {bar}
        <span
          style={{ left: current }}
          className="absolute -inset-y-1 w-0.5 -translate-x-1/2 bg-accent"
        />
      </div>
    </div>
  );
}
