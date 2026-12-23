import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { MonthBars } from "@/components/month-bars";
import { Money } from "@/components/money";
import { Figure, Notice, RetryButton, Title } from "@/components/page";
import { Allocation } from "@/features/dashboard/allocation";
import { fetchHistory } from "@/features/dashboard/api";
import { Evolution } from "@/features/dashboard/evolution";
import { MonthlyReturns } from "@/features/dashboard/monthly-returns";
import { Performance } from "@/features/dashboard/performance";
import { internalRate, monthOf, periodsBy, yearlyGrowth } from "@/features/dashboard/returns";
import { UpcomingIncome } from "@/features/dashboard/upcoming-income";
import { fetchIncome } from "@/features/income/api";
import { byMonth, paidIn, sumNet, toPayment } from "@/features/income/income";
import { fetchHoldings } from "@/features/positions/api";
import { buildPortfolio } from "@/features/positions/portfolio";
import { fetchScores } from "@/features/scores/api";
import { fetchTargets } from "@/features/targets/api";
import { localToday } from "@/features/transactions/fields";
import { formatChange, formatReais, formatWholeReais, monthNames } from "@/lib/format";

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
    portfolio: buildPortfolio(holdings, targets, scores),
    gain: holdings.reduce((sum, { gain }) => sum + Number(gain), 0),
    payments: income.map(toPayment),
  };
}

export function Component() {
  const { history, portfolio, gain, payments } = useLoaderData<typeof loader>();
  if (history.length === 0) {
    return (
      <>
        <Title>Dashboard</Title>
        <Notice>Nada por aqui ainda. Registre sua primeira compra em “Lançamento”.</Notice>
      </>
    );
  }

  const [year, month] = localToday().split("-").map(Number);
  const monthly = periodsBy(history, monthOf);
  const latest = monthly[monthly.length - 1];
  const latestMonth = monthNames[Number(latest.last.on.slice(5, 7)) - 1].toLowerCase();
  const rates = { TWR: yearlyGrowth(history), TIR: internalRate(history) };
  const ofYear = paidIn(payments, String(year));

  return (
    <>
      <header className="flex flex-wrap items-end justify-between gap-x-9 gap-y-3">
        <h1>
          <span className="block text-secondary">Patrimônio</span>
          <span className="block text-display tabular-nums">
            <Money>{formatReais(portfolio.value)}</Money>
          </span>
        </h1>
        <dl className="flex gap-9 tabular-nums">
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
      <div className="grid grid-cols-[minmax(0,1fr)_320px] gap-4">
        <Performance history={history} />
        <Allocation portfolio={portfolio} />
      </div>
      <div className="grid grid-cols-2 gap-4">
        <Evolution history={history} />
        <MonthlyReturns history={history} />
        <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
          <header className="flex items-center justify-between">
            <h2 className="text-section">Proventos em {year}</h2>
            <p className="text-caption text-secondary">Já recebidos e previstos</p>
          </header>
          <p className="text-number tabular-nums">
            <Money>{formatReais(sumNet(ofYear))}</Money>
          </p>
          <MonthBars
            amounts={byMonth(payments, year)}
            highlighted={month - 1}
            format={formatWholeReais}
          />
        </section>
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
