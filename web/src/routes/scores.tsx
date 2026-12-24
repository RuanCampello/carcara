import { useState } from "react";
import { useLoaderData, useRevalidator, type LoaderFunctionArgs } from "react-router";
import { Choices } from "@/components/fields";
import { Notice, RetryButton, Title } from "@/components/page";
import { fetchHoldings, type AssetClass } from "@/features/positions/api";
import { buildPortfolio } from "@/features/positions/portfolio";
import { fetchScores, saveAnswer, type Scores } from "@/features/scores/api";
import { CriteriaList } from "@/features/scores/criteria-list";
import { ScoreTable } from "@/features/scores/score-table";
import { fetchTargets } from "@/features/targets/api";

export async function loader({ request }: LoaderFunctionArgs) {
  const [holdings, targets, scores] = await Promise.all([
    fetchHoldings(request.signal),
    fetchTargets(request.signal),
    fetchScores(request.signal),
  ]);
  return { holdings, targets, scores };
}

export function Component() {
  const { holdings, targets, scores } = useLoaderData<typeof loader>();
  const { revalidate } = useRevalidator();
  /** the answers on their way to the server, shown as if they were already there */
  const [sending, setSending] = useState<(Scores["met"][number] & { met: boolean })[]>([]);
  const [failed, setFailed] = useState(false);
  const [chosen, setChosen] = useState<AssetClass | null>(null);
  const [pointed, setPointed] = useState<number | null>(null);

  const met = sending.reduce((met, { met: yes, ...answer }) => {
    const others = met.filter((other) => !isSame(other, answer));
    return yes ? [...others, answer] : others;
  }, scores.met);
  const portfolio = buildPortfolio(holdings, targets, { ...scores, met });
  const subclasses = portfolio.categories
    .flatMap((category) => category.subclasses)
    .filter(({ class: of, positions }) => positions.length > 0 && !of.startsWith("fixed"));
  const subclass = subclasses.find((subclass) => subclass.class === chosen) ?? subclasses[0];

  if (!subclass) {
    return (
      <>
        <Title>Notas</Title>
        <Notice>Nenhum ativo para dar nota ainda. Suas compras aparecem aqui.</Notice>
      </>
    );
  }

  const criteria = scores.criteria.filter((criterion) => criterion.class === subclass.class);

  const answer = async (criterion_id: number, asset_id: number, met: boolean) => {
    const answer = { criterion_id, asset_id, met };
    setFailed(false);
    setSending((sending) => [...sending, answer]);
    try {
      await saveAnswer(criterion_id, asset_id, met);
      await revalidate();
    } catch {
      setFailed(true);
    }
    setSending((sending) => sending.filter((other) => other !== answer));
  };

  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-y-2">
        <Title>Notas</Title>
        <Choices<string>
          legend="Classe"
          options={Object.fromEntries(subclasses.map((subclass) => [subclass.class, subclass.label]))}
          value={subclass.class}
          onChange={(assetClass) => setChosen(assetClass as AssetClass)}
        />
      </div>
      {failed && (
        <p role="alert" className="rounded-6 border border-strong bg-raised px-3.5 py-2.5">
          Não foi possível salvar a resposta. Tente de novo.
        </p>
      )}
      <div className="flex flex-col gap-4 lg:flex-row lg:items-start">
        <CriteriaList
          key={`criteria ${subclass.class}`}
          assetClass={subclass.class}
          criteria={criteria}
          active={pointed}
        />
        <ScoreTable
          key={subclass.class}
          subclass={subclass}
          criteria={criteria}
          met={met}
          onAnswer={answer}
          onPoint={setPointed}
        />
      </div>
    </>
  );
}

export function ErrorBoundary() {
  return (
    <>
      <Title>Notas</Title>
      <Notice>
        Não foi possível carregar as notas.
        <RetryButton />
      </Notice>
    </>
  );
}

function isSame(a: Scores["met"][number], b: Scores["met"][number]) {
  return a.criterion_id === b.criterion_id && a.asset_id === b.asset_id;
}
