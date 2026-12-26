import { useState } from "react";
import { Select } from "@/components/select";
import { formatRoundReais, formatShare } from "@/lib/format";
import type { Breakdown, Source } from "./api";
import { Card, shadeOf } from "./card";

/** what the company sells and where, of those that tell */
export function RevenueSources({ revenues }: { revenues: Breakdown[] }) {
  const of = (key: "by_business" | "by_region") =>
    revenues
      .map((breakdown) => ({ period: breakdown.period, sources: breakdown[key] }))
      .filter(({ sources }) => sources.length > 0);
  const cards = [
    { title: "Receita por negócio", periods: of("by_business") },
    { title: "Receita por região", periods: of("by_region") },
  ].filter(({ periods }) => periods.length > 0);
  if (cards.length === 0) return null;

  return (
    <div className="grid gap-4 lg:auto-cols-fr lg:grid-flow-col">
      {cards.map((card) => (
        <Sources key={card.title} {...card} />
      ))}
    </div>
  );
}

function Sources({
  title,
  periods,
}: {
  title: string;
  periods: { period: string; sources: Source[] }[];
}) {
  const [period, setPeriod] = useState(periods[0].period);
  const [hovered, setHovered] = useState<string | null>(null);

  const { sources } = periods.find((one) => one.period === period)!;
  const total = sources.reduce((sum, { amount }) => sum + amount, 0);
  const sold = sources.filter(({ amount }) => amount > 0).sort((a, b) => b.amount - a.amount);
  const between = sources.filter(({ amount }) => amount < 0);
  const all = sold.reduce((sum, { amount }) => sum + amount, 0);

  let end = 0;
  const parts = sold.map(({ name, amount }, index) => {
    const share = amount / all;
    return { name, amount, share, start: (end += share) - share, colour: shadeOf(index) };
  });
  const shown = parts.find(({ name }) => name === hovered);

  return (
    <Card
      title={title}
      aside={
        <Select
          label={`Período de ${title.toLowerCase()}`}
          options={periods.map(({ period }) => ({ value: period, label: period }))}
          value={period}
          onChange={setPeriod}
        />
      }
    >
      <div
        onPointerLeave={() => setHovered(null)}
        className="flex flex-1 items-center gap-8 max-sm:flex-col"
      >
        <div className="relative size-44 shrink-0">
          <svg key={period} aria-hidden viewBox="0 0 100 100" className="size-full -rotate-90">
            {parts.map(({ name, share, start, colour }) => (
              <circle
                key={name}
                cx={50}
                cy={50}
                r={43}
                pathLength={1}
                // a thin gap between the parts, even around the smallest ones
                strokeDasharray={`${Math.max(share - (parts.length > 1 ? 0.006 : 0), 0.002)} 1`}
                strokeDashoffset={-start}
                data-dimmed={(shown && shown.name !== name) || undefined}
                onPointerEnter={() => setHovered(name)}
                className={`fill-none stroke-current stroke-14 transition-opacity [pointer-events:stroke] data-dimmed:opacity-35 ${colour}`}
              />
            ))}
          </svg>
          <p className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center px-8 text-center tabular-nums">
            <span className="line-clamp-2 text-caption text-secondary">
              {shown?.name ?? "Receita"}
            </span>
            <span className="text-section">
              {shown ? formatShare(shown.share) : formatRoundReais(total)}
            </span>
          </p>
        </div>
        <dl className="-my-2 w-full min-w-0 flex-1 tabular-nums">
          {parts.map(({ name, amount, share, colour }) => (
            <div
              key={name}
              data-dimmed={(shown && shown.name !== name) || undefined}
              onPointerEnter={() => setHovered(name)}
              className="flex items-center gap-3 border-default py-2 transition-opacity not-last:border-b data-dimmed:opacity-50"
            >
              <span aria-hidden className={`size-2.5 shrink-0 rounded-3 bg-current ${colour}`} />
              <dt data-tip={name} className="min-w-0 flex-1 truncate text-secondary">
                {name}
              </dt>
              <dd className="text-caption text-secondary">{formatRoundReais(amount)}</dd>
              <dd className="w-12 text-right font-semibold">{formatShare(share)}</dd>
            </div>
          ))}
          {between.map(({ name, amount }) => (
            <div key={name} className="flex items-center justify-between gap-3 py-2">
              <dt className="truncate text-secondary">{name}</dt>
              <dd className="text-caption text-secondary">{formatRoundReais(amount)}</dd>
            </div>
          ))}
        </dl>
      </div>
    </Card>
  );
}
