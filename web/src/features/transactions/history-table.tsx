import { PencilSimpleIcon, TrashIcon, type Icon } from "@phosphor-icons/react";
import { useState } from "react";
import { Money } from "@/components/money";
import { hasUnits } from "@/features/positions/api";
import { formatDate, formatQuantity, formatReais } from "@/lib/format";
import { appearsAfter, useSlidingRows } from "@/lib/sliding-rows";
import type { Trade } from "./api";
import { DeleteTransaction } from "./delete-transaction";
import { TransactionDialog } from "./new-transaction";
import { sideLabels, tradeTotal } from "./trade";

export function HistoryTable({ trades }: { trades: Trade[] }) {
  const table = useSlidingRows();
  const [editing, setEditing] = useState<Trade | null>(null);
  const [deleting, setDeleting] = useState<Trade | null>(null);

  return (
    <section className="flex min-h-0 flex-col overflow-hidden rounded-10 border border-default bg-card">
      <h2 id="history" className="px-5 pt-5 pb-3 text-section">
        Histórico
      </h2>
      <div className="min-h-0 overflow-auto scheme-dark">
        <table
          ref={table}
          aria-labelledby="history"
          className="w-full min-w-200 table-fixed border-separate border-spacing-0 text-right whitespace-nowrap tabular-nums"
        >
          <colgroup>
            <col className="w-35" />
            <col className="w-28" />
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
            {trades.map((trade, order) => (
              <TradeRow
                key={trade.id}
                trade={trade}
                order={order}
                onEdit={setEditing}
                onDelete={setDeleting}
              />
            ))}
          </tbody>
        </table>
      </div>
      {editing && <TransactionDialog editing={editing} onClose={() => setEditing(null)} />}
      {deleting && <DeleteTransaction trade={deleting} onClose={() => setDeleting(null)} />}
    </section>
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
    <tr
      style={appearsAfter(order)}
      className="h-12 not-last:*:border-b *:border-default transition-colors hover:bg-raised/60 motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]"
    >
      <td className="pl-5 text-left text-secondary">{date}</td>
      <td className="text-left text-secondary">{type}</td>
      <th title={asset.name} className="truncate text-left font-semibold">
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
      className="flex size-10 cursor-pointer items-center justify-center rounded-6 text-secondary hover:bg-raised hover:text-primary"
    >
      <Icon size={20} />
    </button>
  );
}
