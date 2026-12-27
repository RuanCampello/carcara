import { XIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { Choices, Field } from "@/components/fields";
import { Switch } from "@/components/switch";
import { parseDecimal } from "@/lib/decimal";
import { formatRoundReais, formatShare, formatWholeReais, monthNames } from "@/lib/format";
import { fetchStock, type Day, type Stock } from "./api";
import { Card } from "./card";
import { Lines, type LineSeries } from "./lines";
import { axisOf, daysOf, placesOf, spans, type Span } from "./span";
import { AddStock } from "./stock-search";

const LIMIT = 1_000_000_000_000;
const DAY = 86_400_000;

const indices = {
  ibovespa: { label: "Ibovespa", stroke: "stroke-series-ibov", colour: "bg-series-ibov" },
  cdi: { label: "CDI", stroke: "stroke-series-cdi", colour: "bg-series-cdi" },
  ipca: { label: "IPCA", stroke: "stroke-series-ipca", colour: "bg-series-ipca" },
};

type Index = keyof typeof indices;

const others = [
  { stroke: "stroke-series-small", colour: "bg-series-small" },
  { stroke: "stroke-series-ifix", colour: "bg-series-ifix" },
  { stroke: "stroke-series-sp500", colour: "bg-series-sp500" },
];

/** what an amount put in the stock years ago would be now, next to other places it could have gone */
export function Simulator({ stock }: { stock: Stock }) {
  const [text, setText] = useState("10.000,00");
  const [span, setSpan] = useState<Span>("10");
  const [reinvests, setReinvests] = useState(true);
  const [sellsRights, setSellsRights] = useState(true);
  const [real, setReal] = useState(false);
  const [compared, setCompared] = useState<Index[]>(["ibovespa", "cdi"]);
  const [added, setAdded] = useState<Stock[]>([]);
  const [failed, setFailed] = useState(false);

  const typed = parseDecimal(text, 2, LIMIT);
  const amount = Number(typed ?? 0);
  // all of them have to start on the same day
  const since = [
    ...added.map(({ days }) => days[0].on),
    compared.includes("ibovespa")
      ? (stock.days.find(({ ibovespa }) => ibovespa !== null)?.on ?? "")
      : "",
  ].reduce((latest, on) => (on > latest ? on : latest), "");
  const days = daysOf(stock.days, span, since);
  if (days.length < 2) return null;

  const [first, last] = [days[0], days[days.length - 1]];
  const years = (Date.parse(last.on) - Date.parse(first.on)) / DAY / 365.25;
  const discount = (values: number[]) =>
    real ? values.map((value, index) => value / (days[index].ipca / first.ipca)) : values;

  const own = worthOf(days, amount, reinvests, sellsRights);
  const hasRights = [days, ...added.map(({ days: theirs }) => alignedTo(days, theirs))].some(
    (days) => days[days.length - 1].rights > days[0].rights,
  );
  const main = { label: stock.ticker, stroke: "stroke-accent", colour: "bg-accent" };
  const series: (LineSeries & { values: number[] })[] = [
    { ...main, values: discount(own) },
    ...compared.map((index) => ({
      ...indices[index],
      values: discount(days.map((day) => (amount * (day[index] ?? 0)) / (first[index] || 1))),
    })),
    ...added.map(({ ticker, days: theirs, payouts_known }, index) => ({
      label: payouts_known ? ticker : `${ticker} sem proventos`,
      ...others[index],
      values: discount(worthOf(alignedTo(days, theirs), amount, reinvests, sellsRights)),
    })),
  ];
  const nominal: LineSeries = {
    label: `${stock.ticker} nominal`,
    stroke: "stroke-accent-70",
    colour: "bg-accent-70",
    dashed: true,
    values: own,
  };

  const add = async (ticker: string) => {
    setFailed(false);
    if (ticker === stock.ticker || added.some((other) => other.ticker === ticker)) return;
    try {
      const other = await fetchStock(ticker);
      if (other.days.length > 1) setAdded((added) => [...added, other]);
    } catch {
      setFailed(true);
    }
  };

  return (
    <Card title="Simulador">
      <div className="grid gap-x-8 gap-y-6 lg:grid-cols-[252px_minmax(0,1fr)]">
        <div className="flex flex-col gap-4">
          <Field
            label="Valor investido"
            prefix="R$"
            inputMode="decimal"
            value={text}
            onChange={(event) => setText(event.target.value)}
            help={typed === null && "Número inválido"}
          />
          <Choices
            legend="Período"
            showLegend
            options={spans}
            value={span}
            onChange={setSpan}
          />
          <Switch
            label="Reinvestir proventos"
            hint={stock.payouts_known ? undefined : "Os proventos desta ação ainda não foram carregados"}
            checked={reinvests && stock.payouts_known}
            disabled={!stock.payouts_known}
            onChange={setReinvests}
          />
          <Switch
            label="Vender subscrições"
            hint={hasRights ? undefined : "Nenhuma subscrição no período"}
            checked={sellsRights && hasRights}
            disabled={!hasRights}
            onChange={setSellsRights}
          />
          <Switch label="Descontar inflação" checked={real} onChange={setReal} />
          <div className="flex flex-col gap-1.5">
            <p className="text-caption text-secondary">Comparar com</p>
            <div className="flex flex-wrap gap-1.5">
              {(Object.keys(indices) as Index[]).map((index) => (
                <button
                  key={index}
                  type="button"
                  aria-pressed={compared.includes(index)}
                  onClick={() =>
                    setCompared(
                      (Object.keys(indices) as Index[]).filter(
                        (other) => (other === index) !== compared.includes(other),
                      ),
                    )
                  }
                  className="group flex h-7 cursor-pointer items-center gap-1.5 rounded-6 border border-strong px-2.5 text-caption text-secondary transition-colors hover:text-primary aria-pressed:border-transparent aria-pressed:bg-raised aria-pressed:text-primary"
                >
                  <span
                    className={`size-2 rounded-3 opacity-40 group-aria-pressed:opacity-100 ${indices[index].colour}`}
                  />
                  {indices[index].label}
                </button>
              ))}
              {added.map(({ ticker }, index) => (
                <button
                  key={ticker}
                  type="button"
                  aria-label={`Tirar ${ticker}`}
                  onClick={() => setAdded(added.filter((other) => other.ticker !== ticker))}
                  className="flex h-7 cursor-pointer items-center gap-1.5 rounded-6 bg-raised px-2.5 text-caption"
                >
                  <span className={`size-2 rounded-3 ${others[index].colour}`} />
                  {ticker}
                  <XIcon size={10} weight="bold" className="text-secondary" />
                </button>
              ))}
              {added.length < others.length && <AddStock onPick={add} />}
            </div>
            {failed && (
              <p role="alert" className="text-caption text-secondary">
                Não foi possível carregar a ação
              </p>
            )}
          </div>
        </div>
        <div className="flex min-w-0 flex-col gap-5">
          <dl className="flex flex-wrap gap-x-10 gap-y-3 tabular-nums">
            {series.map(({ label, colour, values }) => {
              const end = values[values.length - 1];
              const total = amount > 0 ? end / amount : 1;
              return (
                <div key={label}>
                  <dt className="flex items-center gap-2 text-caption text-secondary">
                    <span className={`size-2 rounded-3 ${colour}`} />
                    {label}
                  </dt>
                  <dd className="text-number">R$ {formatWholeReais(end)}</dd>
                  <dd className="text-caption text-secondary">
                    {years > 1.01
                      ? `${formatShare(total ** (1 / years) - 1)} ao ano`
                      : `${formatShare(total - 1)} no período`}
                  </dd>
                </div>
              );
            })}
          </dl>
          <Lines
            id={span}
            label="Valor investido ao longo do tempo"
            className="ml-16 h-60"
            series={real ? [nominal, ...series] : series}
            places={placesOf(days)}
            labels={axisOf(days, span)}
            title={(index) => monthOf(days[index].on)}
            format={formatRoundReais}
            fromZero={span !== "1"}
          />
        </div>
      </div>
    </Card>
  );
}

/** what `amount` put in on the first day was worth on each one, with what it paid either way */
function worthOf(days: Day[], amount: number, reinvests: boolean, sellsRights: boolean) {
  const [first] = days;
  return days.map((day) => {
    const paid = day.paid - first.paid + (sellsRights ? day.rights - first.rights : 0);
    const rightsGrowth = sellsRights ? day.rights_growth / first.rights_growth : 1;
    return (
      amount *
      (reinvests ? (day.growth / first.growth) * rightsGrowth : (day.price + paid) / first.price)
    );
  });
}

/** the last of `theirs` up to each of the days */
function alignedTo(days: Day[], theirs: Day[]) {
  let index = 0;
  return days.map(({ on }) => {
    while (index + 1 < theirs.length && theirs[index + 1].on <= on) index += 1;
    return theirs[index];
  });
}

function monthOf(date: string) {
  return `${Number(date.slice(8))} de ${monthNames[Number(date.slice(5, 7)) - 1].toLowerCase()} de ${date.slice(0, 4)}`;
}
