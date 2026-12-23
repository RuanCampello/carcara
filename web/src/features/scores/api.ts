import type { AssetClass } from "@/features/positions/api";

/** a yes or no question about every asset of a class, worth its weight in the score */
export type Criterion = { id: number; class: AssetClass; label: string; weight: number };

export type NewCriterion = Omit<Criterion, "id">;

export type Scores = {
  criteria: Criterion[];
  /** the pairs whose answer is yes */
  met: { criterion_id: number; asset_id: number }[];
};

export async function fetchScores(signal: AbortSignal): Promise<Scores> {
  const response = await fetch("/api/scores", { signal });
  if (!response.ok) throw new Error(`GET /api/scores answered ${response.status}`);
  return response.json();
}

export function createCriteria(criteria: NewCriterion[]) {
  return send("POST", "/api/criteria", criteria);
}

export function updateCriterion({ id, label, weight }: Criterion) {
  return send("PUT", `/api/criteria/${id}`, { label, weight });
}

export function deleteCriterion(id: number) {
  return send("DELETE", `/api/criteria/${id}`);
}

export function saveAnswer(criterionId: number, assetId: number, met: boolean) {
  return send("PUT", `/api/criteria/${criterionId}/answers/${assetId}`, { met });
}

async function send(method: string, path: string, body?: unknown) {
  const response = await fetch(path, {
    method,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`${method} ${path} answered ${response.status}`);
}
