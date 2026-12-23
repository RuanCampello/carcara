import type { Score } from "./score";

export function ScoreBar({ score: { value, max }, className }: { score: Score; className: string }) {
  return (
    <span aria-hidden className={`inline-block h-2 rounded-3 bg-track ${className}`}>
      <span
        style={{ width: `${(value / max) * 100}%` }}
        className="block h-full rounded-3 bg-accent motion-safe:animate-grow motion-safe:transition-[width] motion-safe:duration-300"
      />
    </span>
  );
}
