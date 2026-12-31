import { XIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { Choices, Field } from "@/components/fields";
import { Switch } from "@/components/switch";
import { internalReturn } from "@/features/dashboard/returns";
import { parseDecimal } from "@/lib/decimal";
import { formatRoundReais, formatShare, formatWholeReais, monthNames } from "@/lib/format";
import { fetchStock, type Day } from "./api";
import { Card } from "./card";
import { Lines, type LineSeries } from "./lines";
import { axisOf, daysOf, placesOf, spans, type Span } from "./span";
import { AddStock } from "./stock-search";

const LIMIT = 1_000_000_000_000;
const DAY = 86_400_000;

const indices = {
  ibovespa: {
    label: "Ibovespa",
    hint: "O índice das ações mais negociadas da B3, que já conta os proventos reinvestidos",
    stroke: "stroke-series-ibov",
    colour: "bg-series-ibov",
  },
  cdi: {
    label: "CDI",
    hint: "Uma renda fixa que rende 100% do CDI, sem descontar o imposto de renda",
    stroke: "stroke-series-cdi",
    colour: "bg-series-cdi",
  },
  ipca: {
    label: "IPCA",
    hint: "O mesmo dinheiro corrigido só pela inflação",
    stroke: "stroke-series-ipca",
    colour: "bg-series-ipca",
  },
};

type Index = keyof typeof indices;

const others = [
  { stroke: "stroke-series-small", colour: "bg-series-small" },
  { stroke: "stroke-series-ifix", colour: "bg-series-ifix" },
  { stroke: "stroke-series-sp500", colour: "bg-series-sp500" },
];

/** a stock, or a fund whose days are the ones since when what it paid is known */
export type Simulated = { ticker: string; days: Day[]; payouts_known: boolean };

/** what the page of a fund does differently */
export type FundSimulation = {
  fetchOther: (ticker: string) => Promise<Simulated>;
  /** what a unit pays now, each month */
  paying: number | null;
};

/** what an amount put in the stock years ago, and some more every month, would be now, next to other places it could have gone */
export function Simulator({ stock, fund }: { stock: Simulated; fund?: FundSimulation }) {
  const [text, setText] = useState("10.000,00");
  const [monthlyText, setMonthlyText] = useState(fund ? "500,00" : "0,00");
  const [span, setSpan] = useState<Span>(fund ? "5" : "10");
  const [reinvests, setReinvests] = useState(true);
  const [sellsRights, setSellsRights] = useState(true);
  const [real, setReal] = useState(false);
  const [corrects, setCorrects] = useState(false);
  const [compared, setCompared] = useState<Index[]>(fund ? ["cdi"] : ["ibovespa", "cdi"]);
  const [added, setAdded] = useState<Simulated[]>([]);
  const [failed, setFailed] = useState(false);

  const typed = parseDecimal(text, 2, LIMIT);
  const amount = Number(typed ?? 0);
  const typedMonthly = parseDecimal(monthlyText, 2, LIMIT);
  const monthly = Number(typedMonthly ?? 0);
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
  // in the money of the last day
  const discount = (values: number[]) =>
    real ? values.map((value, index) => (value * last.ipca) / days[index].ipca) : values;

  // what is put in on each day, the first of every month after the one it starts on
  const flows = days.map(({ on, ipca }, index) => {
    if (index === 0) return amount;
    if (on.slice(0, 7) === days[index - 1].on.slice(0, 7)) return 0;
    return corrects ? (monthly * ipca) / first.ipca : monthly;
  });
  const realFlows = discount(flows);
  let sum = 0;
  const invested = realFlows.map((flow) => (sum += flow));
  const returnOf = (values: number[]) =>
    internalReturn(
      days.map(({ on }, index) => ({ on, value: values[index], flow: realFlows[index] })),
    ) ?? 0;

  const own = worthOf(days, flows, reinvests, sellsRights);
  const hasRights = [days, ...added.map(({ days: theirs }) => alignedTo(days, theirs))].some(
    (days) => days[days.length - 1].rights > days[0].rights,
  );
  const main = { label: stock.ticker, stroke: "stroke-accent", colour: "bg-accent" };
  const series: (LineSeries & { values: number[] })[] = [
    { ...main, values: discount(own) },
    ...compared.map((index) => ({
      ...indices[index],
      values: discount(grown(flows, days.map((day) => day[index] ?? 1))),
    })),
    ...added.map(({ ticker, days: theirs, payouts_known }, index) => ({
      label: payouts_known ? ticker : `${ticker} sem proventos`,
      ...others[index],
      values: discount(worthOf(alignedTo(days, theirs), flows, reinvests, sellsRights)),
    })),
  ];
  const nominal: LineSeries = {
    label: `${stock.ticker} nominal`,
    stroke: "stroke-accent-70",
    colour: "bg-accent-70",
    dashed: true,
    values: own,
  };

  const units = own[own.length - 1] / last.price;
  // what is not put back in stays as money, and buys nothing more
  const held = reinvests ? units : flows.reduce((sum, flow, index) => sum + flow / days[index].price, 0);
  const received = real
    ? incomeOf(days, own, flows, reinvests).reduce(
        (sum, paid, index) => sum + (paid * last.ipca) / days[index].ipca,
        0,
      )
    : incomeOf(days, own, flows, reinvests).reduce((sum, paid) => sum + paid, 0);
  const asset = fund ? "cota" : "ação";

  const showsPut = monthly > 0 || real;
  const put: LineSeries = {
    label: "Total investido",
    stroke: "stroke-(--text-secondary)",
    colour: "bg-(--text-secondary)",
    dashed: true,
    values: invested,
  };
  const lines = [...(showsPut ? [put] : []), ...(real ? [nominal] : []), ...series];

  const add = async (ticker: string) => {
    setFailed(false);
    if (ticker === stock.ticker || added.some((other) => other.ticker === ticker)) return;
    try {
      const other = await (fund?.fetchOther ?? fetchStock)(ticker);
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
            hint="O que entra de uma vez, no primeiro dia do período"
            prefix="R$"
            inputMode="decimal"
            value={text}
            onChange={(event) => setText(event.target.value)}
            help={typed === null && "Número inválido"}
          />
          <Field
            label="Aporte por mês"
            hint="O que entra no primeiro pregão de cada mês seguinte, na própria aplicação e em cada comparação"
            prefix="R$"
            inputMode="decimal"
            value={monthlyText}
            onChange={(event) => setMonthlyText(event.target.value)}
            help={typedMonthly === null && "Número inválido"}
          />
          <Choices
            legend="Período"
            hint="Há quanto tempo a simulação começa, ou desde quando tudo o que é comparado tem preço"
            showLegend
            options={spans}
            value={span}
            onChange={setSpan}
          />
          <Switch
            label="Reinvestir proventos"
            hint={hintOf(
              `Cada provento compra mais da própria ${asset} no dia em que ela fica ex. Desligado, o dinheiro é só somado, sem render`,
              !stock.payouts_known && "Os proventos ainda não foram carregados",
            )}
            checked={reinvests && stock.payouts_known}
            disabled={!stock.payouts_known}
            onChange={setReinvests}
          />
          {!fund && <Switch
            label="Vender subscrições"
            hint={hintOf(
              "Vende o direito de comprar ações novas, que perderia o valor se não fosse usado, e trata o dinheiro como um provento",
              !hasRights && "Nenhuma subscrição no período",
            )}
            checked={sellsRights && hasRights}
            disabled={!hasRights}
            onChange={setSellsRights}
          />}
          <Switch
            label="Descontar inflação"
            hint="Mostra tudo em dinheiro de hoje, corrigido pelo IPCA, e só o retorno acima da inflação"
            checked={real}
            onChange={setReal}
          />
          <Switch
            label="Corrigir aporte pela inflação"
            hint={hintOf(
              "Aumenta o aporte de cada mês pelo IPCA desde o início, para ele manter o poder de compra",
              monthly === 0 && "Preencha o aporte por mês",
            )}
            checked={corrects && monthly > 0}
            disabled={monthly === 0}
            onChange={setCorrects}
          />
          <div className="flex flex-col gap-1.5">
            <p
              data-tip="Põe o mesmo dinheiro, nos mesmos dias, em outro lugar"
              className="w-fit cursor-help text-caption text-secondary"
            >
              Comparar com
            </p>
            <div className="flex flex-wrap gap-1.5">
              {(Object.keys(indices) as Index[]).map((index) => (
                <button
                  key={index}
                  type="button"
                  data-tip={indices[index].hint}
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
              {added.length < others.length && <AddStock kind={fund ? "fii" : "stock"} onPick={add} />}
            </div>
            {failed && (
              <p role="alert" className="text-caption text-secondary">
                Não foi possível carregar este ativo
              </p>
            )}
          </div>
        </div>
        <div className="flex min-w-0 flex-col gap-5">
          <dl className="flex flex-wrap gap-x-10 gap-y-3 tabular-nums">
            {showsPut && (
              <div>
                <dt className="flex items-center gap-2 text-caption text-secondary">
                  <span className={`size-2 rounded-3 ${put.colour}`} />
                  {put.label}
                </dt>
                <dd className="text-number">R$ {formatWholeReais(sum)}</dd>
              </div>
            )}
            {series.map(({ label, colour, values }) => {
              const end = values[values.length - 1];
              const total = sum > 0 ? 1 + returnOf(values) : 1;
              return (
                <div key={label}>
                  <dt className="flex items-center gap-2 text-caption text-secondary">
                    <span className={`size-2 rounded-3 ${colour}`} />
                    {label}
                  </dt>
                  <dd className="text-number">R$ {formatWholeReais(end)}</dd>
                  <dd className="text-caption text-secondary">
                    {years > 1.01
                      ? `${formatShare(total ** (1 / years) - 1)}${real ? " real" : ""} ao ano`
                      : `${formatShare(total - 1)}${real ? " real" : ""} no período`}
                  </dd>
                </div>
              );
            })}
            {fund && amount + monthly > 0 && (
              <>
                <div>
                  <dt className="text-caption text-secondary">Rendimentos</dt>
                  <dd className="text-number">R$ {formatWholeReais(received)}</dd>
                </div>
                {fund.paying !== null && (
                  <div>
                    <dt className="text-caption text-secondary">Renda por mês no fim</dt>
                    <dd className="text-number">R$ {formatWholeReais(held * fund.paying)}</dd>
                  </div>
                )}
                <div>
                  <dt className="text-caption text-secondary">Cotas</dt>
                  <dd className="text-number">{formatWholeReais(Math.floor(held))}</dd>
                </div>
              </>
            )}
          </dl>
          <Lines
            id={span}
            label="Valor investido ao longo do tempo"
            className="ml-16 h-60"
            series={lines}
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

function hintOf(meaning: string, blocked: string | false) {
  return blocked ? `${meaning}\n\n${blocked}` : meaning;
}

/** what the flows put in a stock were worth on each day, with what it paid either way */
function worthOf(days: Day[], flows: number[], reinvests: boolean, sellsRights: boolean) {
  if (reinvests) {
    return grown(
      flows,
      days.map(({ growth, rights_growth }) => growth * (sellsRights ? rights_growth : 1)),
    );
  }
  return grown(
    flows,
    days.map(({ price }) => price),
    days.map(({ paid, rights }) => paid + (sellsRights ? rights : 0)),
  );
}

/** what the flows were worth on each day, bought at its level and keeping what a unit has paid */
function grown(flows: number[], levels: number[], paid?: number[]) {
  let units = 0;
  let cash = 0;
  return flows.map((flow, index) => {
    if (paid && index > 0) cash += units * (paid[index] - paid[index - 1]);
    units += flow / levels[index];
    return units * levels[index] + cash;
  });
}

/** what the units held on each day were paid, given what they were `worth` with it put back in */
function incomeOf(days: Day[], worth: number[], flows: number[], reinvests: boolean) {
  let units = 0;
  return days.map(({ price, paid }, index) => {
    const income = index > 0 ? units * (paid - days[index - 1].paid) : 0;
    units = reinvests ? worth[index] / price : units + flows[index] / price;
    return income;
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
