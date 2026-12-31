import type { Backing, Certificate, Fund, Paper, RateIndex } from "./api";
import { lastOf, monthAt, sumOf, weighted } from "./numbers";
import { grouped, type Part } from "./parts";

/** a certificate the fund holds, with what its issuer tells about it */
export type Credit = Paper & {
  certificate: Certificate;
  /** in years, from now */
  term: number | null;
};

export const indexLabels: Record<RateIndex, string> = {
  cdi: "CDI",
  ipca: "IPCA",
  igpm: "IGP-M",
  tr: "TR",
  fixed: "Prefixado",
};

export const backingLabels: Record<Backing, string> = {
  sale: "Compra e venda",
  lease: "Aluguel",
  debenture: "Debênture",
  commercial_note: "Nota comercial",
  bank_credit: "Crédito bancário",
  home_equity: "Home equity",
  financing: "Financiamento",
  other: "Outros",
};

/** in milliseconds */
const YEAR = 365.25 * 24 * 60 * 60 * 1000;

const steps: Partial<Record<RateIndex, number[]>> = {
  cdi: [1.5, 2, 2.5, 3],
  ipca: [6, 7, 8, 9],
};

export function creditsOf({ papers }: Fund): Credit[] {
  return papers.flatMap((paper) =>
    paper.certificate
      ? [
          {
            ...paper,
            certificate: paper.certificate,
            term: paper.matures_on
              ? Math.max((Date.parse(paper.matures_on) - Date.now()) / YEAR, 0)
              : null,
          },
        ]
      : [],
  );
}

/** when the papers were told, which is at the end of a quarter */
export function equityOfPapers({ quarters, months }: Fund) {
  const quarter = lastOf(quarters);
  return (quarter && monthAt(months, quarter.ends_on)?.equity) ?? null;
}

export function qualityOf(fund: Fund) {
  const credits = creditsOf(fund);
  const certificates = fund.papers.filter(({ kind }) => kind === "certificate");
  const total = sumOf(certificates, ({ value }) => value);
  if (credits.length === 0) return null;

  const value = ({ value }: Paper) => value;
  const spreads = (["cdi", "ipca", "igpm", "tr", "fixed"] as RateIndex[])
    .map((index) => {
      const of = credits.filter(({ certificate }) => certificate.rate?.index === index);
      return {
        index,
        value: sumOf(of, value),
        spread: weighted(of, value, ({ certificate }) => certificate.rate!.spread),
      };
    })
    .sort((a, b) => b.value - a.value);
  const [main] = spreads;
  const isSenior = ({ certificate }: Credit) =>
    certificate.class === null ? null : Number(certificate.class === "Sênior");

  return {
    credits,
    /** the part of the certificates whose issuers were found */
    coverage: sumOf(credits, value) / total,
    index: main.index,
    spread: main.spread,
    term: weighted(credits, value, ({ term }) => term),
    duration: weighted(credits, value, ({ certificate }) => certificate.duration),
    senior: weighted(credits, value, isSenior),
    overdue: weighted(credits, value, ({ certificate }) => certificate.overdue),
    /** certificates are sorted, the largest first */
    largest: sumOf(certificates.slice(0, 10), value) / total,
    biggest: total > 0 ? certificates[0].value / total : null,
  };
}

export type Quality = NonNullable<ReturnType<typeof qualityOf>>;

export function formatRate({ index, spread }: { index: RateIndex; spread: number | null }) {
  const rate = spread?.toLocaleString("pt-BR", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
  if (index === "fixed") return rate ? `${rate}%` : indexLabels.fixed;
  return rate ? `${indexLabels[index]} + ${rate}%` : indexLabels[index];
}

export function rateOf({ certificate }: Paper) {
  return certificate?.rate ? formatRate(certificate.rate) : "–";
}

/** how much of what follows the main index pays each range of spread */
export function spreadParts({ credits, index }: Quality) {
  const limits = steps[index];
  if (!limits) return null;
  const known = credits.flatMap(({ certificate: { rate }, value }) =>
    rate?.index === index && rate.spread !== null ? [{ spread: rate.spread, value }] : [],
  );
  const label = (value: number) => value.toLocaleString("pt-BR");
  return shares(
    [
      `até ${label(limits[0])}`,
      ...limits.slice(1).map((limit, at) => `${label(limits[at])} a ${label(limit)}`),
      `${label(limits[limits.length - 1])} ou +`,
    ],
    known,
    ({ spread }) => limits.filter((limit) => spread >= limit).length,
  );
}

const TERMS = [1, 3, 5, 10];

export function termParts({ credits }: Quality) {
  return shares(
    ["1 ano", "1 a 3", "3 a 5", "5 a 10", "10 ou +"],
    credits.filter(({ term }) => term !== null),
    ({ term }) => TERMS.filter((limit) => term! >= limit).length,
  );
}

function shares<T extends { value: number }>(
  labels: string[],
  items: T[],
  place: (item: T) => number,
): Part[] {
  const total = sumOf(items, ({ value }) => value);
  return labels.map((label, index) => ({
    label,
    share: sumOf(
      items.filter((item) => place(item) === index),
      ({ value }) => value,
    ) / (total || 1),
  }));
}

/** the parts of the credits with the same label, leaving out what has none */
export function partsBy({ credits }: Quality, label: (credit: Credit) => string | null): Part[] {
  const known = credits.filter((credit) => label(credit) !== null);
  const total = sumOf(known, ({ value }) => value);
  return grouped(
    known,
    (credit) => label(credit)!,
    ({ value }) => value / total,
  );
}

const small = new Set(["de", "da", "do", "das", "dos", "e"]);
const noise =
  /\b(s\.?\/?a\.?|ltda\.?|sec[a-z]*ti[a-z]*adora|companhia|cia\.?|securitizacao|securitização|de creditos|de créditos|imobiliarios|imobiliários|do agronegocio|capital|sec)\b\.?/gi;

/** turns "OPEA SECURITIZADORA S.A." into "Opea" */
export function issuerName(issuer: string) {
  const short = issuer.replace(/\bcri\b.*/i, " ").replace(noise, " ").replace(/[^\p{L}\p{N}&]+/gu, " ").trim();
  const words = (short || issuer).split(/\s+/);
  while (words.length > 1 && small.has(words[words.length - 1].toLowerCase())) words.pop();
  while (words.length > 1 && small.has(words[0].toLowerCase())) words.shift();
  return calm(words.slice(0, 3).join(" "));
}

/** turns "BTG PACTUAL SERVIÇOS" into "Btg Pactual Serviços" */
export function calm(name: string) {
  return name
    .toLowerCase()
    .split(/\s+/)
    .map((word) => (small.has(word) ? word : word.charAt(0).toUpperCase() + word.slice(1)))
    .join(" ");
}

/** who issued it, whose own reports name it better than the fund does */
export function issuerOf({ issuer, certificate }: Paper) {
  return issuerName(certificate?.issuer ?? issuer);
}

export function paperName(paper: Paper) {
  const { kind, issuer, name, cetip, issue, series } = paper;
  if (kind !== "certificate") return name || issuerName(issuer);
  if (cetip) return `${issuerOf(paper)} ${cetip}`;
  const which = [issue && `${issue}ª`, series && `série ${series}`].filter(Boolean).join(", ");
  return which ? `${issuerOf(paper)} ${which}` : issuerOf(paper);
}
