import { useEffect, useState } from "react";
import { DialogError, DialogForm } from "@/components/dialog";
import { Switch } from "@/components/switch";
import type { Asset } from "@/features/positions/api";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import { formatDecimal, formatReais } from "@/lib/format";
import {
  createRedemption,
  createTrade,
  fetchRedeemable,
  updateRedemption,
  updateTrade,
  type NewTrade,
  type Trade,
} from "./api";
import { DecimalField, PRICE_LIMIT, SaveFooter, TradeDateField, isPastDate } from "./fields";
import { tradeTotal } from "./trade";
import { useSave } from "./use-save";

/** money put into or taken out of an asset without units, such as a CDB */
export function AmountForm({
  asset,
  side,
  editing,
  emptied,
  onClose,
}: {
  asset: Asset;
  side: NewTrade["side"];
  editing?: Trade;
  /** nothing was left after `editing` */
  emptied: boolean;
  onClose: () => void;
}) {
  const redeeming = side === "sell";
  const [everything, setEverything] = useState(editing?.side === "sell" && emptied);
  const takesAll = redeeming && everything;
  const { saving, error, save } = useSave(
    takesAll
      ? "Não dá para salvar: já existe um resgate depois dessa data."
      : redeeming
        ? "Não dá para salvar: é mais do que você tinha nessa data. Se retirou tudo, marque Retirada total."
        : "Não dá para salvar: os resgates passariam das aplicações.",
    onClose,
  );
  const [date, setDate] = useState(editing?.traded_on ?? localToday);
  const [amount, setAmount] = useState(
    editing
      ? formatCents(tradeTotal(editing.side, editing.quantity, editing.price, editing.fees))
      : "",
  );

  // null when it could not be told
  const [redeemable, setRedeemable] = useState<{ on: string; amount: number | null }>();

  const replaced = editing?.id;
  useEffect(() => {
    if (!redeeming || !isPastDate(date)) return;
    const controller = new AbortController();
    fetchRedeemable(asset.id, date, replaced, controller.signal).then(
      (amount) => setRedeemable({ on: date, amount }),
      () => {
        if (!controller.signal.aborted) setRedeemable({ on: date, amount: null });
      },
    );
    return () => controller.abort();
  }, [redeeming, asset.id, date, replaced]);

  const known = redeemable?.on === date ? redeemable.amount : undefined;
  // what the bank paid may be some cents away from what is worked out here
  const untouched = takesAll && emptied && date === editing?.traded_on;
  const shown = takesAll && !untouched ? (known ? formatCents(known) : "") : amount;
  const parsed = parseDecimal(shown, 2, PRICE_LIMIT);
  const ready = isPastDate(date) && Number(parsed) > 0;
  const exempt = asset.product !== "cdb" && asset.product !== "debenture";

  const send = (amount: string) => {
    if (redeeming) {
      const redemption = { asset_id: asset.id, redeemed_on: date, amount: everything ? null : amount };
      return editing ? updateRedemption(editing.id, redemption) : createRedemption(redemption);
    }
    const trade: NewTrade = {
      asset_id: asset.id,
      side,
      traded_on: date,
      quantity: amount,
      price: "1",
      fees: "0",
    };
    return editing ? updateTrade(editing.id, trade) : createTrade(trade);
  };

  return (
    <DialogForm onSubmit={() => {
        if (untouched) onClose();
        else if (ready && parsed) save(() => send(parsed));
      }}>
      <div className="grid grid-cols-2 gap-x-4 gap-y-5">
        <TradeDateField
          label={redeeming ? "Data do resgate" : "Data da aplicação"}
          value={date}
          onChange={setDate}
        />
        <DecimalField
          label={
            redeeming
              ? exempt
                ? "Valor resgatado"
                : "Valor resgatado, antes dos impostos"
              : "Valor aplicado"
          }
          prefix="R$"
          placeholder="0,00"
          text={shown}
          disabled={takesAll}
          onChange={setAmount}
          invalid={parsed === null}
          help={
            redeeming &&
            (known === null
              ? "Não foi possível ver quanto você tinha"
              : known !== undefined &&
                `Você ${date === localToday() ? "tem" : "tinha"} ${formatReais(known)}`)
          }
        />
      </div>
      {redeeming && (
        <Switch label="Retirada total" checked={everything} onChange={setEverything} />
      )}
      <DialogError>{error}</DialogError>
      <SaveFooter
        label={redeeming ? "Valor resgatado" : "Valor aplicado"}
        total={Number(parsed)}
        disabled={!ready}
        busy={saving}
        onCancel={onClose}
      />
    </DialogForm>
  );
}

function formatCents(amount: number) {
  return formatDecimal(Number(amount.toFixed(2)));
}
