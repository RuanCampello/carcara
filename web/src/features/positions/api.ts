export type AssetClass =
  | "stock"
  | "etf"
  | "fii"
  | "fund"
  | "bdr"
  | "fixed_post"
  | "fixed_pre"
  | "fixed_inflation"
  | "crypto";

/** fixed income that each user registers, as opposed to what trades at B3 */
export type Product = "cdb" | "lci" | "lca" | "debenture" | "cri" | "cra";

export type Asset = {
  id: number;
  ticker: string | null;
  name: string;
  class: AssetClass;
  /** only for what the user registers */
  product: Product | null;
};

/** registered fixed income is an amount of money, whose quantity and unit price mean nothing */
export function hasUnits(asset: Asset) {
  return asset.product === null;
}

export type Holding = {
  asset: Asset;
  quantity: string;
  average_price: string | null;
  cost: string;
  last_close: { price: string; on: string } | null;
  value: string | null;
  gain: string | null;
};

export async function fetchHoldings(signal: AbortSignal): Promise<Holding[]> {
  const response = await fetch("/api/positions", { signal });
  if (!response.ok) throw new Error(`GET /api/positions answered ${response.status}`);
  return response.json();
}
