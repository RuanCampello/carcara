import { Select } from "./select";

/** the years a screen has something to show about, latest first */
export function YearPicker({
  first,
  last,
  value,
  onChange,
}: {
  first: number;
  last: number;
  value: number;
  onChange: (year: number) => void;
}) {
  return <Select label="Ano" options={yearsBetween(first, last)} value={value} onChange={onChange} />;
}

export function yearsBetween(first: number, last: number) {
  return Array.from({ length: last - first + 1 }, (_, index) => ({
    value: last - index,
    label: String(last - index),
  }));
}
