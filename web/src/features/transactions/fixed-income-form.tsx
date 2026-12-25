import { useState } from "react";
import { DateField } from "@/components/date-field";
import { DialogError, DialogForm } from "@/components/dialog";
import { Choices, Field, fieldBox } from "@/components/fields";
import { Select } from "@/components/select";
import type { Product } from "@/features/positions/api";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import { createFixedIncome, type NewFixedIncome } from "./api";
import { DecimalField, PRICE_LIMIT, SaveFooter, TradeDateField, isPastDate } from "./fields";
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
        <TradeDateField label="Data da aplicação" value={date} onChange={setDate} />
        <DateField
          label="Vencimento"
          value={maturity}
          first={date || localToday()}
          last={`${Number(localToday().slice(0, 4)) + 40}-12-31`}
          onChange={setMaturity}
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
        <div className="flex flex-col gap-1 text-caption text-secondary">
          Liquidez
          <Select
            label="Liquidez"
            options={[
              { value: "maturity", label: "No vencimento" },
              { value: "daily", label: "Diária" },
            ]}
            value={daily ? "daily" : "maturity"}
            onChange={(liquidity) => setDaily(liquidity === "daily")}
            className={`${fieldBox} hover:bg-raised`}
          />
        </div>
      </div>
      <DialogError>{error}</DialogError>
      <SaveFooter
        label="Valor aplicado"
        total={Number(parsed.amount)}
        disabled={!fixedIncome}
        busy={saving}
        onCancel={onClose}
      />
    </DialogForm>
  );
}
