import type { ReactNode } from "react";
import { REST, shadeOf } from "@/features/stocks/card";
import { formatShare } from "@/lib/format";

const compact = new Intl.NumberFormat("pt-BR", { notation: "compact", maximumFractionDigits: 1 });
const square = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });

/** turns 553000 into "553 mil" */
export const formatCount = compact.format;

export function formatArea(area: number) {
  return `${area < 1e6 ? square.format(area) : compact.format(area)} m²`;
}

/** without the code of the fund, which many write before the name */
export function buildingName(name: string, ticker: string) {
  const code = ticker.slice(0, 4);
  return name.replace(new RegExp(`^${code}(11)?[\\s–-]+`, "i"), "") || name;
}

export type Part = { label: string; share: number; isRest?: boolean };

/** what could not be told, which is not one more of the others */
export const UNKNOWN = "Não informado";

/** the largest ones, with the others as one at the end and then what is not known */
export function largest(parts: Part[], count: number, rest = "Outros"): Part[] {
  const sorted = parts
    .filter(({ label, share }) => share > 0 && label !== rest && label !== UNKNOWN)
    .sort((a, b) => b.share - a.share);
  const others = [...sorted.slice(count), ...parts.filter(({ label }) => label === rest)].reduce(
    (sum, { share }) => sum + share,
    0,
  );
  const unknown = parts.find(({ label }) => label === UNKNOWN);
  return [
    ...sorted.slice(0, count),
    ...(others > 0 ? [{ label: rest, share: others, isRest: true }] : []),
    ...(unknown && unknown.share > 0 ? [{ ...unknown, isRest: true }] : []),
  ];
}

/** adds up the parts with the same label */
export function grouped<T>(items: T[], label: (item: T) => string, share: (item: T) => number) {
  const groups = new Map<string, number>();
  for (const item of items) groups.set(label(item), (groups.get(label(item)) ?? 0) + share(item));
  return [...groups].map(([label, share]) => ({ label, share }));
}

/** each part with a bar of its own, out of the whole */
export function ShareBars({ parts, hatched }: { parts: Part[]; hatched?: boolean }) {
  return (
    <ul className="flex flex-col gap-3 tabular-nums">
      {parts.map(({ label, share, isRest }, index) => (
        <li key={label} className="flex flex-col gap-1.5">
          <p className="flex justify-between gap-4">
            <span data-tip={label} className="min-w-0 truncate text-secondary">
              {label}
            </span>
            <strong className="font-semibold">{formatShare(share)}</strong>
          </p>
          <span aria-hidden className="flex h-1.5 overflow-hidden rounded-3 bg-track">
            <span
              style={{ width: `${Math.min(share * 100, 100)}%` }}
              className={`min-w-0.5 rounded-3 ${hatched ? "bg-hatched" : `bg-current ${isRest ? REST : shadeOf(index)}`}`}
            />
          </span>
        </li>
      ))}
    </ul>
  );
}

/** the parts side by side in one bar, with their names below */
export function StackedBar({ parts }: { parts: Part[] }) {
  const colourOf = ({ isRest }: Part, index: number) => (isRest ? REST : shadeOf(index));

  return (
    <div className="flex flex-col gap-2.5 tabular-nums">
      <div aria-hidden className="flex h-5 gap-0.5">
        {parts.map((part, index) => (
          <span
            key={part.label}
            style={{ flexGrow: part.share }}
            data-tip={`${part.label}: ${formatShare(part.share)}`}
            className={`min-w-0.5 basis-0 rounded-3 bg-current ${colourOf(part, index)}`}
          />
        ))}
      </div>
      <dl>
        {parts.map((part, index) => (
          <div key={part.label} className="flex items-center gap-2 py-1">
            <span aria-hidden className={`size-2.5 rounded-3 bg-current ${colourOf(part, index)}`} />
            <dt className="min-w-0 flex-1 truncate text-secondary">{part.label}</dt>
            <dd className="font-semibold">{formatShare(part.share)}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return (
    <p className="flex min-h-28 flex-1 items-center justify-center rounded-6 border border-dashed border-strong px-5 text-center text-secondary">
      {children}
    </p>
  );
}

/** a number with its name above, inside a `dl` */
export function Highlight({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0 bg-(--tile,var(--bg-card)) px-4 py-3">
      <dt data-tip={label} className="truncate text-caption text-secondary">
        {label}
      </dt>
      <dd className="truncate text-section">{value}</dd>
    </div>
  );
}

export const headClass = "h-8 text-caption text-secondary *:px-2.5 *:font-normal";
export const rowClass =
  "h-9 border-t border-default text-secondary transition-colors *:px-2.5 *:first:rounded-l-6 *:last:rounded-r-6";
