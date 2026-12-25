import { PencilSimpleIcon, TrashIcon, type Icon } from "@phosphor-icons/react";
import { useState } from "react";
import { Money } from "@/components/money";
import { hasUnits } from "@/features/positions/api";
import { formatDate, formatQuantity, formatReais } from "@/lib/format";
import { appearsAfter, useSlidingRows } from "@/lib/sliding-rows";
import type { CorporateEvent, Maturity, Trade } from "./api";
import { completion, eventLabels } from "./corporate-event";
import { CorporateEventDialog } from "./corporate-event-dialog";
import { DeleteTransaction } from "./delete-transaction";
import { KindIcon, type Kind } from "./kind-icon";
import { TransactionDialog } from "./new-transaction";
import { sideLabels, tradeTotal } from "./trade";

export function HistoryTable({
  trades,
  events,
  maturities,
}: {
  trades: Trade[];
  events: CorporateEvent[];
  maturities: Maturity[];
}) {
  const table = useSlidingRows();
  const [editing, setEditing] = useState<Trade | null>(null);
  const [deleting, setDeleting] = useState<Trade | null>(null);
  const [completing, setCompleting] = useState<CorporateEvent | null>(null);

  return (
    <section className="flex min-h-0 flex-col overflow-hidden rounded-10 border border-default bg-card">
      <h2 id="history" className="px-5 pt-5 pb-3 text-section">
        Histórico
      </h2>
      <div className="min-h-0 overflow-auto scheme-dark">
        <table
          ref={table}
          aria-labelledby="history"
          className="w-full min-w-250 table-fixed border-separate border-spacing-0 text-right whitespace-nowrap tabular-nums"
        >
          <colgroup>
            <col className="w-35" />
            <col className="w-44" />
            <col />
            <col className="w-30" />
            <col className="w-36" />
            <col className="w-40" />
            <col className="w-30" />
          </colgroup>
          <thead className="sticky top-0 z-10 bg-card text-caption text-secondary">
            <tr className="h-9 *:border-b *:border-default">
              <th className="pl-5 text-left font-normal">Data</th>
              <th className="text-left font-normal">Tipo</th>
              <th className="text-left font-normal">Ativo</th>
              <th className="font-normal">Quantidade</th>
              <th className="font-normal">Preço</th>
              <th className="font-normal">Total</th>
              <th>
                <span className="sr-only">Ações</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {byDate([...maturities, ...trades, ...events]).map((entry, order) =>
              "on" in entry ? (
                <MaturityRow key={`maturity ${entry.asset.id}`} maturity={entry} order={order} />
              ) : "side" in entry ? (
                <TradeRow
                  key={`trade ${entry.id}`}
                  trade={entry}
                  order={order}
                  onEdit={setEditing}
                  onDelete={setDeleting}
                />
              ) : (
                <CorporateEventRow
                  key={`event ${entry.id}`}
                  event={entry}
                  order={order}
                  onComplete={setCompleting}
                />
              ),
            )}
          </tbody>
        </table>
      </div>
      {editing && <TransactionDialog editing={editing} onClose={() => setEditing(null)} />}
      {completing && (
        <CorporateEventDialog event={completing} onClose={() => setCompleting(null)} />
      )}
      {deleting && <DeleteTransaction trade={deleting} onClose={() => setDeleting(null)} />}
    </section>
  );
}

type Entry = Maturity | Trade | CorporateEvent;

/** latest first, keeping the order of what happened on the same day */
function byDate(entries: Entry[]) {
  const dateOf = (entry: Entry) =>
    "on" in entry ? entry.on : "side" in entry ? entry.traded_on : entry.ex_date;
  return entries.sort((a, b) => dateOf(b).localeCompare(dateOf(a)));
}

const rowClassName =
  "h-9 not-last:*:border-b *:border-default transition-colors hover:bg-raised/60 motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]";

function KindCell({ kind, children }: { kind: Kind; children: string }) {
  return (
    <td className="text-secondary">
      <span className="flex items-center gap-2">
        <KindIcon kind={kind} />
        {children}
      </span>
    </td>
  );
}

function MaturityRow({ maturity, order }: { maturity: Maturity; order: number }) {
  const { asset, on, quantity, amount } = maturity;

  return (
    <tr style={appearsAfter(order)} className={rowClassName}>
      <td className="pl-5 text-left text-secondary">{formatDate(on)}</td>
      <KindCell kind="maturity">Vencimento</KindCell>
      <th data-tip={asset.name} className="truncate text-left font-medium">
        {asset.name}
      </th>
      <td className="text-secondary">
        {hasUnits(asset) ? <Money mask="••••">{formatQuantity(Number(quantity))}</Money> : "–"}
      </td>
      <td className="text-secondary">
        {hasUnits(asset) && amount !== null ? formatReais(Number(amount) / Number(quantity)) : "–"}
      </td>
      <td>{amount === null ? "–" : <Money>{formatReais(Number(amount))}</Money>}</td>
      <td />
    </tr>
  );
}

function CorporateEventRow({
  event,
  order,
  onComplete,
}: {
  event: CorporateEvent;
  order: number;
  onComplete: (event: CorporateEvent) => void;
}) {
  const { asset, kind, ex_date, held, left, declared_cost, unit_cost } = event;
  const added = Number(left) - Number(held);
  const cost = kind === "bonus" ? (declared_cost ?? unit_cost) : null;
  const state = completion(event);
  const description = `${eventLabels[kind].toLowerCase()} de ${asset.ticker} em ${formatDate(ex_date)}`;

  return (
    <tr style={appearsAfter(order)} className={rowClassName}>
      <td className="pl-5 text-left text-secondary">{formatDate(ex_date)}</td>
      <KindCell kind={kind}>{eventLabels[kind]}</KindCell>
      <th data-tip={asset.name} className="truncate text-left font-medium">
        {asset.ticker}
      </th>
      <td className="text-secondary">
        <Money mask="••••">{`${added > 0 ? "+" : ""}${formatQuantity(added)}`}</Money>
      </td>
      <td className="text-secondary">{cost === null ? "–" : formatReais(Number(cost))}</td>
      <td>{cost === null ? "–" : <Money>{formatReais(added * Number(cost))}</Money>}</td>
      <td className="pr-5">
        <div className="flex justify-end">
          {state === "missing" && (
            <button
              type="button"
              aria-label={`Completar ${description}`}
              onClick={() => onComplete(event)}
              className="h-8 cursor-pointer text-accent hover:underline"
            >
              Completar
            </button>
          )}
          {state === "done" && (
            <RowAction
              label={`Editar ${description}`}
              icon={PencilSimpleIcon}
              onClick={() => onComplete(event)}
            />
          )}
        </div>
      </td>
    </tr>
  );
}

function TradeRow({
  trade,
  order,
  onEdit,
  onDelete,
}: {
  trade: Trade;
  order: number;
  onEdit: (trade: Trade) => void;
  onDelete: (trade: Trade) => void;
}) {
  const { asset, side, traded_on, quantity, price, fees } = trade;
  const type = sideLabels(hasUnits(asset))[side];
  const date = formatDate(traded_on);
  const name = asset.ticker ?? asset.name;
  const description = `${type.toLowerCase()} de ${name} em ${date}`;

  return (
    <tr style={appearsAfter(order)} className={rowClassName}>
      <td className="pl-5 text-left text-secondary">{date}</td>
      <KindCell kind={side}>{type}</KindCell>
      <th data-tip={asset.name} className="truncate text-left font-medium">
        {name}
      </th>
      <td className="text-secondary">
        {hasUnits(asset) ? (
          <Money mask="••••">{formatQuantity(Number(quantity))}</Money>
        ) : (
          "–"
        )}
      </td>
      <td className="text-secondary">{hasUnits(asset) ? formatReais(Number(price)) : "–"}</td>
      <td>
        <Money>{formatReais(tradeTotal(side, quantity, price, fees))}</Money>
      </td>
      <td className="pr-5">
        <div className="flex justify-end gap-1">
          <RowAction
            label={`Editar ${description}`}
            icon={PencilSimpleIcon}
            onClick={() => onEdit(trade)}
          />
          <RowAction
            label={`Apagar ${description}`}
            icon={TrashIcon}
            onClick={() => onDelete(trade)}
          />
        </div>
      </td>
    </tr>
  );
}

function RowAction({
  label,
  icon: Icon,
  onClick,
}: {
  label: string;
  icon: Icon;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className="flex size-8 cursor-pointer items-center justify-center rounded-6 text-secondary hover:bg-raised hover:text-primary"
    >
      <Icon size={17} />
    </button>
  );
}
