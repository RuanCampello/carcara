import type { Asset } from "@/features/positions/api";

/** interest and installments are what the titles of the tesouro pay before they mature */
export type IncomeKind =
  | "dividend"
  | "jcp"
  | "fii_income"
  | "capital_return"
  | "interest"
  | "installment"
  | "lending";

/** what one payout meant for the user, who held `quantity` on its record date */
export type Income = {
  asset: Asset;
  kind: IncomeKind;
  /** lent shares have none, nor an amount per unit */
  record_date: string | null;
  /** null until the company sets it */
  pay_date: string | null;
  /** already paid, even if no source tells the day */
  settled: boolean;
  per_unit: string | null;
  quantity: string | null;
  gross: string;
  tax: string;
};

export async function fetchIncome(signal: AbortSignal): Promise<Income[]> {
  const response = await fetch("/api/income", { signal });
  if (!response.ok) throw new Error(`GET /api/income answered ${response.status}`);
  return response.json();
}
