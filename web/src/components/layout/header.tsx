import { EyeIcon, EyeSlashIcon } from "@phosphor-icons/react";

export function Header({
  valuesHidden,
  onToggleValues,
}: {
  valuesHidden: boolean;
  onToggleValues: () => void;
}) {
  const Icon = valuesHidden ? EyeSlashIcon : EyeIcon;

  return (
    <header className="flex h-17 shrink-0 items-center justify-end gap-2 border-b border-default px-6">
      <button
        type="button"
        aria-label="Esconder valores"
        aria-pressed={valuesHidden}
        onClick={onToggleValues}
        className="flex size-11 cursor-pointer items-center justify-center rounded-6 border border-default"
      >
        <Icon size={20} />
      </button>
    </header>
  );
}
