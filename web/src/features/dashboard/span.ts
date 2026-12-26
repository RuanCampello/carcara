import { months } from "@/lib/format";
import type { Snapshot } from "./api";
import { startOf } from "./returns";

export const spans = { "1": "1M", "3": "3M", "6": "6M", "12": "1A", "24": "2A", all: "Tudo" };

export type Span = keyof typeof spans;

/** the days of a span after the one whose close it grew from, or every day when there is none before */
export function sliceSpan(history: Snapshot[], span: Span) {
  const start = span === "all" ? -1 : startOf(history, Number(span));
  return { before: start === -1 ? null : history[start], days: history.slice(start + 1) };
}

/** for the axis of a chart of the span */
export function spanLabel(date: string, span: Span) {
  const [year, month, day] = date.split("-");
  const name = months[Number(month) - 1];
  return span === "1" || span === "3" ? `${Number(day)} ${name}` : `${name} ${year.slice(2)}`;
}
