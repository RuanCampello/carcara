import type { Asset } from "@/features/positions/api";

/** how much of what the portfolio returned came from an asset, where 0.05 is 5 points */
export type Contribution = { asset: Asset; points: number };

/** largest first */
export async function fetchContributions(signal: AbortSignal): Promise<Contribution[]> {
  const response = await fetch("/api/history/contributions", { signal });
  if (!response.ok) throw new Error(`GET /api/history/contributions answered ${response.status}`);
  return response.json();
}
