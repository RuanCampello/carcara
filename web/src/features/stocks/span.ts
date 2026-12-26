import { months } from "@/lib/format";
import type { Day } from "./api";

export const spans = { "1": "1A", "5": "5A", "10": "10A", all: "Máx." };

export type Span = keyof typeof spans;

/** the days of the last years, starting on `since` when it is later */
export function daysOf(days: Day[], span: Span, since = "") {
  const last = days[days.length - 1]?.on ?? "";
  const start =
    span === "all" ? "" : `${Number(last.slice(0, 4)) - Number(span)}${last.slice(4)}`;
  const from = start > since ? start : since;
  return days.filter(({ on }) => on >= from);
}

/** how far each day is into the period, in percent, as the older ones are a week apart */
export function placesOf(days: Day[]) {
  const times = days.map(({ on }) => Date.parse(on));
  const [first, last] = [times[0], times[times.length - 1]];
  return times.map((time) => ((time - first) / (last - first || 1)) * 100);
}

/** some days for the axis, evenly spread and away from its ends: months of a year, or else years */
export function axisOf(days: Day[], span: Span) {
  const starts = days.flatMap(({ on }, index) => {
    const before = days[index - 1]?.on;
    const length = span === "1" ? 7 : 4;
    if (!before || on.slice(0, length) === before.slice(0, length)) return [];
    const label = span === "1" ? months[Number(on.slice(5, 7)) - 1] : on.slice(0, 4);
    return [{ index, label }];
  });
  const places = placesOf(days);
  const every = Math.ceil(starts.length / 6);
  return starts
    .filter((_, index) => (starts.length - 1 - index) % every === 0)
    .filter(({ index }) => places[index] > 4 && places[index] < 97);
}
