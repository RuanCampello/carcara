import type { Asset } from "@/features/positions/api";

export type IncomeKind = "dividend" | "jcp" | "fii_income";

/** what one payout meant for the user, who held `quantity` on its record date */
export type Income = {
  asset: Asset;
  kind: IncomeKind;
  record_date: string;
  /** null until the company sets it */
  pay_date: string | null;
  /** already paid, even if no source tells the day */
  settled: boolean;
  per_unit: string;
  quantity: string;
  gross: string;
  tax: string;
};

export async function fetchIncome(signal: AbortSignal): Promise<Income[]> {
  const response = await fetch("/api/income", { signal });
  if (!response.ok) throw new Error(`GET /api/income answered ${response.status}`);
  return response.json();
}
