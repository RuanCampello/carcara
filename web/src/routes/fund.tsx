import { CaretLeftIcon } from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";
import {
  isRouteErrorResponse,
  Link,
  useLoaderData,
  useRevalidator,
  useRouteError,
  type LoaderFunctionArgs,
} from "react-router";
import { Notice, RetryButton } from "@/components/page";
import { AboutFund, Fees, Holders } from "@/features/funds/about";
import { fetchFund, type Fund, type Paper } from "@/features/funds/api";
import { Buildings } from "@/features/funds/buildings";
import { formatRate, qualityOf } from "@/features/funds/credit";
import {
  BackingCard,
  CreditQuality,
  CreditShape,
  Overdue,
} from "@/features/funds/credit-quality";
import { criteriaOf } from "@/features/funds/criteria";
import { IncomeGoal } from "@/features/funds/income-goal";
import { FundIndicators } from "@/features/funds/indicators-card";
import {
  Adjustments,
  Deals,
  LeaseEnds,
  RentSplit,
  States,
  VacancyCard,
} from "@/features/funds/leases";
import { lastOf, lastPayout, simulatedOf, yearsOf } from "@/features/funds/numbers";
import { OwnUnits } from "@/features/funds/own-position";
import { formatCount, Highlight } from "@/features/funds/parts";
import { Payouts } from "@/features/funds/payouts";
import { Peers } from "@/features/funds/peers";
import { Division, Portfolio } from "@/features/funds/portfolio";
import { FundPrice } from "@/features/funds/price";
import {
  EarnedAndPaid,
  Income,
  Issues,
  PriceToBook,
  Yield,
} from "@/features/funds/results";
import { fetchIncome } from "@/features/income/api";
import { toPayment } from "@/features/income/income";
import { fetchHoldings } from "@/features/positions/api";
import { CriteriaCard } from "@/features/stocks/criteria";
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
  const [fund, holdings, trades, income] = await Promise.all([
    fetchFund(params.ticker!, signal),
    fetchHoldings(signal),
    fetchTrades(signal),
    fetchIncome(signal),
  ]);
  return {
    fund,
    holding: holdings.find(({ asset }) => asset.id === fund.id),
    trades: trades.filter(({ asset }) => asset.id === fund.id),
    income: income.filter(({ asset }) => asset.id === fund.id),
  };
}

export function Component() {
  const { fund, holding, trades, income } = useLoaderData<typeof loader>();
  const { ticker, days, about } = fund;
  const simulated = simulatedOf(fund);

  return (
    // what was typed or opened for one fund means nothing for the next
    <div key={ticker} className="flex flex-col gap-4">
      <Heading fund={fund} />
      <Highlights fund={fund} />
      <Row>
        {days.length > 1 ? (
          <FundPrice fund={fund} trades={trades} />
        ) : (
          <div className="xl:col-span-8">
            <Notice>Este fundo ainda não tem preços</Notice>
          </div>
        )}
        <OwnUnits
          fund={fund}
          holding={holding}
          payments={income.map(toPayment)}
          traded={trades.length > 0}
        />
      </Row>
      <Row>
        <Payouts fund={fund} />
        <IncomeGoal fund={fund} quantity={Number(holding?.quantity ?? 0)} />
      </Row>
      {about ? about.kind === "brick" ? <Brick fund={fund} /> : <Paperwork fund={fund} /> : <Missing />}
      {simulated.payouts_known && simulated.days.length > 1 && (
        <Simulator
          stock={simulated}
          fund={{
            fetchOther: async (ticker) => simulatedOf(await fetchFund(ticker)),
            paying: lastPayout(fund),
          }}
        />
      )}
      {about && (
        <>
          <Row>
            <Peers fund={fund} />
            <CriteriaCard criteria={criteriaOf(fund)} />
          </Row>
          <Row>
            <Holders fund={fund} />
            {about.kind === "brick" ? <States fund={fund} /> : <Fees fund={fund} />}
            <AboutFund fund={fund} />
          </Row>
        </>
      )}
      <FundIndicators fund={fund} />
    </div>
  );
}

function Brick({ fund }: { fund: Fund }) {
  return (
    <>
      <Buildings fund={fund} />
      <Row>
        <VacancyCard fund={fund} />
        <RentSplit fund={fund} />
      </Row>
      <Row>
        <Income fund={fund} />
        <LeaseEnds fund={fund} />
      </Row>
      <Row>
        <PriceToBook fund={fund} />
        <Yield fund={fund} />
        <EarnedAndPaid fund={fund} />
      </Row>
      <Row>
        <Adjustments fund={fund} />
        <Deals fund={fund} />
        <Issues fund={fund} />
      </Row>
    </>
  );
}

function Paperwork({ fund }: { fund: Fund }) {
  const [picked, setPicked] = useState<Paper | null>(null);
  const quality = qualityOf(fund);

  return (
    <>
      <Row>
        <Portfolio fund={fund} pointed={picked} onPick={setPicked} />
        <Division fund={fund} />
      </Row>
      {quality && (
        <>
          <CreditQuality fund={fund} quality={quality} picked={picked} onPick={setPicked} />
          <Row>
            <CreditShape quality={quality} />
          </Row>
          <Row>
            <BackingCard quality={quality} />
            <Overdue quality={quality} />
          </Row>
        </>
      )}
      {/* some of these have a few buildings too */}
      <Buildings fund={fund} />
      <Row>
        <Income fund={fund} />
        <Issues fund={fund} />
      </Row>
      <Row>
        <PriceToBook fund={fund} />
        <Yield fund={fund} />
        <EarnedAndPaid fund={fund} />
      </Row>
    </>
  );
}

/** what the fund told CVM comes after the prices, so it asks until it is there */
function Missing() {
  const { revalidate } = useRevalidator();
  useEffect(() => {
    const timer = setInterval(revalidate, ASK_AGAIN);
    return () => clearInterval(timer);
  }, [revalidate]);

  return <Notice>Este fundo não tem informes na CVM, ou eles ainda não foram carregados</Notice>;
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

function Heading({ fund: { ticker, name, days } }: { fund: Fund }) {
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

function Highlights({ fund }: { fund: Fund }) {
  const { about, months, liquidity, vacancies } = fund;
  const [now] = yearsOf(fund);
  const month = lastOf(months);
  const vacancy = lastOf(vacancies);
  const quality = about?.kind === "brick" ? null : qualityOf(fund);
  const show = (value: number | null | undefined, format: (value: number) => string) =>
    value == null ? "–" : format(value);
  const ofHundred = (value: number) => formatShare(value / 100);

  const highlights = [
    { label: "Último rendimento", value: show(lastPayout(fund), formatReais) },
    { label: "DY em 12 meses", value: show(now?.dividendYield, formatShare) },
    { label: "P/VP", value: show(now?.priceToBook, formatFactor) },
    ...(about?.kind === "brick"
      ? [
          { label: "Vacância física", value: show(vacancy?.physical, ofHundred) },
          { label: "Vacância financeira", value: show(vacancy?.financial, ofHundred) },
        ]
      : [
          { label: "Taxa média dos CRI", value: quality ? formatRate(quality) : "–" },
          { label: "Parcelas vencidas", value: show(quality?.overdue, formatShare) },
        ]),
    { label: "Patrimônio", value: show(month?.equity, formatRoundReais) },
    { label: "Cotistas", value: show(month?.holders, formatCount) },
    { label: "Liquidez diária", value: show(liquidity, formatRoundReais) },
  ];

  return (
    <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-10 border border-default bg-(--border-default) tabular-nums sm:grid-cols-4 xl:grid-cols-8">
      {highlights.map((highlight) => (
        <Highlight key={highlight.label} {...highlight} />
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
          "Este fundo não existe"
        ) : (
          <>
            Não foi possível carregar o fundo.
            <RetryButton />
          </>
        )}
      </Notice>
    </>
  );
}
