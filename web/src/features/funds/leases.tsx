import { useState } from "react";
import { Choices } from "@/components/fields";
import { Bars } from "@/features/stocks/bars";
import { Card, Fact, Legend } from "@/features/stocks/card";
import { Lines } from "@/features/stocks/lines";
import { formatShare, formatWholeShare } from "@/lib/format";
import type { Fund, Leases } from "./api";
import { lastOf, lastWith, quarterOf, shortMonth, sumOf } from "./numbers";
import {
  buildingName,
  Empty,
  formatArea,
  grouped,
  largest,
  ShareBars,
  StackedBar,
  UNKNOWN,
} from "./parts";

const DEALS = 5;

/** as the manager tells it, which is what the reports of the fund show */
export function VacancyCard({ fund: { vacancies, quarters } }: { fund: Fund }) {
  const last = lastOf(vacancies);
  const area = lastWith(quarters, ({ buildings }) => sumOf(buildings, ({ area }) => area) || null);
  if (!last) {
    return (
      <Card title="Vacância" className="xl:col-span-8">
        <Empty>Sem dado confiável do gestor</Empty>
      </Card>
    );
  }

  const facts = [
    { label: "Financeira", value: percent(last.financial) },
    { label: "Física", value: percent(last.physical) },
    {
      label: "Área vaga",
      value: area && last.physical !== null ? formatArea((area * last.physical) / 100) : "–",
    },
  ];
  const series = [
    {
      label: "Financeira",
      legend: "Financeira, parte da receita",
      stroke: "stroke-accent",
      colour: "bg-accent",
      area: vacancies.every(({ financial }) => financial !== null),
      values: vacancies.map(({ financial }) => financial),
    },
    {
      label: "Física",
      legend: "Física, parte da área",
      stroke: "stroke-(--surface-inverse)",
      colour: "bg-inverse",
      dashed: true,
      values: vacancies.map(({ physical }) => physical),
    },
      // one alone makes no line
  ].filter(({ values }) => values.filter((value) => value !== null).length > 1);

  return (
    <Card
      title="Vacância"
      className="xl:col-span-8"
      aside={
        <p className="text-caption text-secondary">Relatório do gestor, {shortMonth(last.month)}</p>
      }
    >
      <dl className="flex flex-wrap gap-x-10 gap-y-2 tabular-nums">
        {facts.map(({ label, value }) => (
          <div key={label}>
            <dt className="text-caption text-secondary">{label}</dt>
            <dd className="text-section">{value}</dd>
          </div>
        ))}
      </dl>
      {vacancies.length > 2 && series.length > 0 && (
        <>
          <Lines
            id="vacancy"
            label="Vacância em cada mês"
            className="ml-11 h-44"
            series={series}
            labels={vacancies
              .map(({ month }, index) => ({ index, label: shortMonth(month) }))
              .filter(({ index }) => (vacancies.length - 1 - index) % 3 === 0)}
            title={(index) => shortMonth(vacancies[index].month)}
            format={(value) => formatShare(value / 100)}
            fromZero
          />
          <Legend items={series.map(({ legend, colour }) => ({ label: legend, colour }))} />
        </>
      )}
    </Card>
  );
}

function percent(value: number | null) {
  return value === null ? "–" : formatShare(value / 100);
}

const splits = { sector: "Setor", state: "Estado" };

export function RentSplit({ fund: { quarters } }: { fund: Fund }) {
  const [by, setBy] = useState<keyof typeof splits>("sector");
  const buildings = lastWith(quarters, ({ buildings }) =>
    sumOf(buildings, ({ share }) => share) > 0 ? buildings : null,
  );
  const parts =
    by === "sector"
      ? grouped(
          (buildings ?? []).flatMap(({ tenants }) => tenants),
          ({ sector }) => sector ?? "Outros",
          ({ share }) => share,
        )
      : grouped(
          buildings ?? [],
          ({ state }) => state ?? UNKNOWN,
          ({ share }) => share,
        );
  const total = sumOf(parts, ({ share }) => share);

  return (
    <Card
      title="Divisão do aluguel"
      className="xl:col-span-4"
      aside={
        buildings && (
          <Choices legend="Dividir o aluguel por" options={splits} value={by} onChange={setBy} />
        )
      }
    >
      {total > 0 ? (
        <ShareBars
          parts={largest(
            parts.map(({ label, share }) => ({ label, share: share / total })),
            5,
          )}
        />
      ) : (
        <Empty>O fundo não informa</Empty>
      )}
    </Card>
  );
}

export function LeaseEnds({ fund }: { fund: Fund }) {
  const leases = leasesOf(fund);
  const parts = leases && [
    { label: "1 ano", share: leases.within_1_year },
    { label: "2 anos", share: leases.within_2_years },
    { label: "3 anos", share: leases.within_3_years },
    { label: "3+ anos", share: leases.later },
    ...(leases.open_ended > 0.0005 ? [{ label: "Sem prazo", share: leases.open_ended }] : []),
  ];

  return (
    <Card title="Vencimento dos contratos" className="xl:col-span-4">
      {parts ? <ShareColumns label="Da receita" parts={parts} /> : <Empty>O fundo não informa</Empty>}
    </Card>
  );
}

/** a column for each part, the tallest one highlighted */
export function ShareColumns({
  label,
  parts,
}: {
  label: string;
  parts: { label: string; share: number }[];
}) {
  return (
    <Bars
      label={label}
      className="ml-11 h-48"
      periods={parts.map(({ label }) => label)}
      series={[
        {
          label,
          colour: "bg-accent-45",
          highest: "bg-accent",
          values: parts.map(({ share }) => share),
        },
      ]}
      format={formatShare}
      formatTick={formatWholeShare}
      written={formatShare}
    />
  );
}

/** out of the rent, as the funds tell them out of all they earn */
export function leasesOf({ quarters }: Fund) {
  return lastWith(quarters, ({ leases }) => {
    if (!leases) return null;
    const { within_1_year, within_2_years, within_3_years, later, open_ended } = leases;
    const total = within_1_year + within_2_years + within_3_years + later + open_ended;
    // more than all of it can not be right
    if (total <= 0 || total > 1.05) return null;
    return Object.fromEntries(
      Object.entries(leases).map(([key, share]) => [key, share / total]),
    ) as Leases;
  });
}

export function Adjustments({ fund }: { fund: Fund }) {
  const leases = leasesOf(fund);
  const parts = leases
    ? [
        { label: "IPCA", share: leases.ipca },
        { label: "IGP-M", share: leases.igpm },
        { label: "INPC", share: leases.inpc },
        { label: "INCC", share: leases.incc },
      ]
    : [];
  const rest = 1 - sumOf(parts, ({ share }) => share);
  const shown = largest(parts, 4).filter(({ share }) => share >= 0.0005);

  return (
    <Card title="Reajuste dos contratos" className="xl:col-span-4">
      {shown.length > 0 ? (
        <StackedBar
          parts={rest > 0.005 ? [...shown, { label: "Outros", share: rest, isRest: true }] : shown}
        />
      ) : (
        <Empty>O fundo não informa</Empty>
      )}
    </Card>
  );
}

export function Deals({ fund: { ticker, quarters } }: { fund: Fund }) {
  const deals = quarters
    .toReversed()
    .flatMap(({ ends_on, deals }) => deals.map((deal) => ({ ...deal, ends_on })));

  return (
    <Card title="Compras e vendas" className="xl:col-span-4">
      {deals.length > 0 ? (
        <dl className="-my-2">
          {deals.slice(0, DEALS).map(({ is_sale, name, area, ends_on }, index) => (
            <Fact
              key={index}
              label={`${is_sale ? "Vendeu" : "Comprou"} ${buildingName(name, ticker)}, ${quarterOf(ends_on)}`}
            >
              {area >= 1 ? formatArea(area) : "–"}
            </Fact>
          ))}
        </dl>
      ) : (
        <Empty>{`Nenhuma desde ${quarters.length > 0 ? quarterOf(quarters[0].ends_on) : "o início"}`}</Empty>
      )}
    </Card>
  );
}

/** by area, unlike the split of the rent */
export function States({ fund: { quarters } }: { fund: Fund }) {
  const buildings = lastWith(quarters, ({ buildings }) => (buildings.length > 0 ? buildings : null));
  const total = sumOf(buildings ?? [], ({ area }) => area);
  const parts = grouped(
    buildings ?? [],
    ({ state }) => state ?? UNKNOWN,
    ({ area }) => area / (total || 1),
  );

  return (
    <Card title="Área por estado" className="xl:col-span-4">
      {total > 0 ? <ShareBars parts={largest(parts, 4)} /> : <Empty>O fundo não informa</Empty>}
    </Card>
  );
}
