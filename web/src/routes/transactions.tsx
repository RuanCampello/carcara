import { useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Notice, RetryButton, Title } from "@/components/page";
import { fetchTrades } from "@/features/transactions/api";
import { HistoryTable } from "@/features/transactions/history-table";

export function loader({ request }: LoaderFunctionArgs) {
  return fetchTrades(request.signal);
}

export function Component() {
  const trades = useLoaderData<typeof loader>();

  return (
    <>
      <Title>Lançamentos</Title>
      {trades.length === 0 ? (
        <Notice>Nenhum lançamento ainda. Suas compras e vendas aparecem aqui.</Notice>
      ) : (
        <HistoryTable trades={trades} />
      )}
    </>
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
