import { Money } from "@/components/money";
import { sumNet, type Payment } from "@/features/income/income";
import type { Holding } from "@/features/positions/api";
import { Card, Fact } from "@/features/stocks/card";
import { NoPosition } from "@/features/stocks/own-position";
import { localToday } from "@/lib/day";
import {
  formatChange,
  formatExactShare,
  formatQuantity,
  formatReais,
  formatShortDate,
} from "@/lib/format";
import type { Fund } from "./api";
import { lastOf, lastPayout, paidBetween, yearsBefore } from "./numbers";

export function OwnUnits({
  fund,
  holding,
  payments,
  traded,
}: {
  fund: Fund;
  holding: Holding | undefined;
  payments: Payment[];
  /** whether it was ever bought */
  traded: boolean;
}) {
  const { id, ticker, name, days } = fund;
  const today = localToday();
  const yearAgo = yearsBefore(today, 1);
  const paid = payments.filter(({ pay_date }) => pay_date && pay_date <= today);

  if (!holding || Number(holding.quantity) === 0) {
    return (
      <NoPosition
        asset={{ id, ticker, name, class: "fii", product: null }}
        last={lastOf(days)}
        text={traded ? "Você não tem mais este fundo" : "Nenhuma compra registrada"}
        received={traded && paid.length > 0 ? sumNet(paid) : null}
      />
    );
  }

  const { average_price, cost, value, gain } = holding;
  const quantity = Number(holding.quantity);
  const payout = lastPayout(fund);
  const yearly = paidBetween(fund, yearAgo, today);
  const received = sumNet(paid.filter(({ pay_date }) => pay_date! > yearAgo));
  const coming = payments.filter(({ pay_date }) => pay_date && pay_date > today);
  const next = coming.map(({ pay_date }) => pay_date!).sort()[0];

  return (
    <Card title="Sua posição" className="xl:col-span-4">
      <p className="-mt-3 text-title tabular-nums">
        <Money>{formatReais(Number(value ?? cost))}</Money>
      </p>
      <dl className="-my-2">
        <Fact label="Cotas">
          <Money mask="••••">{formatQuantity(quantity)}</Money>
        </Fact>
        <Fact label="Preço médio">{average_price ? formatReais(Number(average_price)) : "–"}</Fact>
        <Fact label="Valorização">
          {gain === null ? (
            "–"
          ) : (
            <>
              <Money>{`${Number(gain) > 0 ? "+" : ""}${formatReais(Number(gain))}`}</Money> (
              {formatChange(Number(gain) / Number(cost))})
            </>
          )}
        </Fact>
        <Fact label="Renda por mês">
          {payout === null ? "–" : <Money>{formatReais(quantity * payout)}</Money>}
        </Fact>
        <Fact label="Yield sobre o custo">
          {yearly !== null && Number(average_price) > 0
            ? formatExactShare(yearly / Number(average_price))
            : "–"}
        </Fact>
        <Fact label="Recebido em 12 meses">
          <Money>{formatReais(received)}</Money>
        </Fact>
        {next && (
          <Fact label={`A receber em ${formatShortDate(next)}`}>
            <Money>
              {formatReais(sumNet(coming.filter(({ pay_date }) => pay_date === next)))}
            </Money>
          </Fact>
        )}
      </dl>
    </Card>
  );
}
