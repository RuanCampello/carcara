import type { ReactNode } from "react";
import { DialogActions } from "@/components/dialog";
import { Field } from "@/components/fields";
import { formatReais } from "@/lib/format";

/** the same limits as the API */
export const QUANTITY_LIMIT = 10_000_000_000;
export const PRICE_LIMIT = 100_000_000;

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
