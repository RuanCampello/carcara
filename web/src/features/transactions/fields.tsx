import type { InputHTMLAttributes, ReactNode } from "react";
import { DialogActions } from "@/components/dialog";
import { formatReais } from "@/lib/format";

/** the same limits as the API */
export const QUANTITY_LIMIT = 10_000_000_000;
export const PRICE_LIMIT = 100_000_000;

/** one choice out of a few, all in sight */
export function Choices<Value extends string>({
  legend,
  showLegend,
  options,
  value,
  onChange,
}: {
  legend: string;
  showLegend?: boolean;
  options: Record<Value, string>;
  value: Value;
  onChange: (value: Value) => void;
}) {
  return (
    <fieldset className="flex gap-1">
      <legend className={showLegend ? "mb-1 text-caption text-secondary" : "sr-only"}>{legend}</legend>
      {(Object.keys(options) as Value[]).map((option) => (
        <label
          key={option}
          className="flex h-9 cursor-pointer items-center rounded-6 px-3 text-secondary has-checked:bg-inverse has-checked:text-on-accent has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent transition-colors"
        >
          <input
            type="radio"
            name={legend}
            checked={option === value}
            onChange={() => onChange(option)}
            className="sr-only"
          />
          {options[option]}
        </label>
      ))}
    </fieldset>
  );
}

export function FieldBox({
  label,
  help,
  children,
}: {
  label: string;
  help?: ReactNode;
  children: ReactNode;
}) {
  return (
    <label className="flex flex-col gap-1 text-caption text-secondary">
      {label}
      <span className="flex h-12 items-center gap-1 rounded-6 border border-strong bg-app px-3.5 text-body text-primary focus-within:border-accent">
        {children}
      </span>
      {help}
    </label>
  );
}

export function Field({
  label,
  prefix,
  help,
  ...input
}: InputHTMLAttributes<HTMLInputElement> & { label: string; help?: ReactNode }) {
  return (
    <FieldBox label={label} help={help}>
      {prefix && <span className="text-secondary">{prefix}</span>}
      <input
        {...input}
        autoComplete="off"
        className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
      />
    </FieldBox>
  );
}

/** the day of a trade, which cannot be in the future */
export function DateField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  const today = localToday();

  return (
    <Field
      label={label}
      type="date"
      required
      max={today}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      help={value > today && "A data não pode ser no futuro"}
    />
  );
}

export function DecimalField({
  text,
  onChange,
  invalid,
  help,
  ...field
}: {
  label: string;
  prefix?: string;
  placeholder: string;
  text: string;
  onChange: (text: string) => void;
  invalid: boolean;
  help?: ReactNode;
}) {
  return (
    <Field
      {...field}
      inputMode="decimal"
      value={text}
      onChange={(event) => onChange(event.target.value)}
      help={text !== "" && invalid ? "Número inválido" : help}
    />
  );
}

export function SaveFooter({
  label,
  total,
  disabled,
  onCancel,
}: {
  label: string;
  total: number;
  disabled: boolean;
  onCancel: () => void;
}) {
  return (
    <footer className="flex items-center justify-between border-t border-default pt-4">
      <div className="min-w-0">
        <p className="text-caption text-secondary">{label}</p>
        <p className="truncate text-number tabular-nums">{formatReais(total)}</p>
      </div>
      <DialogActions confirm="Salvar" disabled={disabled} onCancel={onCancel} />
    </footer>
  );
}

export function isPastDate(date: string) {
  return date !== "" && date <= localToday();
}

export function localToday() {
  const now = new Date();
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
