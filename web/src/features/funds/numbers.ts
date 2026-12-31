import type { Simulated } from "@/features/stocks/simulator";
import { localToday } from "@/lib/day";
import { months as monthLabels } from "@/lib/format";
import type { Fund, Month, Quarter } from "./api";

/** a year of the fund, or the last twelve months */
export type Year = {
  /** null for the last twelve months */
  year: number | null;
  price: number;
  book: number | null;
  priceToBook: number | null;
  /** what each unit paid, null when it is not known */
  paid: number | null;
  dividendYield: number | null;
  cdi: number | null;
  /** how many units pay for one more each month, by the average payment */
  magic: number | null;
  holders: number | null;
};

export function lastOf<T>(items: T[]): T | undefined {
  return items[items.length - 1];
}

export function sumOf<T>(items: T[], value: (item: T) => number) {
  return items.reduce((sum, item) => sum + value(item), 0);
}

/** the average of what is known, by the weight of each */
export function weighted<T>(
  items: T[],
  weight: (item: T) => number,
  value: (item: T) => number | null,
) {
  const known = items.filter((item) => value(item) !== null);
  const total = sumOf(known, weight);
  return total > 0 ? sumOf(known, (item) => weight(item) * value(item)!) / total : null;
}

/** the same day of an earlier year */
export function yearsBefore(day: string, years: number) {
  return `${Number(day.slice(0, 4)) - years}${day.slice(4)}`;
}

export function quarterOf(day: string) {
  return `${Math.ceil(Number(day.slice(5, 7)) / 3)}T${day.slice(2, 4)}`;
}

/** turns "2026-11-01" into "nov 26" */
export function shortMonth(day: string) {
  return `${monthLabels[Number(day.slice(5, 7)) - 1]} ${day.slice(2, 4)}`;
}

export function lastPayout({ payouts }: Fund) {
  return lastOf(payouts)?.per_unit ?? null;
}

/** what a unit paid after one day and up to another, null when it is not all known */
export function paidBetween({ payouts, payouts_since }: Fund, after: string, until: string) {
  if (payouts_since === null || payouts_since > nextMonth(after)) return null;
  const paid = payouts.filter(({ record_date }) => record_date > after && record_date <= until);
  return paid.length > 0 ? sumOf(paid, ({ per_unit }) => per_unit) : null;
}

/** as the first payment that is known may come up to a month later */
function nextMonth(day: string) {
  const date = new Date(`${day}T00:00:00Z`);
  date.setUTCDate(date.getUTCDate() + 31);
  return date.toISOString().slice(0, 10);
}

/** the latest first, starting with the last twelve months */
export function yearsOf(fund: Fund): Year[] {
  const { days, months } = fund;
  const last = lastOf(days);
  if (!last) return [];
  const today = localToday();
  const thisYear = Number(today.slice(0, 4));

  const tell = (year: number | null): Year | null => {
    const until = year === null ? today : `${year}-12-31`;
    const start = year === null ? yearsBefore(today, 1) : `${year - 1}-12-31`;
    const day = days.findLast(({ on }) => on <= until);
    if (!day || day.on <= start) return null;
    const before = days.findLast(({ on }) => on <= start);
    const month = months.findLast(({ starts_on }) => starts_on <= until);
    const known = month && month.starts_on > start ? month : null;
    const paid = paidBetween(fund, start, until);
    return {
      year,
      price: day.price,
      book: known?.book_per_unit ?? null,
      priceToBook: known && day.price / known.book_per_unit,
      // the first year is not a whole one
      paid: before ? paid : null,
      dividendYield: before && paid !== null ? paid / day.price : null,
      cdi: before ? day.cdi / before.cdi - 1 : null,
      magic: before && paid !== null ? Math.ceil(day.price / (paid / 12)) : null,
      holders: known?.holders ?? null,
    };
  };

  const first = Number(days[0].on.slice(0, 4));
  const years = Array.from({ length: thisYear - first }, (_, index) => thisYear - 1 - index);
  return [tell(null), ...years.map(tell)].filter((year) => year !== null);
}

/** what was paid for a quarter by what B3 tells, as funds tell CVM their result or half a year instead */
export function distributedIn({ months, payouts, payouts_since }: Fund, quarter: Quarter): number | null {
  const start = Number(quarter.ends_on.slice(5, 7)) - 2;
  const from = `${quarter.ends_on.slice(0, 5)}${String(start).padStart(2, "0")}-01`;
  if (payouts_since === null || payouts_since > `${from.slice(0, 8)}31`) return null;
  const paid = payouts.filter(
    ({ record_date }) => record_date >= from && record_date <= quarter.ends_on,
  );
  const units = (day: string) => monthAt(months, day)?.units;
  if (paid.some(({ record_date }) => !units(record_date))) return null;
  return sumOf(paid, ({ record_date, per_unit }) => per_unit * units(record_date)!);
}

/** what each unit earned and paid in each quarter */
export function perUnit(fund: Fund) {
  return fund.quarters.flatMap((quarter) => {
    const units = monthAt(fund.months, quarter.ends_on)?.units;
    if (!quarter.results || !units) return [];
    const distributed = distributedIn(fund, quarter);
    return [
      {
        ends_on: quarter.ends_on,
        result: quarter.results.result / units,
        distributed: distributed === null ? null : distributed / units,
      },
    ];
  });
}

export function monthAt(months: Month[], day: string) {
  return months.find(({ starts_on }) => starts_on.slice(0, 7) === day.slice(0, 7));
}

export type Issue = { from: string; to: string; units: number; priceToBook: number | null };

/** when it sold new units, the latest first, with the months that follow one another as one */
export function issuesOf({ months, days }: Fund): Issue[] {
  const issues: (Issue & { index: number })[] = [];
  months.forEach((month, index) => {
    const before = months[index - 1];
    if (!before || month.units / before.units < NEW_UNITS) return;
    const units = month.units - before.units;
    const price = days.findLast(({ on }) => on.slice(0, 7) <= month.starts_on.slice(0, 7))?.price;
    const priceToBook = price ? price / month.book_per_unit : null;
    const previous = lastOf(issues);
    if (previous && index - previous.index <= 1) {
      previous.to = month.starts_on;
      previous.units += units;
      previous.index = index;
      previous.priceToBook = priceToBook;
    } else {
      issues.push({ from: month.starts_on, to: month.starts_on, units, priceToBook, index });
    }
  });
  return issues.toReversed();
}

/** less than this is a correction, not an issue */
const NEW_UNITS = 1.005;

/** the last quarter that tells something */
export function lastWith<T>(quarters: Quarter[], tell: (quarter: Quarter) => T | null) {
  for (const quarter of quarters.toReversed()) {
    const told = tell(quarter);
    if (told !== null) return told;
  }
  return null;
}

/** how much of a year's equity goes to who administers it */
export function administrationFee({ quarters, months }: Fund) {
  const year = quarters.slice(-4).flatMap(({ results }) => (results ? [results] : []));
  const equity = lastOf(months)?.equity;
  if (year.length < 4 || !equity) return null;
  return Math.abs(sumOf(year, ({ administration_fee }) => administration_fee)) / equity;
}

/** only from when all it paid is known, or else its returns would look smaller than they were */
export function simulatedOf({ ticker, days, payouts_since }: Fund): Simulated {
  return {
    ticker,
    days: payouts_since === null ? days : days.filter(({ on }) => on >= payouts_since),
    payouts_known: payouts_since !== null,
  };
}
