import type { indicators } from "./indicators";

export type IndicatorKey = keyof typeof indicators;

export type Indicators = Record<IndicatorKey, number | null>;

/** what a company earned over a period and had at the end of it, in reais */
export type Amounts = {
  revenue: number;
  ebitda: number;
  profit: number;
  cash: number;
  debt: number;
  equity: number;
};

export type Period = Amounts & {
  /** null for twelve months that are not a year of the company */
  year: number | null;
  ends_on: string;
  /** what each share paid, null until it is known */
  paid: number | null;
  indicators: Indicators;
};

export type Peer = { ticker: string; name: string; value: number; indicators: Indicators };

/** a day, or the last one of a week when it is more than a year ago */
export type Day = {
  on: string;
  price: number;
  /** what one real became since the first day, with all it paid and gave put back in, after taxes */
  growth: number;
  /** what a share had paid and given until then, after taxes */
  paid: number;
  /** how many times more the growth is with the rights to buy new shares sold and put back in */
  rights_growth: number;
  /** what the rights of a share had been worth until then */
  rights: number;
  cdi: number;
  /** in points, unknown before 1997 */
  ibovespa: number | null;
  ipca: number;
};

/** `amount` is negative for what the businesses of a company sold to each other */
export type Source = { name: string; amount: number };

export type Breakdown = { period: string; by_business: Source[]; by_region: Source[] };

export type Payout = {
  record_date: string;
  pay_date: string | null;
  is_jcp: boolean;
  per_unit: number;
};

export type Stock = {
  id: number;
  ticker: string;
  name: string;
  about: {
    name: string;
    sector: string | null;
    subsector: string | null;
    segment: string | null;
    founded_on: string | null;
    employees: number | null;
    /** people, then companies, then funds and the like */
    investors: number | null;
    corporate_investors: number | null;
    institutional_investors: number | null;
    /** in percent */
    free_float: number | null;
    shares: number | null;
    reported_on: string | null;
    shareholders: { name: string; percent: number }[];
    documents: { delivered_on: string; subject: string; url: string }[];
  } | null;
  is_bank: boolean;
  payouts_known: boolean;
  /** the earliest first */
  payouts: Payout[];
  /** how much of it is traded on an average day, in reais */
  liquidity: number | null;
  /** each share became `ratio` shares, which the prices already account for */
  splits: { ex_date: string; ratio: number }[];
  days: Day[];
  /** as of now, then each year, the latest first */
  periods: Period[];
  /** the twelve months up to each of the last quarters, the latest first */
  trailing: Period[];
  /** each by itself, the earliest first */
  quarters: (Amounts & { ends_on: string })[];
  /** where the revenue came from, the latest period first, only of some companies */
  revenues: Breakdown[];
  /** itself and others of the same subsector, the largest first */
  peers: Peer[];
};

export async function fetchStock(ticker: string, signal?: AbortSignal): Promise<Stock> {
  const response = await fetch(`/api/companies/${encodeURIComponent(ticker)}`, { signal });
  if (!response.ok) throw new Response(null, { status: response.status });
  return response.json();
}

export async function fetchPeer(ticker: string): Promise<Peer | undefined> {
  const response = await fetch(`/api/companies?${new URLSearchParams({ tickers: ticker })}`);
  if (!response.ok) throw new Error(`GET /api/companies answered ${response.status}`);
  const peers: Peer[] = await response.json();
  return peers[0];
}
