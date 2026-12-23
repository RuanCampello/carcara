import { EyeIcon, EyeSlashIcon } from "@phosphor-icons/react";
import type { ReactNode } from "react";

export function Header({
  valuesHidden,
  onToggleValues,
  actions,
}: {
  valuesHidden: boolean;
  onToggleValues: () => void;
  actions: ReactNode;
}) {
  const Icon = valuesHidden ? EyeSlashIcon : EyeIcon;

  return (
    <header className="flex h-17 shrink-0 items-center justify-end gap-2 border-b border-default px-6 xl:px-9">
      <button
        type="button"
        aria-label="Esconder valores"
        aria-pressed={valuesHidden}
        onClick={onToggleValues}
        className="flex size-11 cursor-pointer items-center justify-center rounded-6 border border-default"
      >
        <Icon size={20} />
      </button>
      {actions}
    </header>
  );
}
