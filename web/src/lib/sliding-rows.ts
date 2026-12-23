import { useLayoutEffect, useRef, type CSSProperties } from "react";

const TIMING = { duration: 250, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" };

/** slides the rows of a table to their new place, and its frame to the new height, when rows come or go */
export function useSlidingRows() {
  const table = useRef<HTMLTableElement>(null);
  const tops = useRef(new WeakMap<HTMLTableRowElement, number>());
  const height = useRef<number>(null);

  useLayoutEffect(() => {
    const frame = table.current?.parentElement;
    if (!table.current || !frame) return;
    const animates = !matchMedia("(prefers-reduced-motion: reduce)").matches;

    for (const row of table.current.rows) {
      const top = row.offsetTop;
      const before = tops.current.get(row);
      tops.current.set(row, top);
      if (animates && before !== undefined && before !== top) {
        row.animate({ transform: [`translateY(${before - top}px)`, "none"] }, TIMING);
      }
    }

    const before = height.current;
    const borders = frame.offsetHeight - frame.clientHeight;
    height.current = table.current.offsetHeight + borders;
    if (animates && before !== null && before !== height.current) {
      frame.animate({ height: [`${before}px`, `${height.current}px`] }, TIMING);
    }
  });

  return table;
}

/** each row follows the one above, up to a limit so that long groups do not keep anyone waiting */
export function appearsAfter(order: number): CSSProperties {
  return { "--delay": `${Math.min(order, 12) * 30}ms` } as CSSProperties;
}
