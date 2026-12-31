import type { Criterion } from "@/features/stocks/criteria";
import { localToday } from "@/lib/day";
import { formatFactor, formatRoundReais, formatShare } from "@/lib/format";
import type { Fund } from "./api";
import { qualityOf, termParts } from "./credit";
import { ofRent } from "./buildings";
import { leasesOf } from "./leases";
import { lastOf, lastWith, perUnit, sumOf, yearsOf } from "./numbers";

const MONTHS = 60;
const TAX = 0.15;

/** what who lives on these funds usually looks for, leaving out what is not known */
export function criteriaOf(fund: Fund): Criterion[] {
  const { about, months, liquidity } = fund;
  const [now] = yearsOf(fund);
  const equity = lastOf(months)?.equity ?? null;
  const isPaper = about?.kind === "paper";
  const cdi = now?.cdi == null ? null : now.cdi * (isPaper ? 1 - TAX : 1);

  const below = (label: string, value: number | null | undefined, limit: number) =>
    value != null && { label, met: value < limit, value: formatShare(value) };
  const above = (label: string, value: number | null, limit: number) =>
    value !== null && { label, met: value > limit, value: formatRoundReais(value) };

  return [
    everyMonth(fund),
    now?.priceToBook != null && {
      label: isPaper ? "P/VP até 1,05" : "P/VP abaixo de 1",
      met: isPaper ? now.priceToBook <= 1.05 : now.priceToBook < 1,
      value: formatFactor(now.priceToBook),
    },
    now?.dividendYield != null &&
      cdi !== null && {
        label: isPaper ? "DY acima do CDI após IR" : "DY acima do CDI",
        met: now.dividendYield > cdi,
        value: formatShare(now.dividendYield),
      },
    ...(isPaper ? ofPaper(fund, below) : ofBuildings(fund, below)),
    paysWhatItEarns(fund),
    above("Patrimônio acima de R$ 1 bi", equity, 1e9),
    above("Liquidez acima de R$ 1 mi", liquidity, 1e6),
  ].filter((criterion) => criterion !== false);
}

type Below = (
  label: string,
  value: number | null | undefined,
  limit: number,
) => Criterion | false;

function ofPaper(fund: Fund, below: Below): (Criterion | false)[] {
  const quality = qualityOf(fund);
  if (!quality) return [];
  const { senior } = quality;
  return [
    below("Parcelas vencidas abaixo de 2%", quality.overdue, 0.02),
    senior !== null && {
      label: "Cota sênior acima de 70%",
      met: senior > 0.7,
      value: formatShare(senior),
    },
    below("Maior papel abaixo de 10%", quality.biggest, 0.1),
    below("10 maiores CRI abaixo de 50%", quality.largest, 0.5),
    below("Vencem em 1 ano menos de 20%", termParts(quality)[0].share, 0.2),
  ];
}

function ofBuildings(fund: Fund, below: Below): (Criterion | false)[] {
  const vacancy = fund.vacancies.findLast(({ financial }) => financial !== null)?.financial;
  const buildings = lastWith(fund.quarters, ({ buildings }) =>
    buildings.length > 0 ? buildings : null,
  );
  const tellsShares = sumOf(buildings ?? [], ({ share }) => share) > 0;
  return [
    vacancy != null && below("Vacância financeira abaixo de 10%", vacancy / 100, 0.1),
    buildings !== null && {
      label: "Mais de 10 imóveis",
      met: buildings.length > 10,
      value: String(buildings.length),
    },
    tellsShares &&
      below("Maior imóvel abaixo de 20%", Math.max(...ofRent(buildings!, fund.ticker).map(({ share }) => share)), 0.2),
    below("Vencem em 1 ano menos de 20%", leasesOf(fund)?.within_1_year, 0.2),
  ];
}

/** in the last five years, or since it is known */
function everyMonth({ payouts, payouts_since, days }: Fund): Criterion | false {
  if (payouts_since === null || payouts.length === 0) return false;
  const since = [payouts_since, days[0]?.on ?? ""].sort()[1].slice(0, 7);
  const today = localToday();
  const paid = new Set(payouts.map(({ record_date }) => record_date.slice(0, 7)));
  // the current month may not have told what it pays yet
  const skipped = paid.has(today.slice(0, 7)) ? 0 : 1;
  const months = Array.from({ length: MONTHS }, (_, index) => {
    const date = new Date(Date.UTC(Number(today.slice(0, 4)), Number(today.slice(5, 7)) - 1, 1));
    date.setUTCMonth(date.getUTCMonth() - index - skipped);
    return date.toISOString().slice(0, 7);
  }).filter((month) => month > since);
  if (months.length === 0) return false;
  const count = months.filter((month) => paid.has(month)).length;
  const years = Math.floor(months.length / 12);
  return {
    label:
      years > 1 ? `Paga todo mês há ${years} anos` : `Paga todo mês há ${months.length} meses`,
    met: count === months.length,
    value: `${count} de ${months.length}`,
  };
}

/** over the last year, and not a lot more than that */
function paysWhatItEarns(fund: Fund): Criterion | false {
  const quarters = perUnit(fund).slice(-4);
  if (quarters.some(({ distributed }) => distributed === null)) return false;
  const paid = sumOf(quarters, ({ distributed }) => distributed!);
  const earned = sumOf(quarters, ({ result }) => result);
  if (quarters.length < 4 || paid <= 0) return false;
  return {
    label: "Paga o que ganha",
    met: earned / paid >= 0.995,
    value: `${formatFactor(earned / paid)}x`,
  };
}
