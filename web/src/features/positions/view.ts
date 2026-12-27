import { useState } from "react";
import { columnKeys, columns, models, type ColumnKey, type Row } from "./columns";

/** the columns that are always there can be ordered by too */
export type SortKey = "name" | "value" | "distance" | "share" | "ideal" | ColumnKey;

export type Sort = { key: SortKey; descending: boolean };

export type View = { columns: ColumnKey[]; sort: Sort; grouped: boolean };

type Orderable = { label: string; share: number; ideal: number | null; value: number };

const STORED = "positions-view";

const fixed: SortKey[] = ["name", "value", "distance", "share", "ideal"];

const standard: View = {
  columns: models[0].keys,
  sort: { key: "value", descending: true },
  grouped: true,
};

/** how the user left the table, kept in this browser */
export function useView() {
  const [view, setView] = useState(stored);
  const change = (part: Partial<View>) => {
    const next = { ...view, ...part };
    setView(next);
    localStorage.setItem(STORED, JSON.stringify(next));
  };
  return [view, change] as const;
}

/** the largest first, and then the other way around, but names start from the letter A */
export function nextSort(sort: Sort, key: SortKey): Sort {
  return { key, descending: sort.key === key ? !sort.descending : key !== "name" };
}

/** in the chosen order, with what has nothing to show at the end */
export function ordered<Part extends Orderable>(
  parts: Part[],
  { key, descending }: Sort,
  rowsOf: (part: Part) => Row[] | Row,
) {
  const valueOf = (part: Part) => {
    if (key === "value" || key === "share" || key === "ideal") return part[key];
    if (key === "distance") return part.ideal === null ? null : part.share - part.ideal;
    if (key === "name") return null;
    const rows = rowsOf(part);
    return Array.isArray(rows) ? (columns[key].ofMany?.(rows) ?? null) : columns[key].valueOf(rows);
  };
  const direction = descending ? -1 : 1;

  if (key === "name") {
    return parts.toSorted((a, b) => direction * a.label.localeCompare(b.label, "pt-BR"));
  }
  return parts
    .map((part) => ({ part, value: valueOf(part) }))
    .sort((a, b) => {
      if (a.value === null || b.value === null) return Number(a.value === null) - Number(b.value === null);
      return a.value === b.value ? 0 : a.value < b.value ? -direction : direction;
    })
    .map(({ part }) => part);
}

/** what another version of the page stored may name columns that no longer exist */
function stored(): View {
  try {
    const { columns, sort, grouped } = JSON.parse(localStorage.getItem(STORED) ?? "{}");
    const known = [...fixed, ...columnKeys];
    return {
      columns: Array.isArray(columns)
        ? [...new Set<ColumnKey>(columns)].filter((key) => columnKeys.includes(key))
        : standard.columns,
      sort: known.includes(sort?.key) ? { key: sort.key, descending: sort.descending !== false } : standard.sort,
      grouped: grouped !== false,
    };
  } catch {
    return standard;
  }
}
