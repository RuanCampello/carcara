import type { Income, IncomeKind } from "./api";

/**
 * a payout with what is left of it after tax
 * one paid on an unknown day goes by the day it was due to who held it
 */
export type Payment = Income & { net: number };

export const kindLabels: Record<IncomeKind, string> = {
  dividend: "Dividendo",
  jcp: "JCP",
  fii_income: "Rendimento",
  capital_return: "Restituição de capital",
  interest: "Juros",
  installment: "Parcela",
  lending: "Aluguel",
};

export function toPayment(income: Income): Payment {
  return {
    ...income,
    pay_date: income.settled ? income.record_date : income.pay_date,
    net: Number(income.gross) - Number(income.tax),
  };
}

export function sumNet(payments: Payment[]) {
  return payments.reduce((sum, { net }) => sum + net, 0);
}

export function paidIn(payments: Payment[], period: string) {
  return payments.filter(({ pay_date }) => pay_date?.startsWith(period));
}

export function byMonth(payments: Payment[], year: number) {
  return Array.from({ length: 12 }, (_, month) => sumNet(paidIn(payments, monthKey(year, month))));
}

/** 2026 and 11 make "2026-12" */
export function monthKey(year: number, month: number) {
  return `${year}-${String(month + 1).padStart(2, "0")}`;
}

export function nameOf({ asset }: Income) {
  return asset.ticker ?? asset.name;
}

/** adds up what an asset pays on the same day, such as a dividend and JCP */
export function byAssetAndDay(payments: Payment[]) {
  const sums = new Map<string, { name: string; date: string | null; net: number }>();
  for (const payment of payments) {
    const name = nameOf(payment);
    const key = `${payment.pay_date} ${name}`;
    const net = (sums.get(key)?.net ?? 0) + payment.net;
    sums.set(key, { name, date: payment.pay_date, net });
  }
  return [...sums.values()];
}
