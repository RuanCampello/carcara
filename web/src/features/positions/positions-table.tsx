import { CaretDownIcon } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import { Money } from "@/components/money";
import type { Portfolio, Position } from "@/features/positions/portfolio";
import { formatChange, formatQuantity, formatReais, formatShare } from "@/lib/format";

export function PositionsTable({ portfolio }: { portfolio: Portfolio }) {
  const [collapsed, setCollapsed] = useState<string[]>([]);
  const toggle = (id: string) =>
    setCollapsed((ids) => (ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]));

  const { categories } = portfolio;
  const subclasses = categories.flatMap((category) => category.subclasses);
  const positions = subclasses.flatMap((subclass) => subclass.positions);
  const largest = {
    category: largestShare(categories),
    subclass: largestShare(subclasses),
    position: largestShare(positions),
  };

  return (
    <div className="overflow-x-auto rounded-10 border border-default bg-card">
      <table className="w-full min-w-240 table-fixed text-right whitespace-nowrap tabular-nums">
        <colgroup>
          <col />
          <col className="w-25" />
          <col className="w-29" />
          <col className="w-29" />
          <col className="w-35" />
          <col className="w-43" />
          <col className="w-16" />
          <col className="w-26" />
        </colgroup>
        <thead className="h-11 text-caption text-secondary">
          <tr>
            <th className="pl-5 text-left font-normal">Ativo</th>
            <th className="font-normal">Quantidade</th>
            <th className="font-normal">Preço médio</th>
            <th className="font-normal">Preço atual</th>
            <th className="font-normal">Saldo</th>
            <th colSpan={2} className="font-normal">
              Atual
            </th>
            <th className="pr-5 font-normal">Retorno</th>
          </tr>
        </thead>
        {categories.map((category) => {
          const open = !collapsed.includes(category.label);
          return (
            <tbody key={category.label}>
              <tr className="relative h-13.5 border-t border-default bg-raised">
                <GroupName
                  open={open}
                  onToggle={() => toggle(category.label)}
                  colour={category.colour}
                  count={category.count}
                  className="pl-4 text-section"
                >
                  {category.label}
                </GroupName>
                <Figures {...category} scale={largest.category} level={0} />
              </tr>
              {open &&
                category.subclasses.map((subclass) => {
                  // cryptocurrencies have no subclasses, so a second heading would repeat the first
                  const headed = subclass.label !== category.label;
                  const open = !headed || !collapsed.includes(subclass.class);
                  return [
                    headed && (
                      <tr key={subclass.class} className="relative h-11.5 border-t border-default">
                        <GroupName
                          open={open}
                          onToggle={() => toggle(subclass.class)}
                          colour={subclass.colour}
                          count={subclass.positions.length}
                          className="pl-10 font-bold"
                        >
                          {subclass.label}
                        </GroupName>
                        <Figures {...subclass} scale={largest.subclass} level={1} />
                      </tr>
                    ),
                    open &&
                      subclass.positions.map((position) => (
                        <PositionRow
                          key={position.id}
                          position={position}
                          scale={largest.position}
                          colour={subclass.colour}
                        />
                      )),
                  ];
                })}
            </tbody>
          );
        })}
        <tfoot>
          <tr className="h-13 border-t border-strong">
            <th colSpan={4} className="pl-5 text-left">
              Total
            </th>
            <td className="font-bold">
              <Money>{formatReais(portfolio.value)}</Money>
            </td>
            <td colSpan={2} className="font-bold">
              100%
            </td>
            <td className="pr-5">{orDash(portfolio.change, formatChange)}</td>
          </tr>
        </tfoot>
      </table>
    </div>
  );
}

function PositionRow({
  position,
  scale,
  colour,
}: {
  position: Position;
  scale: number;
  colour: string;
}) {
  return (
    <tr className="h-11 border-t border-default">
      <th title={position.name} className="truncate pl-18 text-left font-normal">
        {position.label}
      </th>
      <td>
        {position.quantity === null ? (
          "–"
        ) : (
          <Money mask="••••">{formatQuantity(position.quantity)}</Money>
        )}
      </td>
      <td>{orDash(position.averagePrice, formatReais)}</td>
      <td>{orDash(position.lastPrice, formatReais)}</td>
      {position.hasPrice ? (
        <Figures {...position} scale={scale} colour={colour} level={2} />
      ) : (
        <td colSpan={4} className="pr-5 text-secondary">
          Sem cotação
        </td>
      )}
    </tr>
  );
}

function GroupName({
  open,
  onToggle,
  colour,
  count,
  className,
  children,
}: {
  open: boolean;
  onToggle: () => void;
  colour: string;
  count: number;
  className: string;
  children: ReactNode;
}) {
  return (
    <th colSpan={4} className={`text-left ${className}`}>
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className="group flex cursor-pointer items-center gap-2 after:absolute after:inset-0"
      >
        <CaretDownIcon
          size={12}
          weight="bold"
          className="transition-transform duration-200 group-aria-[expanded=false]:-rotate-90 motion-reduce:transition-none"
        />
        <span className={`size-3 rounded-3 ${colour}`} />
        {children}
        <span className="text-caption font-normal text-secondary">
          {count} {count === 1 ? "ativo" : "ativos"}
        </span>
      </button>
    </th>
  );
}

function Figures({
  value,
  share,
  change,
  scale,
  colour,
  level,
}: {
  value: number;
  share: number;
  change: number | null;
  scale: number;
  colour: string;
  level: number;
}) {
  const strong = level < 2;

  return (
    <>
      <td data-strong={strong || undefined} className="data-strong:font-bold">
        <Money>{formatReais(value)}</Money>
      </td>
      <td className="pl-3">
        <div className="h-2.5 rounded-3 bg-track">
          <div
            style={{
              width: `${scale > 0 ? (share / scale) * 100 : 0}%`,
              animationDelay: `${level * 90}ms`,
            }}
            className={`h-full rounded-3 motion-safe:animate-grow ${colour}`}
          />
        </div>
      </td>
      <td data-strong={strong || undefined} className="data-strong:font-bold">
        {formatShare(share)}
      </td>
      <td className="pr-5">{orDash(change, formatChange)}</td>
    </>
  );
}

function largestShare(parts: { share: number }[]) {
  return Math.max(0, ...parts.map(({ share }) => share));
}

function orDash(amount: number | null, format: (amount: number) => string) {
  return amount === null ? "–" : format(amount);
}
