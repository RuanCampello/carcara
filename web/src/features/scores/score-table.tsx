import { useState } from "react";
import type { Position, Subclass } from "@/features/positions/portfolio";
import { formatShare, formatWholeShare } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import type { Criterion, Scores } from "./api";
import { ScoreBar } from "./score-bar";

export function ScoreTable({
  subclass,
  criteria,
  met,
  onAnswer,
  onPoint,
}: {
  subclass: Subclass;
  criteria: Criterion[];
  met: Scores["met"];
  onAnswer: (criterionId: number, assetId: number, met: boolean) => void;
  onPoint: (criterionId: number | null) => void;
}) {
  // by score when the class is opened, as rows moving under the pointer would get in the way of answering
  const [order] = useState(() =>
    [...subclass.positions].sort(byScore).map((position) => position.id),
  );
  const rank = ({ id }: Position) => (order.includes(id) ? order.indexOf(id) : order.length);
  const positions = [...subclass.positions].sort((a, b) => rank(a) - rank(b));
  const yes = new Set(met.map(({ criterion_id, asset_id }) => `${criterion_id} ${asset_id}`));
  const max = criteria.reduce((total, { weight }) => total + weight, 0);

  return (
    <section className="min-w-0 flex-1 rounded-10 border border-default bg-card p-5">
      <header className="flex h-5.5 items-center justify-between">
        <h2 className="text-section">{subclass.label} por critério</h2>
        {max > 0 && (
          <p className="text-caption text-secondary">Nota de 0 a {max}, o total dos seus critérios</p>
        )}
      </header>
      <div className="overflow-x-auto pt-3">
        <table className="w-full border-separate border-spacing-0 whitespace-nowrap tabular-nums">
          <thead className="text-caption text-secondary">
            <tr className="h-9 *:border-b *:border-default">
              <th className="pr-4 text-left font-normal">Ativo</th>
              {criteria.map(({ id, label }, index) => (
                <th key={id} title={label} className="w-8 font-normal">
                  {index + 1}
                </th>
              ))}
              <th className="w-full pl-6 text-right font-normal">Nota</th>
              <th className="pl-6 text-right font-normal">Ideal</th>
            </tr>
          </thead>
          <tbody onPointerLeave={() => onPoint(null)}>
            {positions.map((position, index) => (
              <tr
                key={position.id}
                style={appearsAfter(index)}
                className="h-12.5 not-last:*:border-b *:border-default motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]"
              >
                <th title={position.name} className="max-w-52 truncate pr-4 text-left font-semibold">
                  {position.label}
                </th>
                {criteria.map(({ id, label }) => {
                  const checked = yes.has(`${id} ${position.id}`);
                  return (
                    <td key={id} className="px-0.5">
                      <button
                        type="button"
                        role="checkbox"
                        aria-checked={checked}
                        aria-label={`${position.label}: ${label}`}
                        title={label}
                        onClick={() => onAnswer(id, position.id, !checked)}
                        onPointerEnter={() => onPoint(id)}
                        className="flex size-7 cursor-pointer items-center justify-center rounded-6 border border-strong transition-colors duration-150 hover:border-accent aria-checked:border-transparent aria-checked:bg-accent-45 aria-checked:hover:bg-accent-70 not-aria-checked:before:size-0.5 not-aria-checked:before:bg-(--text-secondary)"
                      />
                    </td>
                  );
                })}
                <td className="pl-6 text-right font-bold">
                  {position.score ? (
                    <span className="inline-flex items-center gap-2.5">
                      <ScoreBar score={position.score} className="w-18" />
                      <span className="w-5">{position.score.value}</span>
                    </span>
                  ) : (
                    "–"
                  )}
                </td>
                <td className="pl-6 text-right text-secondary">
                  {position.ideal === null ? "–" : formatShare(position.ideal)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="pt-4 text-secondary">{explainIdeal(subclass)}</p>
    </section>
  );
}

function explainIdeal({ label, ideal, positions }: Subclass) {
  if (positions.length === 0) return "Você ainda não tem ativos desta classe.";
  if (ideal === null) return "Para ver o ideal de cada ativo, defina a alocação ideal em Posições.";
  const within = `dentro dos ${formatWholeShare(ideal)} de ${label}`;
  return positions.some(({ score }) => score?.value)
    ? `O ideal de cada ativo é a parte dele na soma das notas, ${within}.`
    : `Enquanto não há notas, o ideal é igual para todos, ${within}.`;
}

function byScore(a: Position, b: Position) {
  return (b.score?.value ?? 0) - (a.score?.value ?? 0) || a.label.localeCompare(b.label);
}
