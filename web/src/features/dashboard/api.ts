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
};

export async function fetchHistory(signal: AbortSignal): Promise<Snapshot[]> {
  const response = await fetch("/api/history", { signal });
  if (!response.ok) throw new Error(`GET /api/history answered ${response.status}`);
  return response.json();
}
