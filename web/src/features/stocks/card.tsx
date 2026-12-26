import type { ReactNode } from "react";

/** for the parts of a whole, the largest first, then the same grey for all the others */
const shades = [
  "text-accent",
  "text-accent/80",
  "text-accent/60",
  "text-accent/45",
  "text-accent/30",
];
export const REST = "text-(--border-strong)";

export function shadeOf(index: number) {
  return shades[index] ?? REST;
}

export function Card({
  title,
  aside,
  className = "",
  children,
}: {
  title: string;
  aside?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section
      className={`flex min-w-0 flex-col gap-5 rounded-10 border border-default bg-card p-5 ${className}`}
    >
      <header className="flex min-h-7 flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <h2 className="text-section">{title}</h2>
        {aside}
      </header>
      {children}
    </section>
  );
}

export function Legend({ items }: { items: { label: string; colour: string }[] }) {
  return (
    <ul className="flex flex-wrap gap-x-4 gap-y-1 text-caption text-secondary">
      {items.map(({ label, colour }) => (
        <li key={label} className="flex items-center gap-2">
          <span className={`h-0.75 w-3 rounded-3 ${colour}`} />
          {label}
        </li>
      ))}
    </ul>
  );
}

/** a line of a list of facts, inside a `dl` */
export function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 border-default py-2.5 not-last:border-b">
      <dt className="min-w-0 truncate text-secondary" data-tip={label}>
        {label}
      </dt>
      <dd className="shrink-0 font-semibold tabular-nums">{children}</dd>
    </div>
  );
}
