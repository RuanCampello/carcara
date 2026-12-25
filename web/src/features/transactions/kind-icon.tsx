import {
  ArrowSquareInIcon,
  ArrowSquareOutIcon,
  ArrowsInIcon,
  ArrowsOutIcon,
  CalendarCheckIcon,
  GiftIcon,
  type Icon,
} from "@phosphor-icons/react";
import type { CorporateEvent, NewTrade } from "./api";

export type Kind = NewTrade["side"] | CorporateEvent["kind"] | "maturity";

const icons: Record<Kind, Icon> = {
  buy: ArrowSquareInIcon,
  sell: ArrowSquareOutIcon,
  split: ArrowsOutIcon,
  reverse_split: ArrowsInIcon,
  bonus: GiftIcon,
  maturity: CalendarCheckIcon,
};

export function KindIcon({ kind }: { kind: Kind }) {
  const Icon = icons[kind];

  return (
    <Icon
      size={18}
      data-kind={kind}
      className="shrink-0 text-secondary data-[kind=buy]:text-purchase data-[kind=sell]:text-sale"
    />
  );
}
