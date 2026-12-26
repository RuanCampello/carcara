import type { PointerEvent } from "react";

/** which of `count` points spread over the whole width is closest to the pointer */
export function nearestPoint({ currentTarget, clientX }: PointerEvent<HTMLElement>, count: number) {
  return Math.round(placeOf(currentTarget, clientX) * (count - 1));
}

/** the same for points at any `places`, in percent and in order */
export function nearestPlace(
  { currentTarget, clientX }: PointerEvent<HTMLElement>,
  places: number[],
) {
  const place = placeOf(currentTarget, clientX) * 100;
  const after = places.findIndex((other) => other >= place);
  if (after === -1) return places.length - 1;
  return after > 0 && place - places[after - 1] < places[after] - place ? after - 1 : after;
}

/** how close to a mark the pointer has to be for the mark to win over the points around it, in pixels */
const REACH = 14;

/** the mark next to the pointer, if any, given how far along each one is, in percent */
export function markNear(
  { currentTarget, clientX }: PointerEvent<HTMLElement>,
  marks: { index: number; place: number }[],
) {
  const { width } = currentTarget.getBoundingClientRect();
  const pointer = placeOf(currentTarget, clientX) * width;
  let nearest: { index: number; distance: number } | undefined;
  for (const { index, place } of marks) {
    const distance = Math.abs((place / 100) * width - pointer);
    if (distance <= REACH && distance < (nearest?.distance ?? Infinity)) nearest = { index, distance };
  }
  return nearest?.index;
}

function placeOf(element: HTMLElement, clientX: number) {
  const { left, width } = element.getBoundingClientRect();
  return Math.min(Math.max((clientX - left) / width, 0), 1);
}
