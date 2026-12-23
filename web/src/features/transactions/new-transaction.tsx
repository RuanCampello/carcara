import { PlusIcon, XIcon } from "@phosphor-icons/react";
import { useId, useState, type FormEvent, type InputHTMLAttributes, type ReactNode } from "react";
import { useRevalidator } from "react-router";
import { createTrade, type FoundAsset, type NewTrade } from "@/features/transactions/api";
import { AssetSearch } from "@/features/transactions/asset-search";
import { parseDecimal } from "@/lib/decimal";
import { formatDecimal, formatReais, formatShortDate } from "@/lib/format";

/** the same limits as the API */
const QUANTITY_LIMIT = 10_000_000_000;
const PRICE_LIMIT = 100_000_000;

export function NewTransaction() {
  const [open, setOpen] = useState(false);

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="flex h-11 cursor-pointer items-center gap-2 rounded-6 bg-accent px-4 font-bold text-on-accent"
      >
        <PlusIcon size={16} weight="bold" />
        Lançamento
      </button>
      {open && <TransactionDialog onClose={() => setOpen(false)} />}
    </>
  );
}

function TransactionDialog({ onClose }: { onClose: () => void }) {
  const { revalidate } = useRevalidator();
  const title = useId();
  const today = localToday();
  const [asset, setAsset] = useState<FoundAsset | null>(null);
  const [side, setSide] = useState<NewTrade["side"]>("buy");
  const [date, setDate] = useState(today);
  const [quantity, setQuantity] = useState("");
  const [price, setPrice] = useState("");
  const [fees, setFees] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const parsed = {
    quantity: parseDecimal(quantity, 8, QUANTITY_LIMIT),
    price: parseDecimal(price, 8, PRICE_LIMIT),
    fees: parseDecimal(fees || "0", 2, PRICE_LIMIT),
  };
  const trade =
    asset &&
    date !== "" &&
    date <= today &&
    Number(parsed.quantity) > 0 &&
    parsed.quantity !== null &&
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
  const signedFees = side === "buy" ? Number(parsed.fees) : -Number(parsed.fees);
  const total = Number(parsed.quantity) * Number(parsed.price) + signedFees;
  const lastClose = asset?.last_close;

  const select = (asset: FoundAsset | null) => {
    setAsset(asset);
    setPrice(asset?.last_close ? formatDecimal(Number(asset.last_close.price)) : "");
  };

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (!trade || saving) return;
    setSaving(true);
    setError(null);
    try {
      if (await createTrade(trade)) {
        await revalidate();
        onClose();
        return;
      }
      setError(
        side === "sell"
          ? "Você não tem essa quantidade para vender nessa data."
          : "Este lançamento não foi aceito. Confira os dados.",
      );
    } catch {
      setError("Não foi possível salvar. Tente de novo.");
    }
    setSaving(false);
  };

  return (
    <dialog
      ref={(dialog) => {
        if (dialog && !dialog.open) dialog.showModal();
      }}
      aria-labelledby={title}
      onClose={onClose}
      className="m-auto w-140 overflow-visible rounded-10 border border-strong bg-card text-primary backdrop:bg-black/60 motion-safe:animate-unfold"
    >
      <form onSubmit={save} className="flex flex-col gap-5 p-6">
        <header className="flex items-center justify-between">
          <h2 id={title} className="text-number">
            Novo lançamento
          </h2>
          <button
            type="button"
            aria-label="Fechar"
            onClick={onClose}
            className="flex size-11 cursor-pointer items-center justify-center rounded-6 border border-strong"
          >
            <XIcon size={16} />
          </button>
        </header>

        <fieldset className="flex gap-1">
          <legend className="sr-only">Operação</legend>
          <SideOption label="Compra" checked={side === "buy"} onChange={() => setSide("buy")} />
          <SideOption label="Venda" checked={side === "sell"} onChange={() => setSide("sell")} />
        </fieldset>

        <div className="flex flex-col gap-1">
          <label htmlFor="asset" className="text-caption text-secondary">
            Ativo
          </label>
          <AssetSearch asset={asset} onSelect={select} />
        </div>

        <div className="grid grid-cols-2 gap-x-4 gap-y-5">
          <Field
            label="Data"
            type="date"
            required
            max={today}
            value={date}
            onChange={(event) => setDate(event.target.value)}
            help={date > today && "A data não pode ser no futuro"}
          />
          <Field
            label="Quantidade"
            inputMode="decimal"
            placeholder="0"
            value={quantity}
            onChange={(event) => setQuantity(event.target.value)}
            help={quantity !== "" && parsed.quantity === null && "Número inválido"}
          />
          <Field
            label="Preço por unidade"
            prefix="R$"
            inputMode="decimal"
            placeholder="0,00"
            value={price}
            onChange={(event) => setPrice(event.target.value)}
            help={
              price !== "" && parsed.price === null
                ? "Número inválido"
                : lastClose &&
                  Number(parsed.price) === Number(lastClose.price) &&
                  `Fechamento de ${formatShortDate(lastClose.on)}`
            }
          />
          <Field
            label="Custos"
            prefix="R$"
            inputMode="decimal"
            placeholder="0,00"
            value={fees}
            onChange={(event) => setFees(event.target.value)}
            help={parsed.fees === null && "Número inválido"}
          />
        </div>

        {error && (
          <p role="alert" className="rounded-6 border border-strong bg-raised px-3.5 py-2.5">
            {error}
          </p>
        )}

        <footer className="flex items-center justify-between border-t border-default pt-4">
          <div className="min-w-0">
            <p className="text-caption text-secondary">Total</p>
            <p className="truncate text-number tabular-nums">{formatReais(total)}</p>
          </div>
          <div className="flex shrink-0 gap-2">
            <button
              type="button"
              onClick={onClose}
              className="h-11 cursor-pointer rounded-6 border border-strong px-4 font-bold"
            >
              Cancelar
            </button>
            <button
              type="submit"
              disabled={!trade || saving}
              className="h-11 cursor-pointer rounded-6 bg-accent px-4 font-bold text-on-accent disabled:cursor-default disabled:opacity-40"
            >
              Salvar
            </button>
          </div>
        </footer>
      </form>
    </dialog>
  );
}

function SideOption({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: () => void;
}) {
  return (
    <label className="flex h-9 cursor-pointer items-center rounded-6 px-3 text-secondary has-checked:bg-inverse has-checked:text-on-accent has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent">
      <input type="radio" name="side" checked={checked} onChange={onChange} className="sr-only" />
      {label}
    </label>
  );
}

function Field({
  label,
  prefix,
  help,
  ...input
}: InputHTMLAttributes<HTMLInputElement> & { label: string; help?: ReactNode }) {
  return (
    <label className="flex flex-col gap-1 text-caption text-secondary">
      {label}
      <span className="flex h-12 items-center gap-1 rounded-6 border border-strong bg-app px-3.5 text-body text-primary focus-within:border-accent">
        {prefix && <span className="text-secondary">{prefix}</span>}
        <input
          {...input}
          autoComplete="off"
          className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
        />
      </span>
      {help}
    </label>
  );
}

function localToday() {
  const now = new Date();
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
