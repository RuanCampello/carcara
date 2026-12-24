import type { InputHTMLAttributes, ReactNode } from "react";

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
    <fieldset className="flex min-w-0 flex-wrap gap-1">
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
      <span className="flex h-10 items-center gap-1 rounded-6 border border-strong bg-app px-3 text-body text-primary focus-within:border-accent">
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
        autoComplete="off"
        {...input}
        className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
      />
    </FieldBox>
  );
}
