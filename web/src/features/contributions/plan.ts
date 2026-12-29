import type { AssetClass } from "@/features/positions/api";
import type { Portfolio, Position } from "@/features/positions/portfolio";

/** something to buy so that the portfolio gets closer to its ideal */
export type Purchase = {
  position: Position;
  /** null for an amount put into fixed income, whose total says it all */
  units: number | null;
  price: number;
  total: number;
};

/** `parts` is in how many a unit can be split, 1 for what is only sold whole */
type Gap = { position: Position; parts: number; missing: number };

/** spends the amount where most is missing, until the assets bought are all as far from their ideal */
export function planPurchases(portfolio: Portfolio, amount: number): Purchase[] {
  const whole = portfolio.value + amount;
  const gaps = portfolio.categories
    .flatMap(({ subclasses }) => subclasses)
    .flatMap(({ class: assetClass, positions }) =>
      positions
        .filter(({ hasPrice, ideal }) => hasPrice && ideal !== null)
        .map((position) => ({
          position,
          parts: partsOf(assetClass),
          missing: position.ideal! * whole - position.value,
        })),
    )
    .filter(({ missing }) => missing > 0)
    .sort((a, b) => b.missing - a.missing);
  const level = levelOf(gaps, amount);

  const purchases = gaps
    .filter(({ missing }) => missing > level)
    .map((gap) => purchase(gap, gap.missing - level));
  spendRest(gaps, purchases, amount);

  return purchases.filter(({ total }) => total > 0).sort((a, b) => b.total - a.total);
}

/** how much is left missing in each of the largest gaps after the amount brings them down together */
function levelOf(gaps: Gap[], amount: number) {
  let sum = 0;
  for (const [index, { missing }] of gaps.entries()) {
    sum += missing;
    const level = (sum - amount) / (index + 1);
    if (level >= (gaps[index + 1]?.missing ?? 0)) return level;
  }
  return 0;
}

/** what is left from buying only whole units buys one more of whatever misses it the most */
function spendRest(gaps: Gap[], purchases: Purchase[], amount: number) {
  let rest = amount - purchases.reduce((spent, { total }) => spent + total, 0);
  const gapOf = ({ position }: Purchase) => gaps.find((gap) => gap.position === position)!;
  const missing = (purchase: Purchase) => gapOf(purchase).missing - purchase.total;
  const whole = purchases.filter((purchase) => purchase.units !== null && gapOf(purchase).parts === 1);

  for (;;) {
    const next = whole
      .filter((purchase) => {
        const { price } = purchase;
        return price > 0 && price <= rest && missing(purchase) >= price / 2;
      })
      .sort((a, b) => missing(b) - missing(a))[0];
    if (!next) return;
    next.units! += 1;
    next.total = next.units! * next.price;
    rest -= next.price;
  }
}

/** a title of the Tesouro is sold by the hundredth, and a coin by as little as the app can store */
function partsOf(assetClass: AssetClass) {
  if (["stock", "etf", "fii", "bdr"].includes(assetClass)) return 1;
  return assetClass.startsWith("fixed") ? 100 : 1e8;
}

function purchase({ position, parts }: Gap, amount: number): Purchase {
  if (position.lastPrice === null) {
    const total = Math.floor(amount * 100) / 100;
    return { position, units: null, price: 1, total };
  }
  const units = position.lastPrice > 0 ? Math.floor((amount / position.lastPrice) * parts) / parts : 0;
  return { position, units, price: position.lastPrice, total: units * position.lastPrice };
}
