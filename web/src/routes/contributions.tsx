import { useState } from "react";
import { Link, useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Notice, RetryButton, Title } from "@/components/page";
import { ClassesAfter } from "@/features/contributions/classes-after";
import { ContributionsByMonth } from "@/features/contributions/contributions-by-month";
import { planPurchases } from "@/features/contributions/plan";
import { applyEdits, Purchases, type Edits } from "@/features/contributions/purchases";
import { fetchHoldings } from "@/features/positions/api";
import { buildPortfolio } from "@/features/positions/portfolio";
import { fetchScores } from "@/features/scores/api";
import { fetchTargets } from "@/features/targets/api";
import { fetchTrades } from "@/features/transactions/api";
import { PRICE_LIMIT } from "@/features/transactions/fields";
import { parseDecimal } from "@/lib/decimal";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const [holdings, targets, scores, trades] = await Promise.all([
    fetchHoldings(signal),
    fetchTargets(signal),
    fetchScores(signal),
    fetchTrades(signal),
  ]);
  return { portfolio: buildPortfolio(holdings, targets, scores), targets, trades };
}

export function Component() {
  const { portfolio, targets, trades } = useLoaderData<typeof loader>();
  const [amount, setAmount] = useState("1.000");
  const [edits, setEdits] = useState<Edits>({});

  if (portfolio.value === 0 || targets.length === 0) {
    return (
      <>
        <Title>Aportes</Title>
        <Notice>
          {portfolio.value === 0
            ? "Nenhuma posição ainda. Depois da primeira compra, esta tela diz onde pôr o próximo aporte."
            : "Para saber onde aportar, diga antes quanto quer ter em cada classe."}
          {portfolio.value > 0 && (
            <Link to="/positions" className="font-medium text-accent">
              Definir a alocação ideal
            </Link>
          )}
        </Notice>
      </>
    );
  }

  const subclasses = portfolio.categories.flatMap((category) => category.subclasses);
  const planned = planPurchases(portfolio, Number(parseDecimal(amount, 2, PRICE_LIMIT)));
  const lines = planned.map((purchase) =>
    applyEdits(
      purchase,
      subclasses.find(({ positions }) => positions.includes(purchase.position))!,
      edits,
    ),
  );

  return (
    <>
      <Title>Aportes</Title>
      <Purchases
        amount={amount}
        onAmount={(text) => {
          setAmount(text);
          setEdits({});
        }}
        lines={lines}
        portfolioValue={portfolio.value}
        onEdit={(id, edit) => setEdits((edits) => ({ ...edits, [id]: { ...edits[id], ...edit } }))}
      />
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ClassesAfter portfolio={portfolio} lines={lines} />
        <ContributionsByMonth trades={trades} />
      </div>
    </>
  );
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Aportes</Title>
      <Notice>
        Não foi possível carregar os aportes.
        <RetryButton />
      </Notice>
    </>
  );
}
