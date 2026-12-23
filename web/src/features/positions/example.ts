import type { AssetClass, Holding, Product } from "@/features/positions/api";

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
  return assets.map(([label, assetClass, held, value, change], id) => {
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
    };
  });
}
