/** switches between views of the same thing, above what they show */
export function Tabs<Value extends string>({
  label,
  options,
  value,
  onChange,
  className,
}: {
  label: string;
  options: Record<Value, string>;
  value: Value;
  onChange: (value: Value) => void;
  className: string;
}) {
  return (
    <div role="tablist" aria-label={label} className={`flex border-b border-default ${className}`}>
      {(Object.keys(options) as Value[]).map((option) => (
        <button
          key={option}
          type="button"
          role="tab"
          aria-selected={option === value}
          onClick={() => onChange(option)}
          className="-mb-px h-10 cursor-pointer border-b-2 border-transparent px-3.5 text-secondary transition-colors hover:text-primary aria-selected:border-accent aria-selected:font-semibold aria-selected:text-primary"
        >
          {options[option]}
        </button>
      ))}
    </div>
  );
}
