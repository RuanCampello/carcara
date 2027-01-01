import {
  CaretDownIcon,
  CaretUpDownIcon,
  CaretUpIcon,
  FunnelSimpleIcon,
  SlidersHorizontalIcon,
  TreeStructureIcon,
} from "@phosphor-icons/react";
import { Fragment, useState, type CSSProperties, type ReactNode } from "react";
import { Checkbox } from "@/components/checkbox";
import { Money } from "@/components/money";
import { Popup, usePopup } from "@/components/popup";
import { Select } from "@/components/select";
import type { AssetClass, Figures, Past } from "@/features/positions/api";
import {
  categories as allCategories,
  type Portfolio,
  type Subclass,
} from "@/features/positions/portfolio";
import { ScoreBar } from "@/features/scores/score-bar";
import { formatReais, formatShare } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import { ColumnPicker } from "./column-picker";
import { columns, type ColumnKey, type Group, type Row } from "./columns";
import { nextSort, ordered, useView, type Sort, type SortKey } from "./view";

/** for a bar that grows on load and moves to its new width when the data changes */
const GROWS =
  "motion-safe:animate-grow motion-safe:[animation-delay:var(--delay)] motion-safe:transition-[width] motion-safe:duration-500";

const ROW = "grid grid-cols-(--columns) items-center border-default pr-5";

const APPEARS =
  "transition-colors motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]";

const HOVERS = "cursor-pointer hover:bg-[color-mix(in_srgb,var(--bg-raised)_60%,var(--bg-card))]";

/** stays in sight while the other columns scroll, over whatever passes behind it */
const NAME =
  "sticky left-0 z-1 flex h-full min-w-0 items-center bg-inherit text-left group-data-scrolled/table:shadow-[1px_0_0_var(--border-default)]";

const TOOL =
  "flex h-8 cursor-pointer items-center gap-2 rounded-6 px-2.5 font-medium text-secondary outline-offset-2 transition-colors hover:bg-raised hover:text-primary aria-expanded:bg-raised aria-expanded:text-primary";

export function PositionsTable({
  portfolio,
  figures,
  past,
  onDetail,
}: {
  portfolio: Portfolio;
  figures: Figures[];
  past: Past;
  onDetail: (id: number) => void;
}) {
  const [view, change] = useView();
  const [collapsed, setCollapsed] = useState<string[]>([]);
  const [hidden, setHidden] = useState<AssetClass[]>([]);
  const [picking, setPicking] = useState(false);
  const toggle = (id: string) =>
    setCollapsed((ids) => (ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]));

  const { sort, grouped, columns: chosen } = view;
  const known = new Map(figures.map((one) => [one.asset_id, one]));
  const rowsOf = (subclass: Subclass): Row[] =>
    subclass.positions.map((position) => ({
      position,
      class: subclass.class,
      colour: subclass.colour,
      figures: known.get(position.id),
    }));

  const groupOf = (subclasses: Subclass[], classes: AssetClass[]): Group => ({
    rows: subclasses.filter((one) => shown.includes(one)).flatMap(rowsOf),
    classes: classes.filter((one) => !hidden.includes(one)),
    past,
  });
  const classesOf = (label: string) =>
    allCategories
      .filter((category) => category.label === label)
      .flatMap(({ subclasses }) => subclasses.map(([assetClass]) => assetClass));

  const classes = portfolio.categories.flatMap(({ subclasses }) => subclasses);
  const shown = classes.filter((subclass) => !hidden.includes(subclass.class));
  const rows = shown.flatMap(rowsOf);
  const inOrder = (rows: Row[]) =>
    ordered(
      rows.map((row) => ({ ...row.position, row })),
      sort,
      ({ row }, column) => column.valueOf(row),
    ).map(({ row }) => row);
  const categories = ordered(
    portfolio.categories.filter(({ subclasses }) => subclasses.some((one) => shown.includes(one))),
    sort,
    ({ label, subclasses }, column) => column.ofMany?.(groupOf(subclasses, classesOf(label))),
  );
  const largest = {
    category: largestShare(categories),
    subclass: largestShare(shown),
    position: largestShare(rows.map(({ position }) => position)),
  };
  const line = (row: Row, index: number) => (
    <PositionRow
      key={row.position.id}
      row={row}
      chosen={chosen}
      scale={largest.position}
      grouped={grouped}
      order={index + (grouped ? 2 : 0)}
      onDetail={onDetail}
    />
  );
  const total = {
    value: sum(shown.map(({ value }) => value)),
    share: sum(shown.map(({ share }) => share)),
    ideal: classes.some(({ ideal }) => ideal !== null) ? sum(shown.map(({ ideal }) => ideal ?? 0)) : null,
  };

  // a grid instead of a table, whose rows cannot open and close by height
  return (
    <div className="overflow-hidden rounded-10 border border-default bg-card">
      <div className="flex h-12 items-center gap-1 px-3">
        <Select
          label="Agrupar"
          icon={<TreeStructureIcon size={16} className="max-sm:hidden" />}
          options={[
            { value: "class", label: "Por classe de ativo" },
            { value: "none", label: "Sem agrupar" },
          ]}
          value={grouped ? "class" : "none"}
          onChange={(value) => change({ grouped: value === "class" })}
          className="h-8 gap-2 rounded-6 bg-accent-20 px-2.5 font-medium hover:bg-accent-45"
        />
        <ClassFilter
          classes={classes.filter(({ positions }) => positions.length > 0)}
          hidden={hidden}
          onChange={setHidden}
        />
        <button
          type="button"
          aria-haspopup="dialog"
          onClick={() => setPicking(true)}
          className={`${TOOL} ml-auto`}
        >
          <SlidersHorizontalIcon size={16} />
          Colunas
        </button>
      </div>
      <div
        onScroll={({ currentTarget }) =>
          currentTarget.toggleAttribute("data-scrolled", currentTarget.scrollLeft > 0)
        }
        className="group/table overflow-x-auto overflow-y-hidden border-t border-default scheme-dark"
      >
        <div
          role="table"
          aria-label="Posições"
          style={widthsOf(chosen)}
          className="min-w-(--least) text-right whitespace-nowrap tabular-nums"
        >
          <div role="row" className={`${ROW} h-9 bg-card text-caption text-secondary`}>
            <Heading name="name" sort={sort} onSort={(sort) => change({ sort })} className={`${NAME} pl-5`}>
              Ativo
            </Heading>
            {(["value", "distance", "share", "ideal"] as const).map((name) => (
              <Heading key={name} name={name} sort={sort} onSort={(sort) => change({ sort })} {...fixed[name]} />
            ))}
            {chosen.map((key) => (
              <Heading
                key={key}
                name={key}
                sort={sort}
                onSort={(sort) => change({ sort })}
                hint={columns[key].hint}
              >
                {columns[key].label}
              </Heading>
            ))}
          </div>
          {!grouped && inOrder(rows).map(line)}
          {grouped &&
            categories.map((category) => {
              const open = !collapsed.includes(category.label);
              const subclasses = ordered(
                category.subclasses.filter((one) => shown.includes(one)),
                sort,
                (one, column) => column.ofMany?.(groupOf([one], [one.class])),
              );
              return (
                <div key={category.label} role="rowgroup">
                  <div
                    role="row"
                    style={appearsAfter(0)}
                    onClick={() => toggle(category.label)}
                    className={`${ROW} ${APPEARS} h-10 cursor-pointer border-t bg-raised font-semibold hover:bg-track`}
                  >
                    <GroupName
                      open={open}
                      colour={category.colour}
                      count={sum(subclasses.map(({ positions }) => positions.length))}
                      className="pl-4 text-section"
                    >
                      {category.label}
                    </GroupName>
                    <Balance {...category} scale={largest.category} />
                    <Together chosen={chosen} group={groupOf(subclasses, classesOf(category.label))} />
                  </div>
                  <Collapsible open={open}>
                    {subclasses.map((subclass) => {
                      // cryptocurrencies have no subclasses, so a second heading would repeat the first
                      const headed = subclass.label !== category.label;
                      const open = !headed || !collapsed.includes(subclass.class);
                      const rows = rowsOf(subclass);
                      return (
                        <Fragment key={subclass.class}>
                          {headed && (
                            <div
                              role="row"
                              style={appearsAfter(1)}
                              onClick={() => toggle(subclass.class)}
                              className={`${ROW} ${APPEARS} ${HOVERS} h-9 border-t bg-card font-semibold`}
                            >
                              <GroupName
                                open={open}
                                colour={subclass.colour}
                                count={rows.length}
                                className="pl-9"
                              >
                                {subclass.label}
                              </GroupName>
                              <Balance {...subclass} scale={largest.subclass} />
                              <Together chosen={chosen} group={groupOf([subclass], [subclass.class])} />
                            </div>
                          )}
                          <Collapsible open={open}>{inOrder(rows).map(line)}</Collapsible>
                        </Fragment>
                      );
                    })}
                  </Collapsible>
                </div>
              );
            })}
          <div role="row" className={`${ROW} h-10 border-t border-strong bg-card font-semibold`}>
            <span role="rowheader" className={`${NAME} pl-5`}>
              Total
            </span>
            <span role="cell">
              <Money>{formatReais(total.value)}</Money>
            </span>
            <span />
            <span role="cell">{formatShare(total.share)}</span>
            <span role="cell" className="font-normal text-secondary">
              {total.ideal === null ? "–" : formatShare(total.ideal)}
            </span>
            {/* with the classes that nothing is held of anymore, like the return of the dashboard */}
            <Together chosen={chosen} group={groupOf(shown, Object.keys(past.classes) as AssetClass[])} />
          </div>
        </div>
      </div>
      {picking && (
        <ColumnPicker
          chosen={chosen}
          onChange={(columns) => change({ columns })}
          onClose={() => setPicking(false)}
        />
      )}
    </div>
  );
}

const fixed = {
  value: { children: "Saldo" },
  distance: {
    children: "Atual e ideal",
    hint: "Ordena por quanto a posição passa do ideal",
    className: "justify-start pl-3",
  },
  share: { children: "Atual" },
  ideal: { children: "Ideal" },
};

/** room for the heading with its arrow, or for the amounts when they are longer */
function widthsOf(chosen: ColumnKey[]) {
  const widths = chosen.map((key) => {
    const { label, width = 84 } = columns[key];
    return Math.max(Math.round(label.length * 6.1) + 30, width);
  });
  const all = [116, 144, 68, 64, ...widths];
  return {
    "--columns": `minmax(var(--name), 1fr) ${all.map((width) => `${width}px`).join(" ")}`,
    "--name": "clamp(150px, 40vw, 230px)",
    "--least": `calc(var(--name) + ${sum(all) + 20}px)`,
  } as CSSProperties;
}

function Heading({
  name,
  sort,
  onSort,
  hint,
  className = "justify-end",
  children,
}: {
  name: SortKey;
  sort: Sort;
  onSort: (sort: Sort) => void;
  hint?: string;
  className?: string;
  children: ReactNode;
}) {
  const active = sort.key === name;
  const Arrow = !active ? CaretUpDownIcon : sort.descending ? CaretDownIcon : CaretUpIcon;

  return (
    <span
      role="columnheader"
      aria-sort={active ? (sort.descending ? "descending" : "ascending") : undefined}
      className={`flex ${className}`}
    >
      <button
        type="button"
        data-tip={hint}
        data-active={active || undefined}
        onClick={() => onSort(nextSort(sort, name))}
        className="group/sort flex h-7 cursor-pointer items-center gap-1 rounded-3 outline-offset-2 transition-colors hover:text-primary data-active:font-semibold data-active:text-primary"
      >
        <Arrow
          size={12}
          weight="bold"
          className="shrink-0 opacity-50 group-hover/sort:opacity-100 group-data-active/sort:text-accent group-data-active/sort:opacity-100"
        />
        {children}
      </button>
    </span>
  );
}

function ClassFilter({
  classes,
  hidden,
  onChange,
}: {
  classes: Subclass[];
  hidden: AssetClass[];
  onChange: (hidden: AssetClass[]) => void;
}) {
  const { anchor, opens, popup } = usePopup<HTMLButtonElement>();
  const left = classes.filter((one) => !hidden.includes(one.class)).length;

  return (
    <>
      <button {...opens} ref={anchor} className={TOOL}>
        <FunnelSimpleIcon size={16} />
        Filtrar
        {left < classes.length && (
          <span className="rounded-3 bg-accent px-1.5 text-micro font-bold text-on-accent">
            {left} de {classes.length}
          </span>
        )}
      </button>
      <Popup {...popup} width={220} className="p-1">
        {classes.map((one) => {
          const checked = !hidden.includes(one.class);
          return (
            <Checkbox
              key={one.class}
              checked={checked}
              // without any class there would be no table to filter
              disabled={checked && left === 1}
              onChange={() =>
                onChange(checked ? [...hidden, one.class] : hidden.filter((other) => other !== one.class))
              }
            >
              {one.label}
            </Checkbox>
          );
        })}
      </Popup>
    </>
  );
}

/** stays in the page while closed, so that it can be reopened halfway through closing */
function Collapsible({ open, children }: { open: boolean; children: ReactNode }) {
  return (
    <div
      inert={!open}
      data-closed={!open || undefined}
      // clipped instead of hidden, which would keep the names from sticking to the side
      className="grid grid-rows-[1fr] overflow-clip duration-300 ease-in-out data-closed:grid-rows-[0fr] data-closed:opacity-0 motion-safe:transition-[grid-template-rows,opacity]"
    >
      <div className="min-h-0">{children}</div>
    </div>
  );
}

function PositionRow({
  row,
  chosen,
  scale,
  grouped,
  order,
  onDetail,
}: {
  row: Row;
  chosen: ColumnKey[];
  scale: number;
  grouped: boolean;
  order: number;
  onDetail: (id: number) => void;
}) {
  const { position, colour } = row;

  return (
    <div
      role="row"
      style={appearsAfter(order)}
      onClick={() => onDetail(position.id)}
      className={`${ROW} ${APPEARS} ${HOVERS} h-9 border-t bg-card`}
    >
      <span
        role="rowheader"
        data-grouped={grouped || undefined}
        className={`${NAME} gap-2 pl-5 data-grouped:pl-15`}
      >
        {!grouped && <span className={`size-2.5 shrink-0 rounded-3 ${colour}`} />}
        <button type="button" aria-haspopup="dialog" className="min-w-0 cursor-pointer truncate">
          <span data-tip={position.name}>{position.label}</span>
        </button>
      </span>
      {position.hasPrice ? (
        <Balance {...position} scale={scale} colour={colour} />
      ) : (
        <span role="cell" className="col-span-4 text-secondary">
          Sem cotação
        </span>
      )}
      {chosen.map((key) => (
        <Cell key={key} name={key} value={columns[key].valueOf(row)}>
          {key === "score" && position.score && (
            <span className="inline-flex items-center gap-2">
              <ScoreBar score={position.score} className="w-9" />
              <span className="w-5">{position.score.value}</span>
            </span>
          )}
        </Cell>
      ))}
    </div>
  );
}

/** the chosen columns of several positions together */
function Together({ chosen, group }: { chosen: ColumnKey[]; group: Group }) {
  return chosen.map((key) => {
    const { ofMany, partial, valueOf } = columns[key];
    if (!ofMany) return <span key={key} role="cell" />;
    const value = ofMany(group);
    const known = group.rows.filter((row) => valueOf(row) !== null).length;
    const all = group.rows.length;
    const hint = partial && value !== null && known < all ? `De ${known} dos ${all} ativos` : undefined;
    return <Cell key={key} name={key} value={value} hint={hint} />;
  });
}

function Cell({
  name,
  value,
  hint,
  children,
}: {
  name: ColumnKey;
  value: number | null;
  hint?: string;
  /** drawn instead of the value */
  children?: ReactNode;
}) {
  const { format, mask } = columns[name];

  return (
    <span role="cell" data-empty={value === null || undefined} className="data-empty:text-secondary">
      <span data-tip={hint}>
        {value === null ? "–" : children || (mask ? <Money mask={mask}>{format(value)}</Money> : format(value))}
      </span>
    </span>
  );
}

function GroupName({
  open,
  colour,
  count,
  className,
  children,
}: {
  open: boolean;
  colour: string;
  count: number;
  className: string;
  children: ReactNode;
}) {
  return (
    <div role="rowheader" className={`${NAME} ${className}`}>
      <button
        type="button"
        aria-expanded={open}
        className="group flex min-w-0 cursor-pointer items-center gap-2"
      >
        <CaretDownIcon
          size={12}
          weight="bold"
          className="shrink-0 transition-transform duration-300 ease-in-out group-aria-[expanded=false]:-rotate-90 motion-reduce:transition-none"
        />
        <span className={`size-2.5 shrink-0 rounded-3 ${colour}`} />
        <span className="truncate">{children}</span>
        <span className="text-caption font-normal text-secondary max-sm:hidden">
          {count} {count === 1 ? "ativo" : "ativos"}
        </span>
      </button>
    </div>
  );
}

/** the columns that are always there */
function Balance({
  value,
  share,
  ideal,
  scale,
  colour,
}: {
  value: number;
  share: number;
  ideal: number | null;
  scale: number;
  colour: string;
}) {
  const width = (share: number) => ({ width: `${scale > 0 ? (share / scale) * 100 : 0}%` });

  return (
    <>
      <span role="cell">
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
      <span role="cell">{formatShare(share)}</span>
      <span role="cell" className="font-normal text-secondary">
        {ideal === null ? "–" : formatShare(ideal)}
      </span>
    </>
  );
}

/** the longest bar or mark of a level, which the others are drawn in proportion to */
function largestShare(parts: { share: number; ideal: number | null }[]) {
  return Math.max(0, ...parts.map(({ share, ideal }) => Math.max(share, ideal ?? 0)));
}

function sum(amounts: number[]) {
  return amounts.reduce((sum, amount) => sum + amount, 0);
}
