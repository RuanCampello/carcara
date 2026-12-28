export function Switch({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label
      data-tip={hint}
      className="flex cursor-pointer items-center justify-between gap-4 has-disabled:cursor-default has-disabled:text-secondary"
    >
      <span className={hint && "cursor-help"}>{label}</span>
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
        className="peer sr-only"
      />
      <span className="flex h-5 w-9 shrink-0 items-center rounded-6 bg-raised p-0.5 outline-offset-2 transition-colors peer-checked:bg-accent peer-focus-visible:outline-2 peer-focus-visible:outline-accent peer-disabled:opacity-50 *:size-4 *:rounded-[4px] *:bg-chart-neutral *:transition-[translate,background-color] peer-checked:*:translate-x-4 peer-checked:*:bg-app">
        <span />
      </span>
    </label>
  );
}
