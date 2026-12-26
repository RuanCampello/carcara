import { useEffect, useRef } from "react";

const DELAY = 300;
const GAP = 8;

/** shows the `data-tip` of whatever is hovered or focused, above everything else on the page */
export function Tooltip() {
  const popup = useRef<HTMLDivElement>(null);
  const text = useRef<HTMLSpanElement>(null);

  useEffect(() => {
    let anchor: Element | null = null;
    let timer = 0;

    const hide = () => {
      clearTimeout(timer);
      if (popup.current?.matches(":popover-open")) popup.current.hidePopover();
      document.querySelector("[aria-describedby=tooltip]")?.removeAttribute("aria-describedby");
    };
    const show = () => {
      const tip = anchor?.getAttribute("data-tip");
      if (!anchor?.isConnected || !tip || !popup.current || !text.current) return;
      const { left, right, top, bottom, clipped } = placeOf(anchor);
      if (tip === anchor.textContent && !clipped) return;

      text.current.textContent = tip;
      popup.current.showPopover();
      anchor.setAttribute("aria-describedby", "tooltip");
      const { offsetWidth: width, offsetHeight: height, style, dataset } = popup.current;
      const middle = (left + right) / 2;
      // unlike `innerWidth`, without the place kept for the scrollbar
      const page = document.documentElement.getBoundingClientRect().width;
      const start = Math.max(Math.min(middle - width / 2, page - width - GAP), GAP);
      const above = bottom + GAP + height > innerHeight;
      dataset.above = String(above);
      style.left = `${start}px`;
      style.top = `${above ? top - GAP - height : bottom + GAP}px`;
      style.setProperty("--arrow", `${middle - start}px`);
    };
    const moveTo = (target: EventTarget | null, delay: number) => {
      const next = target instanceof Element ? target.closest("[data-tip]") : null;
      if (next === anchor) return;
      hide();
      anchor = next;
      if (next) timer = setTimeout(show, delay);
    };

    const listeners = new AbortController();
    const options = { signal: listeners.signal, capture: true };
    document.addEventListener(
      "pointerover",
      ({ target, pointerType }) => pointerType !== "touch" && moveTo(target, DELAY),
      options,
    );
    document.documentElement.addEventListener("pointerleave", () => moveTo(null, 0), {
      signal: listeners.signal,
    });
    document.addEventListener(
      "focusin",
      ({ target }) => {
        const tapped = matchMedia("(pointer: coarse)").matches;
        if (target instanceof Element && (tapped || target.matches(":focus-visible"))) {
          moveTo(target, 0);
        }
      },
      options,
    );
    document.addEventListener("focusout", () => moveTo(null, 0), options);
    document.addEventListener("pointerdown", hide, options);
    document.addEventListener("scroll", hide, options);
    document.addEventListener("keydown", ({ key }) => key === "Escape" && hide(), options);
    return () => {
      listeners.abort();
      hide();
    };
  }, []);

  return (
    <div
      ref={popup}
      id="tooltip"
      role="tooltip"
      popover="manual"
      className="group pointer-events-none fixed inset-auto m-0 w-max max-w-60 overflow-visible rounded-6 border border-strong bg-raised px-3 py-2 text-caption text-pretty wrap-break-word whitespace-pre-line text-primary shadow-xl shadow-black/40 motion-safe:transition-opacity motion-safe:duration-150 starting:open:opacity-0"
    >
      <span className="absolute bottom-full left-(--arrow) size-2.5 -translate-x-1/2 translate-y-1/2 rotate-45 rounded-tl-3 border-t border-l border-strong bg-raised group-data-[above=true]:top-full group-data-[above=true]:bottom-auto group-data-[above=true]:-translate-y-1/2 group-data-[above=true]:rotate-225" />
      <span ref={text} />
    </div>
  );
}

/** where the content of an element is seen, which may be only part of the element or of the content */
function placeOf(anchor: Element) {
  const box = (anchor.closest(".truncate") ?? anchor).getBoundingClientRect();
  const range = document.createRange();
  range.selectNodeContents(anchor);
  const inside = range.getBoundingClientRect();
  const content = inside.width > 0 ? inside : box;

  return {
    left: Math.max(content.left, box.left),
    right: Math.min(content.right, box.right),
    top: box.top,
    bottom: box.bottom,
    clipped: content.right > box.right + 1,
  };
}
