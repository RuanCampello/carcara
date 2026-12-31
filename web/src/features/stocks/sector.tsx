import { useState, type PointerEvent, type ReactNode } from "react";
import { Link } from "react-router";
import { ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Select } from "@/components/select";
import { formatFactor, formatRoundReais, formatShare } from "@/lib/format";
import { depthOn, ticksFor } from "@/lib/ticks";
import { fetchPeer, type IndicatorKey, type Peer, type Stock } from "./api";
import { Card } from "./card";
import { describe, formatTick } from "./indicators";
import { AddStock } from "./stock-search";

const axes: IndicatorKey[] = [
  "price_to_earnings",
  "return_on_equity",
  "return_on_invested_capital",
  "net_margin",
  "dividend_yield",
  "price_to_book",
  "ev_to_ebitda",
  "net_debt_to_ebitda",
  "revenue_growth",
];
const columns: IndicatorKey[] = [
  "price_to_earnings",
  "price_to_book",
  "return_on_equity",
  "net_margin",
  "ev_to_ebitda",
  "net_debt_to_ebitda",
];
type Size = "value" | "dividend_yield" | "net_margin" | "same";
const sizes: { value: Size; label: string }[] = [
  { value: "value", label: "Valor de mercado" },
  { value: "dividend_yield", label: "Dividend yield" },
  { value: "net_margin", label: "Margem líquida" },
  { value: "same", label: "Igual" },
];
/** in pixels across */
const [SMALLEST, LARGEST] = [9, 46];
/** how many rows are in sight before all of them are asked for */
const ROWS = 5;
/** the room a ticker takes beside its bubble, in percent of the map */
const [LABEL_WIDTH, LABEL_HEIGHT] = [9, 6];
/** about how large the map is, in pixels */
const [MAP_WIDTH, MAP_HEIGHT] = [650, 288];

/** the stock among those of its sector, on a map and in a table that point at each other */
export function Sector({ stock }: { stock: Stock }) {
  const [pointed, setPointed] = useState<string | null>(null);
  const [added, setAdded] = useState<Peer[]>([]);
  const [failed, setFailed] = useState(false);
  const peers = [...stock.peers, ...added];

  const add = async (ticker: string) => {
    setFailed(false);
    if (peers.some((peer) => peer.ticker === ticker)) return;
    try {
      const peer = await fetchPeer(ticker);
      if (peer) setAdded((added) => [...added, peer]);
      else setFailed(true);
    } catch {
      setFailed(true);
    }
  };

  return (
    <>
      <SectorMap
        title={stock.about?.subsector ?? "Setor"}
        isKnown={Boolean(stock.about?.subsector) || added.length > 0}
        ticker={stock.ticker}
        peers={peers}
        pointed={pointed}
        onPoint={setPointed}
      />
      <Comparison
        ticker={stock.ticker}
        peers={peers}
        added={added}
        failed={failed}
        pointed={pointed}
        onPoint={setPointed}
        onAdd={add}
        onRemove={(ticker) => setAdded(added.filter((peer) => peer.ticker !== ticker))}
      />
    </>
  );
}

type Pointing = { pointed: string | null; onPoint: (ticker: string | null) => void };

function SectorMap({
  title,
  isKnown,
  ticker,
  peers,
  pointed,
  onPoint,
}: { title: string; isKnown: boolean; ticker: string; peers: Peer[] } & Pointing) {
  const [across, setAcross] = useState<IndicatorKey>("price_to_earnings");
  const [up, setUp] = useState<IndicatorKey>("return_on_equity");
  const [size, setSize] = useState<Size>("value");

  const placed = peers.flatMap((peer) => {
    const [left, high] = [peer.indicators[across], peer.indicators[up]];
    return left === null || high === null ? [] : [{ peer, left, high }];
  });
  const isUsual = [across, up].map((key) => usualOf(placed.map(({ peer }) => peer.indicators[key]!)));
  const shown = placed.filter(
    ({ peer, left, high }) => peer.ticker === ticker || (isUsual[0](left) && isUsual[1](high)),
  );
  const outside = peers.length - shown.length;

  const xs = shown.map(({ left }) => left);
  const ys = shown.map(({ high }) => high);
  const xTicks = ticksFor(Math.min(0, ...xs), Math.max(...xs), Math.max(...xs) / 6 || 0.01);
  const yTicks = ticksFor(Math.min(0, ...ys), Math.max(...ys), Math.max(...ys) / 5 || 0.01);
  const depth = depthOn(yTicks);
  const fromRight = depthOn(xTicks);
  const weigh = ({ value, indicators }: Peer) =>
    size === "same" ? 0.1 : Math.max(size === "value" ? value : (indicators[size] ?? 0), 0);
  const heaviest = Math.max(...shown.map(({ peer }) => weigh(peer)), Number.MIN_VALUE);

  const bubbles = withLabels(
    shown.map(({ peer, left, high }) => ({
      peer,
      x: 100 - fromRight(left),
      y: depth(high),
      width: Math.max(
        (size === "same" ? 0.35 : Math.sqrt(weigh(peer) / heaviest)) * LARGEST,
        SMALLEST,
      ),
    })),
    ticker,
  );
  const target = bubbles.find(({ peer }) => peer.ticker === pointed);

  return (
    <Card
      title={title}
      className="xl:col-span-8"
      aside={
        <div className="flex flex-wrap gap-1.5">
          <AxisSelect label="Horizontal" value={across} onChange={setAcross} />
          <AxisSelect label="Vertical" value={up} onChange={setUp} />
          <Labelled label="Tamanho">
            <Select
              label="Tamanho"
              options={sizes}
              value={size}
              onChange={setSize}
              className={selectClass}
            />
          </Labelled>
        </div>
      }
    >
      {shown.length === 0 || !isKnown ? (
        <p className="flex h-72 items-center justify-center text-secondary">
          {isKnown ? "Sem dados para estes eixos" : "O setor desta empresa ainda não foi carregado"}
        </p>
      ) : (
        <div
          className="relative mr-4 mb-6 ml-11 h-72 text-caption text-secondary tabular-nums"
          onPointerMove={(event) => onPoint(closest(event, bubbles)?.peer.ticker ?? null)}
          onPointerLeave={() => onPoint(null)}
        >
          <Gridlines ticks={yTicks}>{(tick) => formatTick(up, tick)}</Gridlines>
          {target && (
            <>
              <div
                style={{ top: `${target.y}%`, width: `${target.x}%` }}
                className="absolute left-0 border-t border-dashed border-inverse/50"
              />
              <div
                style={{ left: `${target.x}%`, top: `${target.y}%` }}
                className="absolute bottom-0 border-l border-dashed border-inverse/50"
              />
            </>
          )}
          {bubbles.map(({ peer, x, y, width, side }) => (
            <Link
              key={peer.ticker}
              to={`/stocks/${peer.ticker}`}
              aria-label={peer.ticker}
              data-own={peer.ticker === ticker || undefined}
              data-pointed={peer.ticker === pointed || undefined}
              onFocus={() => onPoint(peer.ticker)}
              onBlur={() => onPoint(null)}
              style={{ left: `${x}%`, top: `${y}%`, width, height: width }}
              className="group absolute -translate-1/2 rounded-full bg-accent-45 outline-offset-0 transition-[left,top,width,height,background-color] duration-300 data-own:z-1 data-own:bg-accent data-pointed:z-2 data-pointed:bg-accent-70 data-pointed:outline-2 data-pointed:outline-(--surface-inverse) data-own:data-pointed:bg-accent motion-reduce:transition-none"
            >
              {(side || peer.ticker === pointed) && (
                <span
                  data-left={side === "left" || undefined}
                  className="absolute top-1/2 left-full -translate-y-1/2 pl-1.5 data-left:right-full data-left:left-auto data-left:pr-1.5 data-left:pl-0 group-data-own:font-semibold group-data-own:text-primary group-data-pointed:text-primary"
                >
                  {peer.ticker}
                </span>
              )}
            </Link>
          ))}
          {target && (
            <ChartTooltip title={`${target.peer.ticker} · ${target.peer.name}`} start={target.x}>
              <TooltipRow label={describe(across).label}>
                {formatValue(across, target.peer.indicators[across])}
              </TooltipRow>
              <TooltipRow label={describe(up).label}>
                {formatValue(up, target.peer.indicators[up])}
              </TooltipRow>
              <TooltipRow label="Valor de mercado">{formatRoundReais(target.peer.value)}</TooltipRow>
            </ChartTooltip>
          )}
          {xTicks.map((tick) => (
            <span
              key={tick}
              style={{ left: `${100 - fromRight(tick)}%` }}
              className="absolute top-full -translate-x-1/2 pt-2"
            >
              {formatTick(across, tick)}
            </span>
          ))}
        </div>
      )}
      {outside > 0 && (
        <p className="text-caption text-secondary">
          {outside === 1 ? "1 ação fora do mapa" : `${outside} ações fora do mapa`}
        </p>
      )}
    </Card>
  );
}

function Comparison({
  ticker,
  peers,
  added,
  failed,
  pointed,
  onPoint,
  onAdd,
  onRemove,
}: {
  ticker: string;
  peers: Peer[];
  added: Peer[];
  failed: boolean;
  onAdd: (ticker: string) => void;
  onRemove: (ticker: string) => void;
} & Pointing) {
  const [all, setAll] = useState(false);
  const own = peers.filter((peer) => peer.ticker === ticker);
  const others = peers.filter((peer) => peer.ticker !== ticker && !added.includes(peer));
  const rows = [...own, ...added, ...(all ? others : others.slice(0, ROWS - own.length))];
  // what is pointed at on the map may not be in sight
  const hidden = others.find((peer) => peer.ticker === pointed && !rows.includes(peer));
  if (hidden && !all) rows[rows.length - 1] = hidden;

  return (
    <Card
      title="Comparar"
      className="xl:col-span-12"
      aside={
        <div className="flex items-center gap-3">
          {failed && (
            <p role="alert" className="text-caption text-secondary">
              Sem dados desta ação
            </p>
          )}
          <AddStock onPick={onAdd} />
        </div>
      }
    >
      <div className="-my-2 overflow-x-auto scheme-dark">
        <table
          onPointerLeave={() => onPoint(null)}
          className="w-full min-w-190 text-right whitespace-nowrap tabular-nums"
        >
          <thead className="text-caption text-secondary">
            <tr className="h-8 *:px-2.5 *:font-normal *:nth-[-n+2]:text-left">
              <th>Ativo</th>
              <th>Empresa</th>
              <th>Valor de mercado</th>
              {columns.map((key) => (
                <th key={key} data-tip={describe(key).hint}>
                  {describe(key).label}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((peer) => (
              <tr
                key={peer.ticker}
                data-own={peer.ticker === ticker || undefined}
                data-pointed={peer.ticker === pointed || undefined}
                onPointerEnter={() => onPoint(peer.ticker)}
                className="h-9 border-t border-default text-secondary transition-colors *:px-2.5 *:first:rounded-l-6 *:last:rounded-r-6 *:nth-[-n+2]:text-left data-pointed:bg-raised data-pointed:text-primary data-own:bg-accent-20 data-own:text-primary"
              >
                <td className="font-semibold text-primary">
                  <Link to={`/stocks/${peer.ticker}`} className="hover:underline">
                    {peer.ticker}
                  </Link>
                </td>
                <td className="max-w-50 truncate">
                  {peer.name}
                  {added.includes(peer) && (
                    <button
                      type="button"
                      onClick={() => onRemove(peer.ticker)}
                      className="cursor-pointer pl-3 text-caption text-accent hover:underline"
                    >
                      Tirar
                    </button>
                  )}
                </td>
                <td>{formatRoundReais(peer.value)}</td>
                {columns.map((key) => (
                  <td key={key}>{formatValue(key, peer.indicators[key])}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {others.length + own.length > ROWS && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="cursor-pointer self-start text-caption font-semibold text-accent hover:underline"
        >
          {all ? "Ver menos" : `Ver as ${peers.length}`}
        </button>
      )}
    </Card>
  );
}

export const selectClass = "h-7 gap-1.5 pl-1.5 text-caption";

function AxisSelect({
  label,
  value,
  onChange,
}: {
  label: string;
  value: IndicatorKey;
  onChange: (key: IndicatorKey) => void;
}) {
  return (
    <Labelled label={label}>
      <Select
        label={label}
        options={axes.map((key) => ({ value: key, label: describe(key).label }))}
        value={value}
        onChange={onChange}
        className={selectClass}
      />
    </Labelled>
  );
}

export function Labelled({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center rounded-6 border border-strong px-2.5 text-caption text-secondary transition-colors hover:bg-raised [&_button]:text-primary">
      {label}
      {children}
    </div>
  );
}

function formatValue(key: IndicatorKey, value: number | null) {
  if (value === null) return "–";
  return describe(key).percent ? formatShare(value) : formatFactor(value);
}

/** tells apart what is so far from the others that it would squeeze them all into a corner */
export function usualOf(values: number[]) {
  const sorted = [...values].sort((a, b) => a - b);
  const [low, high] = [sorted[sorted.length >> 2], sorted[(sorted.length * 3) >> 2]];
  const reach = (high - low) * 2 || Math.abs(high) || 1;
  return (value: number) => sorted.length < 4 || (value >= low - reach && value <= high + reach);
}

export type Bubble<Named = { ticker: string }> = { peer: Named; x: number; y: number; width: number };

/** names as many as fit without covering anything, the current one and the largest first */
export function withLabels<Named extends { ticker: string }>(bubbles: Bubble<Named>[], ticker: string) {
  const taken: { from: number; to: number; y: number; reach: number }[] = [];
  const isFree = (from: number, to: number, y: number, of: Bubble<Named>) =>
    [
      ...taken,
      ...bubbles
        .filter((bubble) => bubble !== of)
        .map(({ x, y, width }) => {
          const across = (width / MAP_WIDTH) * 50;
          const reach = LABEL_HEIGHT / 2 + (width / MAP_HEIGHT) * 50;
          return { from: x - across, to: x + across, y, reach };
        }),
    ].every(
      (other) => other.to < from || other.from > to || Math.abs(other.y - y) > other.reach,
    );

  return [...bubbles]
    .sort(
      (a, b) =>
        Number(b.peer.ticker === ticker) - Number(a.peer.ticker === ticker) || b.width - a.width,
    )
    .map((bubble) => {
      const { x, y } = bubble;
      const reach = LABEL_WIDTH + (bubble.width / MAP_WIDTH) * 50;
      const side = isFree(x, x + reach, y, bubble)
        ? "right"
        : isFree(x - reach, x, y, bubble)
          ? "left"
          : undefined;
      if (side) {
        const from = side === "right" ? x : x - reach;
        taken.push({ from, to: from + reach, y, reach: LABEL_HEIGHT });
      }
      return { ...bubble, side };
    });
}

/** the bubble under the pointer, or the nearest one within reach */
export function closest<T extends Pick<Bubble, "x" | "y" | "width">>(event: PointerEvent<HTMLElement>, bubbles: T[]) {
  const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
  const distances = bubbles.map((bubble) => {
    const across = event.clientX - left - (bubble.x / 100) * width;
    const down = event.clientY - top - (bubble.y / 100) * height;
    return { bubble, distance: Math.hypot(across, down) - bubble.width / 2 };
  });
  const [nearest] = distances.sort((a, b) => a.distance - b.distance);
  return nearest && nearest.distance < 14 ? nearest.bubble : undefined;
}
