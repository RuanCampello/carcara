import type { Snapshot } from "@/features/dashboard/api";
import type { Income } from "@/features/income/api";
import type { Indicators } from "@/features/stocks/api";
import type { CorporateEvent, Trade } from "@/features/transactions/api";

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
  /** the day of the prices or indices behind the value */
  valued_on: string | null;
};

export async function fetchHoldings(signal: AbortSignal): Promise<Holding[]> {
  const response = await fetch("/api/positions", { signal });
  if (!response.ok) throw new Error(`GET /api/positions answered ${response.status}`);
  return response.json();
}

/** what the table can tell about a position, besides what it is worth */
export type Figures = {
  asset_id: number;
  time_weighted: number;
  money_weighted: number | null;
  /** of the last 12 months, like the next two */
  volatility: number | null;
  sharpe: number | null;
  /** what a unit paid, held then or not, before taxes */
  paid_per_unit: number;
  /** what the user was paid until today, after taxes */
  received: string;
  received_lately: string;
  first_bought_on: string | null;
  matures_on: string | null;
  /** null when it only pays at maturity */
  liquidity_days: number | null;
  /** only of stocks */
  indicators: Indicators | null;
};

/** each class on each business day since the first trade, with what was sold since */
export type Past = {
  dates: string[];
  cdi: number[];
  classes: Partial<Record<AssetClass, { value: number; bought: number; received: number }[]>>;
};

export async function fetchFigures(
  signal: AbortSignal,
): Promise<{ assets: Figures[]; past: Past }> {
  const response = await fetch("/api/positions/figures", { signal });
  if (!response.ok) throw new Error(`GET /api/positions/figures answered ${response.status}`);
  return response.json();
}

/** a close in the units of today, as if every split and bonus since then had already happened */
export type Close = {
  on: string;
  price: number;
  /** what one real put in it on the first day became, along with what it paid */
  growth: number;
  /** and what it became at the CDI */
  cdi: number;
};

export type PositionDetails = {
  trades: Trade[];
  events: CorporateEvent[];
  income: Income[];
  /** on each business day since the first trade */
  history: Pick<Snapshot, "on" | "value" | "flow" | "growth">[];
  /** of the last 12 months */
  closes: Close[];
  /** what a unit paid in the last 12 months, held then or not, before taxes */
  paid_per_unit: number;
  /** only of fixed income, where the days are null when it only pays at maturity or are unknown */
  term: { matures_on: string; liquidity_days: number | null } | null;
  /** what would be left of it after taxes today, only of fixed income */
  redemption: { value: string; taxes: string; exempt: boolean } | null;
};

export async function fetchDetails(assetId: number, signal: AbortSignal): Promise<PositionDetails> {
  const response = await fetch(`/api/positions/${assetId}`, { signal });
  if (!response.ok) throw new Error(`GET /api/positions/${assetId} answered ${response.status}`);
  return response.json();
}
