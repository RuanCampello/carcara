import { Link } from "react-router";
import { Money } from "@/components/money";
import { kindLabels, nameOf, type Payment } from "@/features/income/income";
import { localToday } from "@/lib/day";
import { formatReais, months } from "@/lib/format";

const SHOWN = 5;

type Upcoming = { date: string; name: string; what: "pagamento" | "data com"; kinds: Set<string>; net: number };

export function UpcomingIncome({ payments }: { payments: Payment[] }) {
  const today = localToday();
  const upcoming = soonest(payments, today);

  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between pb-4">
        <h2 className="text-section">Próximos proventos</h2>
        <Link to="/income" className="text-caption font-medium text-accent">
          Ver calendário
        </Link>
      </header>
      {upcoming.length === 0 && (
        <p className="border-t border-default py-10 text-center text-secondary">
          Nenhum provento anunciado para os próximos dias.
        </p>
      )}
      <ul className="tabular-nums">
        {upcoming.slice(0, SHOWN).map(({ date, name, what, kinds, net }) => (
          <li
            key={`${date} ${name} ${what}`}
            className="flex h-11 items-center gap-4 border-t border-default"
          >
            <span className="flex w-9 flex-col text-center whitespace-nowrap">
              <span className="font-semibold">{Number(date.slice(-2))}</span>
              <span className="text-micro font-normal text-secondary">
                {months[Number(date.slice(5, 7)) - 1]}
                {date.slice(0, 4) !== today.slice(0, 4) && ` ${date.slice(2, 4)}`}
              </span>
            </span>
            <span className="flex flex-1 flex-col">
              <span className="font-semibold">{name}</span>
              <span className="text-caption text-secondary">
                {[...kinds].join(" e ")}, {what}
              </span>
            </span>
            {what === "pagamento" && <Money>{formatReais(net)}</Money>}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** what an asset does on one day is a single entry, however many payouts it is made of */
function soonest(payments: Payment[], today: string) {
  const entries = new Map<string, Upcoming>();
  const add = (date: string, what: Upcoming["what"], payment: Payment) => {
    const name = nameOf(payment);
    const key = `${date} ${name} ${what}`;
    const entry = entries.get(key) ?? { date, name, what, kinds: new Set(), net: 0 };
    entry.kinds.add(kindLabels[payment.kind]);
    entry.net += payment.net;
    entries.set(key, entry);
  };
  for (const payment of payments) {
    if (payment.pay_date && payment.pay_date > today) add(payment.pay_date, "pagamento", payment);
    if (payment.record_date && payment.record_date >= today) add(payment.record_date, "data com", payment);
  }
  return [...entries.values()].sort((a, b) => a.date.localeCompare(b.date));
}
