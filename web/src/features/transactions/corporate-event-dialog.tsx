import { useState } from "react";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { Money } from "@/components/money";
import { parseDecimal } from "@/lib/decimal";
import { formatDate, formatDecimal, formatQuantity } from "@/lib/format";
import { completeCorporateEvent, type CorporateEvent } from "./api";
import { eventLabels, lacksCost } from "./corporate-event";
import { DecimalField, PRICE_LIMIT } from "./fields";
import { useSave } from "./use-save";

/** asks what no public source tells about a split or bonus */
export function CorporateEventDialog({
  event,
  onClose,
}: {
  event: CorporateEvent;
  onClose: () => void;
}) {
  const { saving, error, save } = useSave("Valores não aceitos. Confira os dados.", onClose);
  const [auctioned, setAuctioned] = useState(toText(event.auctioned));
  const [unitCost, setUnitCost] = useState(toText(event.unit_cost));
  const { asset, kind, ex_date, held, left, leftover } = event;

  const parsed = {
    auctioned: parseDecimal(auctioned || "0", 2, PRICE_LIMIT),
    unitCost: parseDecimal(unitCost || "0", 8, PRICE_LIMIT),
  };
  const isValid = parsed.auctioned !== null && parsed.unitCost !== null;

  return (
    <Dialog title={`${eventLabels[kind]} de ${asset.ticker}`} className="w-110" onClose={onClose}>
      <DialogForm
        onSubmit={() =>
          isValid &&
          save(() =>
            completeCorporateEvent(event.id, {
              auctioned: auctioned && parsed.auctioned,
              unit_cost: unitCost && parsed.unitCost,
            }),
          )
        }
      >
        <p className="text-secondary tabular-nums">
          {formatDate(ex_date)} ·{" "}
          <Money mask="••••">
            {`${formatQuantity(Number(held))} → ${formatQuantity(Number(left))} unidades`}
          </Money>
        </p>
        {Number(leftover) > 0 && (
          <DecimalField
            label={`Recebido pela sobra de ${formatQuantity(Number(leftover))}`}
            prefix="R$"
            placeholder="0,00"
            text={auctioned}
            onChange={setAuctioned}
            invalid={parsed.auctioned === null}
            help="Leilão de frações, no extrato da corretora"
          />
        )}
        {lacksCost(event) && (
          <DecimalField
            label="Valor declarado por unidade"
            prefix="R$"
            placeholder="0,00"
            text={unitCost}
            onChange={setUnitCost}
            invalid={parsed.unitCost === null}
            help="No aviso da empresa, entra no preço médio"
          />
        )}
        <DialogError>{error}</DialogError>
        <DialogActions confirm="Salvar" disabled={!isValid} busy={saving} onCancel={onClose} />
      </DialogForm>
    </Dialog>
  );
}

function toText(amount: string | null) {
  return amount === null ? "" : formatDecimal(Number(amount));
}
