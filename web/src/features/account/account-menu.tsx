import type { ReactNode } from "react";
import { Link, useNavigate } from "react-router";
import { signOut, type Account } from "./api";

const item =
  "flex h-10 w-full cursor-pointer items-center rounded-6 px-2.5 transition-colors hover:bg-track";

export function AccountMenu({ account }: { account: Account }) {
  const navigate = useNavigate();

  return (
    <>
      <button
        type="button"
        popoverTarget="account-menu"
        className="flex h-11 cursor-pointer items-center gap-2.5 rounded-6 border border-default px-1.5 sm:pr-3.5 transition-colors hover:border-strong"
      >
        <span className="flex size-8 items-center justify-center rounded-3 bg-inverse font-bold text-on-accent">
          {[...account.name][0].toUpperCase()}
        </span>
        <span className="max-w-32 truncate max-sm:hidden">{account.name}</span>
      </button>
      <div
        id="account-menu"
        popover="auto"
        className="fixed inset-auto top-15 right-4 w-60 rounded-10 border border-strong bg-raised p-2 text-primary motion-safe:open:animate-unfold md:right-6 xl:right-9"
      >
        <p className="truncate px-2.5 pt-1.5 font-semibold">{account.name}</p>
        <p className="truncate px-2.5 pb-2 text-caption text-secondary">{account.email}</p>
        <Closing>
          <Link to="/preferences" className={item}>
            Minha conta
          </Link>
          <a href="/api/export" download className={item}>
            Exportar meus dados
          </a>
        </Closing>
        <hr className="my-1.5 border-strong" />
        <button
          type="button"
          onClick={async () => {
            await signOut();
            navigate("/login");
          }}
          className={item}
        >
          Sair
        </button>
      </div>
    </>
  );
}

/** closes the menu once something in it is chosen */
function Closing({ children }: { children: ReactNode }) {
  return (
    <div onClick={(event) => event.currentTarget.closest<HTMLElement>("[popover]")?.hidePopover()}>
      {children}
    </div>
  );
}
