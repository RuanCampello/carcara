import { useState } from "react";
import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Notice, RetryButton, Title } from "@/components/page";
import { AllocationLayers } from "@/features/positions/allocation-layers";
import { fetchFigures, fetchHoldings } from "@/features/positions/api";
import { exampleHoldings } from "@/features/positions/example";
import { buildPortfolio, findPosition } from "@/features/positions/portfolio";
import { PositionDrawer } from "@/features/positions/position-drawer";
import { PositionsTable } from "@/features/positions/positions-table";
import { useLiveHoldings } from "@/features/positions/use-live-holdings";
import { fetchScores } from "@/features/scores/api";
import { fetchTargets } from "@/features/targets/api";
import { IdealAllocation } from "@/features/targets/ideal-allocation";

export async function loader({ request }: LoaderFunctionArgs) {
  const [holdings, targets, scores, figures] = await Promise.all([
    fetchHoldings(request.signal),
    fetchTargets(request.signal),
    fetchScores(request.signal),
    fetchFigures(request.signal),
  ]);
  return { holdings, targets, scores, figures };
}

export function Component() {
  const { holdings: loaded, targets, scores, figures } = useLoaderData<typeof loader>();
  const holdings = useLiveHoldings(loaded);
  const showExample = import.meta.env.DEV && holdings.length === 0;
  const portfolio = buildPortfolio(showExample ? exampleHoldings() : holdings, targets, scores);

  const [detailed, setDetailed] = useState<number | null>(null);
  const [open, setOpen] = useState(false);

  return (
    <>
      <div className="flex items-center justify-between">
        <Title>Posições</Title>
        <IdealAllocation portfolio={portfolio} targets={targets} />
      </div>
      {portfolio.categories.every(({ count }) => count === 0) ? (
        <Notice>Nenhuma posição ainda. Suas compras aparecem aqui.</Notice>
      ) : (
        <>
          {portfolio.value > 0 && <AllocationLayers portfolio={portfolio} />}
          <PositionsTable
            portfolio={portfolio}
            figures={figures.assets}
            past={figures.past}
            onDetail={(id) => {
              setDetailed(id);
              setOpen(true);
            }}
          />
          <PositionDrawer
            detailed={findPosition(portfolio, detailed)}
            holdings={loaded}
            scores={scores}
            open={open}
            onClose={() => setOpen(false)}
          />
        </>
      )}
    </>
  );
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Posições</Title>
      <Notice>
        Não foi possível carregar as posições.
        <RetryButton />
      </Notice>
    </>
  );
}
