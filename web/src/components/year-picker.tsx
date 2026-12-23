import { CaretDownIcon } from "@phosphor-icons/react";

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
  const years = Array.from({ length: last - first + 1 }, (_, index) => last - index);

  return (
    <span className="relative flex items-center">
      <select
        aria-label="Ano"
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        className="h-9 cursor-pointer appearance-none rounded-6 border border-strong bg-card pr-8 pl-3 tabular-nums scheme-dark transition-colors hover:bg-raised"
      >
        {years.map((year) => (
          <option key={year}>{year}</option>
        ))}
      </select>
      <CaretDownIcon size={12} weight="bold" className="pointer-events-none absolute right-3" />
    </span>
  );
}
