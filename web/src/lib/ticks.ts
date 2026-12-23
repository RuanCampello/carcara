/** round steps that cover everything, the first at or below the lowest and the last at or above the highest */
export function ticksFor(lowest: number, highest: number, smallestStep: number) {
  const rough = Math.max((highest - lowest) / 6, smallestStep);
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = ([1, 2, 5].find((nice) => nice * power >= rough) ?? 10) * power;
  const first = Math.floor(lowest / step + 1e-9);
  const last = Math.max(Math.ceil(highest / step - 1e-9), first + 1);
  return Array.from({ length: last - first + 1 }, (_, index) => (first + index) * step);
}

/** how far down the chart a value goes, from 0 at the last tick to 100 at the first */
export function depthOn(ticks: number[]) {
  const [bottom, top] = [ticks[0], ticks[ticks.length - 1]];
  return (value: number) => ((top - value) / (top - bottom)) * 100;
}
