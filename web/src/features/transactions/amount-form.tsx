import { useState } from "react";
import { DialogError, DialogForm } from "@/components/dialog";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import { formatDecimal, formatReais } from "@/lib/format";
import { createTrade, updateTrade, type NewTrade, type Trade } from "./api";
import { DecimalField, PRICE_LIMIT, SaveFooter, TradeDateField, isPastDate } from "./fields";
import { tradeTotal } from "./trade";
import { useSave } from "./use-save";

/**
 * money put into or taken out of an asset without units, such as a CDB
 * the quantity stored is what was put in, and the price what each real of it is worth by then
 */
export function AmountForm({
  assetId,
  invested,
  side,
  editing,
  onClose,
}: {
  assetId: number;
  /** what can still be redeemed, unless it is not known yet */
  invested?: string;
  side: NewTrade["side"];
  editing?: Trade;
  onClose: () => void;
}) {
  const { saving, error, save } = useSave(
    "Não dá para salvar: os resgates passariam das aplicações.",
    onClose,
  );
  const [date, setDate] = useState(editing?.traded_on ?? localToday);
  const [amount, setAmount] = useState(
    editing
      ? formatCents(tradeTotal(editing.side, editing.quantity, editing.price, editing.fees))
      : "",
  );
  const [typedPrincipal, setPrincipal] = useState<string | null>(null);

  const redeeming = side === "sell";
  const redeemable = editing?.side === "sell" ? editing.quantity : invested;
  const principal = typedPrincipal ?? (redeemable ? formatDecimal(Number(redeemable)) : "");
  const parsed = {
    amount: parseDecimal(amount, 2, PRICE_LIMIT),
    principal: parseDecimal(redeeming ? principal : amount, 2, PRICE_LIMIT),
  };
  const trade: NewTrade | null =
    isPastDate(date) &&
    Number(parsed.amount) > 0 &&
    parsed.principal !== null &&
    Number(parsed.principal) > 0
      ? {
          asset_id: assetId,
          side,
          traded_on: date,
          quantity: parsed.principal,
          price: (Number(parsed.amount) / Number(parsed.principal)).toFixed(8),
          fees: "0",
        }
      : null;

  return (
    <DialogForm
      onSubmit={() =>
        trade && save(() => (editing ? updateTrade(editing.id, trade) : createTrade(trade)))
      }
    >
      <div className="grid grid-cols-2 gap-x-4 gap-y-5">
        <TradeDateField
          label={redeeming ? "Data do resgate" : "Data da aplicação"}
          value={date}
          onChange={setDate}
        />
        <DecimalField
          label={redeeming ? "Valor resgatado" : "Valor aplicado"}
          prefix="R$"
          placeholder="0,00"
          text={amount}
          onChange={setAmount}
          invalid={parsed.amount === null}
          help={redeeming && "Com o rendimento"}
        />
        {redeeming && (
          <DecimalField
            label="Quanto disso você aplicou"
            prefix="R$"
            placeholder="0,00"
            text={principal}
            onChange={setPrincipal}
            invalid={parsed.principal === null}
            help={!editing && invested && `Você tem ${formatReais(Number(invested))} aplicados`}
          />
        )}
      </div>
      <DialogError>{error}</DialogError>
      <SaveFooter
        label={redeeming ? "Valor resgatado" : "Valor aplicado"}
        total={Number(parsed.amount)}
        disabled={!trade}
        busy={saving}
        onCancel={onClose}
      />
    </DialogForm>
  );
}

function formatCents(amount: number) {
  return formatDecimal(Number(amount.toFixed(2)));
}
