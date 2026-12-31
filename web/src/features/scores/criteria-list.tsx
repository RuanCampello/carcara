import { useEffect, useRef, useState } from "react";
import { useRevalidator } from "react-router";
import type { AssetClass } from "@/features/positions/api";
import { createCriteria, type Criterion } from "./api";
import { CriterionDialog } from "./criterion-dialog";
import { suggestions } from "./suggestions";

export function CriteriaList({
  assetClass,
  criteria,
  active,
}: {
  assetClass: AssetClass;
  criteria: Criterion[];
  /** the criterion being pointed at in the table */
  active: number | null;
}) {
  const [editing, setEditing] = useState<Criterion | "new" | null>(null);
  const list = useRef<HTMLOListElement>(null);

  useEffect(() => {
    const row = list.current?.querySelector<HTMLElement>("[data-active]");
    if (!list.current || !row) return;
    // unlike `scrollIntoView`, leaves the page where it is
    const above = row.getBoundingClientRect().top - list.current.getBoundingClientRect().top;
    const below = above + row.offsetHeight - list.current.clientHeight;
    if (above < 0) list.current.scrollTop += above;
    else if (below > 0) list.current.scrollTop += below;
  }, [active]);

  return (
    <section className="flex max-h-120 shrink-0 lg:max-h-[calc(100dvh-11.5rem)] lg:w-86 flex-col rounded-10 border border-default bg-card p-5">
      <header className="flex items-center justify-between pb-4">
        <h2 className="text-section">Seus critérios</h2>
        <button
          type="button"
          onClick={() => setEditing("new")}
          className="h-9 cursor-pointer rounded-6 border border-strong px-3.5 font-semibold"
        >
          + Critério
        </button>
      </header>
      {criteria.length === 0 ? (
        <Empty assetClass={assetClass} />
      ) : (
        <ol
          ref={list}
          className="-mx-2 min-h-0 overflow-y-auto overscroll-contain px-2 scheme-dark [scrollbar-width:thin]"
        >
          {criteria.map((criterion, index) => (
            <li key={criterion.id} className="border-t border-default">
              <button
                type="button"
                data-active={criterion.id === active || undefined}
                onClick={() => setEditing(criterion)}
                className="-mx-2 flex h-9 w-[calc(100%+1rem)] cursor-pointer items-center gap-3 rounded-6 px-2 text-left transition-colors hover:bg-raised/60 data-active:bg-raised"
              >
                <span className="w-4.5 text-right text-caption text-secondary tabular-nums">
                  {index + 1}
                </span>
                <span className="min-w-0 flex-1 truncate" data-tip={criterion.label}>
                  {criterion.label}
                </span>
                <span className="text-caption text-secondary">peso {criterion.weight}</span>
              </button>
            </li>
          ))}
        </ol>
      )}
      {editing && (
        <CriterionDialog
          assetClass={assetClass}
          editing={editing === "new" ? null : editing}
          onClose={() => setEditing(null)}
        />
      )}
    </section>
  );
}

function Empty({ assetClass }: { assetClass: AssetClass }) {
  const { revalidate } = useRevalidator();
  const [status, setStatus] = useState<"idle" | "saving" | "failed">("idle");
  const labels = suggestions[assetClass];

  const accept = async (labels: string[]) => {
    setStatus("saving");
    try {
      await createCriteria(labels.map((label) => ({ class: assetClass, label, weight: 1 })));
      await revalidate();
    } catch {
      setStatus("failed");
    }
  };

  return (
    <div className="flex flex-col items-start gap-3 border-t border-default pt-4 text-secondary">
      <p>Perguntas de sim ou não. Cada sim soma na nota do ativo.</p>
      {labels && (
        <button
          type="button"
          disabled={status === "saving"}
          aria-busy={status === "saving"}
          onClick={() => accept(labels)}
          className="cursor-pointer font-medium text-accent"
        >
          Começar com {labels.length} critérios prontos
        </button>
      )}
      {status === "failed" && <p role="alert">Não foi possível salvar. Tente de novo.</p>}
    </div>
  );
}
