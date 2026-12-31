import { useState } from "react";
import { Gridlines } from "@/components/chart";
import { Select } from "@/components/select";
import { Card, Fact, Legend } from "@/features/stocks/card";
import { closest, Labelled, selectClass, usualOf } from "@/features/stocks/sector";
import { formatRoundReais, formatShare, monthNames } from "@/lib/format";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Fund, Paper } from "./api";
import {
  backingLabels,
  equityOfPapers,
  indexLabels,
  paperName,
  partsBy,
  rateOf,
  spreadParts,
  termParts,
  type Credit,
  type Quality,
} from "./credit";
import { ShareColumns } from "./leases";
import { weighted } from "./numbers";
import { Empty, headClass, Highlight, largest, type Part, rowClass, ShareBars, StackedBar } from "./parts";

type Axis = "term" | "spread" | "duration" | "overdue" | "share";

const [SMALLEST, LARGEST] = [10, 40];
const LATE = 5;

/** how good the credit of the fund is, as a whole and paper by paper */
export function CreditQuality({
  fund,
  quality,
  picked,
  onPick,
}: {
  fund: Fund;
  quality: Quality;
  picked: Paper | null;
  onPick: (paper: Paper) => void;
}) {
  const { credits, coverage, index } = quality;
  const [across, setAcross] = useState<Axis>("term");
  const [up, setUp] = useState<Axis>("spread");
  const [hovered, setHovered] = useState<Paper | null>(null);
  const equity = equityOfPapers(fund);
  const shown =
    credits.find((credit) => isSame(credit, hovered)) ??
    credits.find((credit) => isSame(credit, picked)) ??
    credits[0];

  const highlights = [
    { label: `Spread médio sobre ${indexLabels[index]}`, value: percent(quality.spread, 2) },
    { label: "Prazo médio", value: years(quality.term) },
    { label: "Duration", value: years(quality.duration) },
    { label: "Cota sênior", value: share(quality.senior) },
    { label: "10 maiores CRI", value: share(quality.largest) },
    { label: "Parcelas vencidas", value: share(quality.overdue) },
  ];

  return (
    <Card
      title="Qualidade do crédito"
      aside={
        <p
          data-tip="Os CRI cujos dados a securitizadora entrega à CVM. O resto fica fora destas contas"
          className="cursor-help text-caption text-secondary"
        >
          {formatShare(coverage)} do valor em CRI
        </p>
      }
    >
      <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-10 border border-default bg-(--border-default) tabular-nums [--tile:var(--bg-app)] sm:grid-cols-3 xl:grid-cols-6">
        {highlights.map((highlight) => (
          <Highlight key={highlight.label} {...highlight} />
        ))}
      </dl>
      <div className="grid gap-x-8 gap-y-6 lg:grid-cols-[minmax(0,1fr)_300px]">
        <div className="flex min-w-0 flex-col gap-5">
          <div className="flex flex-wrap gap-1.5">
            <AxisSelect label="Horizontal" value={across} index={index} onChange={setAcross} />
            <AxisSelect label="Vertical" value={up} index={index} onChange={setUp} />
          </div>
          <CreditMap
            {...{ credits, across, up, index, equity, shown, onPick }}
            onHover={setHovered}
          />
          <Legend
            items={[
              { label: "Selecionado", colour: "bg-accent" },
              { label: "Em dia", colour: "bg-accent-45" },
              { label: "Com parcelas vencidas", colour: "bg-inverse" },
            ]}
          />
        </div>
        <Detail credit={shown} equity={equity} />
      </div>
    </Card>
  );
}

function isSame(credit: Credit, paper: Paper | null) {
  return paper !== null && credit.value === paper.value && paperName(credit) === paperName(paper);
}

function valueOn(axis: Axis, { term, certificate, value }: Credit, equity: number | null) {
  if (axis === "term") return term;
  if (axis === "spread") return certificate.rate?.spread ?? null;
  if (axis === "share") return equity && (value / equity) * 100;
  if (axis === "overdue") return certificate.overdue === null ? null : certificate.overdue * 100;
  return certificate.duration;
}

function CreditMap({
  credits,
  across,
  up,
  index,
  equity,
  shown,
  onHover,
  onPick,
}: {
  credits: Credit[];
  across: Axis;
  up: Axis;
  index: Quality["index"];
  equity: number | null;
  shown: Credit;
  onHover: (paper: Paper | null) => void;
  onPick: (paper: Paper) => void;
}) {
  // spreads over different indices can not be compared
  const usesSpread = across === "spread" || up === "spread";
  const placed = credits
    .filter(({ certificate }) => !usesSpread || certificate.rate?.index === index)
    .flatMap((credit) => {
      const [left, high] = [valueOn(across, credit, equity), valueOn(up, credit, equity)];
      return left === null || high === null ? [] : [{ credit, left, high }];
    });
  const [isUsualX, isUsualY] = [
    usualOf(placed.map(({ left }) => left)),
    usualOf(placed.map(({ high }) => high)),
  ];
  const inside = placed.filter(({ left, high }) => isUsualX(left) && isUsualY(high));
  if (inside.length === 0) return <Empty>Sem dados para estes eixos</Empty>;

  const xs = inside.map(({ left }) => left);
  const ys = inside.map(({ high }) => high);
  const xTicks = ticksFor(Math.min(0, ...xs), Math.max(...xs), Math.max(...xs) / 6 || 1);
  const yTicks = ticksFor(Math.min(...ys), Math.max(...ys), Math.max(...ys) / 6 || 1);
  const [depth, fromRight] = [depthOn(yTicks), depthOn(xTicks)];
  const heaviest = Math.max(...inside.map(({ credit }) => credit.value));
  const bubbles = inside.map(({ credit, left, high }) => ({
    credit,
    x: 100 - fromRight(left),
    y: depth(high),
    width: Math.max(Math.sqrt(credit.value / heaviest) * LARGEST, SMALLEST),
  }));
  const mean = weighted(
    inside,
    ({ credit }) => credit.value,
    ({ high }) => high,
  );
  const outside = credits.length - inside.length;

  return (
    <>
      <div
        className="relative mr-4 mb-6 ml-12 h-72 cursor-pointer text-caption text-secondary tabular-nums"
        onPointerMove={(event) => onHover(closest(event, bubbles)?.credit ?? null)}
        onPointerLeave={() => onHover(null)}
        onPointerUp={(event) => {
          const target = closest(event, bubbles);
          if (target) onPick(target.credit);
        }}
      >
        <Gridlines ticks={yTicks}>{(tick) => formatOn(up, tick)}</Gridlines>
        {mean !== null && (
          <div
            style={{ top: `${depth(mean)}%` }}
            className="absolute inset-x-0 border-t border-dashed border-inverse/70"
          />
        )}
        {bubbles.map(({ credit, x, y, width }, at) => (
          <span
            key={at}
            data-late={(credit.certificate.overdue ?? 0) > 0 || undefined}
            data-shown={credit === shown || undefined}
            style={{ left: `${x}%`, top: `${y}%`, width, height: width }}
            className="absolute -translate-1/2 rounded-full bg-accent-45 outline-2 outline-(--bg-card) transition-[left,top] duration-300 data-late:bg-inverse data-shown:z-1 data-shown:bg-accent data-shown:outline-(--surface-inverse) motion-reduce:transition-none"
          />
        ))}
        {xTicks.map((tick) => (
          <span
            key={tick}
            style={{ left: `${100 - fromRight(tick)}%` }}
            className="absolute top-full -translate-x-1/2 pt-2 whitespace-nowrap"
          >
            {formatOn(across, tick)}
          </span>
        ))}
      </div>
      {outside > 0 && (
        <p className="text-caption text-secondary">
          {outside === 1 ? "1 papel fora do mapa" : `${outside} papéis fora do mapa`}
        </p>
      )}
    </>
  );
}

function AxisSelect({
  label,
  value,
  index,
  onChange,
}: {
  label: string;
  value: Axis;
  index: Quality["index"];
  onChange: (axis: Axis) => void;
}) {
  return (
    <Labelled label={label}>
      <Select
        label={label}
        options={[
          { value: "term", label: "Prazo" },
          { value: "spread", label: `Spread sobre ${indexLabels[index]}` },
          { value: "duration", label: "Duration" },
          { value: "overdue", label: "Parcelas vencidas" },
          { value: "share", label: "Do patrimônio" },
        ]}
        value={value}
        onChange={onChange}
        className={selectClass}
      />
    </Labelled>
  );
}

function formatOn(axis: Axis, value: number) {
  const number = value.toLocaleString("pt-BR", { maximumFractionDigits: 1 });
  return axis === "term" || axis === "duration" ? `${number} anos` : `${number}%`;
}

function Detail({ credit, equity }: { credit: Credit; equity: number | null }) {
  const { certificate, matures_on, issue, series, value } = credit;
  const matures = matures_on
    ? `${monthNames[Number(matures_on.slice(5, 7)) - 1]} de ${matures_on.slice(0, 4)}`
    : "–";

  return (
    <div className="min-w-0">
      <h3 className="truncate text-section">{paperName(credit)}</h3>
      <p className="pb-1 text-caption text-secondary">
        {[issue && `${issue}ª emissão`, series && `${series}ª série`].filter(Boolean).join(", ")}
      </p>
      <dl>
        <Fact label="Taxa">{rateOf(credit)}</Fact>
        <Fact label="Vence em">{matures}</Fact>
        <Fact label="Duration">{years(certificate.duration)}</Fact>
        <Fact label="Classe">{certificate.class ?? "–"}</Fact>
        <Fact label="Lastro">{backingLabels[certificate.backing]}</Fact>
        <Fact label="Rating">{certificate.rating ?? "Não informado"}</Fact>
        <Fact label="Parcelas vencidas">{share(certificate.overdue)}</Fact>
        <Fact label="No fundo">
          {formatRoundReais(value)}
          {equity && ` (${formatShare(value / equity)})`}
        </Fact>
      </dl>
    </div>
  );
}

export function percent(value: number | null, digits = 1) {
  return value === null
    ? "–"
    : `${value.toLocaleString("pt-BR", { minimumFractionDigits: digits, maximumFractionDigits: digits })}%`;
}

function years(value: number | null) {
  if (value === null) return "–";
  const number = value.toLocaleString("pt-BR", {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  });
  return `${number} ${value < 1.95 ? "ano" : "anos"}`;
}

function share(value: number | null) {
  return value === null ? "–" : formatShare(value);
}

/** what would be shown as zero is left out */
function isSeen({ share }: Part) {
  return share >= 0.0005;
}

/** what the certificates pay, when they end and who is paid first */
export function CreditShape({ quality }: { quality: Quality }) {
  const spreads = spreadParts(quality);
  const classes = partsBy(quality, ({ certificate }) => certificate.class);
  const indexes = partsBy(quality, ({ certificate: { rate } }) => rate && indexLabels[rate.index]);

  return (
    <>
      <Card title={`Spread sobre o ${indexLabels[quality.index]}`} className="xl:col-span-4">
        {spreads ? (
          <ShareColumns label={`Do valor em ${indexLabels[quality.index]}`} parts={spreads} />
        ) : (
          <Empty>Sem faixas para este indexador</Empty>
        )}
      </Card>
      <Card title="Vencimento dos CRI" className="xl:col-span-4">
        <ShareColumns label="Do valor em CRI" parts={termParts(quality)} />
      </Card>
      <Card title="Classe" className="xl:col-span-4">
        {classes.length > 0 ? (
          <StackedBar parts={largest(classes, 3).filter(isSeen)} />
        ) : (
          <Empty>Nenhum CRI informa a classe</Empty>
        )}
        {indexes.length > 0 && (
          <>
            <h3 className="font-semibold">Indexador</h3>
            <StackedBar parts={largest(indexes, 3).filter(isSeen)} />
          </>
        )}
      </Card>
    </>
  );
}

export function BackingCard({ quality }: { quality: Quality }) {
  const parts = partsBy(quality, ({ certificate }) =>
    certificate.backing === "other" ? null : backingLabels[certificate.backing],
  );

  return (
    <Card title="Lastro" className="xl:col-span-4">
      {parts.length > 0 ? (
        <ShareBars parts={largest(parts, 5)} />
      ) : (
        <Empty>Nenhum CRI informa o lastro</Empty>
      )}
    </Card>
  );
}

export function Overdue({ quality: { credits } }: { quality: Quality }) {
  const [all, setAll] = useState(false);
  const late = credits
    .filter(({ certificate }) => (certificate.overdue ?? 0) > 0.0005)
    .sort((a, b) => b.value * b.certificate.overdue! - a.value * a.certificate.overdue!);

  return (
    <Card title="Papéis com parcelas vencidas" className="xl:col-span-8">
      {late.length === 0 ? (
        <Empty>Nenhum dos CRI com dados tem parcelas vencidas</Empty>
      ) : (
        <div className="-my-2 overflow-x-auto scheme-dark">
          <table className="w-full min-w-130 whitespace-nowrap tabular-nums">
            <thead>
              <tr className={`${headClass} text-left *:nth-last-[-n+2]:text-right`}>
                <th>Papel</th>
                <th>Taxa</th>
                <th>Vence</th>
                <th>No fundo</th>
                <th data-tip="Quanto do que é devido no CRI já venceu e não foi pago">
                  Vencido no CRI
                </th>
              </tr>
            </thead>
            <tbody>
              {(all ? late : late.slice(0, LATE)).map((credit, index) => (
                <tr key={index} className={`${rowClass} *:nth-last-[-n+2]:text-right`}>
                  <td className="font-semibold text-primary">{paperName(credit)}</td>
                  <td>{rateOf(credit)}</td>
                  <td>{credit.matures_on?.slice(0, 4) ?? "–"}</td>
                  <td>{formatRoundReais(credit.value)}</td>
                  <td>{share(credit.certificate.overdue)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {late.length > LATE && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="cursor-pointer self-start text-caption font-semibold text-accent hover:underline"
        >
          {all ? "Ver menos" : `Ver os ${late.length} papéis`}
        </button>
      )}
    </Card>
  );
}
