import type { Asset } from "@/features/positions/api";
import type { Scores } from "./api";

export type Score = { value: number; max: number };

/** the weights of the criteria an asset meets, or null when its class has no criteria */
export function scoreOf({ id, class: assetClass }: Asset, { criteria, met }: Scores): Score | null {
  const asked = criteria.filter((criterion) => criterion.class === assetClass);
  if (asked.length === 0) return null;

  const answered = new Set(
    met.filter(({ asset_id }) => asset_id === id).map(({ criterion_id }) => criterion_id),
  );
  const sum = (part: typeof asked) => part.reduce((total, { weight }) => total + weight, 0);
  return { value: sum(asked.filter(({ id }) => answered.has(id))), max: sum(asked) };
}

/** how much of its class each asset should be: its part in the sum of the scores, or an equal one without any */
export function partsByScore(scores: (Score | null)[]) {
  const total = scores.reduce((total, score) => total + (score?.value ?? 0), 0);
  return scores.map((score) => (total > 0 ? (score?.value ?? 0) / total : 1 / scores.length));
}
