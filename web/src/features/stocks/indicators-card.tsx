import { CaretDownIcon, XIcon } from "@phosphor-icons/react";
import { Fragment, useState } from "react";
import { Choices } from "@/components/fields";
import { fetchStock, type IndicatorKey, type Period, type Stock } from "./api";
import { Bars, Sparkbars } from "./bars";
import { Card } from "./card";
import {
  averageOf,
  describe,
  formatIndicator,
  formatTick,
  groups,
  known,
  lately,
  medianOf,
  quarterLabel,
  telling,
} from "./indicators";
import { AddStock } from "./stock-search";

const views = { now: "Hoje", history: "Histórico" };
const paces = { yearly: "Anual", quarterly: "Trimestral" };

export function IndicatorsCard({ stock }: { stock: Stock }) {
  const [view, setView] = useState<keyof typeof views>("now");
  const [pace, setPace] = useState<keyof typeof paces>("yearly");
  const [other, setOther] = useState<Stock | null>(null);
  const [failed, setFailed] = useState(false);

  const compare = async (ticker: string) => {
    setFailed(false);
    try {
      const found = await fetchStock(ticker);
      if (found.periods.length > 0) setOther(found);
      else setFailed(true);
    } catch {
      setFailed(true);
    }
  };
  const periodsOf = ({ periods, trailing }: Stock) =>
    pace === "yearly" ? lately(periods) : [...periods.slice(0, 1), ...trailing];

  // a bank has no debt or EBITDA to speak of
  const shown = groups
    .map(({ label, keys }) => ({
      label,
      keys: keys.filter((key) => known(key, stock.periods).length > 0),
    }))
    .filter(({ keys }) => keys.length > 0);

  return (
    <Card
      title="Indicadores"
      aside={
        <div className="flex flex-wrap items-center gap-2">
          {view === "history" && (
            <>
              {failed && (
                <p role="alert" className="text-caption text-secondary">
                  Sem dados desta ação
                </p>
              )}
              {other ? (
                <button
                  type="button"
                  onClick={() => setOther(null)}
                  aria-label={`Parar de comparar com ${other.ticker}`}
                  className="flex h-7 cursor-pointer items-center gap-1.5 rounded-6 bg-raised px-2.5 text-caption"
                >
                  <span className="size-2 rounded-3 bg-series-ibov" />
                  {other.ticker}
                  <XIcon size={10} weight="bold" className="text-secondary" />
                </button>
              ) : (
                <AddStock label="Comparar" onPick={compare} />
              )}
              <Choices
                legend="Indicadores por período"
                options={paces}
                value={pace}
                onChange={setPace}
              />
            </>
          )}
          <Choices legend="Indicadores" options={views} value={view} onChange={setView} />
        </div>
      }
    >
      {view === "now" ? (
        shown.map(({ label, keys }) => (
          <section key={label} className="flex flex-col gap-2">
            <h3 className="text-caption font-medium text-secondary">{label}</h3>
            <div className="grid grid-cols-2 gap-2 md:grid-cols-3 xl:grid-cols-6">
              {keys.map((key) => (
                <Tile key={key} name={key} stock={stock} />
              ))}
            </div>
          </section>
        ))
      ) : (
        <History
          groups={shown}
          stock={stock}
          periods={periodsOf(stock)}
          other={other && { ticker: other.ticker, periods: periodsOf(other) }}
          label={pace === "yearly" ? yearLabel : quarterOf}
        />
      )}
    </Card>
  );
}

function yearLabel({ year }: Period, index: number) {
  return index === 0 ? "Atual" : String(year);
}

function shortYear({ year }: Period, index: number) {
  return index === 0 ? "Atual" : String(year).slice(2);
}

function quarterOf({ ends_on }: Period, index: number) {
  return index === 0 ? "Atual" : quarterLabel(ends_on);
}

/** the current value and its shape over the years, which opens when hovered */
function Tile({ name, stock }: { name: IndicatorKey; stock: Stock }) {
  const [open, setOpen] = useState(false);
  const { label, hint } = describe(name);
  const periods = lately(stock.periods);
  const values = periods.map((period) => telling(name, period)).toReversed();
  const current = formatIndicator(name, periods[0].indicators[name]);
  const [average, sector] = [averageOf(name, periods), medianOf(name, stock.peers)];

  return (
    <div
      tabIndex={0}
      onPointerEnter={() => setOpen(true)}
      onPointerLeave={() => setOpen(false)}
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
      className="group/tile relative flex items-end justify-between gap-2 rounded-6 bg-app px-3 py-2.5 transition-colors outline-accent hover:bg-raised/60 focus-visible:outline-2"
    >
      <dl className="min-w-0 tabular-nums">
        <dt className="truncate text-caption text-secondary">{label}</dt>
        <dd className="text-section">{current}</dd>
      </dl>
      <Sparkbars values={values} className="h-6 w-13 max-sm:hidden" />
      {open && (
        <div
          role="tooltip"
          className="pointer-events-none absolute bottom-full left-1/2 z-20 mb-2 flex w-80 max-w-[calc(100vw-4rem)] -translate-x-1/2 flex-col gap-2 rounded-10 border border-strong bg-raised p-3.5 text-caption text-secondary tabular-nums shadow-xl shadow-black/40 max-md:group-odd/tile:left-0 max-md:group-odd/tile:translate-x-0 max-md:group-even/tile:right-0 max-md:group-even/tile:left-auto max-md:group-even/tile:translate-x-0 xl:group-nth-[6n]/tile:right-0 xl:group-nth-[6n]/tile:left-auto xl:group-nth-[6n]/tile:translate-x-0 xl:group-nth-[6n+1]/tile:left-0 xl:group-nth-[6n+1]/tile:translate-x-0 motion-safe:animate-unfold"
        >
          <p className="flex justify-between text-section text-primary">
            {label}
            <span>{current}</span>
          </p>
          <p className="text-pretty">{hint}</p>
          <Bars
            label={label}
            className="mt-2 ml-9 h-24"
            periods={periods.map(shortYear).toReversed()}
            series={[{ label, colour: "bg-accent-45", now: "bg-accent", values }]}
            format={(value) => formatIndicator(name, value)}
            formatTick={(tick) => formatTick(name, tick)}
            average={average}
          />
          <dl className="flex flex-col gap-1.5">
            <TileFact label="Média do período" value={formatIndicator(name, average)} />
            {sector !== null && <TileFact label="Setor" value={formatIndicator(name, sector)} />}
          </dl>
        </div>
      )}
    </div>
  );
}

function TileFact({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between">
      <dt>{label}</dt>
      <dd className="font-semibold text-primary">{value}</dd>
    </div>
  );
}

type Compared = { ticker: string; periods: Period[] } | null;

function History({
  groups,
  stock,
  periods,
  other,
  label,
}: {
  groups: { label: string; keys: IndicatorKey[] }[];
  stock: Stock;
  periods: Period[];
  other: Compared;
  label: (period: Period, index: number) => string;
}) {
  const [opened, setOpened] = useState<IndicatorKey | null>("price_to_earnings");
  const count = periods.length + (other ? 3 : 2);

  return (
    <div className="-mt-2 overflow-x-auto scheme-dark">
      <table className="w-full min-w-240 text-right whitespace-nowrap tabular-nums">
        {groups.map(({ label: group, keys }) => (
          <tbody key={group} className="not-first:before:block not-first:before:h-5">
            <tr className="h-9 text-caption text-secondary *:px-2.5 *:font-normal">
              <th className="text-left text-body font-semibold! text-primary">{group}</th>
              <th className="max-md:hidden" />
              {periods.map((period, index) => (
                <Fragment key={index}>
                  <th className={index === 0 ? "text-primary" : ""}>{label(period, index)}</th>
                  {index === 0 && other && <th className="text-series-ibov">{other.ticker}</th>}
                </Fragment>
              ))}
            </tr>
            {keys.map((key) => (
              <Fragment key={key}>
                <tr
                  data-open={key === opened || undefined}
                  onClick={() => setOpened(key === opened ? null : key)}
                  className="group h-8 cursor-pointer border-t border-default text-secondary transition-colors *:px-2.5 hover:bg-raised/50 data-open:bg-raised data-open:text-primary"
                >
                  <th className="text-left font-normal">
                    <button
                      type="button"
                      aria-expanded={key === opened}
                      data-tip={describe(key).hint}
                      className="flex cursor-pointer items-center gap-2"
                    >
                      <CaretDownIcon
                        size={10}
                        weight="bold"
                        className="-rotate-90 transition-transform group-data-open:rotate-0"
                      />
                      {describe(key).label}
                    </button>
                  </th>
                  <td className="max-md:hidden">
                    <Sparkbars
                      values={periods.map((period) => telling(key, period)).toReversed()}
                      className="h-4 w-15"
                    />
                  </td>
                  {periods.map(({ indicators }, index) => (
                    <Fragment key={index}>
                      <td className={index === 0 ? "font-semibold text-primary" : ""}>
                        {formatIndicator(key, indicators[key])}
                      </td>
                      {index === 0 && other && (
                        <td>{formatIndicator(key, other.periods[0].indicators[key])}</td>
                      )}
                    </Fragment>
                  ))}
                </tr>
                {key === opened && (
                  <tr>
                    <td colSpan={count} className="text-left">
                      <Opened
                        name={key}
                        stock={stock}
                        periods={periods}
                        other={other}
                        labels={periods.map(label)}
                      />
                    </td>
                  </tr>
                )}
              </Fragment>
            ))}
          </tbody>
        ))}
      </table>
    </div>
  );
}

function Opened({
  name,
  stock,
  periods,
  other,
  labels,
}: {
  name: IndicatorKey;
  stock: Stock;
  periods: Period[];
  other: Compared;
  labels: string[];
}) {
  const values = known(name, periods);
  const average = averageOf(name, periods);
  const format = (value: number) => formatIndicator(name, value);
  const facts = [
    { label: "Média", value: average },
    { label: "Mínimo", value: values.length > 0 ? Math.min(...values) : null },
    { label: "Máximo", value: values.length > 0 ? Math.max(...values) : null },
    { label: "Setor hoje", value: medianOf(name, stock.peers) },
  ].filter(({ value }) => value !== null);

  return (
    <div className="flex flex-col gap-4 px-2.5 py-4 motion-safe:animate-unfold">
      <dl className="flex flex-wrap gap-x-8 gap-y-1 text-caption">
        {facts.map(({ label, value }) => (
          <div key={label} className="flex gap-2">
            <dt className="text-secondary">{label}</dt>
            <dd className="font-medium">{formatIndicator(name, value)}</dd>
          </div>
        ))}
      </dl>
      <Bars
        label={describe(name).label}
        className="ml-14 h-36"
        periods={labels.toReversed()}
        series={[
          {
            label: stock.ticker,
            colour: "bg-accent-45",
            now: "bg-accent",
            values: periods.map((period) => telling(name, period)).toReversed(),
          },
          ...(other
            ? [
                {
                  label: other.ticker,
                  colour: "bg-series-ibov",
                  // their years may not go back as far
                  values: periods
                    .map((_, index) => other.periods[index] ?? null)
                    .map((period) => period && telling(name, period))
                    .toReversed(),
                },
              ]
            : []),
        ]}
        format={format}
        average={average}
      />
    </div>
  );
}
