import type { AssetClass } from "@/features/positions/api";

export type Target = { class: AssetClass; percent: string };

export async function fetchTargets(signal: AbortSignal): Promise<Target[]> {
  const response = await fetch("/api/targets", { signal });
  if (!response.ok) throw new Error(`GET /api/targets answered ${response.status}`);
  return response.json();
}

/** replaces every target, and an empty list clears them */
export async function saveTargets(targets: Target[]) {
  const response = await fetch("/api/targets", {
    method: "PUT",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(targets),
  });
  if (!response.ok) throw new Error(`PUT /api/targets answered ${response.status}`);
}
