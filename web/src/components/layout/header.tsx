import { EyeIcon, EyeSlashIcon, ListIcon } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import { AccountMenu } from "@/features/account/account-menu";
import type { Account } from "@/features/account/api";
import { HeaderSearch } from "@/features/stocks/stock-search";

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
    <header className="flex h-14 shrink-0 items-center justify-end gap-2 border-b border-default px-4 md:px-6 xl:px-9">
      <button
        type="button"
        aria-label="Menu"
        popoverTarget="menu"
        className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-6 border border-default md:hidden"
      >
        <ListIcon size={18} weight="bold" />
      </button>
      <div className="mr-auto flex min-w-0 flex-1">
        <HeaderSearch />
      </div>
      <button
        type="button"
        aria-label="Esconder valores"
        aria-pressed={valuesHidden}
        onClick={onToggleValues}
        className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-6 border border-default"
      >
        <Icon size={18} />
      </button>
      {actions}
      <AccountMenu account={account} />
    </header>
  );
}
