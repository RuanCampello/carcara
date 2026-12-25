/** stands where something will be once it is loaded */
export function Skeleton({ className }: { className: string }) {
  return <span aria-hidden className={`block rounded-3 bg-raised motion-safe:animate-pulse ${className}`} />;
}
