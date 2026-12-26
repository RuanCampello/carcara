import { useState } from "react";
import { Choices } from "@/components/fields";
import { formatFactor, formatReais, formatRoundReais, formatShare, formatWholeShare } from "@/lib/format";
import type { Period, Stock } from "./api";
import { Bars } from "./bars";
import { Card, Legend } from "./card";
import { averageOf, lately, quarterLabel, reported, telling } from "./indicators";
import { Lines } from "./lines";

const paces = { yearly: "Anual", quarterly: "Trimestral" };

export function Results({ stock }: { stock: Stock }) {
  const [pace, setPace] = useState<keyof typeof paces>("yearly");
  const yearly = pace === "yearly";
  const shown = yearly ? reported(stock) : stock.quarters;
  const labels = yearly
    ? yearLabels(reported(stock))
    : shown.map(({ ends_on }) => quarterLabel(ends_on));

  return (
    <Card
      title="Receita e lucro"
      className="xl:col-span-8"
      aside={
        <Choices legend="Resultados por período" options={paces} value={pace} onChange={setPace} />
      }
    >
      <Bars
        key={pace}
        label="Receita e lucro líquido"
        className="ml-16 h-56"
        periods={labels}
        series={[
          { label: "Receita", colour: "bg-accent-45", values: shown.map(({ revenue }) => revenue) },
          { label: "Lucro líquido", colour: "bg-accent", values: shown.map(({ profit }) => profit) },
        ]}
        format={formatRoundReais}
      />
      <Legend
        items={[
          { label: "Receita", colour: "bg-accent-45" },
          { label: "Lucro líquido", colour: "bg-accent" },
        ]}
      />
    </Card>
  );
}

export function Multiple({ stock }: { stock: Stock }) {
  const periods = stock.periods.toReversed();
  const average = averageOf("price_to_earnings", lately(stock.periods));

  return (
    <Card title="P/L" className="xl:col-span-4">
      <Bars
        label="P/L"
        className="ml-9 h-44"
        periods={shortLabels(periods, "12m")}
        series={[
          {
            label: "P/L",
            colour: "bg-accent-45",
            now: "bg-accent",
            values: periods.map((period) => telling("price_to_earnings", period)),
          },
        ]}
        format={formatFactor}
        formatTick={String}
        average={average}
      />
      {average !== null && (
        <Legend items={[{ label: `Média ${formatFactor(average)}`, colour: "bg-inverse" }]} />
      )}
    </Card>
  );
}

const returns = [
  { key: "return_on_equity", label: "ROE", stroke: "stroke-accent", colour: "bg-accent" },
  {
    key: "gross_margin",
    label: "Margem bruta",
    stroke: "stroke-chart-neutral",
    colour: "bg-chart-neutral",
  },
  {
    key: "net_margin",
    label: "Margem líquida",
    stroke: "stroke-series-cdi",
    colour: "bg-series-cdi",
  },
] as const;

export function Profitability({ stock }: { stock: Stock }) {
  const periods = reported(stock);
  const labels = yearLabels(periods);
  const lines = returns
    .map((line) => ({ ...line, values: periods.map(({ indicators }) => indicators[line.key]) }))
    .filter(({ values }) => values.some((value) => value !== null));

  return (
    <Card title="Rentabilidade" className="xl:col-span-4">
      <Lines
        id="returns"
        label="Rentabilidade de cada ano"
        className="ml-11 h-44"
        series={lines}
        labels={labels
          .map((label, index) => ({ index, label }))
          .filter(({ index }) => (labels.length - 1 - index) % 3 === 0)}
        title={(index) => labels[index]}
        format={formatShare}
        formatTick={formatWholeShare}
        fromZero
      />
      <Legend items={lines} />
    </Card>
  );
}

/** a bank borrows for a living, so its own capital says more than its debt */
export function Solvency({ stock }: { stock: Stock }) {
  const periods = reported(stock);
  const last = periods[periods.length - 1];
  const labels = shortLabels(periods, last ? quarterLabel(last.ends_on) : "");
  const series = stock.is_bank
    ? [{ label: "Patrimônio", colour: "bg-accent", values: periods.map(({ equity }) => equity) }]
    : [
        { label: "Caixa", colour: "bg-accent", values: periods.map(({ cash }) => cash) },
        { label: "Dívida", colour: "bg-(--border-strong)", values: periods.map(({ debt }) => debt) },
      ];

  return (
    <Card
      title={stock.is_bank ? "Patrimônio líquido" : "Caixa e dívida"}
      className="xl:col-span-4"
    >
      <Bars
        label={stock.is_bank ? "Patrimônio líquido" : "Caixa e dívida"}
        className="ml-14 h-44"
        periods={labels}
        series={series}
        format={formatRoundReais}
      />
      <Legend items={series} />
    </Card>
  );
}

const measures = { reais: "R$", share: "Yield" };

export function PaidByYear({ stock }: { stock: Stock }) {
  const [measure, setMeasure] = useState<keyof typeof measures>("reais");
  const periods = stock.periods.toReversed();

  return (
    <Card
      title="Proventos por ação"
      className="xl:col-span-6"
      aside={
        stock.payouts_known && (
          <Choices
            legend="Medida dos proventos"
            options={measures}
            value={measure}
            onChange={setMeasure}
          />
        )
      }
    >
      {stock.payouts_known ? (
        <Bars
          key={measure}
          label="Proventos por ação"
          className="ml-14 h-44"
          periods={yearLabels(periods)}
          series={[
            {
              label: "Por ação",
              colour: "bg-accent-70",
              now: "bg-accent",
              values: periods.map(({ paid, indicators }) =>
                measure === "reais" ? paid : indicators.dividend_yield,
              ),
            },
          ]}
          format={measure === "reais" ? formatReais : formatShare}
          written={measure === "reais" ? formatFactor : formatShare}
          formatTick={measure === "reais" ? formatReais : formatShare}
        />
      ) : (
        <p className="flex h-44 items-center justify-center rounded-6 border border-dashed border-strong px-5 text-center text-secondary">
          Os proventos desta ação ainda não foram carregados
        </p>
      )}
    </Card>
  );
}

export function yearLabels(periods: Period[]) {
  return periods.map(({ year }) => String(year ?? "12m"));
}

function shortLabels(periods: Period[], now: string) {
  return periods.map(({ year }) => (year === null ? now : String(year).slice(2)));
}
