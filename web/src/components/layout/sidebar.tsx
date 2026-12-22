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
  return (
    <aside className="sticky top-0 flex h-dvh w-56 shrink-0 flex-col overflow-y-auto border-r border-default bg-app">
      <div className="relative h-38 shrink-0 overflow-hidden bg-accent">
        <img
          src={carcara}
          alt=""
          className="absolute -top-[25.45px] -left-[10.18px] max-w-none"
        />
      </div>
      <p className="border-b border-default px-5 pt-2.5 pb-3 text-number">Carcará</p>
      <nav aria-label="Principal" className="flex flex-col gap-0.5 px-3 py-3.5">
        {items.map(({ label, href, icon: Icon }) => (
          <a
            key={href}
            href={href}
            aria-current={window.location.pathname === href ? "page" : undefined}
            className="group flex h-11 shrink-0 items-center gap-3 rounded-6 px-3 text-secondary aria-[current=page]:bg-raised aria-[current=page]:font-bold aria-[current=page]:text-primary"
          >
            <Icon size={20} className="group-aria-[current=page]:text-accent" />
            {label}
          </a>
        ))}
      </nav>
    </aside>
  );
}
