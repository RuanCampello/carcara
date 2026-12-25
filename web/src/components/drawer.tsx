import { useEffect, useRef, type ReactNode } from "react";
import { CloseButton } from "./dialog";

/** a sheet that floats over the right side, whose content stays while it slides away */
export function Drawer({
  label,
  header,
  open,
  onClose,
  children,
}: {
  label: string;
  header: ReactNode;
  open: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    if (open) dialog.current?.showModal();
    else dialog.current?.close();
  }, [open]);

  return (
    <dialog
      ref={dialog}
      aria-label={label}
      onClose={onClose}
      className="fixed inset-y-2 right-2 left-auto z-20 m-0 h-auto max-h-none w-[calc(100%-1rem)] max-w-160 translate-x-[calc(100%+0.5rem)] flex-col overflow-hidden rounded-10 border border-strong bg-card text-primary shadow-2xl shadow-black/60 transition-discrete duration-300 ease-out backdrop:bg-black/60 backdrop:opacity-0 backdrop:transition-opacity backdrop:duration-300 open:flex open:translate-x-0 open:backdrop:opacity-100 motion-safe:transition-[translate,display,overlay] starting:open:translate-x-[calc(100%+0.5rem)] starting:open:backdrop:opacity-0"
    >
      <header className="flex shrink-0 items-start justify-between gap-4 border-b border-default px-6 py-4">
        <div className="min-w-0">{header}</div>
        <CloseButton onClick={onClose} />
      </header>
      <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto overscroll-contain scheme-dark">{children}</div>
    </dialog>
  );
}
