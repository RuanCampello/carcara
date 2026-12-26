import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";

/** less room than this below what opened it, and it opens above */
const ROOM = 340;
/** kept free at the sides of the window */
const MARGIN = 8;

/**
 * a panel that opens next to `anchor` from any button with `opens` on it
 * the browser closes it on Escape or on a click elsewhere, even inside a dialog
 */
export function usePopup<Anchor extends HTMLElement>() {
  const id = useId();
  const anchor = useRef<Anchor>(null);
  const popup = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);

  return {
    anchor,
    open,
    opens: { type: "button", popoverTarget: id, "aria-expanded": open } as const,
    close: () => popup.current?.hidePopover(),
    popup: { id, ref: popup, anchor, open, onOpenChange: setOpen },
  };
}

export function Popup({
  id,
  ref,
  anchor,
  open,
  onOpenChange,
  width,
  className,
  children,
}: {
  id: string;
  ref: RefObject<HTMLDivElement | null>;
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** at least that of what opens it, or else as wide as what is inside */
  width?: number;
  className: string;
  children: ReactNode;
}) {
  useLayoutEffect(() => {
    if (!open || !ref.current || !anchor.current) return;
    const { left } = anchor.current.getBoundingClientRect();
    const end = innerWidth - ref.current.offsetWidth - MARGIN;
    ref.current.style.left = `${Math.max(Math.min(left, end), MARGIN)}px`;
  }, [open, ref, anchor]);

  useEffect(() => {
    if (!open) return;
    const close = () => ref.current?.hidePopover();
    const onScroll = ({ target }: Event) => {
      if (target instanceof Node && !ref.current?.contains(target)) close();
    };
    addEventListener("scroll", onScroll, true);
    addEventListener("resize", close);
    return () => {
      removeEventListener("scroll", onScroll, true);
      removeEventListener("resize", close);
    };
  }, [open, ref]);

  return (
    <div
      ref={ref}
      id={id}
      popover="auto"
      onBeforeToggle={({ target, currentTarget: { style }, newState }) => {
        if (target !== ref.current || newState !== "open" || !anchor.current) return;
        const { left, top, bottom, width: anchorWidth } = anchor.current.getBoundingClientRect();
        const above = innerHeight - bottom < ROOM && top > innerHeight - bottom;
        style.width = width ? `${width}px` : "max-content";
        style.minWidth = `${anchorWidth}px`;
        style.maxWidth = `${innerWidth - 2 * MARGIN}px`;
        style.left = `${left}px`;
        style.top = above ? "auto" : `${bottom + 6}px`;
        style.bottom = above ? `${innerHeight - top + 6}px` : "auto";
      }}
      onToggle={({ target, newState }) => {
        if (target === ref.current) onOpenChange(newState === "open");
      }}
      className={`fixed inset-auto m-0 rounded-10 border border-strong bg-raised text-body text-primary shadow-xl shadow-black/40 motion-safe:open:animate-unfold ${className}`}
    >
      {open && children}
    </div>
  );
}
