import { useState } from "react";
import { Choices } from "@/components/fields";
import { Card } from "@/features/stocks/card";
import { formatRoundReais, formatShare } from "@/lib/format";
import type { Fund, Paper } from "./api";
import { equityOfPapers, issuerOf, paperName, rateOf } from "./credit";
import { sumOf } from "./numbers";
import { Empty, grouped, headClass, largest, rowClass, ShareBars, StackedBar } from "./parts";

const kinds: Record<Paper["kind"], string> = {
  certificate: "CRI",
  fund: "Cotas de FII",
  letter: "LCI",
  other: "Outros",
};
/** how many are in sight before all of them are asked for */
const ROWS = 8;

/** what the fund holds, which only the end of each quarter tells */
export function Portfolio({
  fund,
  pointed,
  onPick,
}: {
  fund: Fund;
  pointed: Paper | null;
  /** only for what has more to tell */
  onPick: (paper: Paper) => void;
}) {
  const present = (Object.keys(kinds) as Paper["kind"][]).filter((kind) =>
    fund.papers.some((paper) => paper.kind === kind),
  );
  const [chosen, setKind] = useState<Paper["kind"]>(present[0]);
  const [all, setAll] = useState(false);
  const kind = present.includes(chosen) ? chosen : present[0];
  const papers = fund.papers.filter((paper) => paper.kind === kind);
  const equity = equityOfPapers(fund);

  return (
    <Card
      title="Carteira"
      className="xl:col-span-8"
      aside={
        present.length > 1 && (
          <Choices
            legend="O que o fundo tem"
            options={
              Object.fromEntries(present.map((kind) => [kind, kinds[kind]])) as Record<
                Paper["kind"],
                string
              >
            }
            value={kind}
            onChange={setKind}
          />
        )
      }
    >
      {papers.length === 0 ? (
        <Empty>O fundo não informa</Empty>
      ) : (
        <div className="-my-2 max-h-130 overflow-auto scheme-dark">
          <table className="w-full min-w-150 whitespace-nowrap tabular-nums">
            <thead className="sticky top-0 bg-card">
              <tr className={`${headClass} text-left *:nth-last-[-n+2]:text-right`}>
                <th>Papel</th>
                {kind === "certificate" && (
                  <>
                    <th>Taxa</th>
                    <th>Vence</th>
                    <th>Classe</th>
                  </>
                )}
                <th>Valor</th>
                <th>Do patrimônio</th>
              </tr>
            </thead>
            <tbody>
              {(all ? papers : papers.slice(0, ROWS)).map((paper, index) => (
                <tr
                  key={index}
                  data-pointed={paper === pointed || undefined}
                  data-pick={paper.certificate !== null || undefined}
                  onClick={() => paper.certificate && onPick(paper)}
                  className={`${rowClass} *:nth-last-[-n+2]:text-right data-pick:cursor-pointer data-pick:hover:bg-raised data-pointed:bg-accent-20 data-pointed:text-primary data-pointed:hover:bg-accent-20`}
                >
                  <td className="max-w-70 truncate font-semibold text-primary">
                    {paperName(paper)}
                  </td>
                  {kind === "certificate" && (
                    <>
                      <td>{rateOf(paper)}</td>
                      <td>{paper.matures_on?.slice(0, 4) ?? "–"}</td>
                      <td>{paper.certificate?.class ?? "–"}</td>
                    </>
                  )}
                  <td>{formatRoundReais(paper.value)}</td>
                  <td>{equity ? formatShare(paper.value / equity) : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {papers.length > ROWS && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="cursor-pointer self-start text-caption font-semibold text-accent hover:underline"
        >
          {all ? "Ver menos" : `Ver os ${papers.length} papéis`}
        </button>
      )}
    </Card>
  );
}

export function Division({ fund: { about, papers } }: { fund: Fund }) {
  const { assets } = about!;
  const parts = [
    { label: "Imóveis", share: assets.buildings },
    { label: "CRI", share: assets.certificates },
    { label: "Cotas de FII", share: assets.funds },
    { label: "LCI", share: assets.letters },
    { label: "Caixa e títulos públicos", share: assets.cash },
    { label: "Outros", share: assets.others },
  ];
  const total = sumOf(parts, ({ share }) => Math.max(share, 0));
  const certificates = papers.filter(({ kind }) => kind === "certificate");
  const lent = sumOf(certificates, ({ value }) => value);
  const issuers = largest(
    grouped(
      certificates,
      issuerOf,
      ({ value }) => value / lent,
    ),
    4,
  ).filter(({ isRest }) => !isRest);

  return (
    <Card title="Divisão da carteira" className="xl:col-span-4">
      <StackedBar
        parts={largest(
          parts.map(({ label, share }) => ({ label, share: share / total })),
          5,
        ).filter(({ share }) => share >= 0.0005)}
      />
      {issuers.length > 0 && (
        <div className="flex flex-col gap-3">
          <h3 className="font-semibold">Maiores emissores de CRI</h3>
          <ShareBars parts={issuers} />
        </div>
      )}
    </Card>
  );
}
