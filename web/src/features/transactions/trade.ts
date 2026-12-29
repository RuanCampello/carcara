import type { NewTrade, Trade } from "./api";

export function sideLabels(hasUnits: boolean): Record<NewTrade["side"], string> {
  return hasUnits ? { buy: "Compra", sell: "Venda" } : { buy: "Aplicação", sell: "Resgate" };
}

export function tradeTotal(
  side: NewTrade["side"],
  quantity: string | null,
  price: string | null,
  fees: string | null,
) {
  const signedFees = side === "buy" ? Number(fees) : -Number(fees);
  return Number(quantity) * Number(price) + signedFees;
}

/** how much of an asset that is never split was left at the end of the day of one of its trades */
export function heldAfter(trade: Trade, trades: Trade[]) {
  const held = trades
    .filter(({ asset, traded_on }) => asset.id === trade.asset.id && traded_on <= trade.traded_on)
    .reduce(
      (held, { side, quantity }) => held + (side === "buy" ? 1 : -1) * Number(quantity),
      0,
    );
  return Number(held.toFixed(8));
}
