import { CheckIcon } from "@phosphor-icons/react";

export function Checkbox({
  checked,
  disabled,
  hint,
  onChange,
  children,
}: {
  checked: boolean;
  disabled?: boolean;
  hint?: string;
  onChange: () => void;
  children: string;
}) {
  return (
    <label
      data-tip={hint}
      className="relative flex h-8 cursor-pointer items-center gap-2.5 rounded-6 px-2.5 transition-colors hover:bg-track has-focus-visible:outline-2 has-focus-visible:outline-accent has-disabled:cursor-default has-disabled:opacity-50"
    >
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={onChange}
        className="peer sr-only"
      />
      <span className="flex size-4 shrink-0 items-center justify-center rounded-3 border border-(--text-secondary) text-transparent transition-colors peer-checked:border-accent peer-checked:bg-accent peer-checked:text-on-accent">
        <CheckIcon size={11} weight="bold" />
      </span>
      <span className="truncate">{children}</span>
    </label>
  );
}
