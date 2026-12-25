import { CalendarBlankIcon, CaretLeftIcon, CaretRightIcon, type Icon } from "@phosphor-icons/react";
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { dayOf, localToday } from "@/lib/day";
import { formatDate, monthNames } from "@/lib/format";
import { fieldBox } from "./fields";
import { Popup, usePopup } from "./popup";
import { Select } from "./select";
import { yearsBetween } from "./year-picker";

/** a day as "2026-12-24", typed or picked from a calendar, or "" while what is typed is not one */
export function DateField({
  label,
  value,
  first,
  last,
  help,
  onChange,
}: {
  label: string;
  value: string;
  /** the days that can be picked, as any other may still be typed */
  first: string;
  last: string;
  help?: ReactNode;
  onChange: (value: string) => void;
}) {
  const input = useId();
  const [typed, setTyped] = useState(toTyped(value));
  const { anchor, opens, close, popup } = usePopup<HTMLSpanElement>();

  return (
    <div className="flex flex-col gap-1 text-caption text-secondary">
      <label htmlFor={input}>{label}</label>
      <span ref={anchor} className={`${fieldBox} pr-1`}>
        <input
          id={input}
          inputMode="numeric"
          autoComplete="off"
          placeholder="dd/mm/aaaa"
          value={typed}
          onChange={(event) => {
            const text = withSlashes(event.target.value, typed);
            setTyped(text);
            onChange(toDay(text));
          }}
          className="h-full min-w-0 flex-1 tabular-nums outline-none placeholder:text-secondary"
        />
        <button
          {...opens}
          aria-label={`Escolher ${label.toLowerCase()}`}
          className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-6 text-secondary transition-colors hover:bg-raised hover:text-primary aria-expanded:text-accent"
        >
          <CalendarBlankIcon size={18} />
        </button>
      </span>
      {typed.length === 10 && value === "" ? "Data inválida" : help}
      <Popup {...popup} width={288} className="p-3">
        <Calendar
          value={value}
          first={first}
          last={last}
          onPick={(day) => {
            setTyped(toTyped(day));
            onChange(day);
            close();
          }}
        />
      </Popup>
    </div>
  );
}

function Calendar({
  value,
  first,
  last,
  onPick,
}: {
  value: string;
  first: string;
  last: string;
  onPick: (day: string) => void;
}) {
  const clamp = (day: string) => (day < first ? first : day > last ? last : day);
  const today = localToday();
  const [focused, setFocused] = useState(clamp(value || today));
  const grid = useRef<HTMLDivElement>(null);
  const [year, month] = focused.split("-").map(Number);
  // the grid takes the focus only from itself, or the selects above would lose it
  const holdsFocus = useRef(true);

  useEffect(() => {
    if (holdsFocus.current) grid.current?.querySelector<HTMLElement>("[tabindex='0']")?.focus();
  }, [focused]);

  const show = (year: number, month: number) => {
    holdsFocus.current = false;
    setFocused(clamp(inMonth(year, month, Number(focused.slice(8)))));
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const day = Number(focused.slice(8));
    const next = {
      ArrowLeft: dayOf(year, month, day - 1),
      ArrowRight: dayOf(year, month, day + 1),
      ArrowUp: dayOf(year, month, day - 7),
      ArrowDown: dayOf(year, month, day + 7),
      PageUp: inMonth(year, month - 1, day),
      PageDown: inMonth(year, month + 1, day),
    }[event.key];
    if (!next) return;
    event.preventDefault();
    holdsFocus.current = true;
    setFocused(clamp(next));
  };

  const start = 1 - new Date(Date.UTC(year, month - 1, 1)).getUTCDay();
  const length = Number(dayOf(year, month + 1, 0).slice(8));
  const weeks = Math.ceil((length - start + 1) / 7);
  const days = Array.from({ length: weeks * 7 }, (_, index) => dayOf(year, month, start + index));
  const small = "h-8 gap-1.5 rounded-6 px-2 font-semibold hover:bg-track";

  return (
    <div className="flex flex-col gap-2 tabular-nums">
      <div className="flex items-center justify-between">
        <Step
          label="Mês anterior"
          icon={CaretLeftIcon}
          disabled={dayOf(year, month, 0) < first}
          onClick={() => show(year, month - 1)}
        />
        <div className="flex">
          <Select
            label="Mês"
            options={monthNames.map((label, index) => ({ value: index + 1, label }))}
            value={month}
            onChange={(month) => show(year, month)}
            className={small}
          />
          <Select
            label="Ano"
            options={yearsBetween(Number(first.slice(0, 4)), Number(last.slice(0, 4)))}
            value={year}
            onChange={(year) => show(year, month)}
            className={small}
          />
        </div>
        <Step
          label="Próximo mês"
          icon={CaretRightIcon}
          disabled={dayOf(year, month + 1, 1) > last}
          onClick={() => show(year, month + 1)}
        />
      </div>
      <div aria-hidden className="grid grid-cols-7 text-center text-micro text-secondary">
        {["dom", "seg", "ter", "qua", "qui", "sex", "sáb"].map((day) => (
          <span key={day}>{day}</span>
        ))}
      </div>
      <div ref={grid} onKeyDown={onKeyDown} className="grid grid-cols-7 gap-y-0.5">
        {days.map((day) => (
          <button
            key={day}
            type="button"
            aria-label={formatDate(day)}
            aria-pressed={day === value}
            aria-current={day === today ? "date" : undefined}
            data-outside={day.slice(0, 7) !== focused.slice(0, 7) || undefined}
            tabIndex={day === focused ? 0 : -1}
            disabled={day < first || day > last}
            onClick={() => onPick(day)}
            className="mx-auto flex size-8 cursor-pointer items-center justify-center rounded-6 outline-none transition-colors hover:bg-track focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-default disabled:opacity-30 disabled:hover:bg-transparent aria-[current=date]:bg-track aria-[current=date]:font-bold data-outside:text-secondary data-outside:opacity-50 aria-pressed:bg-accent aria-pressed:font-bold aria-pressed:text-on-accent"
          >
            {Number(day.slice(8))}
          </button>
        ))}
      </div>
    </div>
  );
}

function Step({
  label,
  icon: Icon,
  disabled,
  onClick,
}: {
  label: string;
  icon: Icon;
  disabled: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      disabled={disabled}
      onClick={onClick}
      className="flex size-8 cursor-pointer items-center justify-center rounded-6 text-secondary transition-colors hover:bg-track hover:text-primary disabled:cursor-default disabled:opacity-30"
    >
      <Icon size={14} weight="bold" />
    </button>
  );
}

/** the same day of another month, or its last one when it is shorter */
function inMonth(year: number, month: number, day: number) {
  const length = Number(dayOf(year, month + 1, 0).slice(8));
  return dayOf(year, month, Math.min(day, length));
}

/** turns "2026-12-24" into "24/12/2026" */
function toTyped(day: string) {
  return day.split("-").reverse().join("/");
}

/** the reverse, or "" when there is no such day */
function toDay(typed: string) {
  const [, day, month, year] = typed.match(/^(\d{2})\/(\d{2})\/(\d{4})$/) ?? [];
  const found = year ? dayOf(Number(year), Number(month), Number(day)) : "";
  return found === `${year}-${month}-${day}` ? found : "";
}

function withSlashes(text: string, before: string) {
  // a slash that was just erased would come right back
  if (before.startsWith(text)) return text;
  const digits = text.replace(/\D/g, "").slice(0, 8);
  return digits.replace(/^(\d{2})(?=\d|$)/, "$1/").replace(/^(\d{2}\/\d{2})(?=\d|$)/, "$1/");
}
