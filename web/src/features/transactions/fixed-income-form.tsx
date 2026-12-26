import { useState } from "react";
import { DialogError, DialogForm } from "@/components/dialog";
import type { Product } from "@/features/positions/api";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import { AgreementFields, draftAgreement, parseAgreement } from "./agreement";
import { createFixedIncome, type NewFixedIncome } from "./api";
import { DecimalField, PRICE_LIMIT, SaveFooter, TradeDateField, isPastDate } from "./fields";
import { useSave } from "./use-save";

/** registers a CDB or alike along with the first money put into it */
export function FixedIncomeForm({ product, onClose }: { product: Product; onClose: () => void }) {
  const { saving, error, save } = useSave(
    "Este lançamento não foi aceito. Confira os dados.",
    onClose,
  );
  const [draft, setDraft] = useState(() => draftAgreement());
  const [date, setDate] = useState(localToday);
  const [typedAmount, setAmount] = useState("");

  const agreement = parseAgreement(draft, date);
  const amount = parseDecimal(typedAmount, 2, PRICE_LIMIT);
  const fixedIncome: NewFixedIncome | null =
    agreement && isPastDate(date) && amount !== null && Number(amount) > 0
      ? { product, ...agreement, applied_on: date, amount }
      : null;

  return (
    <DialogForm onSubmit={() => fixedIncome && save(() => createFixedIncome(fixedIncome))}>
      <AgreementFields draft={draft} appliedOn={date} autoFocus onChange={setDraft} />
      <div className="grid grid-cols-2 gap-x-4">
        <TradeDateField label="Data da aplicação" value={date} onChange={setDate} />
        <DecimalField
          label="Valor aplicado"
          prefix="R$"
          placeholder="0,00"
          text={typedAmount}
          onChange={setAmount}
          invalid={amount === null}
        />
      </div>
      <DialogError>{error}</DialogError>
      <SaveFooter
        label="Valor aplicado"
        total={Number(amount)}
        disabled={!fixedIncome}
        busy={saving}
        onCancel={onClose}
      />
    </DialogForm>
  );
}
