import type { InputHTMLAttributes, ReactNode } from "react";

export const fieldBox =
  "flex h-9 items-center gap-1 rounded-6 border border-strong bg-app px-3 text-body text-primary focus-within:border-accent has-disabled:border-default has-disabled:text-secondary";

/** one choice out of a few, all in sight */
export function Choices<Value extends string>({
  legend,
  showLegend,
  hint,
  options,
  icons,
  value,
  onChange,
}: {
  legend: string;
  showLegend?: boolean;
  hint?: string;
  options: Record<Value, string>;
  /** makes the choices share the whole width */
  icons?: Record<Value, ReactNode>;
  value: Value;
  onChange: (value: Value) => void;
}) {
  return (
    <fieldset className="min-w-0">
      <legend
        data-tip={hint}
        className={
          showLegend ? "mb-1 text-caption text-secondary data-tip:cursor-help" : "sr-only"
        }
      >
        {legend}
      </legend>
      <div
        data-wide={icons !== undefined || undefined}
        className="group flex w-fit max-w-full flex-wrap gap-1 rounded-6 bg-raised/60 p-1.5 data-wide:w-full select-none"
      >
        {(Object.keys(options) as Value[]).map((option) => (
          <label
            key={option}
            className="flex h-7 cursor-pointer items-center justify-center gap-2 rounded-3 px-3 text-secondary transition-colors group-data-wide:h-8 group-data-wide:flex-1 hover:text-primary has-checked:bg-(--border-strong) has-checked:font-semibold has-checked:text-primary has-focus-visible:outline-2 has-focus-visible:outline-accent"
          >
            <input
              type="radio"
              name={legend}
              checked={option === value}
              onChange={() => onChange(option)}
              className="sr-only"
            />
            {icons?.[option]}
            {options[option]}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

export function FieldBox({
  label,
  hint,
  help,
  children,
}: {
  label: string;
  hint?: string;
  help?: ReactNode;
  children: ReactNode;
}) {
  return (
    <label className="flex flex-col gap-1 text-caption text-secondary">
      <span data-tip={hint} className="w-fit data-tip:cursor-help">
        {label}
      </span>
      <span className={fieldBox}>{children}</span>
      {help}
    </label>
  );
}

export function Field({
  label,
  prefix,
  hint,
  help,
  ...input
}: InputHTMLAttributes<HTMLInputElement> & { label: string; hint?: string; help?: ReactNode }) {
  return (
    <FieldBox label={label} hint={hint} help={help}>
      {prefix && <span className="text-secondary">{prefix}</span>}
      <input
        autoComplete="off"
        aria-description={hint}
        {...input}
        className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
      />
    </FieldBox>
  );
}
