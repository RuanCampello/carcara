import type { Asset, Product } from "@/features/positions/api";
import type { SearchedClass } from "./types";

export type FoundAsset = Asset & {
  last_close: { price: string; on: string } | null;
  /** how many assets of this class match, including the ones left out */
  matches: number;
  /** the ticker it used to have, when that is what was searched for */
  former: string | null;
};

/** a registered CDB or alike that still has money in it */
export type FixedIncome = {
  asset: Asset;
  matures_on: string;
  /** what was put in and not redeemed yet, without what it earned */
  invested: string;
};

/** what was agreed with whoever issued a CDB or alike */
export type Agreement = {
  issuer: string;
  yield: "cdi_percent" | "cdi_plus" | "ipca_plus" | "fixed";
  rate: string;
  matures_on: string;
  /** null when it only pays at maturity */
  liquidity_days: number | null;
};

export type NewFixedIncome = Agreement & {
  product: Product;
  applied_on: string;
  amount: string;
};

export type NewTrade = {
  asset_id: number;
  side: "buy" | "sell";
  traded_on: string;
  quantity: string;
  price: string;
  fees: string;
};

/** money taken out of an asset without units, along with what it earned */
export type NewRedemption = {
  asset_id: number;
  redeemed_on: string;
  /** null to take out everything */
  amount: string | null;
};

export async function searchAssets(
  query: string,
  assetClass: SearchedClass | null,
  signal: AbortSignal,
): Promise<FoundAsset[]> {
  const search = new URLSearchParams({ query, ...(assetClass && { class: assetClass }) });
  const response = await fetch(`/api/assets?${search}`, { signal });
  if (!response.ok) throw new Error(`GET /api/assets answered ${response.status}`);
  return response.json();
}

export type Trade = Omit<NewTrade, "asset_id"> & { id: number; asset: Asset };

export async function fetchTrades(signal: AbortSignal): Promise<Trade[]> {
  const response = await fetch("/api/trades", { signal });
  if (!response.ok) throw new Error(`GET /api/trades answered ${response.status}`);
  return response.json();
}

/** what became, or would become, of each trade of a statement of B3 */
export type ImportReport = {
  added: number;
  /** new payments for lent shares */
  lending: number;
  known: number;
  derivatives: number;
  /** of stocks and the like in the statement about fixed income, which another one has */
  listed: number;
  /** the first day of the statement */
  since: string | null;
  /** of what was bought before the statement starts, which are left out */
  earlier_sales: number;
  /** what those sales were of */
  earlier: string[];
  unknown_tickers: string[];
  /** sold more than was bought, so nothing of them is saved */
  uncovered_tickers: string[];
  /** with transactions typed in the same days that are not in the statement */
  typed: string[];
  /** movements that are not read yet */
  unrecognised: string[];
  /** left out until the user tells what they pay */
  titles: UnansweredTitle[];
};

/** a CDB or alike as B3 tells it, without what it pays or when it matures */
export type UnansweredTitle = {
  code: string;
  product: Product;
  issuer: string;
  applied_on: string;
  amount: string;
};

export type TitleAnswer = Agreement & { code: string };

/** answers null when the file is not such a statement */
export async function importStatement(
  file: File,
  preview: boolean,
  titles: TitleAnswer[] = [],
): Promise<ImportReport | null> {
  const options = new URLSearchParams({
    filename: file.name,
    preview: String(preview),
    titles: JSON.stringify(titles),
  });
  const response = await fetch(`/api/imports?${options}`, { method: "POST", body: file });
  if (response.status === 422) return null;
  if (!response.ok) throw new Error(`POST /api/imports answered ${response.status}`);
  return response.json();
}

type CorporateEventDetails = {
  /** what the user says a bonus was declared to be worth */
  unit_cost: string | null;
  /** what the user received for the leftover */
  auctioned: string | null;
};

/** a split or bonus that changed how many units the user held */
export type CorporateEvent = CorporateEventDetails & {
  id: number;
  asset: Asset;
  kind: "split" | "reverse_split" | "bonus";
  ex_date: string;
  held: string;
  /** whole units held after it */
  left: string;
  /** the fraction of a unit that B3 auctioned */
  leftover: string;
  declared_cost: string | null;
};

export async function fetchCorporateEvents(signal: AbortSignal): Promise<CorporateEvent[]> {
  const response = await fetch("/api/corporate-events", { signal });
  if (!response.ok) throw new Error(`GET /api/corporate-events answered ${response.status}`);
  return response.json();
}

/** an asset that was still held when it matured, and what it paid back before taxes */
export type Maturity = {
  asset: Asset;
  on: string;
  quantity: string;
  amount: string | null;
};

export async function fetchMaturities(signal: AbortSignal): Promise<Maturity[]> {
  const response = await fetch("/api/maturities", { signal });
  if (!response.ok) throw new Error(`GET /api/maturities answered ${response.status}`);
  return response.json();
}

export function completeCorporateEvent(id: number, details: CorporateEventDetails) {
  return send("PUT", `/api/corporate-events/${id}`, {
    unit_cost: details.unit_cost || null,
    auctioned: details.auctioned || null,
  });
}

export async function fetchFixedIncome(signal: AbortSignal): Promise<FixedIncome[]> {
  const response = await fetch("/api/fixed-income", { signal });
  if (!response.ok) throw new Error(`GET /api/fixed-income answered ${response.status}`);
  return response.json();
}

export function createFixedIncome(fixedIncome: NewFixedIncome) {
  return send("POST", "/api/fixed-income", fixedIncome);
}

export function createTrade(trade: NewTrade) {
  return send("POST", "/api/trades", trade);
}

/** saves every trade, or none of them when one is refused */
export function createTrades(trades: NewTrade[]) {
  return send("POST", "/api/trades/batch", trades);
}

export function updateTrade(id: number, trade: NewTrade) {
  return send("PUT", `/api/trades/${id}`, trade);
}

/** what is held of an asset without units on a day, before taxes and as if `replaced` did not exist */
export async function fetchRedeemable(
  assetId: number,
  date: string,
  replaced: number | undefined,
  signal: AbortSignal,
): Promise<number> {
  const search = new URLSearchParams({
    asset_id: String(assetId),
    redeemed_on: date,
    ...(replaced !== undefined && { replaced: String(replaced) }),
  });
  const response = await fetch(`/api/redemptions?${search}`, { signal });
  if (!response.ok) throw new Error(`GET /api/redemptions answered ${response.status}`);
  return Number(await response.json());
}

export function createRedemption(redemption: NewRedemption) {
  return send("POST", "/api/redemptions", redemption);
}

export function updateRedemption(id: number, redemption: NewRedemption) {
  return send("PUT", `/api/redemptions/${id}`, redemption);
}

export function deleteTrade(id: number) {
  return send("DELETE", `/api/trades/${id}`);
}

/** answers the status: 201 or 204 when done, 404 when the trade is gone, 422 when it is refused */
async function send(
  method: string,
  path: string,
  body?: NewTrade | NewTrade[] | NewRedemption | NewFixedIncome | CorporateEventDetails,
) {
  const response = await fetch(path, {
    method,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (![201, 204, 404, 422].includes(response.status)) {
    throw new Error(`${method} ${path} answered ${response.status}`);
  }
  return response.status;
}
