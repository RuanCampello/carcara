import type { AssetClass } from "./api";

/** how many days the money takes to come after a sale, null at maturity and undefined when unknown */
export function daysToCash(assetClass: AssetClass, hasUnits: boolean, days?: number | null) {
  if (!hasUnits) return days;
  if (assetClass === "crypto") return 0;
  if (assetClass === "fund") return undefined;
  return assetClass.startsWith("fixed") ? 1 : 2;
}

export function formatLiquidity(days: number | null | undefined) {
  if (days === undefined) return null;
  return days === null ? "No vencimento" : `D+${days}`;
}
