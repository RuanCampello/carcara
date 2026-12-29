/** the portfolio at the end of a business day */
export type Snapshot = {
  on: string;
  value: number;
  cost: number;
  /** money put in during the day, minus what was sold or paid out by the assets */
  flow: number;
  /** what one real became since the first trade, whatever was put in or taken out */
  growth: number;
  cdi: number;
  /** false while the CDI of the day is not out, when `cdi` is still the one of the last day it was */
  cdi_published: boolean;
  /** null when the index did not exist yet on the first trade */
  ibovespa: number | null;
  idiv: number | null;
  ifix: number | null;
};

/** what the portfolio can be compared with */
export type Benchmark = "cdi" | "ibovespa" | "idiv" | "ifix";

export async function fetchHistory(signal: AbortSignal): Promise<Snapshot[]> {
  const response = await fetch("/api/history", { signal });
  if (!response.ok) throw new Error(`GET /api/history answered ${response.status}`);
  return response.json();
}
