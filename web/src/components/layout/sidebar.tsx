import {
  ArticleIcon,
  ChartBarIcon,
  ChartLineIcon,
  ListChecksIcon,
  PlusIcon,
  SlidersHorizontalIcon,
  SquaresFourIcon,
  TextAlignRightIcon,
} from "@phosphor-icons/react";
import { NavLink, useLocation, useNavigation } from "react-router";
import carcara from "@/assets/carcara.svg";

const items = [
  { label: "Dashboard", href: "/", icon: SquaresFourIcon },
  { label: "Posições", href: "/positions", icon: TextAlignRightIcon },
  { label: "Aportes", href: "/contributions", icon: PlusIcon },
  { label: "Proventos", href: "/income", icon: ChartBarIcon },
  { label: "Análises", href: "/analysis", icon: ChartLineIcon },
  { label: "Lançamentos", href: "/transactions", icon: ArticleIcon },
  { label: "Notas", href: "/scores", icon: ListChecksIcon },
  { label: "Preferências", href: "/preferences", icon: SlidersHorizontalIcon },
];

export function Sidebar() {
  const { pathname } = useLocation();
  // the one just clicked, even before it loads
  const next = useNavigation().location?.pathname ?? pathname;
  const shown = /^\/(stocks|funds)\//.test(next) ? "/positions" : next;

  return (
    // on a phone it is a menu, opened from the header
    <aside
      id="menu"
      popover="auto"
      onClick={(event) => {
        if (event.target instanceof Element && event.target.closest("a")) {
          event.currentTarget.hidePopover();
        }
      }}
      className="fixed inset-y-0 right-auto left-0 h-dvh w-52 shrink-0 flex-col overflow-y-auto border-r border-default bg-app text-primary select-none backdrop:bg-black/60 open:flex motion-safe:open:animate-unfold md:sticky md:top-0 md:flex md:animate-none"
    >
      <div className="relative h-35 shrink-0 overflow-hidden bg-accent">
        <img
          src={carcara}
          alt=""
          className="absolute -top-[23.6px] -left-[9.4px] w-[226.9px] max-w-none"
        />
      </div>
      <p className="border-b border-default px-5 pt-2.5 pb-3 text-number select-none">Carcará</p>
      <nav aria-label="Principal" className="flex flex-col gap-0.5 p-2.5">
        {items.map(({ label, href, icon: Icon }) => (
          <NavLink
            key={href}
            to={href}
            end
            data-shown={href === shown || undefined}
            className="group flex h-8 shrink-0 items-center gap-2.5 rounded-6 px-2.5 font-medium text-secondary max-md:h-11 hover:text-primary data-shown:bg-raised data-shown:text-primary transition-colors"
          >
            <Icon size={18} weight="bold" className="group-data-shown:text-accent" />
            {label}
          </NavLink>
        ))}
      </nav>
    </aside>
  );
}
