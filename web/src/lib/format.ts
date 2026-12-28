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
  signDisplay: "negative",
});
const exactShare = new Intl.NumberFormat("pt-BR", {
  style: "percent",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});
const wholeReais = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });
const roundReais = new Intl.NumberFormat("pt-BR", {
  style: "currency",
  currency: "BRL",
  notation: "compact",
  minimumFractionDigits: 0,
  maximumFractionDigits: 1,
});
const thousands = new Intl.NumberFormat("pt-BR", {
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
const exactChange = new Intl.NumberFormat("pt-BR", {
  style: "percent",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
  signDisplay: "exceptZero",
});
const factor = new Intl.NumberFormat("pt-BR", {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});
const points = new Intl.NumberFormat("pt-BR", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

export const formatReais = reais.format;
export const formatQuantity = quantity.format;
export const formatDecimal = decimal.format;
export const formatShare = share.format;
export const formatExactShare = exactShare.format;
export const formatWholeShare = wholeShare.format;
export const formatChange = change.format;
/** for returns that are compared with each other, which often differ by little */
export const formatExactChange = exactChange.format;
export const formatFactor = factor.format;
/** without cents or the symbol, for the labels of a chart */
export const formatWholeReais = wholeReais.format;

/** turns 150000 into "R$ 150 mil" */
export const formatRoundReais = roundReais.format;

/** turns 0.046 into "+4,6%" */
export function formatPoints(share: number) {
  return `${points.format(share * 100)}%`;
}

/** turns 3512 into "3,5" */
export function formatThousands(amount: number) {
  return thousands.format(amount / 1000);
}

/** turns "2026-12-21" into "21/12" */
export function formatShortDate(date: string) {
  const [, month, day] = date.split("-");
  return `${day}/${month}`;
}

export const months = "jan fev mar abr mai jun jul ago set out nov dez".split(" ");

export const monthNames = [
  "Janeiro",
  "Fevereiro",
  "Março",
  "Abril",
  "Maio",
  "Junho",
  "Julho",
  "Agosto",
  "Setembro",
  "Outubro",
  "Novembro",
  "Dezembro",
];

/** turns "2026-12-09" into "9 dez 2026" */
export function formatDate(date: string) {
  const [year, month, day] = date.split("-");
  return `${Number(day)} ${months[Number(month) - 1]} ${year}`;
}
