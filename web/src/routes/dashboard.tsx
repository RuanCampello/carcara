import { useState } from "react";
import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Money } from "@/components/money";
import { Figure, Notice, RetryButton, Title } from "@/components/page";
import { YearPicker } from "@/components/year-picker";
import { Allocation } from "@/features/dashboard/allocation";
import { fetchHistory } from "@/features/dashboard/api";
import { Evolution } from "@/features/dashboard/evolution";
import { MonthlyReturns } from "@/features/dashboard/monthly-returns";
import { Performance } from "@/features/dashboard/performance";
import { internalRate, monthOf, periodsBy, yearlyGrowth } from "@/features/dashboard/returns";
import { UpcomingIncome } from "@/features/dashboard/upcoming-income";
import { fetchIncome } from "@/features/income/api";
import { toPayment } from "@/features/income/income";
import { IncomeByMonth } from "@/features/income/income-by-month";
import { fetchHoldings } from "@/features/positions/api";
import { buildPortfolio, latestPrices } from "@/features/positions/portfolio";
import { useLiveHoldings } from "@/features/positions/use-live-holdings";
import { fetchScores } from "@/features/scores/api";
import { fetchTargets } from "@/features/targets/api";
import { localToday } from "@/lib/day";
import { formatChange, formatDate, formatReais, monthNames } from "@/lib/format";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const [history, holdings, targets, scores, income] = await Promise.all([
    fetchHistory(signal),
    fetchHoldings(signal),
    fetchTargets(signal),
    fetchScores(signal),
    fetchIncome(signal),
  ]);
  return {
    history,
    holdings,
    targets,
    scores,
    payments: income.map(toPayment),
  };
}

export function Component() {
  const { history, holdings: loaded, targets, scores, payments } = useLoaderData<typeof loader>();
  const holdings = useLiveHoldings(loaded);
  const portfolio = buildPortfolio(holdings, targets, scores);
  const pricedOn = latestPrices(holdings);
  const gain = holdings.reduce((sum, { gain }) => sum + Number(gain), 0);
  const year = Number(localToday().slice(0, 4));
  const [incomeYear, setIncomeYear] = useState(year);

  if (history.length === 0) {
    return (
      <>
        <Title>Dashboard</Title>
        <Notice>Nada por aqui ainda. Registre sua primeira compra em “Lançamento”.</Notice>
      </>
    );
  }

  const monthly = periodsBy(history, monthOf);
  const latest = monthly[monthly.length - 1];
  const latestMonth = monthNames[Number(latest.last.on.slice(5, 7)) - 1].toLowerCase();
  const rates = { TWR: yearlyGrowth(history), TIR: internalRate(history) };

  return (
    <>
      <header className="flex flex-wrap items-end justify-between gap-x-9 gap-y-3">
        <h1>
          <span className="block text-secondary">
            Patrimônio{pricedOn && ` em ${formatDate(pricedOn)}`}
          </span>
          <span className="block text-display tabular-nums">
            <Money>{formatReais(portfolio.value)}</Money>
          </span>
        </h1>
        <dl className="flex flex-wrap gap-x-9 gap-y-3 tabular-nums">
          <Figure label="Resultado">
            <Money>{`${gain > 0 ? "+" : ""}${formatReais(gain)}`}</Money>
          </Figure>
          <Figure label={`Em ${latestMonth}`}>{formatChange(latest.change)}</Figure>
          {Object.entries(rates).map(
            ([name, rate]) =>
              rate !== null && (
                <Figure key={name} label={`${name} ao ano`}>
                  {formatChange(rate)}
                </Figure>
              ),
          )}
        </dl>
      </header>
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
        <Performance history={history} />
        <Allocation portfolio={portfolio} />
      </div>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Evolution history={history} />
        <MonthlyReturns history={history} />
        <IncomeByMonth
          payments={payments}
          year={incomeYear}
        >
          <YearPicker
            first={Number(history[0].on.slice(0, 4))}
            last={year}
            value={incomeYear}
            onChange={setIncomeYear}
          />
        </IncomeByMonth>
        <UpcomingIncome payments={payments} />
      </div>
    </>
  );
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Dashboard</Title>
      <Notice>
        Não foi possível carregar o Dashboard.
        <RetryButton />
      </Notice>
    </>
  );
}
