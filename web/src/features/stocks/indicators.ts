import { formatExactShare, formatFactor, formatReais } from "@/lib/format";
import type { IndicatorKey, Indicators, Peer, Period, Stock } from "./api";

type Indicator = { label: string; hint: string; percent?: true };

export const indicators = {
  dividend_yield: { label: "Dividend yield", hint: "Proventos de 12 meses sobre o preço", percent: true },
  price_to_earnings: { label: "P/L", hint: "Preço sobre o lucro por ação" },
  price_to_growth: { label: "PEG", hint: "P/L sobre o crescimento anual do lucro em 5 anos" },
  price_to_growth_and_yield: {
    label: "PEGY",
    hint: "P/L sobre o crescimento anual do lucro em 5 anos mais o dividend yield",
  },
  price_to_book: { label: "P/VP", hint: "Preço sobre o patrimônio por ação" },
  ev_to_ebitda: { label: "EV/EBITDA", hint: "Valor de mercado mais dívida líquida, sobre o EBITDA" },
  ev_to_ebit: { label: "EV/EBIT", hint: "Valor de mercado mais dívida líquida, sobre o EBIT" },
  price_to_ebitda: { label: "P/EBITDA", hint: "Valor de mercado sobre o EBITDA" },
  price_to_ebit: { label: "P/EBIT", hint: "Valor de mercado sobre o EBIT" },
  price_to_sales: { label: "P/Receita", hint: "Valor de mercado sobre a receita" },
  price_to_assets: { label: "P/Ativo", hint: "Valor de mercado sobre os ativos" },
  price_to_working_capital: {
    label: "P/Capital de giro",
    hint: "Valor de mercado sobre o ativo circulante menos o passivo circulante",
  },
  book_per_unit: { label: "VPA", hint: "Patrimônio por ação" },
  earnings_per_unit: { label: "LPA", hint: "Lucro de 12 meses por ação" },
  net_debt_to_equity: { label: "Dív. líq./PL", hint: "Dívida menos caixa, sobre o patrimônio" },
  net_debt_to_ebitda: { label: "Dív. líq./EBITDA", hint: "Dívida menos caixa, sobre o EBITDA" },
  net_debt_to_ebit: { label: "Dív. líq./EBIT", hint: "Dívida menos caixa, sobre o EBIT" },
  debt_to_equity: { label: "Dív. bruta/PL", hint: "Dívida sobre o patrimônio" },
  equity_to_assets: { label: "PL/Ativos", hint: "Patrimônio sobre os ativos" },
  current_ratio: { label: "Liquidez corrente", hint: "Ativo circulante sobre o passivo circulante" },
  gross_margin: { label: "Margem bruta", hint: "Lucro bruto sobre a receita", percent: true },
  ebitda_margin: { label: "Margem EBITDA", hint: "EBITDA sobre a receita", percent: true },
  ebit_margin: { label: "Margem EBIT", hint: "EBIT sobre a receita", percent: true },
  net_margin: { label: "Margem líquida", hint: "Lucro líquido sobre a receita", percent: true },
  asset_turnover: { label: "Giro do ativo", hint: "Receita sobre os ativos" },
  payout: { label: "Payout", hint: "Proventos sobre o lucro", percent: true },
  return_on_equity: { label: "ROE", hint: "Lucro sobre o patrimônio", percent: true },
  return_on_invested_capital: {
    label: "ROIC",
    hint: "EBIT depois de impostos, sobre patrimônio mais dívida líquida",
    percent: true,
  },
  return_on_capital_employed: {
    label: "ROCE",
    hint: "EBIT sobre os ativos menos o passivo circulante",
    percent: true,
  },
  return_on_assets: { label: "ROA", hint: "Lucro sobre os ativos", percent: true },
  revenue_growth: { label: "Receita 5 anos", hint: "Crescimento da receita por ano", percent: true },
  profit_growth: { label: "Lucro 5 anos", hint: "Crescimento do lucro por ano", percent: true },
} satisfies Record<string, Indicator>;

const keys = Object.keys(indicators) as IndicatorKey[];
const between = (first: IndicatorKey, last: IndicatorKey) =>
  keys.slice(keys.indexOf(first), keys.indexOf(last) + 1);

export const groups = [
  { label: "Preço", keys: between("dividend_yield", "earnings_per_unit") },
  { label: "Dívida", keys: between("net_debt_to_equity", "current_ratio") },
  { label: "Eficiência", keys: between("gross_margin", "payout") },
  { label: "Rentabilidade e crescimento", keys: between("return_on_equity", "profit_growth") },
];

/** as many as the history of an indicator goes back, counting the current one */
const SHOWN = 10;

export function describe(key: IndicatorKey): Indicator {
  return indicators[key];
}

export function formatIndicator(key: IndicatorKey, value: number | null) {
  if (value === null) return "–";
  if (describe(key).percent) return formatExactShare(value);
  return key === "book_per_unit" || key === "earnings_per_unit"
    ? formatReais(value)
    : formatFactor(value);
}

const shortNumber = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 2 });

/** without the zeros that a line of a chart does not need */
export function formatTick(key: IndicatorKey, tick: number) {
  return describe(key).percent ? `${shortNumber.format(tick * 100)}%` : shortNumber.format(tick);
}

/** the current one and the years before it */
export function lately(periods: Period[]) {
  return periods.slice(0, SHOWN);
}

/** for a chart or an average, without the P/L of a loss, which says nothing */
export function telling(key: IndicatorKey, { indicators }: { indicators: Indicators }) {
  const value = indicators[key];
  return key === "price_to_earnings" && value !== null && value <= 0 ? null : value;
}

export function known(key: IndicatorKey, of: { indicators: Indicators }[]) {
  return of.map((one) => telling(key, one)).filter((value) => value !== null);
}

export function averageOf(key: IndicatorKey, periods: Period[]) {
  const values = known(key, periods);
  return values.length > 0 ? values.reduce((sum, value) => sum + value, 0) / values.length : null;
}

export function medianOf(key: IndicatorKey, peers: Peer[]) {
  const values = known(key, peers).sort((a, b) => a - b);
  if (values.length < 2) return null;
  const middle = values.length >> 1;
  return values.length % 2 === 1 ? values[middle] : (values[middle - 1] + values[middle]) / 2;
}

/** turns "2026-09-30" into "3T26" */
export function quarterLabel(date: string) {
  return `${Math.ceil(Number(date.slice(5, 7)) / 3)}T${date.slice(2, 4)}`;
}

/** in the order of a chart, without the last twelve months when they are the last year itself */
export function reported(stock: Stock) {
  const [now, ...years] = stock.periods;
  if (!now) return [];
  const isYear = years[0]?.ends_on === now.ends_on;
  return (isYear ? years : stock.periods).toReversed();
}
