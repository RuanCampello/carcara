import { DateField } from "@/components/date-field";
import { Choices, Field, fieldBox } from "@/components/fields";
import { Select } from "@/components/select";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import type { Agreement } from "./api";
import { DecimalField } from "./fields";

const yields: Record<Agreement["yield"], string> = {
  cdi_percent: "% do CDI",
  cdi_plus: "CDI +",
  ipca_plus: "IPCA +",
  fixed: "Prefixado",
};

const RATE_LIMIT = 1000;

/** an agreement while it is typed */
export type AgreementDraft = {
  yield: Agreement["yield"];
  issuer: string;
  rate: string;
  maturity: string;
  daily: boolean;
};

export function draftAgreement(issuer = ""): AgreementDraft {
  return { yield: "cdi_percent", issuer, rate: "", maturity: "", daily: false };
}

/** null while something is missing or wrong */
export function parseAgreement(draft: AgreementDraft, appliedOn: string): Agreement | null {
  const rate = parseDecimal(draft.rate, 4, RATE_LIMIT);
  if (draft.issuer.trim() === "" || !Number(rate) || rate === null || draft.maturity <= appliedOn) {
    return null;
  }
  return {
    issuer: draft.issuer,
    yield: draft.yield,
    rate,
    matures_on: draft.maturity,
    liquidity_days: draft.daily ? 0 : null,
  };
}

/** what was agreed with whoever issued a CDB or alike */
export function AgreementFields({
  legend = "Rendimento",
  draft,
  appliedOn,
  autoFocus,
  onChange,
}: {
  /** has to differ between the agreements of one window */
  legend?: string;
  draft: AgreementDraft;
  appliedOn: string;
  autoFocus?: boolean;
  onChange: (draft: AgreementDraft) => void;
}) {
  return (
    <>
      <Choices
        legend={legend}
        showLegend={legend === "Rendimento"}
        options={yields}
        value={draft.yield}
        onChange={(chosen) => onChange({ ...draft, yield: chosen })}
      />
      <div className="grid grid-cols-2 gap-x-4 gap-y-5">
        <Field
          label="Emissor"
          autoFocus={autoFocus}
          maxLength={60}
          placeholder="Banco ou empresa"
          value={draft.issuer}
          onChange={(event) => onChange({ ...draft, issuer: event.target.value })}
        />
        <DecimalField
          label="Taxa"
          placeholder="0"
          text={draft.rate}
          onChange={(rate) => onChange({ ...draft, rate })}
          invalid={parseDecimal(draft.rate, 4, RATE_LIMIT) === null}
          help={draft.yield === "cdi_percent" ? "% do CDI" : "% ao ano"}
        />
        <DateField
          label="Vencimento"
          value={draft.maturity}
          first={appliedOn || localToday()}
          last={`${Number(localToday().slice(0, 4)) + 40}-12-31`}
          onChange={(maturity) => onChange({ ...draft, maturity })}
          help={
            draft.maturity !== "" &&
            draft.maturity <= appliedOn &&
            "Precisa ser depois da aplicação"
          }
        />
        <div className="flex flex-col gap-1 text-caption text-secondary">
          Liquidez
          <Select
            label="Liquidez"
            options={[
              { value: "maturity", label: "No vencimento" },
              { value: "daily", label: "Diária" },
            ]}
            value={draft.daily ? "daily" : "maturity"}
            onChange={(liquidity) => onChange({ ...draft, daily: liquidity === "daily" })}
            className={`${fieldBox} hover:bg-raised`}
          />
        </div>
      </div>
    </>
  );
}
