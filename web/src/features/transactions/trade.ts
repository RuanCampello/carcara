import type { NewTrade } from "./api";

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
