import { Card, Fact } from "@/features/stocks/card";
import { Lines } from "@/features/stocks/lines";
import { formatRoundReais, formatShare, monthNames } from "@/lib/format";
import type { Fund } from "./api";
import { calm } from "./credit";
import { administrationFee, lastWith, quarterOf, shortMonth, sumOf } from "./numbers";
import { Empty, formatArea, formatCount } from "./parts";
import { kindLabels } from "./results";

export function Holders({ fund: { months } }: { fund: Fund }) {
  const known = months.filter(({ holders }) => holders !== null);
  const every = Math.ceil(known.length / 4);

  return (
    <Card title="Cotistas" className="xl:col-span-4">
      {known.length > 1 ? (
        <Lines
          id="holders"
          label="Cotistas em cada mês"
          className="ml-14 h-44"
          series={[
            {
              label: "Cotistas",
              stroke: "stroke-accent",
              colour: "bg-accent",
              area: true,
              values: known.map(({ holders }) => holders),
            },
          ]}
          labels={known
            .map(({ starts_on }, index) => ({ index, label: shortMonth(starts_on) }))
            .filter(({ index }) => index % every === every >> 1)}
          title={(index) => shortMonth(known[index].starts_on)}
          format={formatCount}
          fromZero
        />
      ) : (
        <Empty>O fundo não informa</Empty>
      )}
    </Card>
  );
}

export function Fees({ fund }: { fund: Fund }) {
  const yearly = administrationFee(fund);
  const quarter = lastWith(fund.quarters, (quarter) => (quarter.results ? quarter : null));
  const results = quarter?.results;

  return (
    <Card title="Taxas" className="xl:col-span-4">
      {results ? (
        <dl className="-my-2">
          <Fact label="Administração">
            {yearly === null ? "–" : `${formatShare(yearly)} ao ano`}
          </Fact>
          <Fact label={`Performance no ${quarterOf(quarter.ends_on)}`}>
            {results.performance_fee === 0
              ? "Não cobrada"
              : formatRoundReais(Math.abs(results.performance_fee))}
          </Fact>
          <Fact label={`Despesas no ${quarterOf(quarter.ends_on)}`}>
            {formatRoundReais(Math.abs(results.expenses))}
          </Fact>
          <Fact label="Do resultado bruto">
            {results.result - results.expenses > 0
              ? formatShare(Math.abs(results.expenses) / (results.result - results.expenses))
              : "–"}
          </Fact>
        </dl>
      ) : (
        <Empty>O fundo não informa</Empty>
      )}
    </Card>
  );
}

/** without what kind of company it is, which says nothing here */
function administratorName(name: string) {
  const [short] = name.split(
    /\s+(?:-|s\.?\/?a\b|ltda|dtvm|distribuidora|corretora|servi[cç]os|administradora|administra[cç][aã]o)/i,
  );
  return calm(short).replace(/\b(bem|btg|brl|xp|bnp|brb|cm|bny|rjb|id|qi)\b/gi, (word) => word.toUpperCase());
}

/** showing only what is known */
export function AboutFund({ fund }: { fund: Fund }) {
  const { kind, segment, administrator, management, term, started_on } = fund.about!;
  const buildings = lastWith(fund.quarters, ({ buildings }) =>
    buildings.length > 0 ? buildings : null,
  );
  const fee = administrationFee(fund);
  const isBrick = kind === "brick";
  const facts = [
    {
      label: "Tipo",
      value: isBrick && segment ? `Tijolo, ${segment.toLowerCase()}` : kindLabels[kind],
    },
    { label: "Imóveis", value: isBrick && buildings?.length },
    { label: "Área", value: isBrick && buildings && formatArea(sumOf(buildings, ({ area }) => area)) },
    { label: "Administrador", value: administrator && administratorName(administrator) },
    { label: "Gestão", value: management },
    {
      label: "Início",
      value:
        started_on &&
        // a fund that already told of itself did not start later
        started_on.slice(0, 7) <= (fund.months[0]?.starts_on ?? started_on).slice(0, 7) &&
        `${monthNames[Number(started_on.slice(5, 7)) - 1]} de ${started_on.slice(0, 4)}`,
    },
    { label: "Prazo", value: term },
    { label: "Taxa de administração", value: isBrick && fee && `${formatShare(fee)} ao ano` },
  ].filter(({ value }) => value);

  return (
    <Card title="Sobre o fundo" className="xl:col-span-4">
      <dl className="-my-2">
        {facts.map(({ label, value }) => (
          <div
            key={label}
            className="flex items-center justify-between gap-4 border-default py-2.5 not-last:border-b"
          >
            <dt className="shrink-0 text-secondary">{label}</dt>
            <dd
              data-tip={String(value).length > 28 ? value : undefined}
              className="min-w-0 truncate font-semibold tabular-nums"
            >
              {value}
            </dd>
          </div>
        ))}
      </dl>
    </Card>
  );
}
