import { PlusIcon } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { Dialog } from "@/components/dialog";
import { Choices } from "@/components/fields";
import { fetchHoldings, hasUnits, type Holding } from "@/features/positions/api";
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
  emptied = false,
  onClose,
}: {
  asset?: Omit<FoundAsset, "matches" | "former">;
  editing?: Trade;
  /** nothing was left after `editing` */
  emptied?: boolean;
  onClose: () => void;
}) {
  const [side, setSide] = useState<NewTrade["side"]>(editing?.side ?? "buy");
  const [type, setType] = useState<AssetType | null>(null);
  const [chosenAsset, setChoice] = useState<Choice | null>(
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

  const [holdings, setHoldings] = useState<Holding[] | null>();
  const picksSale = side === "sell" && !editing;

  useEffect(() => {
    if (!picksSale) return;
    const controller = new AbortController();
    fetchHoldings(controller.signal).then(setHoldings, () => {
      if (!controller.signal.aborted) setHoldings(null);
    });
    return () => controller.abort();
  }, [picksSale]);

  // comes back with "Compra", which does not need it to be held
  const unsellable =
    picksSale &&
    holdings &&
    chosenAsset &&
    "asset" in chosenAsset &&
    !holdings.some(({ asset }) => asset.id === chosenAsset.asset.id);
  const choice = unsellable ? null : chosenAsset;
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
            holdings={holdings}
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
          asset={asset}
          side={side}
          editing={editing}
          emptied={emptied}
          onClose={onClose}
        />
      )}
    </Dialog>
  );
}
