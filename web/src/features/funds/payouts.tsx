import { useState } from "react";
import { Choices } from "@/components/fields";
import { Bars } from "@/features/stocks/bars";
import { Card } from "@/features/stocks/card";
import { localToday } from "@/lib/day";
import { formatFactor, formatReais, formatShortDate, monthNames, months } from "@/lib/format";
import type { Fund } from "./api";
import { sumOf, yearsOf } from "./numbers";
import { Empty } from "./parts";

const views = { months: "2 anos", calendar: "Calendário", years: "Por ano" };
const YEARS = 6;
/** the classes of a month by how much it paid, out of the most that one did */
const shades = [
  { from: 0.8, class: "bg-accent text-on-accent" },
  { from: 0.6, class: "bg-accent-70 text-primary" },
  { from: 0.4, class: "bg-accent-45 text-primary" },
  { from: 0, class: "bg-accent-20 text-primary" },
];

/** what each unit paid, by the month one had to hold it */
export function Payouts({ fund }: { fund: Fund }) {
  const [view, setView] = useState<keyof typeof views>(
    fund.about?.kind === "paper" ? "calendar" : "months",
  );

  return (
    <Card
      title="Rendimento por cota"
      className="xl:col-span-8"
      aside={
        fund.payouts.length > 0 && (
          <Choices legend="Rendimentos" options={views} value={view} onChange={setView} />
        )
      }
    >
      {fund.payouts.length === 0 ? (
        <Empty>
          {fund.payouts_since === null
            ? "Os rendimentos ainda não foram carregados"
            : "Nenhum rendimento pago"}
        </Empty>
      ) : view === "months" ? (
        <LastMonths fund={fund} />
      ) : view === "calendar" ? (
        <Calendar fund={fund} />
      ) : (
        <ByYear fund={fund} />
      )}
    </Card>
  );
}

function paidIn({ payouts }: Fund, month: string) {
  return payouts.filter(({ record_date }) => record_date.startsWith(month));
}

function LastMonths({ fund }: { fund: Fund }) {
  const today = localToday();
  const [year, month] = [Number(today.slice(0, 4)), Number(today.slice(5, 7)) - 1];
  const all = Array.from({ length: 24 }, (_, index) => {
    const date = new Date(Date.UTC(year, month - 23 + index, 1));
    const paid = paidIn(fund, date.toISOString().slice(0, 7));
    return { date, value: paid.length > 0 ? sumOf(paid, ({ per_unit }) => per_unit) : null };
  });
  // the current month may not have told what it pays yet
  const shown = all.at(-1)?.value === null ? all.slice(0, -1) : all;

  return (
    <Bars
      label="Rendimento por cota em cada mês"
      className="ml-16 h-52"
      periods={shown.map(
        ({ date }) => `${monthNames[date.getUTCMonth()]} de ${date.getUTCFullYear()}`,
      )}
      axis={shown.map(({ date }) => monthNames[date.getUTCMonth()][0])}
      series={[
        {
          label: "Por cota",
          colour: "bg-accent-45",
          now: "bg-accent",
          values: shown.map(({ value }) => value),
        },
      ]}
      format={formatReais}
      written={formatFactor}
    />
  );
}

function Calendar({ fund }: { fund: Fund }) {
  const thisYear = Number(localToday().slice(0, 4));
  const first = Number(fund.payouts[0].record_date.slice(0, 4));
  const years = Array.from({ length: YEARS }, (_, index) => thisYear - index).filter(
    (year) => year >= first,
  );
  const cells = years.map((year) =>
    months.map((_, month) => paidIn(fund, `${year}-${String(month + 1).padStart(2, "0")}`)),
  );
  const total = (paid: Fund["payouts"]) => sumOf(paid, ({ per_unit }) => per_unit);
  const most = Math.max(...cells.flat().map(total));

  return (
    <div className="overflow-x-auto scheme-dark">
      <table className="w-full min-w-150 table-fixed border-separate border-spacing-1 text-center text-caption tabular-nums">
        <thead className="text-secondary">
          <tr className="*:font-normal">
            <th className="w-10" />
            {months.map((month) => (
              <th key={month}>{month}</th>
            ))}
            <th className="w-18">Total</th>
          </tr>
        </thead>
        <tbody>
          {years.map((year, row) => (
            <tr key={year} className="h-7">
              <th className="text-left font-normal text-secondary">{year}</th>
              {cells[row].map((paid, month) => (
                <td
                  key={month}
                  data-tip={
                    paid
                      .map(
                        ({ record_date, per_unit }) =>
                          `${formatShortDate(record_date)}: ${formatReais(per_unit)}`,
                      )
                      .join("\n") || undefined
                  }
                  className={`rounded-3 ${paid.length > 0 ? shades.find(({ from }) => total(paid) / most >= from)!.class : "bg-app"}`}
                >
                  {paid.length > 0 && formatFactor(total(paid))}
                </td>
              ))}
              <td className="font-semibold">{formatReais(total(cells[row].flat()))}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function ByYear({ fund }: { fund: Fund }) {
  const years = yearsOf(fund)
    .filter(({ paid }) => paid !== null)
    .toReversed();
  if (years.length === 0) return <Empty>Ainda não há um ano inteiro de rendimentos</Empty>;

  return (
    <Bars
      label="Rendimento por cota em cada ano"
      className="ml-16 h-52"
      periods={years.map(({ year }) => String(year ?? "12m"))}
      series={[
        {
          label: "Por cota",
          colour: "bg-accent-45",
          now: "bg-accent",
          values: years.map(({ paid }) => paid),
        },
      ]}
      format={formatReais}
      written={formatFactor}
    />
  );
}
