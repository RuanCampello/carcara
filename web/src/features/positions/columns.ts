import type { IndicatorKey } from "@/features/stocks/api";
import { describe, formatIndicator } from "@/features/stocks/indicators";
import {
  formatDate,
  formatExactChange,
  formatExactShare,
  formatFactor,
  formatQuantity,
  formatReais,
} from "@/lib/format";
import type { AssetClass, Figures } from "./api";
import { daysToCash, formatLiquidity } from "./liquidity";
import type { Position } from "./portfolio";

/** a position with everything that a column may show about it */
export type Row = { position: Position; class: AssetClass; colour: string; figures?: Figures };

export type Column = {
  label: string;
  group: (typeof columnGroups)[number];
  hint?: string;
  /** what it is ordered by, null when there is nothing to show */
  valueOf: (row: Row) => number | null;
  format: (value: number) => string;
  /** what stands for it while values are hidden, for what tells how much someone has */
  mask?: string;
  /** the least it takes, when its heading is shorter than what is under it */
  width?: number;
  /** the same for several positions together, when that means something */
  ofMany?: (rows: Row[]) => number | null;
};

export const columnGroups = ["Posição", "Rentabilidade e risco", "Proventos", "Fundamentos"] as const;

const REAIS = "R$\u00a0••••";

const amount = (valueOf: Column["valueOf"]) => ({
  valueOf,
  ofMany: (rows: Row[]) => sumOf(rows, valueOf),
  format: formatReais,
  mask: REAIS,
  width: 112,
});

const figure = (pick: (figures: Figures) => number | null) => (row: Row) =>
  row.figures && row.position.hasPrice ? pick(row.figures) : null;

/** what a unit paid in 12 months over one of its prices */
const yieldOver = (priceOf: (position: Position) => number | null) => (row: Row) => {
  const price = priceOf(row.position);
  const paid = row.figures?.paid_per_unit;
  return price && paid ? paid / price : null;
};

/** turns the days since 1970 back into a date */
const formatDay = (day: number) => formatDate(new Date(day * DAY).toISOString().slice(0, 10));
const DAY = 86_400_000;
const dayOf = (date: string | null | undefined) => (date ? Date.parse(date) / DAY : null);

const indicatorKeys = [
  "price_to_earnings",
  "price_to_growth",
  "price_to_growth_and_yield",
  "price_to_book",
  "ev_to_ebitda",
  "price_to_sales",
  "earnings_per_unit",
  "book_per_unit",
  "return_on_equity",
  "return_on_invested_capital",
  "net_margin",
  "ebitda_margin",
  "net_debt_to_ebitda",
  "net_debt_to_equity",
  "payout",
  "revenue_growth",
  "profit_growth",
] as const satisfies IndicatorKey[];

const own = {
  quantity: {
    label: "Quantidade",
    group: "Posição",
    valueOf: ({ position }) => position.quantity,
    format: formatQuantity,
    mask: "••••",
  },
  average_price: {
    label: "Preço médio",
    group: "Posição",
    valueOf: ({ position }) => position.averagePrice,
    format: formatReais,
  },
  last_price: {
    label: "Preço atual",
    group: "Posição",
    valueOf: ({ position }) => position.lastPrice,
    format: formatReais,
  },
  cost: { label: "Valor investido", group: "Posição", ...amount(({ position }) => position.cost) },
  score: {
    label: "Nota",
    group: "Posição",
    valueOf: ({ position }) => position.score && position.score.value / position.score.max,
    format: formatExactShare,
  },
  liquidity: {
    label: "Liquidez",
    group: "Posição",
    hint: "Em quantos dias úteis o dinheiro cai depois da venda",
    valueOf: ({ position, class: assetClass, figures }) => {
      const days = daysToCash(assetClass, position.quantity !== null, figures?.liquidity_days);
      return days === undefined ? null : (days ?? Infinity);
    },
    width: 112,
    format: (days) => formatLiquidity(days === Infinity ? null : days) ?? "–",
  },
  first_bought: {
    label: "Primeira compra",
    group: "Posição",
    valueOf: ({ figures }) => dayOf(figures?.first_bought_on),
    format: formatDay,
  },
  maturity: {
    label: "Vencimento",
    group: "Posição",
    valueOf: ({ figures }) => dayOf(figures?.matures_on),
    format: formatDay,
  },
  change: {
    label: "Retorno",
    group: "Rentabilidade e risco",
    hint: "Quanto o preço subiu ou caiu sobre o seu preço médio, sem os proventos",
    valueOf: ({ position }) => position.change,
    ofMany: changeOf,
    format: formatExactChange,
  },
  gain: {
    label: "Valorização",
    group: "Rentabilidade e risco",
    hint: "O retorno em reais, sem os proventos",
    ...amount(({ position }) => (position.hasPrice ? position.value - position.cost : null)),
  },
  time_weighted: {
    label: "TWR",
    group: "Rentabilidade e risco",
    hint: "Quanto o ativo rendeu desde a sua primeira compra, com proventos, sem contar quando e quanto você aportou",
    valueOf: figure((figures) => figures.time_weighted),
    format: formatExactChange,
  },
  money_weighted: {
    label: "TIR",
    group: "Rentabilidade e risco",
    hint: "Quanto o seu dinheiro rendeu desde a primeira compra, com proventos, contando quando e quanto você aportou",
    valueOf: figure((figures) => figures.money_weighted),
    format: formatExactChange,
  },
  sharpe: {
    label: "Sharpe",
    group: "Rentabilidade e risco",
    hint: "Quanto rendeu acima do CDI para cada ponto de volatilidade, em 12 meses",
    valueOf: figure((figures) => figures.sharpe),
    format: formatFactor,
  },
  volatility: {
    label: "Volatilidade",
    group: "Rentabilidade e risco",
    hint: "Quanto o preço oscila em um ano, pelos últimos 12 meses",
    valueOf: figure((figures) => figures.volatility),
    format: formatExactShare,
  },
  dividend_yield: {
    label: "Dividend yield",
    group: "Proventos",
    hint: "Proventos de 12 meses sobre o preço atual",
    valueOf: yieldOver(({ lastPrice }) => lastPrice),
    format: formatExactShare,
  },
  yield_on_cost: {
    label: "Yield on cost",
    group: "Proventos",
    hint: "Proventos de 12 meses sobre o seu preço médio",
    valueOf: yieldOver(({ averagePrice }) => averagePrice),
    format: formatExactShare,
  },
  received_lately: {
    label: "Proventos em 12 meses",
    group: "Proventos",
    hint: "O que você recebeu, já sem impostos",
    ...amount(({ figures }) => (figures ? Number(figures.received_lately) : null)),
  },
  received: {
    label: "Proventos recebidos",
    group: "Proventos",
    hint: "O que você recebeu desde a primeira compra, já sem impostos",
    ...amount(({ figures }) => (figures ? Number(figures.received) : null)),
  },
} satisfies Record<string, Column>;

export type ColumnKey = keyof typeof own | (typeof indicatorKeys)[number];

/** what can be added to the table, in the order it is offered */
export const columns = {
  ...own,
  ...Object.fromEntries(
    indicatorKeys.map((key): [string, Column] => [
      key,
      {
        label: describe(key).label,
        group: "Fundamentos",
        hint: describe(key).hint,
        valueOf: ({ figures }) => figures?.indicators?.[key] ?? null,
        format: (value) => formatIndicator(key, value),
      },
    ]),
  ),
} as Record<ColumnKey, Column>;

export const columnKeys = Object.keys(columns) as ColumnKey[];

export const models: { label: string; keys: ColumnKey[] }[] = [
  {
    label: "Padrão",
    keys: ["quantity", "average_price", "last_price", "change", "score"],
  },
  {
    label: "Proventos",
    keys: ["dividend_yield", "yield_on_cost", "received_lately", "received", "payout"],
  },
  {
    label: "Fundamentos",
    keys: [
      "price_to_earnings",
      "price_to_growth",
      "price_to_book",
      "ev_to_ebitda",
      "return_on_equity",
      "net_margin",
      "net_debt_to_ebitda",
    ],
  },
  { label: "Rentabilidade", keys: ["cost", "gain", "change", "time_weighted", "money_weighted", "sharpe"] },
];

/** the gain over the cost of what has a price */
function changeOf(rows: Row[]) {
  const priced = rows.filter(({ position }) => position.hasPrice);
  const cost = sumOf(priced, ({ position }) => position.cost);
  const value = sumOf(priced, ({ position }) => position.value);
  return cost && value !== null ? value / cost - 1 : null;
}

function sumOf(rows: Row[], valueOf: Column["valueOf"]) {
  const values = rows.map(valueOf).filter((value) => value !== null);
  return values.length > 0 ? values.reduce((sum, value) => sum + value, 0) : null;
}
