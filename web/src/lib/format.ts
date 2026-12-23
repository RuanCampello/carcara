const reais = new Intl.NumberFormat("pt-BR", { style: "currency", currency: "BRL" });
const quantity = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 8 });
const decimal = new Intl.NumberFormat("pt-BR", {
  minimumFractionDigits: 2,
  maximumFractionDigits: 8,
});
const share = new Intl.NumberFormat("pt-BR", {
  style: "percent",
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});
const wholeShare = new Intl.NumberFormat("pt-BR", { style: "percent" });
const change = new Intl.NumberFormat("pt-BR", {
  style: "percent",
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

export const formatReais = reais.format;
export const formatQuantity = quantity.format;
export const formatDecimal = decimal.format;
export const formatShare = share.format;
export const formatWholeShare = wholeShare.format;
export const formatChange = change.format;

/** turns "2026-12-21" into "21/12" */
export function formatShortDate(date: string) {
  const [, month, day] = date.split("-");
  return `${day}/${month}`;
}
