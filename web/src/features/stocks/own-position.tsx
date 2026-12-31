import { PlusIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { Money } from "@/components/money";
import { sumNet, type Payment } from "@/features/income/income";
import type { Asset, Holding } from "@/features/positions/api";
import { TransactionDialog } from "@/features/transactions/new-transaction";
import { localToday } from "@/lib/day";
import {
  formatChange,
  formatExactShare,
  formatQuantity,
  formatReais,
  formatShortDate,
} from "@/lib/format";
import type { Day, Stock } from "./api";
import { Card, Fact } from "./card";

/** what the user has of the stock, or a way to register the first purchase */
export function OwnPosition({
  stock,
  holding,
  payments,
  traded,
}: {
  stock: Stock;
  holding: Holding | undefined;
  payments: Payment[];
  /** whether it was ever bought */
  traded: boolean;
}) {
  const { id, ticker, name, days, periods } = stock;
  const last = days[days.length - 1];
  const today = localToday();
  const received = sumNet(payments.filter(({ pay_date }) => pay_date && pay_date <= today));
  const coming = payments.filter(({ pay_date }) => pay_date && pay_date > today);
  const next = coming.map(({ pay_date }) => pay_date!).sort()[0];

  if (!holding || Number(holding.quantity) === 0) {
    return (
      <NoPosition
        asset={{ id, ticker, name, class: "stock", product: null }}
        last={last}
        text={traded ? "Você não tem mais esta ação" : "Nenhuma compra registrada"}
        received={traded && payments.length > 0 ? received : null}
      />
    );
  }

  const { quantity, average_price, cost, value, gain } = holding;
  const paid = periods[0]?.paid ?? null;
  const signed = gain === null ? null : `${Number(gain) > 0 ? "+" : ""}${formatReais(Number(gain))}`;

  return (
    <Card title="Sua posição" className="xl:col-span-4">
      <p className="-mt-3 text-title tabular-nums">
        <Money>{formatReais(Number(value ?? cost))}</Money>
      </p>
      <dl className="-my-2">
        <Fact label="Quantidade">
          <Money mask="••••">{formatQuantity(Number(quantity))}</Money>
        </Fact>
        <Fact label="Preço médio">{average_price ? formatReais(Number(average_price)) : "–"}</Fact>
        <Fact label="Valorização">
          {signed === null ? (
            "–"
          ) : (
            <>
              <Money>{signed}</Money> ({formatChange(Number(gain) / Number(cost))})
            </>
          )}
        </Fact>
        <Fact label="Proventos recebidos">
          <Money>{formatReais(received)}</Money>
        </Fact>
        <Fact label="Yield sobre o custo">
          {paid !== null && Number(average_price) > 0
            ? formatExactShare(paid / Number(average_price))
            : "–"}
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

/** in place of the position in what the user does not have */
export function NoPosition({
  asset,
  last,
  text,
  received,
}: {
  asset: Asset;
  last: Day | undefined;
  text: string;
  /** null when it never paid the user */
  received: number | null;
}) {
  const [adding, setAdding] = useState(false);

  return (
    <Card title="Sua posição" className="self-start xl:col-span-4">
      <p className="text-secondary">{text}</p>
      {received !== null && (
        <dl>
          <Fact label="Proventos recebidos">
            <Money>{formatReais(received)}</Money>
          </Fact>
        </dl>
      )}
      <button
        type="button"
        onClick={() => setAdding(true)}
        className="flex h-9 cursor-pointer items-center justify-center gap-2 rounded-6 bg-accent font-semibold text-on-accent"
      >
        <PlusIcon size={16} weight="bold" />
        Lançamento
      </button>
      {adding && (
        <TransactionDialog
          asset={{ ...asset, last_close: last ? { price: String(last.price), on: last.on } : null }}
          onClose={() => setAdding(false)}
        />
      )}
    </Card>
  );
}
