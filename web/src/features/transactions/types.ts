import type { Asset, AssetClass, Product } from "@/features/positions/api";
import { classLabels } from "@/features/positions/portfolio";

/** what the search can be narrowed down to */
export type AssetType = SearchedClass | Product;

/** the titles of Tesouro Direto are of several classes */
export type SearchedClass = AssetClass | "treasury";

export const products: Record<Product, { label: string; feminine: boolean }> = {
  cdb: { label: "CDB", feminine: false },
  lci: { label: "LCI", feminine: true },
  lca: { label: "LCA", feminine: true },
  debenture: { label: "Debênture", feminine: true },
  cri: { label: "CRI", feminine: false },
  cra: { label: "CRA", feminine: false },
};

export const typeMenu: { label: string; types: AssetType[] }[] = [
  { label: "Bolsa", types: ["stock", "fii", "etf", "bdr", "fund"] },
  { label: "Outros", types: ["crypto"] },
  { label: "Renda fixa", types: ["treasury", ...(Object.keys(products) as Product[])] },
];

export function isProduct(type: AssetType | null): type is Product {
  return type !== null && type in products;
}

export function typeOf(asset: Asset): AssetType {
  if (asset.product) return asset.product;
  return asset.class.startsWith("fixed_") ? "treasury" : asset.class;
}

export function typeLabel(type: AssetType) {
  if (type === "treasury") return "Tesouro Direto";
  return isProduct(type) ? products[type].label : classLabels[type];
}
