import { Money } from "@/components/money";
import type { Portfolio } from "@/features/positions/portfolio";
import { formatReais, formatShare, formatWholeShare } from "@/lib/format";

/** how much of the portfolio each class is, next to its target */
export function Allocation({ portfolio }: { portfolio: Portfolio }) {
  const categories = portfolio.categories.filter(
    ({ value, ideal }) => value > 0 || (ideal ?? 0) > 0,
  );

  return (
    <section className="rounded-10 border border-default bg-card p-5 tabular-nums">
      <header className="flex items-center justify-between pb-4">
        <h2 className="text-section">Alocação</h2>
        <p className="font-semibold">
          <Money>{formatReais(portfolio.value)}</Money>
        </p>
      </header>
      <div aria-hidden className="flex h-11 gap-0.75 motion-safe:animate-unfold">
        {categories.flatMap(({ subclasses }) =>
          subclasses
            .filter(({ value }) => value > 0)
            .map(({ class: assetClass, value, colour }) => (
              <div
                key={assetClass}
                style={{ flexGrow: value }}
                className={`min-w-1 basis-0 rounded-3 ${colour}`}
              />
            )),
        )}
      </div>
      {categories.map((category) => (
        <ul key={category.label} className="mt-4 flex flex-col gap-2 border-t border-default pt-3">
          <li className="flex items-baseline font-semibold">
            <span className="flex-1">{category.label}</span>
            <Shares {...category} />
          </li>
          {category.subclasses.map((subclass) => (
            <li key={subclass.class} className="flex items-baseline">
              <span className={`mr-2 size-3 self-center rounded-3 ${subclass.colour}`} />
              <span className="flex-1">{subclass.label}</span>
              <Shares {...subclass} />
            </li>
          ))}
        </ul>
      ))}
    </section>
  );
}

function Shares({ share, ideal }: { share: number; ideal: number | null }) {
  return (
    <>
      <span>{formatShare(share)}</span>
      {ideal !== null && (
        <span className="w-17 text-right text-caption font-normal text-secondary">
          alvo {formatWholeShare(ideal)}
        </span>
      )}
    </>
  );
}
