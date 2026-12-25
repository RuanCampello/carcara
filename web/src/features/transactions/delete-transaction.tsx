import { useState } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { Money } from "@/components/money";
import { hasUnits } from "@/features/positions/api";
import { formatDate, formatReais } from "@/lib/format";
import { deleteTrade, type Trade } from "./api";
import { sideLabels, tradeTotal } from "./trade";

export function DeleteTransaction({ trade, onClose }: { trade: Trade; onClose: () => void }) {
  const { revalidate } = useRevalidator();
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { asset, side, traded_on, quantity, price, fees } = trade;

  const remove = async () => {
    if (deleting) return;
    setDeleting(true);
    setError(null);
    try {
      // a trade already gone is as good as deleted
      if ((await deleteTrade(trade.id)) !== 422) {
        await revalidate();
        onClose();
        return;
      }
      setError(
        hasUnits(asset)
          ? "Não dá para apagar: você vendeu essas unidades depois."
          : "Não dá para apagar: você resgatou esse valor depois.",
      );
    } catch {
      setError("Não foi possível apagar. Tente de novo.");
    }
    setDeleting(false);
  };

  return (
    <Dialog title="Apagar lançamento?" className="w-110" onClose={onClose}>
      <DialogForm onSubmit={remove}>
        <div className="flex flex-col gap-1">
          <p className="text-section">
            {sideLabels(hasUnits(asset))[side]} de {asset.ticker ?? asset.name}
          </p>
          <p className="text-secondary tabular-nums">
            {formatDate(traded_on)} ·{" "}
            <Money>{formatReais(tradeTotal(side, quantity, price, fees))}</Money>
          </p>
          <p className="text-secondary">
            Saldo, preço médio e gráficos são recalculados. Não dá para desfazer.
          </p>
        </div>

        <DialogError>{error}</DialogError>

        <DialogActions confirm="Apagar" disabled={false} busy={deleting} onCancel={onClose} />
      </DialogForm>
    </Dialog>
  );
}
