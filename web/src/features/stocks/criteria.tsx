import { CheckIcon, XIcon } from "@phosphor-icons/react";
import { localToday } from "@/lib/day";
import { formatFactor, formatRoundReais, formatWholeShare } from "@/lib/format";
import type { Period, Stock } from "./api";
import { Card } from "./card";

export type Criterion = { label: string; met: boolean; value: string };

/** what buy and hold investors usually look for, leaving out what is not known */
export function Criteria({ stock }: { stock: Stock }) {
  return <CriteriaCard criteria={criteriaOf(stock)} />;
}

export function CriteriaCard({ criteria }: { criteria: Criterion[] }) {
  const met = criteria.filter(({ met }) => met).length;

  return (
    <Card
      title="Critérios"
      className="xl:col-span-4"
      aside={
        <p className="text-section text-accent">
          {met} de {criteria.length}
        </p>
      }
    >
      <ul className="flex flex-1 flex-col justify-between gap-1.5">
        {criteria.map(({ label, met, value }) => (
          <li
            key={label}
            data-met={met || undefined}
            className="group flex items-center gap-2.5 text-secondary data-met:text-primary"
          >
            {met ? (
              <CheckIcon size={14} weight="bold" className="shrink-0 text-accent" aria-label="Sim" />
            ) : (
              <XIcon size={14} weight="bold" className="shrink-0" aria-label="Não" />
            )}
            <span className="min-w-0 flex-1 truncate">{label}</span>
            <span className="text-caption text-secondary tabular-nums">{value}</span>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function criteriaOf({ periods, about, liquidity }: Stock): Criterion[] {
  const now = periods[0]?.indicators;
  const years = periods.filter(({ year }) => year !== null);
  const payout = now?.payout ?? null;
  const debt = now?.net_debt_to_ebitda ?? null;
  const multiple = now?.price_to_earnings ?? null;
  const growth = years.slice(0, -1).map(({ revenue }, index) => revenue > years[index + 1].revenue);
  const age = about?.founded_on
    ? Number(localToday().slice(0, 4)) - Number(about.founded_on.slice(0, 4))
    : null;

  /** met only when it holds in every year that is known */
  const everyYear = (label: string, test: (year: Period) => boolean | null) =>
    counted(label, years.map(test));

  return [
    everyYear("Lucro todos os anos", ({ profit }) => profit > 0),
    everyYear("ROE acima de 10%", ({ indicators }) => above(indicators.return_on_equity, 0.1)),
    counted("Receita crescendo", growth),
    everyYear("Margem líquida acima de 10%", ({ indicators }) => above(indicators.net_margin, 0.1)),
    debt !== null && {
      label: "Dívida abaixo de 3x EBITDA",
      met: debt < 3,
      value: formatFactor(debt),
    },
    everyYear("Proventos todos os anos", ({ paid }) => above(paid, 0)),
    payout !== null && {
      label: "Payout abaixo de 80%",
      met: payout < 0.8,
      value: formatWholeShare(payout),
    },
    age !== null && { label: "Mais de 30 anos", met: age > 30, value: String(age) },
    liquidity !== null && {
      label: "Liquidez acima de R$ 10 mi",
      met: liquidity > 10_000_000,
      value: formatRoundReais(liquidity),
    },
    multiple !== null && {
      label: "P/L abaixo de 15",
      met: multiple > 0 && multiple < 15,
      value: formatFactor(multiple),
    },
  ].filter((criterion) => criterion !== false);
}

function counted(label: string, years: (boolean | null)[]): Criterion | false {
  const known = years.filter((met) => met !== null);
  const count = known.filter(Boolean).length;
  return (
    known.length > 0 && {
      label,
      met: count === known.length,
      value: `${count} de ${known.length}`,
    }
  );
}

function above(value: number | null, limit: number) {
  return value === null ? null : value > limit;
}
