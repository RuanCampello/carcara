import type { ReactNode } from "react";
import { useLoaderData, useRevalidator, type LoaderFunctionArgs } from "react-router";
import { AllocationLayers } from "@/features/positions/allocation-layers";
import { fetchHoldings } from "@/features/positions/api";
import { exampleHoldings } from "@/features/positions/example";
import { buildPortfolio } from "@/features/positions/portfolio";
import { PositionsTable } from "@/features/positions/positions-table";

export async function loader({ request }: LoaderFunctionArgs) {
  const holdings = await fetchHoldings(request.signal);
  const showExample = import.meta.env.DEV && holdings.length === 0;
  return buildPortfolio(showExample ? exampleHoldings() : holdings);
}

export function Component() {
  const portfolio = useLoaderData<typeof loader>();

  return (
    <>
      <Title />
      {portfolio.categories.length === 0 ? (
        <Notice>Nenhuma posição ainda. Suas compras aparecem aqui.</Notice>
      ) : (
        <>
          {portfolio.value > 0 && <AllocationLayers portfolio={portfolio} />}
          <PositionsTable portfolio={portfolio} />
        </>
      )}
    </>
  );
}

export function ErrorBoundary() {
  const { revalidate, state } = useRevalidator();

  return (
    <>
      <Title />
      <Notice>
        Não foi possível carregar as posições.
        <button
          type="button"
          disabled={state === "loading"}
          onClick={revalidate}
          className="h-11 cursor-pointer rounded-6 border border-strong px-4 font-bold text-primary"
        >
          Tentar de novo
        </button>
      </Notice>
    </>
  );
}

function Title() {
  return <h1 className="flex h-11 items-center text-title">Posições</h1>;
}

function Notice({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-4 rounded-10 border border-default bg-card px-5 py-12 text-secondary">
      {children}
    </div>
  );
}
