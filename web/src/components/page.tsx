import type { ReactNode } from "react";
import { useRevalidator } from "react-router";

export function Title({ children }: { children: ReactNode }) {
  return <h1 className="flex h-10 shrink-0 items-center text-title">{children}</h1>;
}

/** one number of the row beside a title, inside a `dl` */
export function Figure({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt className="text-secondary">{label}</dt>
      <dd className="text-section">{children}</dd>
    </div>
  );
}

export function Notice({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-4 rounded-10 border border-default bg-card px-5 py-12 text-secondary">
      {children}
    </div>
  );
}

export function RetryButton() {
  const { revalidate, state } = useRevalidator();

  return (
    <button
      type="button"
      disabled={state === "loading"}
      aria-busy={state === "loading"}
      onClick={revalidate}
      className="h-9 cursor-pointer rounded-6 border border-strong px-3.5 font-semibold text-primary"
    >
      Tentar de novo
    </button>
  );
}
