import { MagnifyingGlassIcon, PlusIcon } from "@phosphor-icons/react";
import { useEffect, useState, type KeyboardEvent } from "react";
import { useNavigate } from "react-router";
import { fieldBox } from "@/components/fields";
import { Popup, usePopup } from "@/components/popup";
import { searchAssets, type FoundAsset } from "@/features/transactions/api";
import type { Asset } from "@/features/positions/api";
import { formatReais } from "@/lib/format";

type Kind = "stock" | "fii";

const kinds = {
  stock: { search: "Buscar ação", none: "Nenhuma ação encontrada", add: "Ação" },
  fii: { search: "Buscar FII", none: "Nenhum FII encontrado", add: "FII" },
  both: { search: "Buscar ação ou FII", none: "Nada encontrado", add: "" },
};

/** the page of a stock or of a fund, null for what has none */
export function pageOf({ class: assetClass, ticker }: Pick<Asset, "class" | "ticker">) {
  if (assetClass === "stock") return `/stocks/${ticker}`;
  return assetClass === "fii" ? `/funds/${ticker}` : null;
}

/** in the header, opens the page of a stock or of a fund */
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
        onPick={(asset) => {
          setOpen(false);
          if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
          navigate(pageOf(asset)!);
        }}
      />
    </div>
  );
}

/** a button that opens a search for one more stock or fund */
export function AddStock({
  kind = "stock",
  label = kinds[kind].add,
  onPick,
}: {
  kind?: Kind;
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
          kind={kind}
          listClassName="pt-1.5"
          onPick={({ ticker }) => {
            close();
            onPick(ticker!);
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
  kind,
  listClassName,
  onPick,
}: {
  id: string;
  open: boolean;
  autoFocus?: boolean;
  /** both when it is left out */
  kind?: Kind;
  listClassName: string;
  onPick: (asset: FoundAsset) => void;
}) {
  const [typed, setTyped] = useState("");
  /** null when they could not be loaded */
  const [found, setFound] = useState<FoundAsset[] | null>([]);
  const [searched, setSearched] = useState("");
  const [active, setActive] = useState(0);
  const query = typed.trim();
  const words = kinds[kind ?? "both"];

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
      find(query, kind, controller.signal).then(show, () => show(null));
    }, 120);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [query, kind]);

  const pick = (asset: FoundAsset | undefined) => {
    if (!asset?.ticker) return;
    setTyped("");
    setSearched("");
    onPick(asset);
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
          aria-label={words.search}
          aria-expanded={shown}
          aria-controls={`${id}-results`}
          aria-activedescendant={shown && found?.[active] ? `${id}-${found[active].id}` : undefined}
          autoComplete="off"
          autoFocus={autoFocus}
          spellCheck={false}
          placeholder={words.search}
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
          aria-label="Resultados"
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
              {found ? words.none : "Não foi possível buscar"}
            </p>
          )}
        </div>
      )}
    </>
  );
}

/** of both kinds, first the one with the best match */
async function find(query: string, kind: Kind | undefined, signal: AbortSignal) {
  if (kind) return searchAssets(query, kind, signal);
  const [stocks, funds] = await Promise.all([
    searchAssets(query, "stock", signal),
    searchAssets(query, "fii", signal),
  ]);
  const typed = query.toUpperCase();
  const starts = (found: FoundAsset[]) => found.some(({ ticker }) => ticker?.startsWith(typed));
  return starts(funds) && !starts(stocks) ? [...funds, ...stocks] : [...stocks, ...funds];
}
