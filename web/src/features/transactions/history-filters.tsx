import { MagnifyingGlassIcon } from "@phosphor-icons/react";
import { fieldBox } from "@/components/fields";
import { Select } from "@/components/select";
import { yearsBetween } from "@/components/year-picker";
import type { CorporateEvent, Maturity, Trade } from "./api";

export type Entry = Maturity | Trade | CorporateEvent;

const kinds = {
  all: "Todos os tipos",
  buy: "Compras e aplicações",
  sell: "Vendas e resgates",
  event: "Desdobramentos e bônus",
  maturity: "Vencimentos",
};

export type Filters = {
  search: string;
  kind: keyof typeof kinds;
  /** 0 for every year */
  year: number;
};

export const noFilters: Filters = { search: "", kind: "all", year: 0 };

export function dateOf(entry: Entry) {
  return "on" in entry ? entry.on : "side" in entry ? entry.traded_on : entry.ex_date;
}

export function matches(entry: Entry, { search, kind, year }: Filters) {
  const own = "on" in entry ? "maturity" : "side" in entry ? entry.side : "event";
  const names = plain(`${entry.asset.ticker ?? ""} ${entry.asset.name}`);
  return (
    (kind === "all" || kind === own) &&
    (year === 0 || dateOf(entry).startsWith(String(year))) &&
    plain(search)
      .split(/\s+/)
      .every((word) => names.includes(word))
  );
}

/** `entries` are given latest first */
export function HistoryFilters({
  entries,
  filters,
  onChange,
}: {
  entries: Entry[];
  filters: Filters;
  onChange: (filters: Filters) => void;
}) {
  const [last, first] = [entries[0], entries[entries.length - 1]].map((entry) =>
    Number(dateOf(entry).slice(0, 4)),
  );

  return (
    <div role="search" className="flex flex-wrap gap-2">
      <label className={`${fieldBox} w-56 gap-2 max-sm:w-full`}>
        <MagnifyingGlassIcon size={16} className="shrink-0 text-secondary" />
        <input
          type="search"
          aria-label="Buscar ativo"
          placeholder="Buscar ativo"
          autoComplete="off"
          value={filters.search}
          onChange={(event) => onChange({ ...filters, search: event.target.value })}
          className="h-full min-w-0 flex-1 outline-none placeholder:text-secondary"
        />
      </label>
      <Select
        label="Tipo"
        options={(Object.keys(kinds) as Filters["kind"][]).map((value) => ({
          value,
          label: kinds[value],
        }))}
        value={filters.kind}
        onChange={(kind) => onChange({ ...filters, kind })}
        className="h-9 w-56 gap-2 rounded-6 border border-strong bg-card px-3 hover:bg-raised"
      />
      <Select
        label="Ano"
        options={[{ value: 0, label: "Todos os anos" }, ...yearsBetween(first, last)]}
        value={filters.year}
        onChange={(year) => onChange({ ...filters, year })}
        className="h-9 w-38 gap-2 rounded-6 border border-strong bg-card px-3 hover:bg-raised"
      />
    </div>
  );
}

/** without accents or capitals */
function plain(text: string) {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();
}
