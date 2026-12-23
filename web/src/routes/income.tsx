import { useState } from "react";
import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { MonthBars } from "@/components/month-bars";
import { Money } from "@/components/money";
import { Figure, Notice, RetryButton, Title } from "@/components/page";
import { Accumulated } from "@/features/income/accumulated";
import { fetchIncome } from "@/features/income/api";
import { Calendar } from "@/features/income/calendar";
import { byMonth, paidIn, sumNet, toPayment } from "@/features/income/income";
import { ByKind, TopPayers } from "@/features/income/rankings";
import { fetchHoldings } from "@/features/positions/api";
import { localToday } from "@/features/transactions/fields";
import { formatReais, formatShare, formatWholeReais } from "@/lib/format";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const [income, holdings] = await Promise.all([fetchIncome(signal), fetchHoldings(signal)]);
  // the only classes whose income is known
  const payers = holdings.filter(({ asset }) => asset.class === "stock" || asset.class === "fii");
  return {
    payments: income.map(toPayment),
    cost: payers.reduce((sum, { cost }) => sum + Number(cost), 0),
  };
}

export function Component() {
  const { payments, cost } = useLoaderData<typeof loader>();
  const today = localToday();
  const [thisYear, thisMonth] = today.split("-").map(Number);
  const [shown, setShown] = useState(thisYear * 12 + thisMonth - 1);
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
  const amounts = byMonth(payments, year);
  const monthsOver = year < thisYear ? 12 : year === thisYear ? thisMonth : 0;

  return (
    <>
      <div className="flex items-end justify-between">
        <Title>Proventos</Title>
        <dl className="flex gap-9 tabular-nums">
          <Figure label={`Recebido em ${year}`}>
            <Money>{formatReais(received)}</Money>
          </Figure>
          <Figure label={`Previsto em ${year}`}>
            <Money>{formatReais(total - received)}</Money>
          </Figure>
          {monthsOver > 0 && (
            <Figure label="Média mensal">
              <Money>{formatReais(received / monthsOver)}</Money>
            </Figure>
          )}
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
      {total > 0 && (
        <div key={year} className="grid grid-cols-2 gap-4">
          <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
            <header className="flex items-center justify-between">
              <h2 className="text-section">Proventos em {year}</h2>
              <p className="text-caption text-secondary">Mês a mês</p>
            </header>
            <p className="text-number tabular-nums">
              <Money>{formatReais(total)}</Money>
            </p>
            <MonthBars amounts={amounts} highlighted={month} format={formatWholeReais} />
          </section>
          <Accumulated amounts={amounts} year={year} currentMonth={monthsOver} />
          <TopPayers payments={ofYear} year={year} />
          <ByKind payments={ofYear} />
        </div>
      )}
    </>
  );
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
