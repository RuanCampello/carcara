import { CaretDownIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { DialogError, DialogForm } from "@/components/dialog";
import { Choices, Field, FieldBox } from "@/components/fields";
import type { Product } from "@/features/positions/api";
import { parseDecimal } from "@/lib/decimal";
import { createFixedIncome, type NewFixedIncome } from "./api";
import { DateField, DecimalField, PRICE_LIMIT, SaveFooter, isPastDate, localToday } from "./fields";
import { useSave } from "./use-save";

const yields: Record<NewFixedIncome["yield"], string> = {
  cdi_percent: "% do CDI",
  cdi_plus: "CDI +",
  ipca_plus: "IPCA +",
  fixed: "Prefixado",
};

const RATE_LIMIT = 1000;

/** registers a CDB or alike along with the first money put into it */
export function FixedIncomeForm({ product, onClose }: { product: Product; onClose: () => void }) {
  const { saving, error, save } = useSave(
    "Este lançamento não foi aceito. Confira os dados.",
    onClose,
  );
  const [yieldKind, setYieldKind] = useState<NewFixedIncome["yield"]>("cdi_percent");
  const [issuer, setIssuer] = useState("");
  const [rate, setRate] = useState("");
  const [date, setDate] = useState(localToday);
  const [maturity, setMaturity] = useState("");
  const [amount, setAmount] = useState("");
  const [daily, setDaily] = useState(false);

  const parsed = {
    rate: parseDecimal(rate, 4, RATE_LIMIT),
    amount: parseDecimal(amount, 2, PRICE_LIMIT),
  };
  const fixedIncome: NewFixedIncome | null =
    issuer.trim() !== "" &&
    parsed.rate !== null &&
    Number(parsed.rate) > 0 &&
    isPastDate(date) &&
    maturity > date &&
    parsed.amount !== null &&
    Number(parsed.amount) > 0
      ? {
          product,
          issuer,
          yield: yieldKind,
          rate: parsed.rate,
          matures_on: maturity,
          liquidity_days: daily ? 0 : null,
          applied_on: date,
          amount: parsed.amount,
        }
      : null;

  return (
    <DialogForm onSubmit={() => fixedIncome && save(() => createFixedIncome(fixedIncome))}>
      <Choices
        legend="Rendimento"
        showLegend
        options={yields}
        value={yieldKind}
        onChange={setYieldKind}
      />
      <div className="grid grid-cols-2 gap-x-4 gap-y-5">
        <Field
          label="Emissor"
          autoFocus
          maxLength={60}
          placeholder="Banco ou empresa"
          value={issuer}
          onChange={(event) => setIssuer(event.target.value)}
        />
        <DecimalField
          label="Taxa"
          placeholder="0"
          text={rate}
          onChange={setRate}
          invalid={parsed.rate === null}
          help={yieldKind === "cdi_percent" ? "% do CDI" : "% ao ano"}
        />
        <DateField label="Data da aplicação" value={date} onChange={setDate} />
        <Field
          label="Vencimento"
          type="date"
          required
          value={maturity}
          onChange={(event) => setMaturity(event.target.value)}
          help={maturity !== "" && maturity <= date && "Precisa ser depois da aplicação"}
        />
        <DecimalField
          label="Valor aplicado"
          prefix="R$"
          placeholder="0,00"
          text={amount}
          onChange={setAmount}
          invalid={parsed.amount === null}
        />
        <FieldBox label="Liquidez">
          <select
            value={daily ? "daily" : "maturity"}
            onChange={(event) => setDaily(event.target.value === "daily")}
            className="h-full min-w-0 flex-1 cursor-pointer appearance-none outline-none *:bg-card"
          >
            <option value="maturity">No vencimento</option>
            <option value="daily">Diária</option>
          </select>
          <CaretDownIcon size={16} className="pointer-events-none" />
        </FieldBox>
      </div>
      <DialogError>{error}</DialogError>
      <SaveFooter
        label="Valor aplicado"
        total={Number(parsed.amount)}
        disabled={!fixedIncome || saving}
        onCancel={onClose}
      />
    </DialogForm>
  );
}
