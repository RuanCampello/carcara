import type { Benchmark, Snapshot } from "@/features/dashboard/api";
import { changeOf } from "@/features/dashboard/returns";

/** the portfolio or an index, by what one real in it became on each day */
export type Curve = { name: string; own?: boolean; growth: number[] };

export type Risk = {
  volatility: number;
  /** what was earned above the CDI for each unit of volatility, or null when it follows the CDI */
  sharpe: number | null;
  /** how much it moved for each 1% of the Ibovespa, or null without the Ibovespa */
  beta: number | null;
  worstFall: number;
};

const BUSINESS_DAYS = 252;
/** fewer days than this tell nothing about how much something swings */
const FEWEST_DAYS = 20;

const benchmarkNames: Record<Benchmark, string> = {
  cdi: "CDI",
  ibovespa: "Ibovespa",
  idiv: "IDIV",
  ifix: "IFIX",
};

/** the indices known since the first trade */
export function benchmarksOf(history: Snapshot[]) {
  return (Object.keys(benchmarkNames) as Benchmark[]).filter((key) => history[0][key] !== null);
}

/** the portfolio, followed by the indices */
export function curvesOf(history: Snapshot[]): Curve[] {
  return [
    { name: "Carteira", own: true, growth: history.map(({ growth }) => growth) },
    ...benchmarksOf(history).map((key) => ({
      name: benchmarkNames[key],
      growth: history.map((day) => day[key] ?? 1),
    })),
  ];
}

export function riskOf({ growth }: Curve, history: Snapshot[]): Risk | null {
  if (history.length <= FEWEST_DAYS) return null;

  const changes = changesOf(growth);
  const ibovespa =
    history[0].ibovespa === null ? null : changesOf(history.map(({ ibovespa }) => ibovespa ?? 1));

  return {
    volatility: yearly(changes),
    sharpe: sharpeOf(growth, history.map(({ cdi }) => cdi)),
    beta: ibovespa && covariance(changes, ibovespa) / covariance(ibovespa, ibovespa),
    worstFall: Math.min(...fallsOf(growth)),
  };
}

/** how much something swings in a year, or null when there are too few days to tell */
export function volatilityOf(growth: number[]) {
  return growth.length <= FEWEST_DAYS ? null : yearly(changesOf(growth));
}

export function sharpeOf(growth: number[], cdi: number[]) {
  if (growth.length <= FEWEST_DAYS) return null;
  const free = changesOf(cdi);
  const excess = changesOf(growth).map((change, index) => change - free[index]);
  const swing = deviation(excess);
  return swing === 0 ? null : (mean(excess) / swing) * Math.sqrt(BUSINESS_DAYS);
}

function yearly(changes: number[]) {
  return deviation(changes) * Math.sqrt(BUSINESS_DAYS);
}

/** how far below its highest value so far something was on each day */
export function fallsOf(growth: number[]) {
  let highest = 1;
  return growth.map((value) => {
    highest = Math.max(highest, value);
    return value / highest - 1;
  });
}

function changesOf(growth: number[]) {
  return growth.slice(1).map((value, index) => changeOf(growth[index], value));
}

function mean(values: number[]) {
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

function covariance(a: number[], b: number[]) {
  const [meanA, meanB] = [mean(a), mean(b)];
  const products = a.map((value, index) => (value - meanA) * (b[index] - meanB));
  return products.reduce((sum, product) => sum + product, 0) / (a.length - 1);
}

function deviation(values: number[]) {
  return Math.sqrt(covariance(values, values));
}
