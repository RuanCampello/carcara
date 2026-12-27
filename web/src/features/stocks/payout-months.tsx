import { localToday } from "@/lib/day";
import { formatDecimal, formatShortDate, monthNames } from "@/lib/format";
import type { Payout, Stock } from "./api";
import { Card, Fact } from "./card";

const YEARS = 5;

/** in which months of the last years one had to hold it to be paid */
export function PayoutMonths({ stock: { payouts, payouts_known: known } }: { stock: Stock }) {
  const today = localToday();
  const thisYear = Number(today.slice(0, 4));
  const years = Array.from({ length: YEARS }, (_, index) => thisYear - YEARS + 1 + index);
  const next = payouts
    .filter(({ pay_date }) => pay_date !== null && pay_date >= today)
    .sort((a, b) => a.pay_date!.localeCompare(b.pay_date!))[0];

  if (!known) {
    return (
      <Card title="Meses da data com" className="xl:col-span-6">
        <p className="flex h-44 items-center justify-center rounded-6 border border-dashed border-strong px-5 text-center text-secondary">
          Os proventos desta ação ainda não foram carregados
        </p>
      </Card>
    );
  }

  return (
    <Card title="Meses da data com" className="xl:col-span-6">
      <div
        role="table"
        aria-label="Meses da data com"
        className="grid flex-1 grid-cols-[auto_repeat(12,minmax(0,1fr))] items-center gap-1 text-caption text-secondary tabular-nums"
      >
        <span />
        {monthNames.map((name) => (
          <span key={name} className="text-center">
            {name[0]}
          </span>
        ))}
        {years.map((year) => (
          <Year key={year} year={year} payouts={payouts} />
        ))}
      </div>
      {next && (
        <dl className="-my-2">
          <Fact label="Próximo pagamento">
            {formatShortDate(next.pay_date!)}, R$ {formatDecimal(sum(payouts, next.pay_date!))}
          </Fact>
        </dl>
      )}
    </Card>
  );
}

function Year({ year, payouts }: { year: number; payouts: Payout[] }) {
  return (
    <>
      <span className="pr-2">{year}</span>
      {monthNames.map((name, month) => {
        const start = `${year}-${String(month + 1).padStart(2, "0")}`;
        const paid = payouts.filter(({ record_date }) => record_date.startsWith(start));
        const tip = paid
          .map(
            ({ record_date, is_jcp, per_unit }) =>
              `${formatShortDate(record_date)}: ${is_jcp ? "JCP" : "dividendo"} de R$ ${formatDecimal(per_unit)}`,
          )
          .join("\n");
        return (
          <span
            key={name}
            data-tip={tip || undefined}
            data-paid={paid.length > 0 || undefined}
            className="h-full min-h-6 rounded-3 bg-app transition-colors data-paid:bg-accent-70 data-paid:hover:bg-accent"
          />
        );
      })}
    </>
  );
}

function sum(payouts: Payout[], payDate: string) {
  const total = payouts
    .filter(({ pay_date }) => pay_date === payDate)
    .reduce((sum, { per_unit }) => sum + per_unit, 0);
  return Math.round(total * 1e6) / 1e6;
}
