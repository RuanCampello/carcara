import { useState } from "react";
import { Choices, Field } from "@/components/fields";
import { Money } from "@/components/money";
import { Card, Fact } from "@/features/stocks/card";
import { parseDecimal } from "@/lib/decimal";
import { formatQuantity, formatReais, formatThousands, formatWholeShare } from "@/lib/format";
import type { Fund } from "./api";
import { lastOf, lastPayout } from "./numbers";
import { Empty } from "./parts";

const goals = { magic: "Magic number", income: "Meta" };
const LIMIT = 1_000_000_000;
/** further than this says nothing */
const LONGEST = 12 * 60;

/** how many units it takes for them to buy one more each month, or to pay what the user wants */
export function IncomeGoal({ fund, quantity }: { fund: Fund; quantity: number }) {
  const [goal, setGoal] = useState<keyof typeof goals>("magic");
  const [incomeText, setIncomeText] = useState("1.000,00");
  const [monthlyText, setMonthlyText] = useState("500,00");

  const price = lastOf(fund.days)?.price ?? null;
  const payout = lastPayout(fund);
  const typedIncome = parseDecimal(incomeText, 2, LIMIT);
  const typedMonthly = parseDecimal(monthlyText, 2, LIMIT);
  const monthly = Number(typedMonthly ?? 0);

  return (
    <Card
      title="Renda"
      className="xl:col-span-4"
      aside={
        <Choices
          legend="O que alcançar"
          hint="Magic number é quantas cotas pagam uma cota nova por mês"
          options={goals}
          value={goal}
          onChange={setGoal}
        />
      }
    >
      {!price || !payout ? (
        <Empty>Sem o último rendimento não dá para calcular</Empty>
      ) : (
        <Progress
          wanted={Math.max(
            Math.ceil((goal === "magic" ? price : Number(typedIncome ?? 0)) / payout - 1e-9),
            1,
          )}
          isMagic={goal === "magic"}
          {...{ price, payout, quantity, monthly }}
        />
      )}
      <div className="mt-auto grid grid-cols-2 gap-3">
        {goal === "income" && (
          <Field
            label="Renda por mês"
            prefix="R$"
            inputMode="decimal"
            value={incomeText}
            onChange={(event) => setIncomeText(event.target.value)}
            help={typedIncome === null && "Número inválido"}
          />
        )}
        <Field
          label="Aporte por mês"
          hint="Os rendimentos também compram cotas"
          prefix="R$"
          inputMode="decimal"
          value={monthlyText}
          onChange={(event) => setMonthlyText(event.target.value)}
          help={typedMonthly === null && "Número inválido"}
        />
      </div>
    </Card>
  );
}

function Progress({
  wanted,
  isMagic,
  price,
  payout,
  quantity,
  monthly,
}: {
  wanted: number;
  isMagic: boolean;
  price: number;
  payout: number;
  quantity: number;
  monthly: number;
}) {
  const reached = quantity >= wanted;
  const every = Math.floor(quantity / wanted) + 1;
  const missing = (reached ? every * wanted : wanted) - quantity;
  const months = monthsUntil(quantity + missing, { price, payout, quantity, monthly });

  return (
    <div className="flex flex-col gap-3">
      <p className="flex flex-wrap items-baseline gap-x-2.5 tabular-nums">
        <strong className="text-title">
          {formatQuantity(wanted)} {wanted === 1 ? "cota" : "cotas"}
        </strong>
        <span className="text-caption text-secondary">{formatReais(wanted * price)}</span>
      </p>
      <span aria-hidden className="flex h-2 overflow-hidden rounded-3 bg-track">
        <span
          style={{ width: `${Math.min(quantity / wanted, 1) * 100}%` }}
          className="rounded-3 bg-accent transition-[width] duration-300 group-data-[values=hidden]/app:hidden"
        />
      </span>
      <dl className="-mb-2">
        <Fact label="Você tem">
          <Money mask="••••">{`${formatQuantity(quantity)} (${formatWholeShare(quantity / wanted)})`}</Money>
        </Fact>
        <Fact
          label={
            reached && isMagic
              ? `Para ${every} cotas por mês`
              : reached
                ? `Para ${every} vezes a meta`
                : "Faltam"
          }
        >
          <Money mask="••••">
            {`${reached ? "mais " : ""}${formatQuantity(missing)} ${missing === 1 ? "cota" : "cotas"}, ${formatReais(missing * price)}`}
          </Money>
        </Fact>
        {reached && isMagic && (
          <Fact label="Sua renda compra">
            <Money mask="••••">
              {`${formatThousands(((quantity * payout) / price) * 1000)} cotas por mês`}
            </Money>
          </Fact>
        )}
        <Fact label="Chega em">
          <span className="text-accent">
            <Money mask="••••">{formatMonths(months)}</Money>
          </span>
        </Fact>
      </dl>
    </div>
  );
}

/** buying whole units each month with what comes in, at the price and payment of today */
function monthsUntil(
  wanted: number,
  { price, payout, quantity, monthly }: Record<"price" | "payout" | "quantity" | "monthly", number>,
) {
  let units = quantity;
  let cash = 0;
  for (let month = 0; month <= LONGEST; month += 1) {
    if (units >= wanted) return month;
    cash += monthly + units * payout;
    const bought = Math.floor(cash / price);
    units += bought;
    cash -= bought * price;
  }
  return null;
}

function formatMonths(months: number | null) {
  if (months === null) return "mais de 60 anos";
  if (months < 24) return months === 1 ? "1 mês" : `${months} meses`;
  const [years, rest] = [Math.floor(months / 12), months % 12];
  return rest === 0 ? `${years} anos` : `${years} anos e ${rest} ${rest === 1 ? "mês" : "meses"}`;
}
