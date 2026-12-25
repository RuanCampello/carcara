import { MinusIcon, PlusIcon } from "@phosphor-icons/react";
import { useId, useState, type ReactNode } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import type { AssetClass } from "@/features/positions/api";
import { colourBySize } from "@/features/positions/colours";
import { categories, type Portfolio } from "@/features/positions/portfolio";
import { parseDecimal } from "@/lib/decimal";
import { formatQuantity, formatShare } from "@/lib/format";
import { saveTargets, type Target } from "./api";

/** percentages are added up in whole hundredths, so that thirds reach exactly 100 */
const WHOLE = 100_00;
const STEP = 1_00;

type Props = { portfolio: Portfolio; targets: Target[] };

export function IdealAllocation(props: Props) {
  const [open, setOpen] = useState(false);

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="h-9 cursor-pointer rounded-6 border border-strong bg-card px-3.5 font-semibold"
      >
        Alocação ideal
      </button>
      {open && <AllocationDialog {...props} onClose={() => setOpen(false)} />}
    </>
  );
}

function AllocationDialog({ portfolio, targets, onClose }: Props & { onClose: () => void }) {
  const { revalidate } = useRevalidator();
  const [typed, setTyped] = useState<Partial<Record<AssetClass, string>>>(() =>
    Object.fromEntries(
      targets.map((target) => [target.class, formatQuantity(Number(target.percent))]),
    ),
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const held = new Map(
    portfolio.categories.flatMap(({ subclasses }) =>
      subclasses.map((subclass) => [subclass.class, subclass]),
    ),
  );
  const groups = categories.map(({ label, palette, subclasses }) => {
    const size = (assetClass: AssetClass) => held.get(assetClass)?.value ?? -1;
    const bySize = subclasses.map(([assetClass]) => assetClass).sort((a, b) => size(b) - size(a));
    const classes = subclasses.map(([assetClass, label]) => {
      const text = typed[assetClass] ?? "";
      const percent = parseDecimal(text || "0", 2, 100.01);
      return {
        assetClass,
        label,
        text,
        invalid: percent === null,
        hundredths: Math.round(Number(percent) * 100),
        share: held.get(assetClass)?.share ?? 0,
        colour: colourBySize(palette, bySize.indexOf(assetClass)),
      };
    });
    return { label, classes, hundredths: sum(classes) };
  });
  const classes = groups.flatMap((group) => group.classes);
  const total = sum(classes);
  const valid = classes.every(({ invalid }) => !invalid);
  const clears = total === 0 && targets.length > 0;
  const savable = valid && (total === WHOLE || clears);

  const change = (assetClass: AssetClass, text: string) =>
    setTyped((typed) => ({ ...typed, [assetClass]: text }));

  const save = async () => {
    if (!savable || saving) return;
    setSaving(true);
    setError(null);
    try {
      await saveTargets(
        classes
          .filter(({ hundredths }) => hundredths > 0)
          .map(({ assetClass, hundredths }) => ({
            class: assetClass,
            percent: String(hundredths / 100),
          })),
      );
      await revalidate();
      onClose();
    } catch {
      setError("Não foi possível salvar. Tente de novo.");
      setSaving(false);
    }
  };

  return (
    <Dialog title="Alocação ideal" className="w-220" onClose={onClose}>
      <DialogForm onSubmit={save}>
        <div className="relative -m-1 flex max-h-[calc(100dvh-14rem)] items-center gap-12 overflow-y-auto p-1 pl-5">
          <Ring classes={classes} total={total} />
          <div className="flex min-w-0 flex-1 flex-col self-start">
            {groups.map((group) => (
              <fieldset
                key={group.label}
                className="border-default not-first:border-t not-first:pt-3 not-last:pb-2"
              >
                <legend className="sr-only">{group.label}</legend>
                {group.classes.length > 1 && (
                  <p className="flex h-8 items-center justify-between font-bold">
                    {group.label}
                    <span className="mr-11.25 w-16 text-center tabular-nums">
                      {formatPercent(group.hundredths)}
                    </span>
                  </p>
                )}
                {group.classes.map(({ assetClass, ...row }) => (
                  <ClassRow
                    key={assetClass}
                    {...row}
                    onChange={(text) => change(assetClass, text)}
                  />
                ))}
              </fieldset>
            ))}
          </div>
        </div>

        <DialogError>{error}</DialogError>

        <DialogActions confirm="Salvar" disabled={!savable} busy={saving} onCancel={onClose} />
      </DialogForm>
    </Dialog>
  );
}

/** one tick for each percentage point, in the order of the list beside it */
function Ring({
  classes,
  total,
}: {
  classes: { hundredths: number; colour: string }[];
  total: number;
}) {
  let end = 0;
  const slices = classes.map(({ hundredths, colour }) => ({ end: (end += hundredths), colour }));
  const left = WHOLE - total;

  return (
    <div className="relative size-75 shrink-0">
      {Array.from({ length: 100 }, (_, tick) => (
        <span
          key={tick}
          aria-hidden
          style={{ rotate: `${tick * 3.6}deg` }}
          className={`absolute inset-0 [clip-path:polygon(50.5%_0,52.6%_0,51.8%_15%,50.4%_15%)] ${
            slices.find((slice) => slice.end > tick * STEP + STEP / 2)?.colour ?? "bg-track"
          }`}
        />
      ))}
      <p
        role="status"
        className="absolute inset-0 flex flex-col items-center justify-center tabular-nums"
      >
        <span className="text-title">{formatPercent(total)}</span>
        {left > 0 && (
          <span className="text-secondary">
            {left < 2 * STEP ? "Falta" : "Faltam"} {formatPercent(left)}
          </span>
        )}
        {left < 0 && <span className="text-secondary">Passou {formatPercent(-left)}</span>}
      </p>
    </div>
  );
}

function ClassRow({
  label,
  text,
  invalid,
  hundredths,
  share,
  colour,
  onChange,
}: {
  label: string;
  text: string;
  invalid: boolean;
  hundredths: number;
  share: number;
  colour: string;
  onChange: (text: string) => void;
}) {
  const input = useId();
  const note = useId();

  const step = (by: number) =>
    onChange(formatQuantity(Math.min(Math.max(hundredths + by, 0), WHOLE) / 100));

  return (
    <div className="flex h-11 items-center gap-3">
      <span aria-hidden className={`size-3 shrink-0 rounded-3 ${colour}`} />
      <label htmlFor={input} className="min-w-0 flex-1">
        {label}
      </label>
      <span id={note} className="text-caption text-secondary tabular-nums">
        {invalid ? "Número inválido" : `hoje ${formatShare(share)}`}
      </span>
      <span className="flex h-9 items-center rounded-6 border border-strong bg-app focus-within:border-accent">
        <StepButton
          label={`Diminuir ${label}`}
          disabled={hundredths <= 0}
          onClick={() => step(-STEP)}
        >
          <MinusIcon size={14} weight="bold" />
        </StepButton>
        <span className="flex w-16 justify-center font-bold tabular-nums">
          <input
            id={input}
            inputMode="decimal"
            placeholder="0"
            autoComplete="off"
            aria-invalid={invalid}
            aria-describedby={note}
            value={text}
            onFocus={(event) => event.target.select()}
            onChange={(event) => onChange(event.target.value)}
            className="field-sizing-content max-w-12 min-w-[1ch] text-right outline-none select-text placeholder:text-secondary"
          />
          %
        </span>
        <StepButton
          label={`Aumentar ${label}`}
          disabled={hundredths >= WHOLE}
          onClick={() => step(STEP)}
        >
          <PlusIcon size={14} weight="bold" />
        </StepButton>
      </span>
    </div>
  );
}

function StepButton({
  label,
  disabled,
  onClick,
  children,
}: {
  label: string;
  disabled: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-disabled={disabled}
      onClick={onClick}
      className="flex size-9 cursor-pointer items-center justify-center rounded-6 aria-disabled:cursor-default aria-disabled:opacity-30"
    >
      {children}
    </button>
  );
}

function sum(classes: { hundredths: number }[]) {
  return classes.reduce((total, { hundredths }) => total + hundredths, 0);
}

function formatPercent(hundredths: number) {
  return `${formatQuantity(hundredths / 100)}%`;
}
