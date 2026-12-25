import type { InputHTMLAttributes, ReactNode } from "react";

export const fieldBox =
  "flex h-9 items-center gap-1 rounded-6 border border-strong bg-app px-3 text-body text-primary focus-within:border-accent";

/** one choice out of a few, all in sight */
export function Choices<Value extends string>({
  legend,
  showLegend,
  options,
  icons,
  value,
  onChange,
}: {
  legend: string;
  showLegend?: boolean;
  options: Record<Value, string>;
  /** makes the choices share the whole width */
  icons?: Record<Value, ReactNode>;
  value: Value;
  onChange: (value: Value) => void;
}) {
  return (
    <fieldset className="min-w-0">
      <legend className={showLegend ? "mb-1 text-caption text-secondary" : "sr-only"}>{legend}</legend>
      <div
        data-wide={icons !== undefined || undefined}
        className="group flex w-fit max-w-full flex-wrap gap-1 rounded-6 bg-raised/60 p-1.5 data-wide:w-full"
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
      <span className={fieldBox}>{children}</span>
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
