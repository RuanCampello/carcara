import type { Criterion, Scores } from "./api";

/** a block for each criterion, as wide as its weight and filled when the asset meets it */
export function ScoreBlocks({
  assetId,
  criteria,
  met,
}: {
  assetId: number;
  criteria: Criterion[];
  met: Scores["met"];
}) {
  const answered = new Set(
    met.filter(({ asset_id }) => asset_id === assetId).map(({ criterion_id }) => criterion_id),
  );

  return (
    <ul className="flex gap-0.75">
      {criteria.map(({ id, label, weight }, index) => (
        <li
          key={id}
          style={{ flexGrow: weight }}
          data-met={answered.has(id) || undefined}
          data-end={index >= criteria.length / 2 || undefined}
          className="group relative h-8 min-w-0 basis-0 rounded-3 border border-strong bg-track transition-colors duration-300 hover:border-primary data-met:border-transparent data-met:bg-accent data-met:hover:border-primary"
        >
          <span className="pointer-events-none absolute bottom-full left-0 z-10 mb-1.5 w-max max-w-64 rounded-6 border border-strong bg-raised px-3 py-2 text-caption opacity-0 transition-opacity group-hover:opacity-100 group-data-end:right-0 group-data-end:left-auto">
            {label}
            <span className="text-secondary">{answered.has(id) ? ", atende" : ", não atende"}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}
