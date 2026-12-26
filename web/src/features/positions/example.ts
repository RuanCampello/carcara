import type {
  AssetClass,
  Close,
  Holding,
  PositionDetails,
  Product,
} from "@/features/positions/api";
import type { Trade } from "@/features/transactions/api";

const assets: [label: string, assetClass: AssetClass, quantity: number | Product, value: number, change: number][] = [
  ["ITSA4", "stock", 1000, 10890, 0.437],
  ["WEGE3", "stock", 200, 9408, 0.396],
  ["CMIG4", "stock", 700, 8330, 0.315],
  ["BBAS3", "stock", 320, 8064, -0.125],
  ["VALE3", "stock", 110, 7315, 0.087],
  ["ABEV3", "stock", 500, 6850, 0.062],
  ["SAPR4", "stock", 900, 6570, 0.304],
  ["ALUP11", "stock", 190, 6156, 0.113],
  ["FLRY3", "stock", 380, 5928, 0.13],
  ["VIVA3", "stock", 150, 4185, 0.246],
  ["MUND11", "etf", 100, 21870, 0.41],
  ["SPXI11", "etf", 40, 16080, 0.489],
  ["GOLD11", "etf", 200, 5220, 0.458],
  ["BTLG11", "fii", 45, 4689, 0.059],
  ["KNRI11", "fii", 28, 4242, 0.098],
  ["LCI 93% CDI", "fixed_post", "lci", 20230, 0.19],
  ["CDB 104% CDI", "fixed_post", "cdb", 5950, 0.19],
  ["CDB 12,4%", "fixed_pre", "cdb", 4760, 0.19],
  ["Tesouro Pré 2029", "fixed_pre", 3, 2380, 0.19],
  ["Tesouro IPCA+ 2035", "fixed_inflation", 3, 6890, 0.148],
  ["Bitcoin", "crypto", 0.0125, 7000, 0.474],
];

/** the portfolio from the Figma file, shown only in development while there are no trades */
export function exampleHoldings(): Holding[] {
  return assets.map(([label, assetClass, held, value, change], index) => {
    // no real asset has it, so the server knows nothing about them
    const id = -1 - index;
    const [quantity, product] = typeof held === "number" ? [held, null] : [1, held];
    const cost = value / (1 + change);
    return {
      asset: { id, ticker: null, name: label, class: assetClass, product },
      quantity: String(quantity),
      average_price: String(cost / quantity),
      cost: String(cost),
      last_close: { price: String(value / quantity), on: "2026-12-21" },
      value: String(value),
      gain: String(value - cost),
      valued_on: "2026-12-21",
    };
  });
}

const LAST_CLOSE = Date.UTC(2026, 11, 21);
const DAY = 86_400_000;

/** made up prices, purchases and dividends that end where the example holding is */
export function exampleDetails(id: number): PositionDetails {
  const { asset, quantity, cost, value } = exampleHoldings()[-1 - id];
  const held = Number(quantity);
  const bought = Number(cost) / held;
  const units = asset.product === null;
  const closes = units ? exampleCloses(id, bought, Number(value) / held) : [];

  const trade = (order: number, traded_on: string, part: number, price: number): Trade => ({
    id: order,
    asset,
    side: "buy",
    traded_on,
    quantity: String(units ? Number((held * part).toFixed(4)) : 1),
    price: price.toFixed(2),
    fees: "0",
  });
  const day = (on: string, value: number, flow: number, growth: number) => ({ on, value, flow, growth });
  const heldOn = (index: number) => held * (index < 60 ? 0.5 : index < 170 ? 0.8 : 1);
  const pays = asset.class === "stock" || asset.class === "fii";

  return {
    trades: units
      ? [
          trade(3, closes[170].on, 0.2, closes[170].price),
          trade(2, closes[60].on, 0.3, closes[60].price),
          trade(1, "2025-03-10", 0.5, bought),
        ]
      : [trade(1, "2025-03-10", 1, Number(cost))],
    events: [],
    income: pays
      ? [200, 130, 50].map((index) => {
          const gross = held * bought * 0.02;
          return {
            asset,
            kind: asset.class === "fii" ? "fii_income" : "dividend",
            record_date: closes[index].on,
            pay_date: closes[index + 10].on,
            settled: true,
            per_unit: (bought * 0.02).toFixed(4),
            quantity,
            gross: gross.toFixed(2),
            tax: "0",
          };
        })
      : [],
    history: units
      ? [
          day("2025-03-10", 0.5 * Number(cost), 0.5 * Number(cost), 1),
          ...closes.map(({ on, price, growth }, index) =>
            day(on, heldOn(index) * price, (heldOn(index) - heldOn(Math.max(index - 1, 0))) * price, growth),
          ),
        ]
      : [
          day("2025-03-10", Number(cost), Number(cost), 1),
          day("2026-12-21", Number(value), 0, Number(value) / Number(cost)),
        ],
    closes,
    paid_per_unit: pays ? bought * 0.06 : 0,
    term: units ? null : { matures_on: "2028-03-10", liquidity_days: null },
    redemption: null,
  };
}

function exampleCloses(seed: number, first: number, last: number): Close[] {
  const days = Array.from({ length: 365 }, (_, index) => new Date(LAST_CLOSE - (364 - index) * DAY));
  const open = days.filter((day) => day.getUTCDay() % 6 !== 0);
  const wave = (index: number) =>
    Math.sin(index / 9 + seed) * 0.04 + Math.sin(index / 2.3 + seed * 2) * 0.012;
  const priceAt = (index: number) => {
    const past = index / (open.length - 1);
    // flat at both ends, so it starts and stops at the given prices
    return (first + (last - first) * past) * (1 + wave(index) * Math.sin(past * Math.PI));
  };
  return open.map((day, index) => ({
    on: day.toISOString().slice(0, 10),
    price: priceAt(index),
    growth: priceAt(index) / priceAt(0),
    cdi: 1.0005 ** index,
  }));
}
