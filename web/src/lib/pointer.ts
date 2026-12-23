import type { PointerEvent } from "react";

/** which of `count` points spread over the whole width is closest to the pointer */
export function nearestPoint({ currentTarget, clientX }: PointerEvent<HTMLElement>, count: number) {
  const { left, width } = currentTarget.getBoundingClientRect();
  const place = Math.min(Math.max((clientX - left) / width, 0), 1);
  return Math.round(place * (count - 1));
}
