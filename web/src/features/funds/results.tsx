import { useState } from "react";
import { ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Choices } from "@/components/fields";
import { Bars } from "@/features/stocks/bars";
import { Card, Legend } from "@/features/stocks/card";
import {
  formatFactor,
  formatReais,
  formatRoundReais,
  formatShare,
  formatWholeShare,
} from "@/lib/format";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Fund, FundKind, Results } from "./api";
import { distributedIn, issuesOf, perUnit, quarterOf, shortMonth, yearsOf, type Year } from "./numbers";
import { Empty, formatCount, headClass, rowClass } from "./parts";

/** how many quarters can be chosen */
const QUARTERS = 4;
/** the years before this one */
const YEARS = 6;
const AVERAGED = 5;
const ISSUES = 5;
/** of the CDI, for what is kept for more than two years */
const TAX = 0.15;

/** what came in, what was spent and what was left for the holders */
export function Income({ fund }: { fund: Fund }) {
  const quarters = fund.quarters.filter(({ results }) => results !== null).slice(-QUARTERS);
  const last = quarters[quarters.length - 1];
  const [chosen, setChosen] = useState(last?.ends_on);
  const quarter = quarters.find(({ ends_on }) => ends_on === chosen) ?? last;

  return (
    <Card
      title="De onde vem o rendimento"
      className="xl:col-span-8"
      aside={
        quarters.length > 1 && (
          <Choices
            legend="Trimestre do resultado"
            options={Object.fromEntries(
              quarters.map(({ ends_on }) => [ends_on, quarterOf(ends_on)]),
            )}
            value={quarter.ends_on}
            onChange={setChosen}
          />
        )
      }
    >
      {quarter ? (
        <Waterfall
          key={quarter.ends_on}
          results={quarter.results!}
          distributed={distributedIn(fund, quarter)}
        />
      ) : (
        <Empty>O fundo não informa</Empty>
      )}
    </Card>
  );
}

function Waterfall({ results, distributed }: { results: Results; distributed: number | null }) {
  const [hovered, setHovered] = useState<number | null>(null);
  let level = 0;
  const steps = [
    { label: "Imóveis", value: results.buildings, colour: "bg-accent" },
    { label: "CRI e cotas", value: results.papers, colour: "bg-accent-70" },
    { label: "Caixa", value: results.cash, colour: "bg-accent-45" },
    { label: "Despesas", value: results.expenses, colour: "bg-(--border-strong)" },
  ]
    .filter(({ value }) => Math.abs(value) > Math.abs(results.result) / 500)
    .map((step) => ({ ...step, from: level, to: (level += step.value) }));
  const bars = [
    ...steps,
    { label: "Resultado", value: results.result, from: 0, to: results.result, colour: "bg-accent" },
    ...(distributed === null
      ? []
      : [
          {
            label: "Distribuído",
            value: distributed,
            from: 0,
            to: distributed,
            colour: "bg-inverse",
          },
        ]),
  ];
  const ends = bars.flatMap(({ from, to }) => [from, to]);
  const ticks = ticksFor(Math.min(...ends, 0), Math.max(...ends), Math.max(...ends) / 4 || 1);
  const y = depthOn(ticks);
  const width = 100 / bars.length;

  return (
    <div className="relative mb-6 ml-16 h-56 text-caption tabular-nums">
      <Gridlines ticks={ticks}>{formatRoundReais}</Gridlines>
      <ol
        aria-label="Resultado do trimestre"
        onPointerLeave={() => setHovered(null)}
        className="relative flex h-full"
      >
        {bars.map(({ label, value, from, to, colour }, index) => (
          <li
            key={label}
            data-dimmed={(hovered !== null && hovered !== index) || undefined}
            onPointerEnter={() => setHovered(index)}
            className="group relative flex-1"
          >
            <span
              aria-hidden
              style={{
                top: `${y(Math.max(from, to))}%`,
                height: `${Math.abs(y(from) - y(to))}%`,
              }}
              className={`absolute inset-x-[18%] min-h-0.5 rounded-3 transition-opacity group-data-dimmed:opacity-40 ${colour}`}
            />
            {index < steps.length && (
              <span
                aria-hidden
                style={{ top: `${y(to)}%` }}
                className="absolute -right-[18%] left-[82%] border-t border-dashed border-strong"
              />
            )}
            <span
              style={{ bottom: `${100 - y(Math.max(from, to))}%` }}
              className="absolute inset-x-0 pb-1 text-center"
            >
              {(value / 1e6).toLocaleString("pt-BR", {
                minimumFractionDigits: 1,
                maximumFractionDigits: 1,
              })}
            </span>
            <span className="absolute inset-x-0 top-full truncate pt-2 text-center text-secondary">
              {label}
            </span>
          </li>
        ))}
      </ol>
      {hovered !== null && (
        <ChartTooltip
          title={bars[hovered].label}
          start={hovered * width}
          end={(hovered + 1) * width}
        >
          <TooltipRow colour={bars[hovered].colour} label="No trimestre">
            {formatReais(bars[hovered].value)}
          </TooltipRow>
          {hovered === steps.length + 1 && results.result > 0 && (
            <TooltipRow label="Do resultado">
              {formatShare(bars[hovered].value / results.result)}
            </TooltipRow>
          )}
        </ChartTooltip>
      )}
    </div>
  );
}

/** the earliest first, up to now */
function shownYears(fund: Fund, is: (year: Year) => boolean) {
  return yearsOf(fund)
    .slice(0, YEARS + 1)
    .filter(is)
    .toReversed();
}

const labelOf = ({ year }: Year) => (year === null ? "hoje" : String(year).slice(2));

export function PriceToBook({ fund }: { fund: Fund }) {
  const years = shownYears(fund, ({ priceToBook }) => priceToBook !== null);
  const before = years.filter(({ year }) => year !== null).slice(-AVERAGED);
  const average =
    before.length > 1
      ? before.reduce((sum, { priceToBook }) => sum + priceToBook!, 0) / before.length
      : null;

  return (
    <Card title="P/VP" className="xl:col-span-4">
      {years.length > 0 ? (
        <Bars
          label="P/VP no fim de cada ano"
          className="ml-9 h-44"
          periods={years.map(labelOf)}
          series={[
            {
              label: "P/VP",
              colour: "bg-accent-45",
              now: "bg-accent",
              values: years.map(({ priceToBook }) => priceToBook),
            },
          ]}
          format={formatFactor}
          average={average}
        />
      ) : (
        <Empty>Sem o valor patrimonial</Empty>
      )}
      {average !== null && (
        <Legend
          items={[
            {
              label: `Média de ${before.length} anos ${formatFactor(average)}`,
              colour: "bg-inverse",
            },
          ]}
        />
      )}
    </Card>
  );
}

const taxes = { gross: "Bruto", net: "Após IR" };

/** next to the CDI, whose tax the income of a fund does not pay */
export function Yield({ fund }: { fund: Fund }) {
  const [tax, setTax] = useState<keyof typeof taxes>(
    fund.about?.kind === "paper" ? "net" : "gross",
  );
  const years = shownYears(fund, ({ dividendYield }) => dividendYield !== null);
  const kept = tax === "net" ? 1 - TAX : 1;
  const cdi = tax === "net" ? "CDI após 15% de IR" : "CDI";

  return (
    <Card
      title="Dividend yield"
      className="xl:col-span-4"
      aside={
        years.length > 0 && (
          <Choices legend="Imposto do CDI" options={taxes} value={tax} onChange={setTax} />
        )
      }
    >
      {years.length > 0 ? (
        <>
          <Bars
            label="Dividend yield e CDI de cada ano"
            className="ml-11 h-44"
            periods={years.map(labelOf)}
            series={[
              {
                label: fund.ticker,
                colour: "bg-accent",
                values: years.map(({ dividendYield }) => dividendYield),
              },
              {
                label: cdi,
                colour: "bg-(--border-strong)",
                values: years.map(({ cdi }) => cdi && cdi * kept),
              },
            ]}
            format={formatShare}
            formatTick={formatWholeShare}
          />
          <Legend
            items={[
              { label: fund.ticker, colour: "bg-accent" },
              { label: cdi, colour: "bg-(--border-strong)" },
            ]}
          />
        </>
      ) : (
        <Empty>Ainda não há um ano inteiro de rendimentos</Empty>
      )}
    </Card>
  );
}

export function EarnedAndPaid({ fund }: { fund: Fund }) {
  const quarters = perUnit(fund).slice(-7);
  const series = [
    { label: "Resultado", colour: "bg-accent", values: quarters.map(({ result }) => result) },
    {
      label: "Distribuído",
      colour: "bg-(--border-strong)",
      values: quarters.map(({ distributed }) => distributed),
    },
  ];

  return (
    <Card title="Resultado e distribuição por cota" className="xl:col-span-4">
      {quarters.length > 0 ? (
        <>
          <Bars
            label="Resultado e distribuição por cota"
            className="ml-14 h-44"
            periods={quarters.map(({ ends_on }) => quarterOf(ends_on))}
            series={series}
            format={formatReais}
          />
          <Legend items={series} />
        </>
      ) : (
        <Empty>O fundo não informa</Empty>
      )}
    </Card>
  );
}

export function Issues({ fund }: { fund: Fund }) {
  const issues = issuesOf(fund).slice(0, ISSUES);

  return (
    <Card title="Emissões" className="xl:col-span-4">
      {issues.length > 0 ? (
        <table className="-my-2 w-full text-right tabular-nums">
          <thead>
            <tr className={`${headClass} *:first:text-left`}>
              <th>Quando</th>
              <th>Cotas</th>
              <th data-tip="Preço no fim da emissão sobre o valor patrimonial da cota. Abaixo de 1, quem já tinha cotas foi diluído">
                P/VP na época
              </th>
            </tr>
          </thead>
          <tbody>
            {issues.map(({ from, to, units, priceToBook }) => (
              <tr key={from} className={`${rowClass} *:first:text-left`}>
                <td className="font-semibold text-primary">
                  {from === to ? shortMonth(from) : `${shortMonth(from)} a ${shortMonth(to)}`}
                </td>
                <td>{formatCount(units)}</td>
                <td>{priceToBook === null ? "–" : formatFactor(priceToBook)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <Empty>
          {fund.months.length > 0
            ? `Nenhuma desde ${shortMonth(fund.months[0].starts_on)}`
            : "O fundo não informa"}
        </Empty>
      )}
    </Card>
  );
}

export const kindLabels: Record<FundKind, string> = {
  brick: "Tijolo",
  paper: "Papel",
  funds: "Fundo de fundos",
  other: "Outros",
};
