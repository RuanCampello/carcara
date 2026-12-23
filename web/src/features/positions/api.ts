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

export type Holding = {
  asset: { id: number; ticker: string | null; name: string; class: AssetClass };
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
