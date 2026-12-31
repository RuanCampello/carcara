import type { Day, Payout, Stock } from "@/features/stocks/api";

/** by where most of its money is */
export type FundKind = "brick" | "paper" | "funds" | "other";

/** where its money is, in reais */
export type Assets = {
  buildings: number;
  certificates: number;
  funds: number;
  letters: number;
  cash: number;
  others: number;
};

export type Month = {
  starts_on: string;
  equity: number;
  units: number;
  book_per_unit: number;
  holders: number | null;
};

/** in reais, with what was spent below zero */
export type Results = {
  buildings: number;
  papers: number;
  cash: number;
  expenses: number;
  administration_fee: number;
  performance_fee: number;
  result: number;
  distributed: number;
};

/** when the contracts end and what adjusts them, as parts of the revenue */
export type Leases = {
  within_1_year: number;
  within_2_years: number;
  within_3_years: number;
  later: number;
  open_ended: number;
  igpm: number;
  inpc: number;
  ipca: number;
  incc: number;
};

export type Building = {
  name: string;
  address: string;
  state: string | null;
  /** in square metres */
  area: number;
  /** null when what CVM has is not what the manager tells */
  vacancy: number | null;
  /** of the revenue of the fund */
  share: number;
  tenants: { sector: string | null; share: number }[];
};

export type Quarter = {
  ends_on: string;
  results: Results | null;
  leases: Leases | null;
  buildings: Building[];
  deals: { is_sale: boolean; name: string; area: number }[];
};

/** in percent, as the manager tells them */
export type Vacancy = { month: string; physical: number | null; financial: number | null };

export type RateIndex = "cdi" | "ipca" | "igpm" | "tr" | "fixed";

export type Backing =
  | "sale"
  | "lease"
  | "debenture"
  | "commercial_note"
  | "bank_credit"
  | "home_equity"
  | "financing"
  | "other";

export type Certificate = {
  issuer: string;
  class: string | null;
  /** the spread is in percent a year */
  rate: { index: RateIndex; spread: number | null } | null;
  matures_on: string | null;
  backing: Backing;
  rating: string | null;
  /** in years */
  duration: number | null;
  /** the part of what is owed that was due and not paid */
  overdue: number | null;
};

export type Paper = {
  kind: "certificate" | "fund" | "letter" | "other";
  issuer: string;
  name: string;
  cetip: string | null;
  issue: string;
  series: string;
  matures_on: string | null;
  value: number;
  certificate: Certificate | null;
};

export type FundPeer = {
  ticker: string;
  segment: string | null;
  equity: number;
  price_to_book: number;
  dividend_yield: number | null;
  /** in percent */
  vacancy: number | null;
  liquidity: number;
  holders: number | null;
};

export type Fund = {
  id: number;
  ticker: string;
  name: string;
  about: {
    kind: FundKind;
    segment: string | null;
    management: string | null;
    term: string | null;
    administrator: string | null;
    started_on: string | null;
    reported_on: string;
    assets: Assets;
  } | null;
  /** since when all it paid is known, null while nothing is */
  payouts_since: string | null;
  payouts: Payout[];
  liquidity: number | null;
  splits: Stock["splits"];
  days: Day[];
  /** the earliest first, like the quarters and the vacancies */
  months: Month[];
  quarters: Quarter[];
  vacancies: Vacancy[];
  /** the largest first */
  papers: Paper[];
  peers: FundPeer[];
};

export async function fetchFund(ticker: string, signal?: AbortSignal): Promise<Fund> {
  const response = await fetch(`/api/funds/${encodeURIComponent(ticker)}`, { signal });
  if (!response.ok) throw new Response(null, { status: response.status });
  return response.json();
}
