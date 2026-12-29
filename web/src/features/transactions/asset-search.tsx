import { MagnifyingGlassIcon, PlusIcon, XIcon } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Skeleton } from "@/components/skeleton";
import { hasUnits, type AssetClass, type Holding, type Product } from "@/features/positions/api";
import { classLabels } from "@/features/positions/portfolio";
import { formatDate, formatQuantity, formatReais } from "@/lib/format";
import { searchAssets, type FixedIncome, type FoundAsset, type NewTrade } from "./api";
import {
  isProduct,
  products,
  typeLabel,
  typeMenu,
  typeOf,
  type AssetType,
  type SearchedClass,
} from "./types";

/** an asset that exists, or a product to register a new one of */
export type Choice = { asset: Omit<FoundAsset, "matches" | "former"> } | { product: Product };

type Results = { query: string; type: SearchedClass | null; found: FoundAsset[] | null };

type Option = {
  id: string;
  content: ReactNode;
  /** why it is in sight but cannot be chosen */
  unavailable?: string;
  choose: () => void;
};

type Group = {
  label?: string;
  action?: { label: string; run: () => void };
  options: Option[];
};

export function ChosenAsset({ choice, onClear }: { choice: Choice; onClear?: () => void }) {
  const [title, detail] =
    "product" in choice
      ? [registerLabel(choice.product, "Nov")]
      : choice.asset.ticker
        ? [choice.asset.ticker, choice.asset.name]
        : [choice.asset.name];

  return (
    <Box>
      <strong className="truncate font-semibold">{title}</strong>
      <span className="min-w-0 flex-1 truncate text-secondary">{detail}</span>
      {onClear && <ClearButton label="Trocar ativo" onClick={onClear} />}
    </Box>
  );
}

/** starts with the types to choose from, and becomes a search as soon as something is typed */
export function AssetSearch({
  type,
  onTypeChange,
  side,
  registered,
  holdings,
  onChoose,
}: {
  type: AssetType | null;
  onTypeChange: (type: AssetType | null) => void;
  side: NewTrade["side"];
  /** undefined while it loads, null when it could not be loaded */
  registered?: FixedIncome[] | null;
  /** the only ones that can be sold, told like `registered` */
  holdings?: Holding[] | null;
  onChoose: (choice: Choice) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [typed, setTyped] = useState("");
  const [results, setResults] = useState<Results | null>(null);
  const [active, setActive] = useState(0);

  const query = typed.trim();
  const product = isProduct(type) ? type : null;
  const assetClass = isProduct(type) ? null : type;
  // there are few enough of these to show them all
  const listed = assetClass === "treasury" || assetClass === "crypto";
  const selling = side === "sell";
  const searches = !selling && (listed || (query !== "" && !product));
  const upToDate = results?.query === query && results.type === assetClass;

  useEffect(() => input.current?.focus(), []);

  useEffect(() => {
    if (!searches) {
      setResults(null);
      return;
    }
    const controller = new AbortController();
    const show = (found: FoundAsset[] | null) => {
      if (controller.signal.aborted) return;
      setResults({ query, type: assetClass, found });
      setActive(0);
    };
    const timer = setTimeout(() => {
      searchAssets(query, assetClass, controller.signal).then(show, () => show(null));
    }, 120);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [searches, query, assetClass]);

  const search = (text: string) => {
    setTyped(text);
    setActive(0);
  };

  const narrow = (type: AssetType | null, text = typed) => {
    onTypeChange(type);
    search(text);
    input.current?.focus();
  };

  const typeOption = (type: AssetType): Option => ({
    id: type,
    content: typeLabel(type),
    unavailable:
      selling && !holdings?.some(({ asset }) => typeOf(asset) === type) ? "Você não tem" : undefined,
    choose: () => narrow(type, ""),
  });

  const menu = query === "" && !type;
  const groups: Group[] = selling && !holdings?.length
    ? []
    : menu
    ? typeMenu.map(({ label, types }) => ({ label, options: types.map(typeOption) }))
    : selling
      ? [
          ...(type ? [] : typeGroups(query, typeOption)),
          ...heldGroups(holdings ?? [], registered ?? [], type, query, onChoose),
        ]
    : product
      ? productGroups(product, registered ?? [], query, onChoose)
      : [
          ...(type ? [] : typeGroups(query, typeOption)),
          ...foundGroups(results, narrow, onChoose),
        ];
  const options = groups
    .flatMap(({ options }) => options)
    .filter(({ unavailable }) => !unavailable);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Backspace" && typed === "") narrow(null);
    if (event.key === "Enter" && (!searches || upToDate)) options[active]?.choose();
    if (event.key === "ArrowDown") setActive(Math.min(active + 1, options.length - 1));
    if (event.key === "ArrowUp") setActive(Math.max(active - 1, 0));
    if (["Enter", "ArrowDown", "ArrowUp"].includes(event.key)) event.preventDefault();
  };

  const waits = selling
    ? holdings === undefined
    : (searches && !results) || (product !== null && registered === undefined);
  const empty = groups.every(({ options }) => options.length === 0);
  const notice = selling
    ? sellingNotice(holdings, type, query, empty)
    : searchNotice({ product, registered, results, empty });

  return (
    <div className="flex flex-col gap-1.5">
      <Box>
        {type && (
          <button
            type="button"
            aria-label={`Remover o filtro ${typeLabel(type)}`}
            onClick={() => narrow(null)}
            className="flex cursor-pointer items-center gap-1.5 rounded-3 bg-raised px-2 py-1 text-caption font-semibold"
          >
            {typeLabel(type)}
            <XIcon size={10} weight="bold" />
          </button>
        )}
        <input
          ref={input}
          id="asset"
          role="combobox"
          aria-expanded={!empty}
          aria-controls="asset-results"
          aria-autocomplete="list"
          aria-activedescendant={options[active] && `asset-${options[active].id}`}
          autoComplete="off"
          spellCheck={false}
          placeholder={product ? "Emissor ou nome" : type === "treasury"
                ? "Selic, IPCA+, ano…"
                : type
                  ? "Ticker ou nome" : "Ticker, nome ou tipo"}
          value={typed}
          onChange={(event) => search(event.target.value)}
          onKeyDown={onKeyDown}
          className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
        />
        {typed !== "" && (
          <ClearButton
            label="Limpar busca"
            onClick={() => {
              search("");
              input.current?.focus();
            }}
          />
        )}
      </Box>
      {(!empty || notice || waits) && (
        <div
          id="asset-results"
          role="listbox"
          aria-label="Ativos e tipos"
          tabIndex={-1}
          // keeps the focus in the input
          onMouseDown={(event) => event.preventDefault()}
          data-menu={menu || undefined}
          className="max-h-80 overflow-y-auto rounded-6 border border-strong bg-app p-2 data-menu:grid data-menu:grid-flow-col data-menu:grid-cols-2 data-menu:grid-rows-[auto_1fr] data-menu:gap-1 data-menu:*:last:row-span-2"
        >
          {groups.map(({ label, action, options: inGroup }, index) => (
            <div key={label ?? index} role="group" aria-label={label}>
              {label && (
                <div className="flex justify-between px-3 pt-1.5 pb-1 text-micro text-secondary">
                  {label}
                  {action && (
                    <button
                      type="button"
                      onClick={action.run}
                      className="cursor-pointer text-accent hover:underline"
                    >
                      {action.label}
                    </button>
                  )}
                </div>
              )}
              {inGroup.map((option) => (
                <OptionRow
                  key={option.id}
                  option={option}
                  active={option.id === options[active]?.id}
                  onPointerMove={() => setActive(options.findIndex(({ id }) => id === option.id))}
                />
              ))}
            </div>
          ))}
          {waits && (
            <div role="status" aria-label="Buscando" className="flex flex-col gap-4 px-3 py-3">
              {["w-3/5", "w-2/5", "w-1/2"].map((width) => (
                <Skeleton key={width} className={`h-4 ${width}`} />
              ))}
            </div>
          )}
          {notice && <p className="px-3 py-2.5 text-secondary">{notice}</p>}
        </div>
      )}
    </div>
  );
}

function productGroups(
  product: Product,
  registered: FixedIncome[],
  query: string,
  onChoose: (choice: Choice) => void,
): Group[] {
  const { label, feminine } = products[product];
  const held = registered.filter(
    (held) => held.asset.product === product && simplify(held.asset.name).includes(simplify(query)),
  );

  const register: Group = {
    options: [
      {
        id: "new",
        content: (
          <span className="flex items-center gap-2.5 font-semibold text-accent">
            <PlusIcon size={16} weight="bold" />
            {registerLabel(product, "Cadastrar nov")}
          </span>
        ),
        choose: () => onChoose({ product }),
      },
    ],
  };
  const existing: Group = {
    label: `${feminine ? "Suas" : "Seus"} ${label}s`,
    options: held.map(({ asset, matures_on, invested }) => ({
      id: String(asset.id),
      content: (
        <>
          <span className="min-w-0 flex-1 py-2">
            <span className="block truncate">{asset.name}</span>
            <span className="block text-caption text-secondary">
              Vence em {formatDate(matures_on)}
            </span>
          </span>
          <span className="text-caption text-secondary tabular-nums">
            {formatReais(Number(invested))}
          </span>
        </>
      ),
      choose: () => onChoose({ asset: { ...asset, last_close: null } }),
    })),
  };

  return [register, ...(held.length > 0 ? [existing] : [])];
}

/** what can be sold, by type and in the order of the menu */
function heldGroups(
  holdings: Holding[],
  registered: FixedIncome[],
  type: AssetType | null,
  query: string,
  onChoose: (choice: Choice) => void,
): Group[] {
  const matching = holdings.filter(({ asset }) =>
    simplify(`${asset.ticker ?? ""} ${asset.name}`).includes(simplify(query)),
  );

  return typeMenu
    .flatMap(({ types }) => types)
    .filter((other) => !type || other === type)
    .map((type) => ({
      label: typeLabel(type),
      options: matching
        .filter(({ asset }) => typeOf(asset) === type)
        .map(({ asset, quantity, value, last_close }) => {
          const maturity = registered.find((other) => other.asset.id === asset.id)?.matures_on;
          return {
            id: String(asset.id),
            content: (
              <>
                {asset.ticker && (
                  <strong className="w-20 shrink-0 font-semibold">{asset.ticker}</strong>
                )}
                <span className="min-w-0 flex-1 truncate text-secondary">
                  {asset.name}
                  {maturity && `, vence em ${formatDate(maturity)}`}
                </span>
                <span className="text-caption text-secondary tabular-nums">
                  {hasUnits(asset)
                    ? `Você tem ${formatQuantity(Number(quantity))}`
                    : value && formatReais(Number(value))}
                </span>
              </>
            ),
            choose: () => onChoose({ asset: { ...asset, last_close } }),
          };
        }),
    }))
    .filter(({ options }) => options.length > 0);
}

function typeGroups(query: string, typeOption: (type: AssetType) => Option): Group[] {
  // shorter ones are more likely the start of a ticker
  if (query.length < 3) return [];
  const types = typeMenu
    .flatMap(({ types }) => types)
    .filter((type) => simplify(typeLabel(type)).startsWith(simplify(query)));

  return types.length > 0 ? [{ label: "Tipos", options: types.map(typeOption) }] : [];
}

function foundGroups(
  results: Results | null,
  narrow: (type: AssetType | null) => void,
  onChoose: (choice: Choice) => void,
): Group[] {
  const groups = new Map<AssetClass, FoundAsset[]>();
  for (const asset of results?.found ?? []) {
    groups.set(asset.class, [...(groups.get(asset.class) ?? []), asset]);
  }

  return [...groups].map(([assetClass, assets], index) => ({
    label:
      results?.type && results.type !== "treasury" ? countResults(assets) : classLabels[assetClass],
    action: results?.type
      ? index === 0
        ? { label: "Ver todos os tipos", run: () => narrow(null) }
        : undefined
      : {
          label: `Ver só ${classLabels[assetClass]} (${assets[0].matches})`,
          run: () => narrow(assetClass),
        },
    options: assets.map((asset) => ({
      id: String(asset.id),
      content: (
        <>
          {asset.ticker && <strong className="w-20 shrink-0 font-semibold">{asset.ticker}</strong>}
          <span className="min-w-0 flex-1 truncate text-secondary">{asset.name}</span>
          {asset.former && (
            <span className="text-caption text-secondary">antes {asset.former}</span>
          )}
          {asset.last_close && (
            <span className="text-caption text-secondary tabular-nums">
              {formatReais(Number(asset.last_close.price))}
            </span>
          )}
        </>
      ),
      choose: () => onChoose({ asset }),
    })),
  }));
}

function searchNotice({
  product,
  registered,
  results,
  empty,
}: {
  product: Product | null;
  registered?: FixedIncome[] | null;
  results: Results | null;
  empty: boolean;
}) {
  if (product && registered === null) return "Não foi possível carregar o que você já tem.";
  if (results?.found === null) return "Não foi possível buscar os ativos.";
  return results && empty ? "Nenhum ativo encontrado." : null;
}

function sellingNotice(
  holdings: Holding[] | null | undefined,
  type: AssetType | null,
  query: string,
  empty: boolean,
) {
  if (holdings === undefined || !empty) return null;
  if (holdings === null) return "Não foi possível carregar o que você tem.";
  if (holdings.length === 0) return "Você ainda não tem nada para vender.";
  if (type && !holdings.some(({ asset }) => typeOf(asset) === type)) {
    return `Você não tem ${typeLabel(type)} para ${isProduct(type) ? "resgatar" : "vender"}.`;
  }
  return `Você não tem nada com “${query}”.`;
}

function OptionRow({
  option,
  active,
  onPointerMove,
}: {
  option: Option;
  active: boolean;
  onPointerMove: () => void;
}) {
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (active) row.current?.scrollIntoView({ block: "nearest" });
  }, [active]);

  return (
    <div
      ref={row}
      id={`asset-${option.id}`}
      role="option"
      aria-selected={active}
      aria-disabled={option.unavailable !== undefined || undefined}
      onPointerMove={option.unavailable ? undefined : onPointerMove}
      onClick={option.unavailable ? undefined : option.choose}
      className="flex min-h-9 cursor-pointer items-center gap-3 rounded-6 px-3 aria-disabled:cursor-not-allowed aria-disabled:text-secondary aria-selected:bg-raised"
    >
      {option.unavailable ? (
        <>
          <span className="flex-1 opacity-50">{option.content}</span>
          <span className="text-micro opacity-70">{option.unavailable}</span>
        </>
      ) : (
        option.content
      )}
    </div>
  );
}

function Box({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-9 items-center gap-2.5 rounded-6 border border-strong bg-app px-3 focus-within:border-accent">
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

/** ends `start` with the gender of the product, as in "Novo CDB" and "Nova LCI" */
function registerLabel(product: Product, start: string) {
  const { label, feminine } = products[product];
  return `${start}${feminine ? "a" : "o"} ${label}`;
}

/** ignores accents and capitals, so that "itau" finds "Itaú" */
function simplify(text: string) {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function countResults(assets: FoundAsset[]) {
  const { matches } = assets[0];
  if (matches > assets.length) return `${assets.length} de ${matches} resultados`;
  return matches === 1 ? "1 resultado" : `${matches} resultados`;
}
