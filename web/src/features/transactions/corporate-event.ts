import type { CorporateEvent } from "./api";

export const eventLabels: Record<CorporateEvent["kind"], string> = {
  split: "Desdobramento",
  reverse_split: "Grupamento",
  bonus: "Bonificação",
};

/** no public source tells what the bonus was declared to be worth */
export function lacksCost({ kind, declared_cost }: CorporateEvent) {
  return kind === "bonus" && declared_cost === null;
}

/** whether the user may tell something about it, and whether they still have not */
export function completion(event: CorporateEvent): "none" | "missing" | "done" {
  const asked = [
    ...(Number(event.leftover) > 0 ? [event.auctioned] : []),
    ...(lacksCost(event) ? [event.unit_cost] : []),
  ];
  if (asked.length === 0) return "none";
  return asked.includes(null) ? "missing" : "done";
}
