/** how much of the portfolio something is today, with what is being bought, and should be */
export function WeightBar({
  today,
  added,
  ideal,
  scale,
}: {
  today: number;
  added: number;
  ideal: number;
  scale: number;
}) {
  const percent = (share: number) => `${scale > 0 ? (share / scale) * 100 : 0}%`;
  const moves = "motion-safe:transition-[width,left] motion-safe:duration-300";

  return (
    <div aria-hidden className="relative h-2.5 rounded-3 bg-track">
      <div className="flex h-full gap-0.5">
        <div style={{ width: percent(today) }} className={`rounded-3 bg-accent-45 ${moves}`} />
        {added > 0 && (
          <div style={{ width: percent(added) }} className={`rounded-3 bg-inverse ${moves}`} />
        )}
      </div>
      <div style={{ left: percent(ideal) }} className={`absolute -inset-y-1 rounded-full border-l-3 border-accent outline outline-(--bg-card) ${moves}`} />
    </div>
  );
}
