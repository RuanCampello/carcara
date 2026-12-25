import { CaretDownIcon } from "@phosphor-icons/react";
import { Fragment, useState, type ReactNode } from "react";
import { Money } from "@/components/money";
import type { Portfolio, Position } from "@/features/positions/portfolio";
import { ScoreBar } from "@/features/scores/score-bar";
import type { Score } from "@/features/scores/score";
import { formatChange, formatQuantity, formatReais, formatShare } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";

/** for a bar that grows on load and moves to its new width when the data changes */
const GROWS =
  "motion-safe:animate-grow motion-safe:[animation-delay:var(--delay)] motion-safe:transition-[width] motion-safe:duration-500";

const ROW =
  "grid grid-cols-[minmax(0,1fr)_92px_100px_100px_116px_152px_60px_60px_76px_100px] items-center border-default";

const APPEARS =
  "transition-colors motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]";

export function PositionsTable({
  portfolio,
  onDetail,
}: {
  portfolio: Portfolio;
  onDetail: (id: number) => void;
}) {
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

  // a grid instead of a table, whose rows cannot open and close by height
  return (
    <div className="overflow-x-auto overflow-y-hidden rounded-10 border border-default bg-card">
      <div
        role="table"
        aria-label="Posições"
        className="min-w-248 text-right whitespace-nowrap tabular-nums"
      >
        <div role="row" className={`${ROW} h-9 text-caption text-secondary`}>
          <span role="columnheader" className="pl-5 text-left">
            Ativo
          </span>
          <span role="columnheader">Quantidade</span>
          <span role="columnheader">Preço médio</span>
          <span role="columnheader">Preço atual</span>
          <span role="columnheader">Saldo</span>
          <span role="columnheader" className="pl-3 text-left">
            Atual e ideal
          </span>
          <span role="columnheader">Atual</span>
          <span role="columnheader">Ideal</span>
          <span role="columnheader">Retorno</span>
          <span role="columnheader" className="pr-5">
            Nota
          </span>
        </div>
        {categories.map((category) => {
          const open = !collapsed.includes(category.label);
          return (
            <div key={category.label} role="rowgroup">
              <div
                role="row"
                style={appearsAfter(0)}
                className={`${ROW} ${APPEARS} relative h-10 border-t bg-raised hover:bg-track`}
              >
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
              </div>
              <Collapsible open={open}>
                {category.subclasses.map((subclass) => {
                  // cryptocurrencies have no subclasses, so a second heading would repeat the first
                  const headed = subclass.label !== category.label;
                  const open = !headed || !collapsed.includes(subclass.class);
                  return (
                    <Fragment key={subclass.class}>
                      {headed && (
                        <div
                          role="row"
                          style={appearsAfter(1)}
                          className={`${ROW} ${APPEARS} relative h-9 border-t hover:bg-raised/60`}
                        >
                          <GroupName
                            open={open}
                            onToggle={() => toggle(subclass.class)}
                            colour={subclass.colour}
                            count={subclass.positions.length}
                            className="pl-9 font-semibold"
                          >
                            {subclass.label}
                          </GroupName>
                          <Figures {...subclass} scale={largest.subclass} level={1} />
                        </div>
                      )}
                      <Collapsible open={open}>
                        {subclass.positions.map((position, index) => (
                          <PositionRow
                            key={position.id}
                            position={position}
                            scale={largest.position}
                            colour={subclass.colour}
                            order={index + 2}
                            onDetail={onDetail}
                          />
                        ))}
                      </Collapsible>
                    </Fragment>
                  );
                })}
              </Collapsible>
            </div>
          );
        })}
        <div role="row" className={`${ROW} h-10 border-t border-strong font-semibold`}>
          <span role="rowheader" className="col-span-4 pl-5 text-left">
            Total
          </span>
          <span role="cell">
            <Money>{formatReais(portfolio.value)}</Money>
          </span>
          <span role="cell" className="col-span-2">
            100%
          </span>
          <span role="cell" className="font-normal text-secondary">
            {categories[0].ideal === null ? "–" : "100%"}
          </span>
          <span role="cell" className="font-normal">
            {orDash(portfolio.change, formatChange)}
          </span>
        </div>
      </div>
    </div>
  );
}

/** stays in the page while closed, so that it can be reopened halfway through closing */
function Collapsible({ open, children }: { open: boolean; children: ReactNode }) {
  return (
    <div
      inert={!open}
      data-closed={!open || undefined}
      className="grid grid-rows-[1fr] overflow-hidden duration-300 ease-in-out data-closed:grid-rows-[0fr] data-closed:opacity-0 motion-safe:transition-[grid-template-rows,opacity]"
    >
      <div className="min-h-0">{children}</div>
    </div>
  );
}

function PositionRow({
  position,
  scale,
  colour,
  order,
  onDetail,
}: {
  position: Position;
  scale: number;
  colour: string;
  order: number;
  onDetail: (id: number) => void;
}) {
  return (
    <div
      role="row"
      style={appearsAfter(order)}
      className={`${ROW} ${APPEARS} relative h-9 border-t hover:bg-raised/60`}
    >
      <span
        role="rowheader"
        data-wide={position.quantity === null || undefined}
        className="truncate pl-15 text-left data-wide:col-span-4"
      >
        <button
          type="button"
          aria-haspopup="dialog"
          onClick={() => onDetail(position.id)}
          className="cursor-pointer after:absolute after:inset-0"
        >
          <span data-tip={position.name} className="relative z-1">
            {position.label}
          </span>
        </button>
      </span>
      {position.quantity !== null && (
        <>
          <span role="cell">
            <Money mask="••••">{formatQuantity(position.quantity)}</Money>
          </span>
          <span role="cell">{orDash(position.averagePrice, formatReais)}</span>
          <span role="cell">{orDash(position.lastPrice, formatReais)}</span>
        </>
      )}
      {position.hasPrice ? (
        <Figures {...position} scale={scale} colour={colour} level={2} />
      ) : (
        <span role="cell" className="col-span-6 pr-5 text-secondary">
          Sem cotação
        </span>
      )}
    </div>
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
    <div role="rowheader" className={`col-span-4 text-left ${className}`}>
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className="group flex cursor-pointer items-center gap-2 after:absolute after:inset-0"
      >
        <CaretDownIcon
          size={12}
          weight="bold"
          className="transition-transform duration-300 ease-in-out group-aria-[expanded=false]:-rotate-90 motion-reduce:transition-none"
        />
        <span className={`size-2.5 rounded-3 ${colour}`} />
        {children}
        <span className="text-caption font-normal text-secondary">
          {count} {count === 1 ? "ativo" : "ativos"}
        </span>
      </button>
    </div>
  );
}

function Figures({
  value,
  share,
  change,
  ideal,
  score,
  scale,
  colour,
  level,
}: {
  value: number;
  share: number;
  change: number | null;
  ideal: number | null;
  /** only assets have one */
  score?: Score | null;
  scale: number;
  colour: string;
  level: number;
}) {
  const strong = level < 2;
  const width = (share: number) => ({ width: `${scale > 0 ? (share / scale) * 100 : 0}%` });

  return (
    <>
      <span role="cell" data-strong={strong || undefined} className="data-strong:font-semibold">
        <Money>{formatReais(value)}</Money>
      </span>
      <div role="cell" className="pl-3">
        <div className="relative h-2 rounded-3 bg-track">
          <div style={width(share)} className={`h-full rounded-3 ${GROWS} ${colour}`} />
          {ideal !== null && (
            <div style={width(ideal)} className={`absolute -inset-y-1 left-0 min-w-0.5 ${GROWS}`}>
              <div className="ml-auto h-full w-0 border-l-2 border-inverse outline outline-(--bg-card)" />
            </div>
          )}
        </div>
      </div>
      <span role="cell" data-strong={strong || undefined} className="data-strong:font-semibold">
        {formatShare(share)}
      </span>
      <span role="cell" className="text-secondary">{orDash(ideal, formatShare)}</span>
      <span role="cell">{orDash(change, formatChange)}</span>
      <span role="cell" className="pr-5">
        {score && (
          <span className="inline-flex items-center gap-2">
            <ScoreBar score={score} className="w-9" />
            <span className="w-5">{score.value}</span>
          </span>
        )}
      </span>
    </>
  );
}

/** the longest bar or mark of a level, which the others are drawn in proportion to */
function largestShare(parts: { share: number; ideal: number | null }[]) {
  return Math.max(0, ...parts.map(({ share, ideal }) => Math.max(share, ideal ?? 0)));
}

function orDash(amount: number | null, format: (amount: number) => string) {
  return amount === null ? "–" : format(amount);
}
