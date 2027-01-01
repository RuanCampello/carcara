import { startOf } from "@/features/dashboard/returns";
import type { AssetClass, Past } from "./api";

/** some classes together at the end of a day, told like the portfolio */
type Day = { on: string; value: number; flow: number; growth: number; cdi: number };

/** since the first purchase in any of them */
export function daysOf({ dates, cdi, classes }: Past, chosen: AssetClass[]): Day[] {
  const parts = chosen.flatMap((one) => (classes[one] ? [classes[one]] : []));
  const first = dates.findIndex((_, index) => parts.some((days) => days[index].bought > 0));
  if (first < 0) return [];

  let growth = 1;
  let before = 0;
  return dates.slice(first).map((on, index) => {
    const day = { value: 0, bought: 0, received: 0 };
    for (const days of parts) {
      const part = days[first + index];
      day.value += part.value;
      day.bought += part.bought;
      day.received += part.received;
    }
    // the same as `time_weighted` in the server
    const invested = before + day.bought;
    if (invested > 0) growth *= (day.value + day.received) / invested;
    before = day.value;
    return { on, value: day.value, flow: day.bought - day.received, growth, cdi: cdi[first + index] };
  });
}

/** the last 12 months, or all of them when there are fewer */
export function lastYear(days: Day[]) {
  return days.length > 0 ? days.slice(Math.max(0, startOf(days, 12))) : days;
}
