import { sharpeOf, volatilityOf } from "@/features/analysis/risk";
import { internalReturn } from "@/features/dashboard/returns";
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
import type { AssetClass, Figures, Past } from "./api";
import { daysToCash, formatLiquidity } from "./liquidity";
import { daysOf, lastYear } from "./past";
import type { Position } from "./portfolio";

/** a position with everything that a column may show about it */
export type Row = { position: Position; class: AssetClass; colour: string; figures?: Figures };

/** several positions together, and the past of their classes */
export type Group = { rows: Row[]; classes: AssetClass[]; past: Past };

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
  ofMany?: (group: Group) => number | null;
  /** whether `ofMany` leaves out the positions without a value */
  partial?: true;
};

export const columnGroups = ["Posição", "Rentabilidade e risco", "Proventos", "Fundamentos"] as const;

const REAIS = "R$\u00a0••••";

const amount = (valueOf: Column["valueOf"]) => ({
  valueOf,
  ofMany: ({ rows }: Group) => sumOf(rows, valueOf),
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

/** the same for many, over the sum of what they are worth or cost */
const yieldOfMany = (amountOf: (position: Position) => number) => ({ rows }: Group) => {
  const units = rows.filter(({ position, figures }) => figures && position.hasPrice && position.quantity);
  const paid = sumOf(units, ({ position, figures }) => position.quantity! * figures!.paid_per_unit);
  const amount = sumOf(units, ({ position }) => amountOf(position));
  return paid && amount ? paid / amount : null;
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

/**
 * of many companies as if they were a single one, which takes dividing what is held by each
 * multiple: an average of the multiples would let a tiny profit weigh more than all the others
 */
const indicatorsOfMany: Partial<Record<IndicatorKey, Column["ofMany"]>> = {
  ...Object.fromEntries(
    (
      [
        "price_to_earnings",
        "price_to_growth",
        "price_to_growth_and_yield",
        "price_to_book",
        "price_to_sales",
      ] as const
    ).map((key) => [
      key,
      ({ rows }: Group) => {
        const known = knownOf(rows, [key]);
        const earned = known && sumOf(known, behind(key));
        return earned ? sumOf(known, ({ position }) => position.value)! / earned : null;
      },
    ]),
  ),
  return_on_equity: profitOver("price_to_book"),
  net_margin: profitOver("price_to_sales"),
};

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
    ofMany: ({ past, classes }) => {
      const last = daysOf(past, classes).at(-1);
      return last ? last.growth - 1 : null;
    },
    format: formatExactChange,
  },
  money_weighted: {
    label: "TIR",
    group: "Rentabilidade e risco",
    hint: "Quanto o seu dinheiro rendeu desde a primeira compra, com proventos, contando quando e quanto você aportou",
    valueOf: figure((figures) => figures.money_weighted),
    ofMany: ({ past, classes }) => {
      const days = daysOf(past, classes);
      return days.length > 0 ? internalReturn(days) : null;
    },
    format: formatExactChange,
  },
  sharpe: {
    label: "Sharpe",
    group: "Rentabilidade e risco",
    hint: "Quanto rendeu acima do CDI para cada ponto de volatilidade, em 12 meses. Nas classes, só conta desde a sua primeira compra",
    valueOf: figure((figures) => figures.sharpe),
    ofMany: ({ rows, past, classes }) => {
      if (!swings(rows)) return null;
      const days = lastYear(daysOf(past, classes));
      return sharpeOf(days.map(({ growth }) => growth), days.map(({ cdi }) => cdi));
    },
    format: formatFactor,
  },
  volatility: {
    label: "Volatilidade",
    group: "Rentabilidade e risco",
    hint: "Quanto o preço oscila em um ano, pelos últimos 12 meses. Nas classes, só conta desde a sua primeira compra",
    valueOf: figure((figures) => figures.volatility),
    ofMany: ({ rows, past, classes }) =>
      swings(rows) ? volatilityOf(lastYear(daysOf(past, classes)).map(({ growth }) => growth)) : null,
    format: formatExactShare,
  },
  dividend_yield: {
    label: "Dividend yield",
    group: "Proventos",
    hint: "Proventos de 12 meses sobre o preço atual",
    valueOf: yieldOver(({ lastPrice }) => lastPrice),
    ofMany: yieldOfMany(({ value }) => value),
    format: formatExactShare,
  },
  yield_on_cost: {
    label: "Yield on cost",
    group: "Proventos",
    hint: "Proventos de 12 meses sobre o seu preço médio",
    valueOf: yieldOver(({ averagePrice }) => averagePrice),
    ofMany: yieldOfMany(({ cost }) => cost),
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
        ofMany: indicatorsOfMany[key],
        partial: true,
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
function changeOf({ rows }: Group) {
  const priced = rows.filter(({ position }) => position.hasPrice);
  const cost = sumOf(priced, ({ position }) => position.cost);
  const value = sumOf(priced, ({ position }) => position.value);
  return cost && value !== null ? value / cost - 1 : null;
}

/** what only accrues a rate has no risk to tell, and dividing by so little gives absurd numbers */
function swings(rows: Row[]) {
  return rows.some(({ figures }) => figures && figures.volatility !== null);
}

/** how much of what is held stands behind a multiple, such as its part of the profit */
function behind(key: IndicatorKey) {
  return ({ position, figures }: Row) => position.value / figures!.indicators![key]!;
}

/** the positions with all of these, or null when they are less than half of what is held */
function knownOf(rows: Row[], keys: IndicatorKey[]) {
  const known = rows.filter(({ figures }) => keys.every((key) => figures?.indicators?.[key]));
  const worth = (rows: Row[]) => sumOf(rows, ({ position }) => position.value) ?? 0;
  return known.length > 0 && worth(known) * 2 >= worth(rows) ? known : null;
}

/** the profit over what else can be told from a multiple, such as the equity from the P/VP */
function profitOver(key: IndicatorKey) {
  return ({ rows }: Group) => {
    const known = knownOf(rows, ["price_to_earnings", key]);
    const whole = known && sumOf(known, behind(key));
    return whole ? sumOf(known, behind("price_to_earnings"))! / whole : null;
  };
}

function sumOf(rows: Row[], valueOf: Column["valueOf"]) {
  const values = rows.map(valueOf).filter((value) => value !== null);
  return values.length > 0 ? values.reduce((sum, value) => sum + value, 0) : null;
}
