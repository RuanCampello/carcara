import { useState } from "react";
import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Money } from "@/components/money";
import { Figure, Notice, RetryButton, Title } from "@/components/page";
import { YearPicker } from "@/components/year-picker";
import { Accumulated } from "@/features/income/accumulated";
import { fetchIncome } from "@/features/income/api";
import { Calendar } from "@/features/income/calendar";
import { byMonth, monthKey, paidIn, sumNet, toPayment } from "@/features/income/income";
import { IncomeByMonth } from "@/features/income/income-by-month";
import { ByAsset, MonthByAsset } from "@/features/income/by-asset";
import { fetchHoldings } from "@/features/positions/api";
import { fetchTrades } from "@/features/transactions/api";
import { localToday } from "@/features/transactions/fields";
import { formatReais, formatShare } from "@/lib/format";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const [income, holdings, trades] = await Promise.all([
    fetchIncome(signal),
    fetchHoldings(signal),
    fetchTrades(signal),
  ]);
  // the only classes whose income is known
  const payers = holdings.filter(({ asset }) => asset.class === "stock" || asset.class === "fii");
  return {
    payments: income.map(toPayment),
    years: yearsOf([...trades.map(({ traded_on }) => traded_on), ...income.map(({ pay_date }) => pay_date)]),
    cost: payers.reduce((sum, { cost }) => sum + Number(cost), 0),
  };
}

export function Component() {
  const { payments, years, cost } = useLoaderData<typeof loader>();
  const today = localToday();
  const [thisYear, thisMonth] = today.split("-").map(Number);
  const [shown, setShown] = useState(thisYear * 12 + thisMonth - 1);
  const [pointed, setPointed] = useState<number | null>(null);
  const year = Math.floor(shown / 12);
  const month = shown % 12;

  if (payments.length === 0) {
    return (
      <>
        <Title>Proventos</Title>
        <Notice>Nenhum provento ainda. Dividendos, JCP e rendimentos aparecem aqui.</Notice>
      </>
    );
  }

  const ofYear = paidIn(payments, String(year));
  const received = sumNet(ofYear.filter(({ pay_date }) => pay_date! <= today));
  const total = sumNet(ofYear);
  const monthsOver = year < thisYear ? 12 : year === thisYear ? thisMonth : 0;

  return (
    <>
      <div className="flex flex-wrap items-end justify-between gap-x-9 gap-y-3">
        <div className="flex items-center gap-4">
          <Title>Proventos</Title>
          <YearPicker
            first={Math.min(years.first, year)}
            last={Math.max(years.last, year)}
            value={year}
            onChange={(year) => setShown(year * 12 + (year === thisYear ? thisMonth - 1 : month))}
          />
        </div>
        <dl className="flex flex-wrap gap-x-9 gap-y-3 tabular-nums">
          <Figure label="Recebido">
            <Money>{formatReais(received)}</Money>
          </Figure>
          <Figure label="Previsto">
            <Money>{formatReais(total - received)}</Money>
          </Figure>
          {year === thisYear && cost > 0 && (
            <Figure label="Sobre o custo">{formatShare(total / cost)}</Figure>
          )}
        </dl>
      </div>
      <Calendar
        payments={payments}
        year={year}
        month={month}
        onMove={(by) => setShown((shown) => shown + by)}
      />
      {total === 0 ? (
        <Notice>Nenhum provento encontrado em {year}.</Notice>
      ) : (
        <>
          <IncomeByMonth
            payments={payments}
            year={year}
            chosen={month}
            onChoose={(month) => setShown(year * 12 + month)}
            onPoint={setPointed}
          />
          <div key={year} className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <section className="relative rounded-10 border border-default bg-card">
              {/* stays in place, so that the line is not drawn again after every hover */}
              <div
                data-covered={pointed !== null || undefined}
                className="flex h-full flex-col gap-4 p-5 data-covered:invisible"
              >
                <Accumulated amounts={byMonth(payments, year)} currentMonth={monthsOver} />
              </div>
              {pointed !== null && (
                <div className="absolute inset-0 flex flex-col gap-4 p-5">
                  <MonthByAsset
                    month={pointed}
                    payments={paidIn(payments, monthKey(year, pointed))}
                  />
                </div>
              )}
            </section>
            <ByAsset payments={ofYear} />
          </div>
        </>
      )}
    </>
  );
}

function yearsOf(dates: (string | null)[]) {
  const years = dates.filter((date) => date !== null).map((date) => Number(date.slice(0, 4)));
  return { first: Math.min(...years), last: Math.max(...years) };
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Proventos</Title>
      <Notice>
        Não foi possível carregar os proventos.
        <RetryButton />
      </Notice>
    </>
  );
}
