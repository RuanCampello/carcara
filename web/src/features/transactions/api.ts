import type { AssetClass } from "@/features/positions/api";

export type FoundAsset = {
  id: number;
  ticker: string | null;
  name: string;
  class: AssetClass;
  last_close: { price: string; on: string } | null;
  /** how many assets of this class match, including the ones left out */
  matches: number;
};

export type NewTrade = {
  asset_id: number;
  side: "buy" | "sell";
  traded_on: string;
  quantity: string;
  price: string;
  fees: string;
};

export async function searchAssets(
  query: string,
  assetClass: AssetClass | null,
  signal: AbortSignal,
): Promise<FoundAsset[]> {
  const search = new URLSearchParams({ query, ...(assetClass && { class: assetClass }) });
  const response = await fetch(`/api/assets?${search}`, { signal });
  if (!response.ok) throw new Error(`GET /api/assets answered ${response.status}`);
  return response.json();
}

/** false when the API refuses the trade, such as a sale of more than is held */
export async function createTrade(trade: NewTrade) {
  const response = await fetch("/api/trades", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(trade),
  });
  if (!response.ok && response.status !== 422) {
    throw new Error(`POST /api/trades answered ${response.status}`);
  }
  return response.ok;
}
