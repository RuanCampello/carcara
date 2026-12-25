import { useState } from "react";
import { DialogError, DialogForm } from "@/components/dialog";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import { formatDecimal, formatShortDate } from "@/lib/format";
import { createTrade, updateTrade, type FoundAsset, type NewTrade, type Trade } from "./api";
import {
  DecimalField,
  PRICE_LIMIT,
  QUANTITY_LIMIT,
  SaveFooter,
  TradeDateField,
  isPastDate,
  quantityDecimals,
} from "./fields";
import { tradeTotal } from "./trade";
import { useSave } from "./use-save";

/** a trade of something counted in units, such as a stock */
export function UnitsForm({
  asset,
  lastClose,
  side,
  editing,
  onClose,
}: {
  asset: Pick<FoundAsset, "id" | "class">;
  lastClose: FoundAsset["last_close"];
  side: NewTrade["side"];
  editing?: Trade;
  onClose: () => void;
}) {
  const { saving, error, save } = useSave(refusal(side, editing), onClose);
  const [date, setDate] = useState(editing?.traded_on ?? localToday);
  // not through a number, which would round the longest quantities
  const [quantity, setQuantity] = useState(editing?.quantity.replace(".", ",") ?? "");
  const [price, setPrice] = useState(formatAmount(editing?.price ?? lastClose?.price));
  const [fees, setFees] = useState(Number(editing?.fees) > 0 ? formatAmount(editing?.fees) : "");

  const parsed = {
    quantity: parseDecimal(quantity, quantityDecimals(asset.class), QUANTITY_LIMIT),
    price: parseDecimal(price, 8, PRICE_LIMIT),
    fees: parseDecimal(fees || "0", 2, PRICE_LIMIT),
  };
  const trade: NewTrade | null =
    isPastDate(date) &&
    parsed.quantity !== null &&
    Number(parsed.quantity) > 0 &&
    parsed.price !== null &&
    parsed.fees !== null
      ? {
          asset_id: asset.id,
          side,
          traded_on: date,
          quantity: parsed.quantity,
          price: parsed.price,
          fees: parsed.fees,
        }
      : null;

  return (
    <DialogForm
      onSubmit={() =>
        trade && save(() => (editing ? updateTrade(editing.id, trade) : createTrade(trade)))
      }
    >
      <div className="grid grid-cols-2 gap-x-4 gap-y-5">
        <TradeDateField label="Data" value={date} onChange={setDate} />
        <DecimalField
          label="Quantidade"
          placeholder="0"
          text={quantity}
          onChange={setQuantity}
          invalid={parsed.quantity === null}
        />
        <DecimalField
          label="Preço por unidade"
          prefix="R$"
          placeholder="0,00"
          text={price}
          onChange={setPrice}
          invalid={parsed.price === null}
          help={
            lastClose &&
            Number(parsed.price) === Number(lastClose.price) &&
            `Fechamento de ${formatShortDate(lastClose.on)}`
          }
        />
        <DecimalField
          label="Custos"
          prefix="R$"
          placeholder="0,00"
          text={fees}
          onChange={setFees}
          invalid={parsed.fees === null}
        />
      </div>
      <DialogError>{error}</DialogError>
      <SaveFooter
        label="Total"
        total={tradeTotal(side, parsed.quantity, parsed.price, parsed.fees)}
        disabled={!trade}
        busy={saving}
        onCancel={onClose}
      />
    </DialogForm>
  );
}

function refusal(side: NewTrade["side"], editing?: Trade) {
  if (side === "sell") return "Você não tem essa quantidade para vender nessa data.";
  return editing
    ? "Não dá para salvar: você vendeu essas unidades depois."
    : "Este lançamento não foi aceito. Confira os dados.";
}

function formatAmount(amount?: string) {
  return amount ? formatDecimal(Number(amount)) : "";
}
