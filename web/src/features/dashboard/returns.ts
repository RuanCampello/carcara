import type { Snapshot } from "./api";

const DAY = 86_400_000;

/** a month or a quarter by its last day, with what the portfolio and the CDI earned during it */
export type Period = { last: Snapshot; change: number; cdi: number };

/** the day whose close a span of months grew from, or -1 when the history is shorter than that */
export function startOf(history: Snapshot[], months: number) {
  const start = monthsBefore(history[history.length - 1].on, months);
  return history.findLastIndex(({ on }) => on <= start);
}

/** the last day of each group of consecutive days, such as those of the same month */
export function periodsBy(history: Snapshot[], keyOf: (date: string) => string): Period[] {
  const lasts = history.filter(
    ({ on }, index) => index === history.length - 1 || keyOf(on) !== keyOf(history[index + 1].on),
  );
  return lasts.map((last, index) => ({
    last,
    change: last.growth / (index === 0 ? 1 : lasts[index - 1].growth) - 1,
    cdi: last.cdi / (index === 0 ? 1 : lasts[index - 1].cdi) - 1,
  }));
}

export function monthOf(date: string) {
  return date.slice(0, 7);
}

/** turns "2026-12-09" into "2026-4" */
export function quarterOf(date: string) {
  return `${date.slice(0, 4)}-${Math.ceil(Number(date.slice(5, 7)) / 3)}`;
}

/** the time weighted return per year, or null before there is a whole year to tell */
export function yearlyGrowth(history: Snapshot[]) {
  const years = yearsBetween(history[0], history[history.length - 1]);
  return years < 1 ? null : history[history.length - 1].growth ** (1 / years) - 1;
}

/** the yearly rate at which everything put in would have become today's value */
export function internalRate(history: Snapshot[]) {
  const last = history[history.length - 1];
  if (yearsBetween(history[0], last) < 1) return null;

  const flows = history
    .filter(({ flow }) => flow !== 0)
    .map((day) => ({ flow: day.flow, years: yearsBetween(day, last) }));
  const excess = (rate: number) =>
    flows.reduce((sum, { flow, years }) => sum + flow * (1 + rate) ** years, 0) - last.value;

  let low = -0.99;
  let high = 10;
  if (excess(low) > 0 || excess(high) < 0) return null;
  while (high - low > 1e-6) {
    const middle = (low + high) / 2;
    if (excess(middle) > 0) high = middle;
    else low = middle;
  }
  return low;
}

function monthsBefore(date: string, count: number) {
  const [year, month, day] = date.split("-").map(Number);
  const lastDay = new Date(Date.UTC(year, month - count, 0)).getUTCDate();
  return new Date(Date.UTC(year, month - 1 - count, Math.min(day, lastDay)))
    .toISOString()
    .slice(0, 10);
}

function yearsBetween(from: Snapshot, to: Snapshot) {
  return (Date.parse(to.on) - Date.parse(from.on)) / DAY / 365.25;
}
