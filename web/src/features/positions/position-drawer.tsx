import {
  CaretRightIcon,
  ChartLineUpIcon,
  CoinsIcon,
  HandCoinsIcon,
  WalletIcon,
  type Icon,
} from "@phosphor-icons/react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Link } from "react-router";
import { Drawer } from "@/components/drawer";
import { Money } from "@/components/money";
import { Skeleton } from "@/components/skeleton";
import { Tabs } from "@/components/tabs";
import { internalReturn } from "@/features/dashboard/returns";
import { sharpeOf, volatilityOf } from "@/features/analysis/risk";
import { kindLabels, sumNet, toPayment } from "@/features/income/income";
import type { Scores } from "@/features/scores/api";
import { ScoreBlocks } from "@/features/scores/score-blocks";
import { eventLabels } from "@/features/transactions/corporate-event";
import { KindIcon, type Kind } from "@/features/transactions/kind-icon";
import { sideLabels, tradeTotal } from "@/features/transactions/trade";
import { localToday } from "@/lib/day";
import {
  formatChange,
  formatDate,
  formatDecimal,
  formatFactor,
  formatQuantity,
  formatReais,
  formatShare,
  formatShortDate,
} from "@/lib/format";
import { exampleDetails } from "./example";
import { fetchDetails, type AssetClass, type Holding, type PositionDetails } from "./api";
import type { Category, Position, Subclass } from "./portfolio";
import { PriceChart } from "./price-chart";

type Detailed = { position: Position; subclass: Subclass; category: Category };

type Loaded = PositionDetails | "loading" | "failed";

export function PositionDrawer({
  detailed,
  holdings,
  scores,
  open,
  onClose,
}: {
  /** the last one opened, still shown while the drawer closes */
  detailed: Detailed | null;
  /** once they change, what was loaded about each of them may have changed too */
  holdings: Holding[];
  scores: Scores;
  open: boolean;
  onClose: () => void;
}) {
  const known = useMemo(() => new Map<number, PositionDetails>(), [holdings]);
  const id = detailed?.position.id;

  return (
    <Drawer
      label="Detalhes da posição"
      header={detailed && <Heading {...detailed} />}
      open={open && detailed !== null}
      onClose={onClose}
    >
      {detailed && <Details key={id} {...detailed} known={known} scores={scores} />}
    </Drawer>
  );
}

function Heading({ position, subclass, category }: Detailed) {
  return (
    <>
      <p className="flex items-center gap-2 text-caption text-secondary">
        <span className={`size-2.5 rounded-3 ${subclass.colour}`} />
        {subclass.label === category.label
          ? category.label
          : `${category.label}, ${subclass.label}`}
      </p>
      <h2 className="truncate pt-1 text-title">
        {subclass.class === "stock" && position.id > 0 ? (
          <Link to={`/stocks/${position.label}`} className="hover:underline">
            {position.label}
          </Link>
        ) : (
          position.label
        )}
      </h2>
      {position.name !== position.label && (
        <p className="truncate text-secondary">{position.name}</p>
      )}
    </>
  );
}

function Details({
  position,
  subclass,
  known,
  scores,
}: Detailed & { known: Map<number, PositionDetails>; scores: Scores }) {
  const { id, value, cost, change, share, ideal, quantity, averagePrice, lastPrice, pricedOn, score } =
    position;
  const [details, retry] = useDetails(id, known);
  const loading = details === "loading";
  const loaded = typeof details === "object" ? details : null;
  const payments = loaded?.income.map(toPayment) ?? [];
  const received = sumNet(payments.filter(({ pay_date }) => pay_date && pay_date <= localToday()));
  const hasUnits = quantity !== null;
  const growth = loaded?.closes.map(({ growth }) => growth) ?? [];
  const volatility = volatilityOf(growth);
  const sharpe = sharpeOf(growth, loaded?.closes.map(({ cdi }) => cdi) ?? []);
  const history = position.hasPrice && loaded?.history.length ? loaded.history : null;
  const timeWeighted = history && history[history.length - 1].growth - 1;
  const moneyWeighted = history && internalReturn(history);
  const rate = (total: number | null) =>
    loading ? <Skeleton className="my-1 h-4 w-14" /> : total === null ? "–" : formatChange(total);
  const paid = loaded?.paid_per_unit ?? 0;
  const yieldOver = (price: number | null) =>
    paid > 0 && price !== null && price > 0 ? formatShare(paid / price) : null;
  const firstTrade = loaded?.trades.at(-1)?.traded_on;
  const term = loaded?.term;

  return (
    <div className="flex flex-col gap-7 pt-6 tabular-nums *:px-6">
      <dl className="grid grid-cols-2 gap-2 sm:grid-cols-4">
        <Tile icon={WalletIcon} label="Saldo">
          {position.hasPrice ? <Money>{formatReais(value)}</Money> : "–"}
        </Tile>
        <Tile
          icon={ChartLineUpIcon}
          label="TWR"
          hint="Quanto o ativo rendeu desde a sua primeira compra, com proventos, sem contar quando e quanto você aportou"
        >
          {rate(timeWeighted)}
        </Tile>
        <Tile
          icon={CoinsIcon}
          label="TIR"
          hint="Quanto o seu dinheiro rendeu desde a primeira compra, com proventos, contando quando e quanto você aportou"
        >
          {rate(moneyWeighted)}
        </Tile>
        <Tile icon={HandCoinsIcon} label="Proventos">
          {loading ? (
            <Skeleton className="my-1 h-4 w-20" />
          ) : loaded ? (
            <Money>{formatReais(received)}</Money>
          ) : (
            "–"
          )}
        </Tile>
      </dl>

      {details === "failed" && (
        <div>
          <div className="flex items-center justify-between gap-4 rounded-6 border border-strong bg-raised px-4 py-3">
            Não foi possível carregar os preços e as transações.
            <button
              type="button"
              onClick={retry}
              className="shrink-0 cursor-pointer font-semibold text-accent hover:underline"
            >
              Tentar de novo
            </button>
          </div>
        </div>
      )}

      {hasUnits && details !== "failed" && (
        <Section
          title="Preço em 12 meses"
          aside={
            <p className="flex items-center gap-2 text-caption text-secondary">
              <span className="w-5 border-t-2 border-dashed border-inverse/70" />
              Preço médio
            </p>
          }
        >
          {!loaded ? (
            <Skeleton className="h-54 rounded-6" />
          ) : loaded.closes.length > 1 ? (
            <PriceChart closes={loaded.closes} trades={loaded.trades} averagePrice={averagePrice} />
          ) : (
            <p className="flex h-54 items-center justify-center rounded-6 border border-dashed border-strong text-secondary">
              Sem preços nos últimos 12 meses
            </p>
          )}
        </Section>
      )}

      <Section title="Dados da posição">
        <div className="grid sm:grid-cols-2 sm:divide-x sm:divide-(--border-default)">
          <dl className="sm:pr-6">
            <Datum label="Valor investido">
              <Money>{formatReais(cost)}</Money>
            </Datum>
            <Datum label="Valorização">
              {change !== null && (
                <>
                  <Money>{formatReais(value - cost)}</Money> ({formatChange(change)})
                </>
              )}
            </Datum>
            {hasUnits && (
              <>
                <Datum label="Preço médio">{averagePrice && formatReais(averagePrice)}</Datum>
                <Datum label="Dividend yield (12m)" loading={loading}>
                  {yieldOver(lastPrice)}
                </Datum>
                <Datum label="Yield sobre o custo (12m)" loading={loading}>
                  {yieldOver(averagePrice)}
                </Datum>
                <Datum label="Volatilidade (12m)" loading={loading}>
                  {volatility && formatShare(volatility)}
                </Datum>
              </>
            )}
            {loaded?.redemption && (
              <>
                <Datum
                  label="Líquido hoje"
                  hint="O que sobraria depois do imposto de renda e do IOF se você resgatasse tudo hoje"
                >
                  <Money>{formatReais(Number(loaded.redemption.value))}</Money>
                </Datum>
                <Datum label="IR e IOF hoje">
                  {loaded.redemption.exempt ? (
                    "Isento"
                  ) : (
                    <Money>{formatReais(Number(loaded.redemption.taxes))}</Money>
                  )}
                </Datum>
              </>
            )}
            <Datum label="Liquidez" loading={!hasUnits && loading}>
              {liquidityOf(subclass.class, hasUnits, term?.liquidity_days)}
            </Datum>
          </dl>
          <dl className="sm:pl-6">
            {hasUnits && (
              <>
                <Datum label={`Último preço${pricedOn ? ` (${formatShortDate(pricedOn)})` : ""}`}>
                  {lastPrice && formatReais(lastPrice)}
                </Datum>
                <Datum label="Quantidade total">
                  <Money mask="••••">{formatQuantity(quantity)}</Money>
                </Datum>
                <Datum label="Sharpe (12m)" loading={loading}>
                  {sharpe && formatFactor(sharpe)}
                </Datum>
              </>
            )}
            {(!hasUnits || term) && (
              <Datum label="Vencimento" loading={loading}>
                {term && formatDate(term.matures_on)}
              </Datum>
            )}
            <Datum label="Peso atual">{formatShare(share)}</Datum>
            <Datum label="Peso ideal">{ideal !== null && formatShare(ideal)}</Datum>
            {hasUnits && (
              <Datum label="Primeira compra" loading={loading}>
                {firstTrade && formatDate(firstTrade)}
              </Datum>
            )}
          </dl>
        </div>
      </Section>

      {score && (
        <Section title="Nota" aside={<p className="font-bold">{`${score.value} de ${score.max}`}</p>}>
          <ScoreBlocks
            assetId={id}
            criteria={scores.criteria.filter((criterion) => criterion.class === subclass.class)}
            met={scores.met}
          />
        </Section>
      )}

      {subclass.class === "stock" && id > 0 && (
        <div>
          <Link
            to={`/stocks/${position.label}`}
            className="flex h-9 items-center justify-center gap-1.5 rounded-6 border border-strong font-semibold transition-colors hover:bg-raised"
          >
            Ver página da ação
            <CaretRightIcon size={12} weight="bold" />
          </Link>
        </div>
      )}

      {details !== "failed" && <Past details={loaded} hasUnits={hasUnits} />}
    </div>
  );
}

/** how long the money takes to come after a sale */
function liquidityOf(assetClass: AssetClass, hasUnits: boolean, days?: number | null) {
  if (!hasUnits) {
    if (days === undefined) return null;
    return days === null ? "No vencimento" : `D+${days}`;
  }
  if (assetClass === "crypto") return "D+0";
  if (assetClass === "fund") return null;
  return assetClass.startsWith("fixed") ? "D+1" : "D+2";
}

const pasts = { trades: "Histórico", income: "Proventos" };

function Past({ details, hasUnits }: { details: PositionDetails | null; hasUnits: boolean }) {
  const [shown, setShown] = useState<keyof typeof pasts>("trades");
  const rows = details && (shown === "trades" ? transactionRows(details, hasUnits) : incomeRows(details));
  const head =
    shown === "trades"
      ? ["Data", "Tipo", "Quantidade", "Preço", "Custos", "Valor total"]
      : ["Data", "Tipo", "Quantidade", "Por unidade", "Imposto", "Valor líquido"];

  return (
    <section className="px-0!">
      <Tabs label="Histórico" options={pasts} value={shown} onChange={setShown} className="px-2" />
      {rows?.length === 0 ? (
        <p className="py-10 text-center text-secondary">
          {shown === "trades" ? "Nenhuma transação registrada" : "Nenhum provento ainda"}
        </p>
      ) : (
        <div className="overflow-x-auto scheme-dark">
          <table className="w-full min-w-150 text-right whitespace-nowrap">
            <thead className="bg-raised/50 text-caption text-secondary">
              <tr className="h-9 *:px-2 *:font-normal *:first:pl-6 *:last:pr-6 *:nth-[-n+2]:text-left">
                {head.map((name) => (
                  <th key={name}>{name}</th>
                ))}
              </tr>
            </thead>
            <tbody
              key={shown}
              className="*:h-9 *:border-t *:border-default *:transition-colors *:hover:bg-raised/40 motion-safe:animate-unfold"
            >
              {rows
                ? rows.map(({ key, cells }) => <PastRow key={key} cells={cells} />)
                : Array.from({ length: 4 }, (_, index) => (
                    <PastRow
                      key={index}
                      cells={head.map(() => (
                        <Skeleton className="inline-block h-4 w-14 align-middle" />
                      ))}
                    />
                  ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

function PastRow({ cells }: { cells: ReactNode[] }) {
  return (
    <tr className="*:px-2 *:text-secondary *:first:pl-6 *:last:pr-6 *:last:font-semibold *:last:text-primary *:nth-[-n+2]:text-left">
      {cells.map((cell, index) => (
        <td key={index}>{cell}</td>
      ))}
    </tr>
  );
}

type PastEntry = { key: string; on: string; cells: ReactNode[] };

function transactionRows({ trades, events }: PositionDetails, hasUnits: boolean): PastEntry[] {
  const traded = trades.map(({ id, side, traded_on, quantity, price, fees }) => ({
    key: `trade ${id}`,
    on: traded_on,
    cells: [
      formatDate(traded_on),
      <KindName kind={side}>{sideLabels(hasUnits)[side]}</KindName>,
      hasUnits ? <Money mask="••••">{formatQuantity(Number(quantity))}</Money> : "–",
      hasUnits ? formatReais(Number(price)) : "–",
      <Money>{formatReais(Number(fees))}</Money>,
      <Money>{formatReais(tradeTotal(side, quantity, price, fees))}</Money>,
    ],
  }));
  const applied = events.map(({ id, kind, ex_date, held, left }) => {
    const added = Number(left) - Number(held);
    return {
      key: `event ${id}`,
      on: ex_date,
      cells: [
        formatDate(ex_date),
        <KindName kind={kind}>{eventLabels[kind]}</KindName>,
        <Money mask="••••">{`${added > 0 ? "+" : ""}${formatQuantity(added)}`}</Money>,
        "–",
        "–",
        "–",
      ],
    };
  });
  return latestFirst([...traded, ...applied]);
}

function incomeRows({ income }: PositionDetails): PastEntry[] {
  return latestFirst(
    income
      .map(toPayment)
      .map(({ kind, pay_date, record_date, quantity, per_unit, tax, net }, index) => ({
        key: String(index),
        // the ones still without a day come first
        on: pay_date ?? "9999",
        cells: [
          pay_date ? formatDate(pay_date) : `com ${formatDate(record_date)}`,
          <span className="flex items-center gap-2">
            <HandCoinsIcon size={18} />
            {kindLabels[kind]}
          </span>,
          <Money mask="••••">{formatQuantity(Number(quantity))}</Money>,
          `R$ ${formatDecimal(Number(per_unit))}`,
          <Money>{formatReais(Number(tax))}</Money>,
          <Money>{formatReais(net)}</Money>,
        ],
      })),
  );
}

function latestFirst(entries: PastEntry[]) {
  return entries.sort((a, b) => b.on.localeCompare(a.on));
}

function KindName({ kind, children }: { kind: Kind; children: string }) {
  return (
    <span className="flex items-center gap-2">
      <KindIcon kind={kind} />
      {children}
    </span>
  );
}

function Tile({
  icon: Icon,
  label,
  hint,
  children,
}: {
  icon: Icon;
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <div
      tabIndex={hint ? 0 : undefined}
      data-tip={hint}
      className="min-w-0 rounded-6 border border-default bg-raised/40 p-3"
    >
      <dt className="flex items-center gap-1.5 text-caption text-secondary">
        <Icon size={16} />
        {label}
      </dt>
      <dd className="truncate pt-1 text-section">{children}</dd>
    </div>
  );
}

/** a dash when there is nothing to tell */
function Datum({
  label,
  hint,
  loading,
  children,
}: {
  label: string;
  hint?: string;
  loading?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      tabIndex={hint ? 0 : undefined}
      data-tip={hint}
      className="flex items-center justify-between gap-3 py-1.5"
    >
      <dt className="text-secondary">{label}</dt>
      <dd className="font-semibold">
        {loading ? <Skeleton className="h-4 w-14" /> : children || "–"}
      </dd>
    </div>
  );
}

function Section({
  title,
  aside,
  children,
}: {
  title: string;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-3">
      <header className="flex items-center justify-between">
        <h3 className="text-section">{title}</h3>
        {aside}
      </header>
      {children}
    </section>
  );
}

function useDetails(id: number, known: Map<number, PositionDetails>): [Loaded, () => void] {
  const [details, setDetails] = useState<Loaded>(known.get(id) ?? "loading");
  const [tries, setTries] = useState(0);

  useEffect(() => {
    const before = known.get(id);
    if (before) {
      setDetails(before);
      return;
    }
    const controller = new AbortController();
    const loading =
      import.meta.env.DEV && id < 0
        ? Promise.resolve(exampleDetails(id))
        : fetchDetails(id, controller.signal);
    loading.then(
      (details) => {
        known.set(id, details);
        setDetails(details);
      },
      () => {
        if (!controller.signal.aborted) setDetails("failed");
      },
    );
    return () => controller.abort();
  }, [id, known, tries]);

  const retry = () => {
    setDetails("loading");
    setTries((tries) => tries + 1);
  };
  return [details, retry];
}
