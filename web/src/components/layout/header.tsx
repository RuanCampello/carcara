import { EyeIcon, EyeSlashIcon, ListIcon } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { AccountMenu } from "@/features/account/account-menu";
import type { Account } from "@/features/account/api";

export function Header({
  valuesHidden,
  onToggleValues,
  actions,
  account,
}: {
  valuesHidden: boolean;
  onToggleValues: () => void;
  actions: ReactNode;
  account: Account;
}) {
  const Icon = valuesHidden ? EyeSlashIcon : EyeIcon;

  return (
    <header className="flex h-17 shrink-0 items-center justify-end gap-2 border-b border-default px-4 md:px-6 xl:px-9">
      <button
        type="button"
        aria-label="Menu"
        popoverTarget="menu"
        className="mr-auto flex size-11 cursor-pointer items-center justify-center rounded-6 border border-default md:hidden"
      >
        <ListIcon size={20} weight="bold" />
      </button>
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
      <AccountMenu account={account} />
    </header>
  );
}
