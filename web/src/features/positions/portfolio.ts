import { hasUnits, type AssetClass, type Holding } from "@/features/positions/api";
import { colourBySize, type Palette } from "@/features/positions/colours";
import type { Scores } from "@/features/scores/api";
import { partsByScore, scoreOf, type Score } from "@/features/scores/score";
import type { Target } from "@/features/targets/api";

type Summary = {
  label: string;
  value: number;
  share: number;
  /** gain over cost, or null when nothing in it has a price */
  change: number | null;
};

export type Position = Summary & {
  id: number;
  name: string;
  hasPrice: boolean;
  /** null, like the prices, for assets without units, such as a CDB */
  quantity: number | null;
  averagePrice: number | null;
  lastPrice: number | null;
  pricedOn: string | null;
  cost: number;
  score: Score | null;
  /** the share it should have, by its score within its class, or null without targets */
  ideal: number | null;
};

type Group = Summary & {
  /** for the narrow blocks of the allocation layers */
  shortLabel: string;
  colour: string;
  /** the share it should have, or null while the user has set no targets */
  ideal: number | null;
};

export type Subclass = Group & { class: AssetClass; positions: Position[] };

export type Category = Group & {
  count: number;
  subclasses: Subclass[];
};

export type Portfolio = Summary & { categories: Category[] };

export const categories: {
  label: string;
  shortLabel: string;
  palette: Palette;
  subclasses: [assetClass: AssetClass, label: string, shortLabel: string][];
}[] = [
  {
    label: "Renda variável",
    shortLabel: "Renda variável",
    palette: "variable",
    subclasses: [
      ["stock", "Ações", "Ações"],
      ["etf", "ETFs", "ETFs"],
      ["fii", "FIIs", "FIIs"],
      ["bdr", "BDRs", "BDRs"],
      ["fund", "Fundos", "Fundos"],
    ],
  },
  {
    label: "Renda fixa",
    shortLabel: "Renda fixa",
    palette: "fixed",
    subclasses: [
      ["fixed_post", "Pós-fixado", "Pós"],
      ["fixed_pre", "Prefixado", "Pré"],
      ["fixed_inflation", "Inflação", "IPCA"],
    ],
  },
  {
    label: "Criptomoedas",
    shortLabel: "Cripto",
    palette: "crypto",
    subclasses: [["crypto", "Criptomoedas", "Cripto"]],
  },
];

export const classLabels = Object.fromEntries(
  categories.flatMap(({ subclasses }) => subclasses.map(([assetClass, label]) => [assetClass, label])),
) as Record<AssetClass, string>;

/** includes the classes with a target that nothing is held of yet */
export function buildPortfolio(
  holdings: Holding[],
  targets: Target[],
  scores: Scores,
): Portfolio {
  const total = sum(holdings, ({ value }) => value);

  const summarise = (label: string, part: Holding[]): Summary => {
    const priced = part.filter(({ value }) => value !== null);
    const value = sum(priced, (holding) => holding.value);
    const cost = sum(priced, (holding) => holding.cost);
    return {
      label,
      value,
      share: total > 0 ? value / total : 0,
      change: cost > 0 ? (value - cost) / cost : null,
    };
  };

  const idealOf = (classes: AssetClass[]) =>
    targets.length === 0
      ? null
      : targets
          .filter((target) => classes.includes(target.class))
          .reduce((total, { percent }) => total + Number(percent), 0) / 100;

  const toPosition = (holding: Holding, score: Score | null, ideal: number | null): Position => ({
    ...summarise(holding.asset.ticker ?? holding.asset.name, [holding]),
    id: holding.asset.id,
    name: holding.asset.name,
    hasPrice: holding.value !== null,
    pricedOn: holding.last_close?.on ?? null,
    cost: Number(holding.cost),
    score,
    ideal,
    ...(hasUnits(holding.asset)
      ? {
          quantity: Number(holding.quantity),
          averagePrice: toNumber(holding.average_price),
          lastPrice: toNumber(holding.last_close?.price ?? null),
        }
      : { quantity: null, averagePrice: null, lastPrice: null }),
  });

  return {
    ...summarise("Total", holdings),
    categories: categories
      .map(({ label, shortLabel, palette, subclasses }) => {
        const classes = subclasses.map(([assetClass]) => assetClass);
        const inCategory = holdings.filter(({ asset }) => classes.includes(asset.class));
        return {
          ...summarise(label, inCategory),
          shortLabel,
          colour: colourBySize(palette, 0),
          ideal: idealOf(classes),
          count: inCategory.length,
          subclasses: subclasses
            .map(([assetClass, label, shortLabel]) => {
              const inSubclass = inCategory.filter(({ asset }) => asset.class === assetClass);
              const scored = inSubclass.map(({ asset }) => scoreOf(asset, scores));
              const parts = partsByScore(scored);
              const ideal = idealOf([assetClass]);
              return {
                ...summarise(label, inSubclass),
                shortLabel,
                ideal,
                class: assetClass,
                positions: inSubclass
                  .map((holding, index) =>
                    toPosition(holding, scored[index], ideal === null ? null : ideal * parts[index]),
                  )
                  .sort(byValue),
              };
            })
            .filter(({ positions, ideal }) => positions.length > 0 || ideal)
            .sort(byValue)
            .map((subclass, rank) => ({ ...subclass, colour: colourBySize(palette, rank) })),
        };
      })
      .filter(({ subclasses }) => subclasses.length > 0)
      .sort(byValue),
  };
}

/** the day of the latest prices, which for coins are of right now and say nothing about the rest */
export function latestPrices(holdings: Holding[]) {
  const dates = (part: Holding[]) => part.flatMap(({ valued_on }) => valued_on ?? []).sort();
  const others = dates(holdings.filter(({ asset }) => asset.class !== "crypto"));
  return (others.length > 0 ? others : dates(holdings)).at(-1) ?? null;
}

/** null once it was sold */
export function findPosition({ categories }: Portfolio, id: number | null) {
  for (const category of categories) {
    for (const subclass of category.subclasses) {
      const position = subclass.positions.find((position) => position.id === id);
      if (position) return { position, subclass, category };
    }
  }
  return null;
}

function sum(holdings: Holding[], amount: (holding: Holding) => string | null) {
  return holdings.reduce((total, holding) => total + Number(amount(holding) ?? 0), 0);
}

function toNumber(amount: string | null) {
  return amount === null ? null : Number(amount);
}

function byValue(a: Summary, b: Summary) {
  return b.value - a.value;
}
