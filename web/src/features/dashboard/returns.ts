import type { Snapshot } from "./api";

const DAY = 86_400_000;

/** past this there is no rate to find */
const MOST_GROWTH = 1e6;

/** a month or a quarter by its last day, with what the portfolio and the CDI earned during it */
export type Period = { last: Snapshot; change: number; cdi: number };

/** the day whose close a span of months grew from, or -1 when the history is shorter than that */
export function startOf(history: Pick<Snapshot, "on">[], months: number) {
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
    change: changeOf(index === 0 ? 1 : lasts[index - 1].growth, last.growth),
    cdi: changeOf(index === 0 ? 1 : lasts[index - 1].cdi, last.cdi),
  }));
}

/** from one growth to a later one, or none once everything was lost */
export function changeOf(before: number, after: number) {
  return before === 0 ? 0 : after / before - 1;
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
  const years = yearsBetween(history[0], history[history.length - 1]);
  const total = years < 1 ? null : internalReturn(history);
  return total === null ? null : (1 + total) ** (1 / years) - 1;
}

/** what the same rate adds up to from the first day to the last */
export function internalReturn(history: Pick<Snapshot, "on" | "value" | "flow">[]) {
  const last = history[history.length - 1];
  const years = yearsBetween(history[0], last);
  if (years === 0) return null;

  const flows = history
    .filter(({ flow }) => flow !== 0)
    .map((day) => ({ flow: day.flow, part: yearsBetween(day, last) / years }));
  const excess = (growth: number) =>
    flows.reduce((sum, { flow, part }) => sum + flow * growth ** part, 0) - last.value;

  let low = 0;
  let high = 1;
  while (excess(high) < 0) {
    high *= 2;
    if (high > MOST_GROWTH) return null;
  }
  if (excess(low) > 0) return null;
  while (high - low > 1e-6) {
    const middle = (low + high) / 2;
    if (excess(middle) > 0) high = middle;
    else low = middle;
  }
  return low - 1;
}

function monthsBefore(date: string, count: number) {
  const [year, month, day] = date.split("-").map(Number);
  const lastDay = new Date(Date.UTC(year, month - count, 0)).getUTCDate();
  return new Date(Date.UTC(year, month - 1 - count, Math.min(day, lastDay)))
    .toISOString()
    .slice(0, 10);
}

function yearsBetween(from: Pick<Snapshot, "on">, to: Pick<Snapshot, "on">) {
  return (Date.parse(to.on) - Date.parse(from.on)) / DAY / 365.25;
}
