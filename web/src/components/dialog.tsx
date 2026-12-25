import { XIcon } from "@phosphor-icons/react";
import { useId, type FormEvent, type ReactNode } from "react";

/** a modal window, open for as long as it is rendered */
export function Dialog({
  title,
  className,
  onClose,
  children,
}: {
  title: string;
  className: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const heading = useId();

  return (
    <dialog
      ref={(dialog) => {
        if (dialog && !dialog.open) dialog.showModal();
      }}
      aria-labelledby={heading}
      onClose={onClose}
      className={`m-auto rounded-10 border border-strong bg-card text-primary backdrop:bg-black/60 motion-safe:animate-unfold select-none ${className}`}
    >
      <div className="flex flex-col gap-4 p-5">
        <header className="flex items-center justify-between">
          <h2 id={heading} className="text-number">
            {title}
          </h2>
          <CloseButton onClick={onClose} />
        </header>
        {children}
      </div>
    </dialog>
  );
}

/** for the corner of a window */
export function CloseButton({ onClick }: { onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label="Fechar"
      onClick={onClick}
      className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-6 text-secondary transition-colors hover:bg-raised hover:text-primary"
    >
      <XIcon size={16} weight="bold" />
    </button>
  );
}

export function DialogForm({ onSubmit, children }: { onSubmit: () => void; children: ReactNode }) {
  const submit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit();
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      {children}
    </form>
  );
}

export function DialogError({ children }: { children: string | null }) {
  return (
    children && (
      <p role="alert" className="rounded-6 border border-strong bg-raised px-3.5 py-2.5">
        {children}
      </p>
    )
  );
}

export function DialogActions({
  confirm,
  disabled,
  busy,
  onCancel,
}: {
  confirm: string;
  disabled: boolean;
  /** already sending */
  busy: boolean;
  onCancel: () => void;
}) {
  return (
    <div className="flex shrink-0 justify-end gap-2">
      <button
        type="button"
        onClick={onCancel}
        className="h-9 cursor-pointer rounded-6 border border-strong px-3.5 font-semibold"
      >
        Cancelar
      </button>
      <button
        type="submit"
        disabled={disabled || busy}
        aria-busy={busy}
        className="h-9 cursor-pointer rounded-6 bg-accent px-3.5 font-semibold text-on-accent disabled:cursor-default disabled:opacity-40"
      >
        {confirm}
      </button>
    </div>
  );
}
