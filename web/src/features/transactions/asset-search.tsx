import { MagnifyingGlassIcon, XIcon } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { AssetClass } from "@/features/positions/api";
import { classLabels } from "@/features/positions/portfolio";
import { searchAssets, type FoundAsset } from "@/features/transactions/api";
import { formatReais } from "@/lib/format";

type Results = { query: string; assetClass: AssetClass | null; found: FoundAsset[] | null };

export function AssetSearch({
  asset,
  onSelect,
}: {
  asset: FoundAsset | null;
  onSelect: (asset: FoundAsset | null) => void;
}) {
  if (!asset) return <Search onSelect={onSelect} />;

  return (
    <Box>
      <strong className="font-semibold">{asset.ticker ?? asset.name}</strong>
      <span className="min-w-0 flex-1 truncate text-secondary">{asset.ticker && asset.name}</span>
      <ClearButton label="Trocar ativo" onClick={() => onSelect(null)} />
    </Box>
  );
}

function Search({ onSelect }: { onSelect: (asset: FoundAsset) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [typed, setTyped] = useState("");
  const [assetClass, setAssetClass] = useState<AssetClass | null>(null);
  const [results, setResults] = useState<Results | null>(null);
  const [active, setActive] = useState(0);
  const [dismissed, setDismissed] = useState(false);

  const query = typed.trim();
  const open = query !== "" && results !== null && !dismissed;
  const found = results?.found ?? [];
  const upToDate = results?.query === query && results.assetClass === assetClass;

  useEffect(() => input.current?.focus(), []);

  useEffect(() => {
    if (query === "") {
      setResults(null);
      return;
    }
    const controller = new AbortController();
    const show = (found: FoundAsset[] | null) => {
      if (controller.signal.aborted) return;
      setResults({ query, assetClass, found });
      setActive(0);
    };
    const timer = setTimeout(() => {
      searchAssets(query, assetClass, controller.signal).then(show, () => show(null));
    }, 120);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [query, assetClass]);

  const filterBy = (assetClass: AssetClass | null) => {
    setAssetClass(assetClass);
    setDismissed(false);
    input.current?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Backspace" && typed === "") setAssetClass(null);
    // enter would send the form, so it never leaves the search
    if (event.key === "Enter") event.preventDefault();
    if (!open) return;

    if (event.key === "Enter" && upToDate && found[active]) onSelect(found[active]);
    if (event.key === "ArrowDown") setActive(Math.min(active + 1, found.length - 1));
    if (event.key === "ArrowUp") setActive(Math.max(active - 1, 0));
    if (event.key === "Escape") setDismissed(true);
    if (["ArrowDown", "ArrowUp", "Escape"].includes(event.key)) event.preventDefault();
  };

  return (
    <div
      className="relative"
      onFocus={() => setDismissed(false)}
      onBlur={({ currentTarget, relatedTarget }) => {
        // switching to another window also blurs the input, but keeps it as the active element
        const left = document.activeElement !== input.current;
        setDismissed(left && !currentTarget.contains(relatedTarget));
      }}
    >
      <Box>
        {assetClass && (
          <button
            type="button"
            aria-label={`Remover o filtro ${classLabels[assetClass]}`}
            onClick={() => filterBy(null)}
            className="flex cursor-pointer items-center gap-1.5 rounded-3 bg-inverse px-2 py-0.5 text-caption font-semibold text-on-accent"
          >
            {classLabels[assetClass]}
            <XIcon size={10} weight="bold" />
          </button>
        )}
        <input
          ref={input}
          id="asset"
          role="combobox"
          aria-expanded={open}
          aria-controls="asset-results"
          aria-autocomplete="list"
          aria-activedescendant={open && found[active] ? `asset-${found[active].id}` : undefined}
          autoComplete="off"
          spellCheck={false}
          placeholder="Busque por ticker ou nome"
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value);
            setDismissed(false);
          }}
          onKeyDown={onKeyDown}
          className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
        />
        {typed !== "" && (
          <ClearButton
            label="Limpar busca"
            onClick={() => {
              setTyped("");
              input.current?.focus();
            }}
          />
        )}
      </Box>
      {open && (
        <div
          id="asset-results"
          role="listbox"
          aria-label="Ativos encontrados"
          tabIndex={-1}
          // keeps the focus in the input, so the list does not close before the click arrives
          onPointerDown={(event) => event.preventDefault()}
          onMouseDown={(event) => event.preventDefault()}
          className="absolute inset-x-0 top-full z-10 mt-1 max-h-80 overflow-y-auto rounded-6 border border-strong bg-card p-2 shadow-2xl shadow-black/50"
        >
          {results.found === null && <Notice>Não foi possível buscar os ativos.</Notice>}
          {results.found?.length === 0 && <Notice>Nenhum ativo encontrado.</Notice>}
          {groupByClass(found).map(([group, assets]) => (
            <div key={group} role="group" aria-label={classLabels[group]}>
              <div className="flex justify-between px-3 pt-2.5 pb-1 text-micro text-secondary/80">
                {results.assetClass ? countResults(assets) : classLabels[group]}
                <button
                  type="button"
                  onClick={() => filterBy(results.assetClass ? null : group)}
                  className="cursor-pointer text-accent hover:underline"
                >
                  {results.assetClass
                    ? "Ver todos os tipos"
                    : `Ver só ${classLabels[group]} (${assets[0].matches})`}
                </button>
              </div>
              {assets.map((asset) => (
                <Option
                  key={asset.id}
                  asset={asset}
                  active={asset === found[active]}
                  onPointerMove={() => setActive(found.indexOf(asset))}
                  onClick={() => onSelect(asset)}
                />
              ))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function Option({
  asset,
  active,
  onPointerMove,
  onClick,
}: {
  asset: FoundAsset;
  active: boolean;
  onPointerMove: () => void;
  onClick: () => void;
}) {
  const option = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (active) option.current?.scrollIntoView({ block: "nearest" });
  }, [active]);

  return (
    <div
      ref={option}
      id={`asset-${asset.id}`}
      role="option"
      aria-selected={active}
      onPointerMove={onPointerMove}
      onClick={onClick}
      className="flex h-11 cursor-pointer items-center gap-3 rounded-6 px-3 aria-selected:bg-raised"
    >
      {asset.ticker && <strong className="w-20 shrink-0 font-semibold">{asset.ticker}</strong>}
      <span className="min-w-0 flex-1 truncate text-secondary">{asset.name}</span>
      {asset.last_close && (
        <span className="text-caption text-secondary tabular-nums">
          {formatReais(Number(asset.last_close.price))}
        </span>
      )}
    </div>
  );
}

function Box({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-12 items-center gap-2.5 rounded-6 border border-strong bg-app px-3.5 focus-within:border-accent">
      <MagnifyingGlassIcon size={20} className="shrink-0 text-secondary" />
      {children}
    </div>
  );
}

function ClearButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className="-mr-2 cursor-pointer p-2 text-secondary hover:text-primary"
    >
      <XIcon size={16} />
    </button>
  );
}

function Notice({ children }: { children: ReactNode }) {
  return <p className="px-3 py-2.5 text-secondary">{children}</p>;
}

function groupByClass(found: FoundAsset[]) {
  const groups = new Map<AssetClass, FoundAsset[]>();
  for (const asset of found) groups.set(asset.class, [...(groups.get(asset.class) ?? []), asset]);
  return [...groups];
}

function countResults(assets: FoundAsset[]) {
  const { matches } = assets[0];
  if (matches > assets.length) return `${assets.length} de ${matches} resultados`;
  return matches === 1 ? "1 resultado" : `${matches} resultados`;
}
