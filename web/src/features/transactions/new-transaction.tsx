import { PlusIcon } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { Dialog } from "@/components/dialog";
import { Choices } from "@/components/fields";
import { hasUnits } from "@/features/positions/api";
import { AmountForm } from "./amount-form";
import { fetchFixedIncome, type FixedIncome, type FoundAsset, type NewTrade, type Trade } from "./api";
import { AssetSearch, ChosenAsset, type Choice } from "./asset-search";
import { SaveFooter } from "./fields";
import { FixedIncomeForm } from "./fixed-income-form";
import { KindIcon } from "./kind-icon";
import { sideLabels } from "./trade";
import { isProduct, type AssetType } from "./types";
import { UnitsForm } from "./units-form";

export function NewTransaction() {
  const [open, setOpen] = useState(false);

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="flex h-9 shrink-0 cursor-pointer items-center gap-2 rounded-6 bg-accent px-3.5 font-semibold text-on-accent max-sm:px-2.5"
      >
        <PlusIcon size={16} weight="bold" />
        <span className="max-sm:sr-only">Lançamento</span>
      </button>
      {open && <TransactionDialog onClose={() => setOpen(false)} />}
    </>
  );
}

/** adds a trade, maybe of an `asset` already chosen, or changes `editing`, whose asset stays as it is */
export function TransactionDialog({
  asset: chosen,
  editing,
  onClose,
}: {
  asset?: Omit<FoundAsset, "matches" | "former">;
  editing?: Trade;
  onClose: () => void;
}) {
  const [side, setSide] = useState<NewTrade["side"]>(editing?.side ?? "buy");
  const [type, setType] = useState<AssetType | null>(null);
  const [choice, setChoice] = useState<Choice | null>(
    editing
      ? { asset: { ...editing.asset, last_close: null } }
      : chosen
        ? { asset: chosen }
        : null,
  );
  // null when it could not be loaded
  const [registered, setRegistered] = useState<FixedIncome[] | null>();

  useEffect(() => {
    const controller = new AbortController();
    fetchFixedIncome(controller.signal).then(setRegistered, () => {
      if (!controller.signal.aborted) setRegistered(null);
    });
    return () => controller.abort();
  }, []);

  const asset = choice && "asset" in choice ? choice.asset : null;
  const inUnits = asset ? hasUnits(asset) : !isProduct(type);

  const changeSide = (side: NewTrade["side"]) => {
    setSide(side);
    // there is nothing to redeem from what is not registered yet
    if (side === "sell" && !asset) setChoice(null);
  };

  return (
    <Dialog
      title={editing ? "Editar lançamento" : "Novo lançamento"}
      className="w-140"
      onClose={onClose}
    >
      <Choices
        legend="Operação"
        options={sideLabels(inUnits)}
        icons={{ buy: <KindIcon kind="buy" />, sell: <KindIcon kind="sell" /> }}
        value={side}
        onChange={changeSide}
      />

      <div className="flex flex-col gap-1">
        <label htmlFor="asset" className="text-caption text-secondary">
          Ativo
        </label>
        {choice ? (
          <ChosenAsset choice={choice} onClear={editing ? undefined : () => setChoice(null)} />
        ) : (
          <AssetSearch
            type={type}
            onTypeChange={setType}
            side={side}
            registered={registered}
            onChoose={setChoice}
          />
        )}
      </div>

      {!choice && <SaveFooter label="Total" total={0} disabled onCancel={onClose} />}
      {choice && "product" in choice && (
        <FixedIncomeForm product={choice.product} onClose={onClose} />
      )}
      {asset && inUnits && (
        <UnitsForm
          asset={asset}
          lastClose={asset.last_close}
          side={side}
          editing={editing}
          onClose={onClose}
        />
      )}
      {asset && !inUnits && (
        <AmountForm
          assetId={asset.id}
          invested={registered?.find((held) => held.asset.id === asset.id)?.invested}
          side={side}
          editing={editing}
          onClose={onClose}
        />
      )}
    </Dialog>
  );
}
