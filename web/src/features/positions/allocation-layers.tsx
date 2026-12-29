import { useState, type CSSProperties, type PointerEvent, type ReactNode } from "react";
import { Money } from "@/components/money";
import type { Portfolio } from "@/features/positions/portfolio";
import { formatReais, formatShare, formatWholeShare } from "@/lib/format";

type Slice = { label: string; value: number; share: number };

/** where a block sits: its category, then its subclass, then its position */
type Path = (string | number)[];

export function AllocationLayers({ portfolio }: { portfolio: Portfolio }) {
  const [active, setActive] = useState<{ slice: Slice; path: Path; anchor: CSSProperties } | null>(null);

  const blockProps = (slice: Slice, path: Path) => ({
    dimmed: active !== null && !sameBranch(active.path, path),
    layer: path.length - 1,
    onPointerEnter: ({ currentTarget }: PointerEvent<HTMLElement>) =>
      setActive({ slice, path, anchor: anchorTo(currentTarget) }),
  });

  return (
    <section className="flex flex-col gap-4 rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between">
        <h2 className="text-section">Alocação em camadas</h2>
        <p className="text-caption text-secondary">Classe, subclasse e ativo</p>
      </header>
      <div data-layers className="relative flex gap-0.75 select-none cursor-crosshair" onPointerLeave={() => setActive(null)}>
        {active && <Tooltip {...active.slice} anchor={active.anchor} />}
        {portfolio.categories.filter(hasValue).map((category) => (
          <Column key={category.label} slice={category}>
            <Block
              {...blockProps(category, [category.label])}
              className={`h-8 pl-1 text-caption/8 font-semibold @min-[64px]:pl-2 ${category.colour}`}
            >
              {category.shortLabel}
              <span className="hidden @min-[80px]:inline">
                &ensp;{formatWholeShare(category.share)}
              </span>
            </Block>
            <div className="flex gap-0.75">
              {category.subclasses.filter(hasValue).map((subclass) => (
                <Column key={subclass.class} slice={subclass}>
                  <Block
                    {...blockProps(subclass, [category.label, subclass.class])}
                    className={`h-11 py-1.75 pl-1 text-micro @min-[64px]:pl-1.5 ${subclass.colour}`}
                  >
                    <p className="truncate">{subclass.shortLabel}</p>
                    <p>{formatWholeShare(subclass.share)}</p>
                  </Block>
                  <div className="flex gap-0.5">
                    {subclass.positions.filter(hasValue).map((position) => (
                      <Column key={position.id} slice={position}>
                        <Block
                          {...blockProps(position, [category.label, subclass.class, position.id])}
                          className={`h-8.5 truncate px-0.5 text-center text-micro/8.5 ${subclass.colour}`}
                        >
                          {position.label}
                        </Block>
                      </Column>
                    ))}
                  </div>
                </Column>
              ))}
            </div>
          </Column>
        ))}
      </div>
    </section>
  );
}

function Column({ slice, children }: { slice: Slice; children: ReactNode }) {
  return (
    <div
      style={{ flexGrow: slice.value }}
      className="@container flex min-w-0 basis-0 flex-col gap-0.75 overflow-hidden"
    >
      {children}
    </div>
  );
}

function Block({
  dimmed,
  layer,
  onPointerEnter,
  className,
  children,
}: {
  dimmed: boolean;
  layer: number;
  onPointerEnter: (event: PointerEvent<HTMLElement>) => void;
  className: string;
  children: ReactNode;
}) {
  return (
    <div
      data-dimmed={dimmed || undefined}
      onPointerEnter={onPointerEnter}
      style={{ animationDelay: `${layer * 90}ms` }}
      className={`overflow-hidden rounded-3 whitespace-nowrap transition-opacity duration-200 data-dimmed:opacity-30 motion-safe:animate-unfold ${className}`}
    >
      {children}
    </div>
  );
}

function Tooltip({ label, value, share, anchor }: Slice & { anchor: CSSProperties }) {
  return (
    <div
      role="tooltip"
      style={anchor}
      className="pointer-events-none absolute z-10 mb-1.5 rounded-6 border border-strong bg-raised px-2.5 py-1.5 text-caption whitespace-nowrap text-secondary tabular-nums"
    >
      <span className="font-semibold text-primary">{label}</span>&ensp;{formatShare(share)}&ensp;
      <Money>{formatReais(value)}</Money>
    </div>
  );
}

/** above the block, growing towards the middle so that it never leaves the card */
function anchorTo(block: HTMLElement): CSSProperties {
  const layers = block.closest("[data-layers]")!.getBoundingClientRect();
  const { left, right, top } = block.getBoundingClientRect();
  const bottom = layers.bottom - top;
  return left + right < layers.left + layers.right
    ? { bottom, left: left - layers.left }
    : { bottom, right: layers.right - right };
}

function sameBranch(a: Path, b: Path) {
  return a.slice(0, b.length).every((step, depth) => step === b[depth]);
}

function hasValue({ value }: Slice) {
  return value > 0;
}
