import { CaretLeftIcon, CaretRightIcon, type Icon } from "@phosphor-icons/react";
import { useState } from "react";
import { Choices } from "@/components/fields";
import { Money } from "@/components/money";
import { localToday } from "@/lib/day";
import { formatReais, monthNames } from "@/lib/format";
import type { IncomeKind } from "./api";
import { byAssetAndDay, monthKey, nameOf, paidIn, type Payment } from "./income";
import { DayDetail, MonthSummary } from "./month-summary";

type Filter = "all" | IncomeKind | "record";

const filters: Record<Filter, string> = {
  all: "Todos",
  jcp: "JCP",
  dividend: "Dividendos",
  fii_income: "Rendimentos",
  capital_return: "Restituições",
  interest: "Juros",
  installment: "Parcelas",
  lending: "Aluguéis",
  record: "Data com",
};

const weekdays = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

/** what one asset does on one day */
type Entry = { name: string; kind: "received" | "expected" | "record"; net: number };

const SHOWN = 2;

function isOfTreasury(kind: string) {
  return kind === "interest" || kind === "installment";
}

/** what few assets pay is left out until something paid it */
function isOffered(option: Filter, payments: Payment[]) {
  const isRare = option === "capital_return" || option === "lending" || isOfTreasury(option);
  return !isRare || payments.some(({ kind }) => kind === option);
}

export function Calendar({
  payments,
  year,
  month,
  onMove,
}: {
  payments: Payment[];
  year: number;
  month: number;
  onMove: (by: number) => void;
}) {
  const [filter, setFilter] = useState<Filter>("all");
  const [chosen, setChosen] = useState<string | null>(null);
  const today = localToday();
  const options = Object.fromEntries(
    Object.entries(filters).filter(([option]) => isOffered(option as Filter, payments)),
  ) as Record<Filter, string>;
  const period = monthKey(year, month);
  const days = new Date(year, month + 1, 0).getDate();
  const day = chosen?.startsWith(period) ? chosen : null;

  const paidOn = (date: string) =>
    payments.filter(
      ({ pay_date, kind }) => pay_date === date && (filter === "all" || filter === kind),
    );
  const recordedOn = (date: string) =>
    filter === "all" || filter === "record"
      ? payments.filter(({ record_date, kind }) => record_date === date && !isOfTreasury(kind))
      : [];

  return (
    <section className="flex flex-col rounded-10 border border-default bg-card lg:flex-row">
      <div className="min-w-0 flex-1 p-3 sm:p-5">
        <header className="flex flex-wrap items-center gap-3 pb-4">
          <MoveButton label="Mês anterior" icon={CaretLeftIcon} onClick={() => onMove(-1)} />
          <MoveButton label="Próximo mês" icon={CaretRightIcon} onClick={() => onMove(1)} />
          <h2 aria-live="polite" className="flex-1 text-number whitespace-nowrap">
            {monthNames[month]} de {year}
          </h2>
          <Choices legend="Mostrar" options={options} value={filter} onChange={setFilter} />
        </header>
        <div className="grid grid-cols-7 gap-1 text-center text-caption text-secondary">
          {weekdays.map((weekday) => (
            <span key={weekday} className="pb-1">
              {weekday}
            </span>
          ))}
        </div>
        <ol key={period} className="grid grid-cols-7 gap-1 motion-safe:animate-unfold">
          {Array.from({ length: days }, (_, index) => {
            const date = `${period}-${String(index + 1).padStart(2, "0")}`;
            return (
              <li
                key={date}
                style={index === 0 ? { gridColumnStart: new Date(year, month, 1).getDay() + 1 } : {}}
              >
                <Day
                  date={date}
                  isToday={date === today}
                  isChosen={date === day}
                  entries={toEntries(paidOn(date), recordedOn(date), today)}
                  onChoose={() => setChosen(date === day ? null : date)}
                />
              </li>
            );
          })}
        </ol>
        <ul className="flex flex-wrap gap-x-4 gap-y-1 pt-4 text-caption text-secondary">
          <LegendItem className="bg-accent-45">Recebido</LegendItem>
          <LegendItem className="border border-accent">Previsto</LegendItem>
          <LegendItem className="border border-dashed border-strong">Data com</LegendItem>
          <LegendItem className="border border-primary">Hoje</LegendItem>
        </ul>
      </div>
      <aside className="relative shrink-0 border-default max-lg:border-t lg:w-77.5 lg:border-l">
        {/* beside the calendar it is out of the flow, so that the calendar alone decides the height */}
        <div
          key={day ?? period}
          className="px-5 pb-5 scheme-dark lg:absolute lg:inset-0 lg:overflow-y-auto lg:rounded-r-10"
        >
          {day ? (
            <DayDetail
              date={day}
              paid={payments.filter(({ pay_date }) => pay_date === day)}
              recorded={payments.filter(({ record_date }) => record_date === day)}
              onClose={() => setChosen(null)}
            />
          ) : (
            <MonthSummary paid={paidIn(payments, period)} payments={payments} />
          )}
        </div>
      </aside>
    </section>
  );
}

function Day({
  date,
  isToday,
  isChosen,
  entries,
  onChoose,
}: {
  date: string;
  isToday: boolean;
  isChosen: boolean;
  entries: Entry[];
  onChoose: () => void;
}) {
  const hidden = entries.length - SHOWN;

  return (
    <button
      type="button"
      disabled={entries.length === 0}
      aria-current={isToday ? "date" : undefined}
      aria-pressed={isChosen}
      onClick={onChoose}
      className="flex h-14 w-full cursor-pointer flex-col gap-1 rounded-6 border border-transparent bg-app p-1.5 text-left sm:h-28 transition-colors hover:border-strong disabled:cursor-default disabled:border-transparent disabled:text-secondary aria-[current=date]:border-primary aria-pressed:border-accent"
    >
      <span className="flex justify-between text-caption">
        {Number(date.slice(-2))}
        {hidden > 0 && <span className="text-micro text-secondary">+{hidden}</span>}
      </span>
      {entries.slice(0, SHOWN).map(({ name, kind, net }) => (
        <span
          key={`${kind} ${name}`}
          data-kind={kind}
          className="flex w-full flex-col rounded-3 border border-accent text-micro max-sm:h-1.5 max-sm:*:hidden sm:px-1.5 sm:py-0.5 text-primary tabular-nums data-[kind=received]:border-transparent data-[kind=received]:bg-accent-45 data-[kind=record]:border-dashed data-[kind=record]:border-strong"
        >
          <span className="truncate font-semibold">{name}</span>
          <span className="truncate font-normal">
            {kind === "record" ? "data com" : <Money>{formatReais(net)}</Money>}
          </span>
        </span>
      ))}
    </button>
  );
}

function toEntries(paid: Payment[], recorded: Payment[], today: string): Entry[] {
  return [
    ...byAssetAndDay(paid)
      .sort((a, b) => b.net - a.net)
      .map(({ name, date, net }): Entry => ({
        name,
        kind: date! <= today ? "received" : "expected",
        net,
      })),
    ...[...new Set(recorded.map(nameOf))].map((name): Entry => ({ name, kind: "record", net: 0 })),
  ];
}

function MoveButton({
  label,
  icon: Icon,
  onClick,
}: {
  label: string;
  icon: Icon;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-6 border border-strong transition-colors hover:bg-raised"
    >
      <Icon size={14} weight="bold" />
    </button>
  );
}

function LegendItem({ className, children }: { className: string; children: string }) {
  return (
    <li className="flex items-center gap-2">
      <span className={`size-3 rounded-3 ${className}`} />
      {children}
    </li>
  );
}
