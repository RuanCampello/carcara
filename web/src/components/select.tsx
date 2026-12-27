import { CaretDownIcon, CheckIcon } from "@phosphor-icons/react";
import type { KeyboardEvent, ReactNode } from "react";
import { Popup, usePopup } from "./popup";

/** one choice out of a list that would take too much room in sight */
export function Select<Value extends string | number>({
  label,
  options,
  value,
  onChange,
  icon,
  className = "h-9 gap-2 rounded-6 border border-strong bg-card px-3 hover:bg-raised",
}: {
  label: string;
  options: { value: Value; label: string }[];
  value: Value;
  onChange: (value: Value) => void;
  icon?: ReactNode;
  className?: string;
}) {
  const { anchor, open, opens, close, popup } = usePopup<HTMLButtonElement>();
  const chosen = options.find((option) => option.value === value);

  return (
    <>
      <button
        {...opens}
        ref={anchor}
        aria-haspopup="listbox"
        aria-label={`${label}: ${chosen?.label}`}
        className={`group flex cursor-pointer items-center justify-between tabular-nums outline-offset-2 transition-colors focus-visible:outline-2 focus-visible:outline-accent ${className}`}
      >
        {icon}
        <span className="truncate">{chosen?.label}</span>
        <CaretDownIcon
          size={12}
          weight="bold"
          className="shrink-0 text-secondary transition-transform duration-200 group-aria-expanded:rotate-180 motion-reduce:transition-none"
        />
      </button>
      <Popup {...popup} className="max-h-72 overflow-y-auto p-1 scheme-dark">
        <div role="listbox" aria-label={label} onKeyDown={moveFocus}>
          {options.map((option) => (
            <button
              key={option.value}
              ref={(button) => {
                if (button && open && option.value === value) button.focus();
              }}
              type="button"
              role="option"
              aria-selected={option.value === value}
              onClick={() => {
                onChange(option.value);
                close();
              }}
              onPointerEnter={(event) => event.currentTarget.focus({ preventScroll: true })}
              className="group flex h-8 w-full cursor-pointer items-center justify-between gap-4 rounded-6 px-2.5 whitespace-nowrap text-secondary tabular-nums outline-none focus:bg-track focus:text-primary aria-selected:text-primary"
            >
              {option.label}
              <CheckIcon
                size={14}
                weight="bold"
                className="text-accent opacity-0 group-aria-selected:opacity-100"
              />
            </button>
          ))}
        </div>
      </Popup>
    </>
  );
}

function moveFocus(event: KeyboardEvent<HTMLElement>) {
  const options = [...event.currentTarget.children] as HTMLElement[];
  const focused = options.indexOf(document.activeElement as HTMLElement);
  const next = {
    ArrowDown: focused + 1,
    ArrowUp: focused - 1,
    Home: 0,
    End: options.length - 1,
  }[event.key];
  if (next === undefined) return;
  event.preventDefault();
  options[next]?.focus();
}
