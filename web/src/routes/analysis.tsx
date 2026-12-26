import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Figure, Notice, RetryButton, Title } from "@/components/page";
import { fetchContributions } from "@/features/analysis/api";
import { RiskTable, Scoreboard } from "@/features/analysis/comparison";
import { Contributions } from "@/features/analysis/contributions";
import { Falls } from "@/features/analysis/falls";
import { benchmarksOf, curvesOf, riskOf } from "@/features/analysis/risk";
import { Wealth } from "@/features/analysis/wealth";
import { YearlyReturns } from "@/features/analysis/yearly-returns";
import { fetchHistory } from "@/features/dashboard/api";
import { Performance } from "@/features/dashboard/performance";
import { formatFactor, formatShare } from "@/lib/format";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const [history, contributions] = await Promise.all([
    fetchHistory(signal),
    fetchContributions(signal),
  ]);
  return { history, contributions };
}

export function Component() {
  const { history, contributions } = useLoaderData<typeof loader>();

  if (history.length === 0) {
    return (
      <>
        <Title>Análises</Title>
        <Notice>Nada por aqui ainda. Registre sua primeira compra em “Lançamento”.</Notice>
      </>
    );
  }

  const curves = curvesOf(history);
  const risk = riskOf(curves[0], history);

  return (
    <>
      <header className="flex flex-wrap items-end justify-between gap-x-9 gap-y-3">
        <Title>Análises</Title>
        {risk && (
          <dl className="flex flex-wrap gap-x-9 gap-y-3 tabular-nums">
            <Figure label="Volatilidade">{formatShare(risk.volatility)}</Figure>
            {risk.sharpe !== null && <Figure label="Sharpe">{formatFactor(risk.sharpe)}</Figure>}
            <Figure label="Pior queda">{formatShare(risk.worstFall)}</Figure>
            {risk.beta !== null && <Figure label="Beta Ibov">{formatFactor(risk.beta)}</Figure>}
          </dl>
        )}
      </header>
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1fr)_320px]">
        <Performance history={history} choices={benchmarksOf(history)} />
        <YearlyReturns history={history} />
      </div>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Scoreboard history={history} curves={curves} />
        <RiskTable history={history} curves={curves.filter(({ name }) => name !== "CDI")} />
        <Wealth history={history} />
        <Falls history={history} />
        <Contributions contributions={contributions} />
      </div>
    </>
  );
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Análises</Title>
      <Notice>
        Não foi possível carregar as análises.
        <RetryButton />
      </Notice>
    </>
  );
}
