import { MagnifyingGlassIcon, PlusIcon } from "@phosphor-icons/react";
import { useEffect, useState, type KeyboardEvent } from "react";
import { useNavigate } from "react-router";
import { fieldBox } from "@/components/fields";
import { Popup, usePopup } from "@/components/popup";
import { searchAssets, type FoundAsset } from "@/features/transactions/api";
import { formatReais } from "@/lib/format";

/** in the header, opens the page of a stock */
export function HeaderSearch() {
  const navigate = useNavigate();
  const [open, setOpen] = useState(false);

  return (
    <div
      onFocus={() => setOpen(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false);
      }}
      className="relative min-w-0 flex-1 md:max-w-120"
    >
      <Search
        id="stock"
        open={open}
        listClassName="absolute inset-x-0 top-full z-30 mt-1.5 max-sm:fixed max-sm:inset-x-4 max-sm:top-12 rounded-10 border border-strong bg-raised p-1 shadow-xl shadow-black/40 motion-safe:animate-unfold"
        onPick={(ticker) => {
          setOpen(false);
          if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
          navigate(`/stocks/${ticker}`);
        }}
      />
    </div>
  );
}

/** a button that opens a search for one more stock */
export function AddStock({
  label = "Ação",
  onPick,
}: {
  label?: string;
  onPick: (ticker: string) => void;
}) {
  const { anchor, open, opens, close, popup } = usePopup<HTMLButtonElement>();

  return (
    <>
      <button
        {...opens}
        ref={anchor}
        className="flex h-7 cursor-pointer items-center gap-1.5 rounded-6 border border-strong px-2.5 text-caption font-medium transition-colors hover:bg-raised"
      >
        <PlusIcon size={10} weight="bold" />
        {label}
      </button>
      <Popup {...popup} width={300} className="p-2">
        <Search
          id={`${popup.id}-stock`}
          open={open}
          autoFocus
          listClassName="pt-1.5"
          onPick={(ticker) => {
            close();
            onPick(ticker);
          }}
        />
      </Popup>
    </>
  );
}

function Search({
  id,
  open,
  autoFocus,
  listClassName,
  onPick,
}: {
  id: string;
  open: boolean;
  autoFocus?: boolean;
  listClassName: string;
  onPick: (ticker: string) => void;
}) {
  const [typed, setTyped] = useState("");
  /** null when they could not be loaded */
  const [found, setFound] = useState<FoundAsset[] | null>([]);
  const [searched, setSearched] = useState("");
  const [active, setActive] = useState(0);
  const query = typed.trim();

  useEffect(() => {
    if (query === "") return;
    const controller = new AbortController();
    const show = (found: FoundAsset[] | null) => {
      if (controller.signal.aborted) return;
      setFound(found);
      setSearched(query);
      setActive(0);
    };
    const timer = setTimeout(() => {
      searchAssets(query, "stock", controller.signal).then(show, () => show(null));
    }, 120);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [query]);

  const pick = (asset: FoundAsset | undefined) => {
    if (!asset?.ticker) return;
    setTyped("");
    setSearched("");
    onPick(asset.ticker);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const count = found?.length ?? 0;
    if (event.key === "Enter" && searched === query) pick(found?.[active]);
    else if (event.key === "ArrowDown") setActive(Math.min(active + 1, count - 1));
    else if (event.key === "ArrowUp") setActive(Math.max(active - 1, 0));
    else return;
    event.preventDefault();
  };
  // the ones before stay in sight while the next ones load
  const shown = open && query !== "" && searched !== "";

  return (
    <>
      <label className={`${fieldBox} gap-2.5`}>
        <MagnifyingGlassIcon size={18} className="shrink-0 text-secondary" />
        <input
          role="combobox"
          aria-label="Buscar ação"
          aria-expanded={shown}
          aria-controls={`${id}-results`}
          aria-activedescendant={shown && found?.[active] ? `${id}-${found[active].id}` : undefined}
          autoComplete="off"
          autoFocus={autoFocus}
          spellCheck={false}
          placeholder="Buscar ação"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={onKeyDown}
          className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
        />
      </label>
      {shown && (
        <div
          id={`${id}-results`}
          role="listbox"
          aria-label="Ações"
          // keeps the focus in the input
          onMouseDown={(event) => event.preventDefault()}
          className={listClassName}
        >
          {found?.map((asset, index) => (
            <div
              key={asset.id}
              id={`${id}-${asset.id}`}
              role="option"
              aria-selected={index === active}
              onPointerMove={() => setActive(index)}
              onClick={() => pick(asset)}
              className="flex h-9 cursor-pointer items-center gap-3 rounded-6 px-2.5 aria-selected:bg-track"
            >
              <strong className="w-16 shrink-0 font-semibold">{asset.ticker}</strong>
              <span className="min-w-0 flex-1 truncate text-secondary">{asset.name}</span>
              {asset.last_close && (
                <span className="text-caption text-secondary tabular-nums">
                  {formatReais(Number(asset.last_close.price))}
                </span>
              )}
            </div>
          ))}
          {!found?.length && (
            <p className="px-2.5 py-2 text-secondary">
              {found ? "Nenhuma ação encontrada" : "Não foi possível buscar as ações"}
            </p>
          )}
        </div>
      )}
    </>
  );
}
