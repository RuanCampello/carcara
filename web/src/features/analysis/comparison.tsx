import type { ReactNode } from "react";
import type { Snapshot } from "@/features/dashboard/api";
import { changeOf, startOf } from "@/features/dashboard/returns";
import { formatExactChange, formatFactor, formatShare } from "@/lib/format";
import { riskOf, type Curve } from "./risk";

const spans = { "1 mês": 1, "6 meses": 6, "1 ano": 12 };

/** what the portfolio and the indices returned in the last months */
export function Scoreboard({ history, curves }: { history: Snapshot[]; curves: Curve[] }) {
  const starts = Object.values(spans).map((months) => startOf(history, months));

  return (
    <ComparisonTable
      title="Placar contra os índices"
      columns={[...Object.keys(spans), "Tudo"]}
      rows={curves.map((curve) => {
        const latest = curve.growth[curve.growth.length - 1];
        return {
          curve,
          cells: [
            ...starts.map((start) =>
              start === -1 ? null : formatExactChange(changeOf(curve.growth[start], latest)),
            ),
            formatExactChange(latest - 1),
          ],
        };
      })}
    />
  );
}

export function RiskTable({ history, curves }: { history: Snapshot[]; curves: Curve[] }) {
  return (
    <ComparisonTable
      title="Risco"
      columns={["Volatilidade", "Sharpe", "Pior queda", "Beta Ibov"]}
      rows={curves.map((curve) => {
        const risk = riskOf(curve, history);
        return {
          curve,
          cells: risk
            ? [
                formatShare(risk.volatility),
                risk.sharpe && formatFactor(risk.sharpe),
                formatShare(risk.worstFall),
                risk.beta === null ? null : formatFactor(risk.beta),
              ]
            : [null, null, null, null],
        };
      })}
    />
  );
}

function ComparisonTable({
  title,
  columns,
  rows,
}: {
  title: string;
  columns: string[];
  rows: { curve: Curve; cells: ReactNode[] }[];
}) {
  return (
    <section className="flex flex-col gap-3 rounded-10 border border-default bg-card p-5">
      <h2 className="text-section">{title}</h2>
      <div className="overflow-x-auto scheme-dark">
        <table className="w-full text-right tabular-nums">
          <thead className="text-caption text-secondary">
            <tr>
              <th className="sr-only">Nome</th>
              {columns.map((column) => (
                <th key={column} className="h-9 px-2 font-normal last:pr-3">
                  {column}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map(({ curve: { name, own }, cells }, index) => (
              <tr
                key={name}
                data-own={own}
                style={{ animationDelay: `${index * 40}ms` }}
                className="border-b border-default transition-colors last:border-0 hover:bg-raised data-own:bg-accent-20 data-own:font-semibold motion-safe:animate-unfold"
              >
                <th scope="row" className="h-9 rounded-l-6 px-3 text-left font-medium">
                  {name}
                </th>
                {cells.map((cell, column) => (
                  <td key={columns[column]} className="px-2 last:rounded-r-6 last:pr-3">
                    {cell ?? "–"}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
