import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Notice, RetryButton, Title } from "@/components/page";
import { fetchCorporateEvents, fetchMaturities, fetchTrades } from "@/features/transactions/api";
import { HistoryTable } from "@/features/transactions/history-table";
import { ImportTransactions } from "@/features/transactions/import-dialog";

export function loader({ request }: LoaderFunctionArgs) {
  return Promise.all([
    fetchTrades(request.signal),
    fetchCorporateEvents(request.signal),
    fetchMaturities(request.signal),
  ]);
}

export function Component() {
  const [trades, events, maturities] = useLoaderData<typeof loader>();

  return (
    <div className="flex h-[calc(100dvh-(--spacing(27)))] flex-col gap-4 xl:h-[calc(100dvh-(--spacing(31)))]">
      <div className="flex justify-between">
        <Title>Lançamentos</Title>
        <ImportTransactions />
      </div>
      {trades.length === 0 ? (
        <Notice>Nenhum lançamento ainda. Suas compras e vendas aparecem aqui.</Notice>
      ) : (
        <HistoryTable trades={trades} events={events} maturities={maturities} />
      )}
    </div>
  );
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Lançamentos</Title>
      <Notice>
        Não foi possível carregar os lançamentos.
        <RetryButton />
      </Notice>
    </>
  );
}
