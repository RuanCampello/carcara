import { hasUnits, type AssetClass, type Holding } from "@/features/positions/api";
import { colourBySize, type Palette } from "@/features/positions/colours";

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
};

/** `shortLabel` is for the narrow blocks of the allocation layers */
type Group = Summary & { shortLabel: string; colour: string };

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

export function buildPortfolio(holdings: Holding[]): Portfolio {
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

  const toPosition = (holding: Holding): Position => ({
    ...summarise(holding.asset.ticker ?? holding.asset.name, [holding]),
    id: holding.asset.id,
    name: holding.asset.name,
    hasPrice: holding.value !== null,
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
          count: inCategory.length,
          subclasses: subclasses
            .map(([assetClass, label, shortLabel]) => {
              const inSubclass = inCategory.filter(({ asset }) => asset.class === assetClass);
              return {
                ...summarise(label, inSubclass),
                shortLabel,
                class: assetClass,
                positions: inSubclass.map(toPosition).sort(byValue),
              };
            })
            .filter(({ positions }) => positions.length > 0)
            .sort(byValue)
            .map((subclass, rank) => ({ ...subclass, colour: colourBySize(palette, rank) })),
        };
      })
      .filter(({ count }) => count > 0)
      .sort(byValue),
  };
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
