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
      <div className="flex flex-col gap-5 p-6">
        <header className="flex items-center justify-between">
          <h2 id={heading} className="text-number">
            {title}
          </h2>
          <button
            type="button"
            aria-label="Fechar"
            onClick={onClose}
            className="flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-6 border border-strong"
          >
            <XIcon size={16} />
          </button>
        </header>
        {children}
      </div>
    </dialog>
  );
}

export function DialogForm({ onSubmit, children }: { onSubmit: () => void; children: ReactNode }) {
  const submit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit();
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-5">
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
  onCancel,
}: {
  confirm: string;
  disabled: boolean;
  onCancel: () => void;
}) {
  return (
    <div className="flex shrink-0 justify-end gap-2">
      <button
        type="button"
        onClick={onCancel}
        className="h-11 cursor-pointer rounded-6 border border-strong px-4 font-bold"
      >
        Cancelar
      </button>
      <button
        type="submit"
        disabled={disabled}
        className="h-11 cursor-pointer rounded-6 bg-accent px-4 font-bold text-on-accent disabled:cursor-default disabled:opacity-40"
      >
        {confirm}
      </button>
    </div>
  );
}
