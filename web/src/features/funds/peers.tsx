import { useState } from "react";
import { Link } from "react-router";
import { ChartTooltip, Gridlines, TooltipRow } from "@/components/chart";
import { Select } from "@/components/select";
import { Card } from "@/features/stocks/card";
import {
  closest,
  Labelled,
  selectClass,
  usualOf,
  withLabels,
} from "@/features/stocks/sector";
import { formatFactor, formatRoundReais, formatShare, formatWholeShare } from "@/lib/format";
import { depthOn, ticksFor } from "@/lib/ticks";
import type { Fund, FundPeer } from "./api";
import { formatCount } from "./parts";

type Axis = "price_to_book" | "dividend_yield" | "vacancy" | "equity" | "liquidity" | "holders";

const axes: Record<
  Axis,
  { label: string; format: (value: number) => string; tick?: (value: number) => string }
> = {
  price_to_book: { label: "P/VP", format: formatFactor },
  dividend_yield: { label: "DY", format: formatShare, tick: formatWholeShare },
  vacancy: { label: "Vacância", format: (value) => formatShare(value / 100) },
  equity: { label: "Patrimônio", format: formatRoundReais },
  liquidity: { label: "Liquidez diária", format: formatRoundReais },
  holders: { label: "Cotistas", format: formatCount },
};
const [SMALLEST, LARGEST] = [9, 40];
/** more than this and none can be told apart */
const MOST = 40;
/** with fewer than this, a segment says little */
const FEWEST = 4;

/** the funds that invest in the same as this one */
export function peersOf({ about, peers }: Fund) {
  const segment = about?.kind === "brick" ? about.segment : null;
  const same = peers.filter((peer) => peer.segment === segment);
  return segment && same.length >= FEWEST ? { segment, peers: same } : { segment: null, peers };
}

/** the fund among those that invest in the same */
export function Peers({ fund }: { fund: Fund }) {
  const [across, setAcross] = useState<Axis>("price_to_book");
  const [up, setUp] = useState<Axis>("dividend_yield");
  const [pointed, setPointed] = useState<string | null>(null);

  const { ticker, about } = fund;
  const { segment, peers } = peersOf(fund);
  const isPaper = about?.kind === "paper";
  const title = segment
    ? `Fundos de ${segment.toLowerCase()}`
    : { brick: "Fundos de tijolo", paper: "Fundos de papel", funds: "Fundos de fundos" }[
        about?.kind as string
      ] ?? "Outros fundos";
  const options = (Object.keys(axes) as Axis[])
    .filter((axis) => axis !== "vacancy" || !isPaper)
    .map((axis) => ({ value: axis, label: axes[axis].label }));

  const largest = peers.slice(0, MOST);
  const own = peers.find((peer) => peer.ticker === ticker);
  if (own && !largest.includes(own)) largest.push(own);
  const placed = largest.flatMap((peer) => {
    const [left, high] = [peer[across], peer[up]];
    return left === null || high === null ? [] : [{ peer, left, high }];
  });
  const [isUsualX, isUsualY] = [
    usualOf(placed.map(({ left }) => left)),
    usualOf(placed.map(({ high }) => high)),
  ];
  const inside = placed.filter(
    ({ peer, left, high }) => peer.ticker === ticker || (isUsualX(left) && isUsualY(high)),
  );
  const outside = peers.length - inside.length;

  return (
    <Card
      title={title}
      className="xl:col-span-8"
      aside={
        <div className="flex flex-wrap gap-1.5">
          <Labelled label="Horizontal">
            <Select
              label="Horizontal"
              options={options}
              value={across}
              onChange={setAcross}
              className={selectClass}
            />
          </Labelled>
          <Labelled label="Vertical">
            <Select
              label="Vertical"
              options={options}
              value={up}
              onChange={setUp}
              className={selectClass}
            />
          </Labelled>
        </div>
      }
    >
      {inside.length === 0 ? (
        <p className="flex h-72 items-center justify-center text-secondary">
          Sem dados para estes eixos
        </p>
      ) : (
        <PeerMap {...{ ticker, inside, across, up, pointed }} onPoint={setPointed} />
      )}
      {outside > 0 && (
        <p className="text-caption text-secondary">
          {outside === 1 ? "1 fundo fora do mapa" : `${outside} fundos fora do mapa`}
        </p>
      )}
    </Card>
  );
}

function PeerMap({
  ticker,
  inside,
  across,
  up,
  pointed,
  onPoint,
}: {
  ticker: string;
  inside: { peer: FundPeer; left: number; high: number }[];
  across: Axis;
  up: Axis;
  pointed: string | null;
  onPoint: (ticker: string | null) => void;
}) {
  const ticks = (values: number[]) => {
    const [lowest, highest] = [Math.min(...values), Math.max(...values)];
    return ticksFor(lowest, highest, (highest - lowest) / 6 || Math.abs(highest) / 10 || 1);
  };
  const xTicks = ticks(inside.map(({ left }) => left));
  const yTicks = ticks(inside.map(({ high }) => high));
  const [depth, fromRight] = [depthOn(yTicks), depthOn(xTicks)];
  const heaviest = Math.max(...inside.map(({ peer }) => peer.equity));
  const bubbles = withLabels(
    inside.map(({ peer, left, high }) => ({
      peer,
      x: 100 - fromRight(left),
      y: depth(high),
      width: Math.max(Math.sqrt(peer.equity / heaviest) * LARGEST, SMALLEST),
    })),
    ticker,
  );
  const target = bubbles.find(({ peer }) => peer.ticker === pointed);
  const tickOf = (axis: Axis) => axes[axis].tick ?? axes[axis].format;

  return (
    <div
      className="relative mr-6 mb-6 ml-16 h-72 text-caption text-secondary tabular-nums"
      onPointerMove={(event) => onPoint(closest(event, bubbles)?.peer.ticker ?? null)}
      onPointerLeave={() => onPoint(null)}
    >
      <Gridlines ticks={yTicks}>{tickOf(up)}</Gridlines>
      {bubbles.map(({ peer, x, y, width, side }) => (
        <Link
          key={peer.ticker}
          to={`/funds/${peer.ticker}`}
          aria-label={peer.ticker}
          data-own={peer.ticker === ticker || undefined}
          data-pointed={peer.ticker === pointed || undefined}
          onFocus={() => onPoint(peer.ticker)}
          onBlur={() => onPoint(null)}
          style={{ left: `${x}%`, top: `${y}%`, width, height: width }}
          className="group absolute -translate-1/2 rounded-full bg-accent-45 transition-[left,top,background-color] duration-300 data-own:z-1 data-own:bg-accent data-pointed:z-2 data-pointed:bg-accent-70 data-pointed:outline-2 data-pointed:outline-(--surface-inverse) data-own:data-pointed:bg-accent motion-reduce:transition-none"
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
        <ChartTooltip title={target.peer.ticker} start={target.x}>
          {[...new Set<Axis>([across, up, "equity"])].map((axis) => (
            <TooltipRow key={axis} label={axes[axis].label}>
              {axes[axis].format(target.peer[axis]!)}
            </TooltipRow>
          ))}
        </ChartTooltip>
      )}
      {xTicks.map((tick) => (
        <span
          key={tick}
          style={{ left: `${100 - fromRight(tick)}%` }}
          className="absolute top-full -translate-x-1/2 pt-2 whitespace-nowrap"
        >
          {tickOf(across)(tick)}
        </span>
      ))}
    </div>
  );
}
