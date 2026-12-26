import { CaretLeftIcon } from "@phosphor-icons/react";
import { useEffect, type ReactNode } from "react";
import {
  isRouteErrorResponse,
  Link,
  useLoaderData,
  useRevalidator,
  useRouteError,
  type LoaderFunctionArgs,
} from "react-router";
import { Notice, RetryButton } from "@/components/page";
import { fetchIncome } from "@/features/income/api";
import { toPayment } from "@/features/income/income";
import { fetchHoldings } from "@/features/positions/api";
import { fetchStock, type Stock } from "@/features/stocks/api";
import { Company } from "@/features/stocks/company";
import { Criteria } from "@/features/stocks/criteria";
import { IndicatorsCard } from "@/features/stocks/indicators-card";
import { Methods } from "@/features/stocks/methods";
import { OwnPosition } from "@/features/stocks/own-position";
import { PayoutMonths } from "@/features/stocks/payout-months";
import { Price } from "@/features/stocks/price";
import { ProfitAndPrice } from "@/features/stocks/profit-and-price";
import {
  Multiple,
  PaidByYear,
  Profitability,
  Results,
  Solvency,
} from "@/features/stocks/results";
import { RevenueSources } from "@/features/stocks/revenue-sources";
import { Sector } from "@/features/stocks/sector";
import { Simulator } from "@/features/stocks/simulator";
import { fetchTrades } from "@/features/transactions/api";
import {
  formatExactChange,
  formatFactor,
  formatReais,
  formatRoundReais,
  formatShare,
} from "@/lib/format";

/** in milliseconds */
const ASK_AGAIN = 30_000;

export async function loader({ request: { signal }, params }: LoaderFunctionArgs) {
  const [stock, holdings, trades, income] = await Promise.all([
    fetchStock(params.ticker!, signal),
    fetchHoldings(signal),
    fetchTrades(signal),
    fetchIncome(signal),
  ]);
  return {
    stock,
    holding: holdings.find(({ asset }) => asset.id === stock.id),
    trades: trades.filter(({ asset }) => asset.id === stock.id),
    income: income.filter(({ asset }) => asset.id === stock.id),
  };
}

export function Component() {
  const { stock, holding, trades, income } = useLoaderData<typeof loader>();
  const { ticker, days, periods, about } = stock;
  const averagePrice = holding?.average_price ? Number(holding.average_price) : null;

  return (
    // what was typed or opened for one stock means nothing for the next
    <div key={ticker} className="flex flex-col gap-4">
      <Heading stock={stock} />
      {periods.length > 0 && <Highlights stock={stock} />}
      <Row>
        {days.length > 1 ? (
          <Price stock={stock} trades={trades} averagePrice={averagePrice} />
        ) : (
          <div className="xl:col-span-8">
            <Notice>Esta ação ainda não tem preços</Notice>
          </div>
        )}
        <OwnPosition
          stock={stock}
          holding={holding}
          payments={income.map(toPayment)}
          traded={trades.length > 0}
        />
      </Row>
      {periods.length > 0 && (
        <>
          <Row>
            <Criteria stock={stock} />
            <Results stock={stock} />
          </Row>
          <RevenueSources revenues={stock.revenues} />
          {days.length > 1 && <ProfitAndPrice stock={stock} />}
          <Row>
            <Multiple stock={stock} />
            <Profitability stock={stock} />
            <Solvency stock={stock} />
          </Row>
          <Row>
            <PaidByYear stock={stock} />
            <PayoutMonths stock={stock} />
          </Row>
        </>
      )}
      {periods.length === 0 && <Missing />}
      {days.length > 1 && <Simulator stock={stock} />}
      {periods.length > 0 && days.length > 1 && (
        <Row>
          <Methods stock={stock} />
          <Sector stock={stock} />
        </Row>
      )}
      {about && <Company about={about} />}
      {periods.length > 0 && <IndicatorsCard stock={stock} />}
    </div>
  );
}

/** the statements come after the prices, so it asks for them until they are there */
function Missing() {
  const { revalidate } = useRevalidator();
  useEffect(() => {
    const timer = setInterval(revalidate, ASK_AGAIN);
    return () => clearInterval(timer);
  }, [revalidate]);

  return <Notice>Os balanços desta empresa ainda não foram carregados</Notice>;
}

function Row({ children }: { children: ReactNode }) {
  return <div className="grid gap-4 xl:grid-cols-12">{children}</div>;
}

function Back() {
  return (
    <Link
      to="/positions"
      className="flex w-fit items-center gap-1 text-caption text-secondary hover:text-primary"
    >
      <CaretLeftIcon size={10} weight="bold" />
      Posições
    </Link>
  );
}

function Heading({ stock: { ticker, name, days } }: { stock: Stock }) {
  const [before, last] = days.slice(-2);

  return (
    <header className="flex items-end justify-between gap-6">
      <div className="min-w-0">
        <Back />
        <h1 className="flex items-baseline gap-3 pt-1 text-title">
          {ticker}
          <span className="truncate text-body font-normal tracking-normal text-secondary">
            {name}
          </span>
        </h1>
      </div>
      {last && (
        <p className="shrink-0 text-right text-title tabular-nums">
          {formatReais(last.price)}
          <span className="block text-caption font-normal tracking-normal text-secondary">
            {formatExactChange(last.price / before.price - 1)}
          </span>
        </p>
      )}
    </header>
  );
}

function Highlights({ stock: { ticker, periods, peers } }: { stock: Stock }) {
  const now = periods[0].indicators;
  const value = peers.find((peer) => peer.ticker === ticker)?.value ?? null;
  const show = (value: number | null, format: (value: number) => string) =>
    value === null ? "–" : format(value);

  const highlights = [
    { label: "P/L", value: show(now.price_to_earnings, formatFactor) },
    { label: "P/VP", value: show(now.price_to_book, formatFactor) },
    { label: "ROE", value: show(now.return_on_equity, formatShare) },
    { label: "Margem líquida", value: show(now.net_margin, formatShare) },
    { label: "Dividend yield", value: show(now.dividend_yield, formatShare) },
    now.ev_to_ebitda === null
      ? { label: "PL/Ativos", value: show(now.equity_to_assets, formatShare) }
      : { label: "EV/EBITDA", value: show(now.ev_to_ebitda, formatFactor) },
    { label: "Valor de mercado", value: show(value, formatRoundReais) },
  ];

  return (
    <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-10 border border-default bg-(--border-default) tabular-nums sm:grid-cols-4 xl:grid-cols-7 *:last:max-xl:sm:col-span-2 *:last:max-sm:col-span-2">
      {highlights.map(({ label, value }) => (
        <div key={label} className="bg-card px-4 py-3">
          <dt className="text-caption text-secondary">{label}</dt>
          <dd className="text-section">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

export function ErrorBoundary() {
  const error = useRouteError();
  const unknown = isRouteErrorResponse(error) || error instanceof Response;

  return (
    <>
      <Back />
      <Notice>
        {unknown && error.status === 404 ? (
          "Esta ação não existe"
        ) : (
          <>
            Não foi possível carregar a ação.
            <RetryButton />
          </>
        )}
      </Notice>
    </>
  );
}
