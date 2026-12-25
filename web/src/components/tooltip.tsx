/** explains the `group/tip relative` element it is in, once that is hovered, focused or tapped */
export function Tooltip({ id, children }: { id: string; children: string }) {
  return (
    <span
      role="tooltip"
      id={id}
      className="pointer-events-none invisible absolute top-full left-1/2 z-10 mt-2 w-48 -translate-x-1/2 -translate-y-1 rounded-6 border border-strong bg-raised px-3 py-2.5 text-caption text-pretty text-primary opacity-0 shadow-xl shadow-black/40 group-hover/tip:visible group-hover/tip:translate-y-0 group-hover/tip:opacity-100 group-hover/tip:delay-150 group-focus-visible/tip:visible group-focus-visible/tip:translate-y-0 group-focus-visible/tip:opacity-100 motion-safe:transition-[opacity,translate,visibility] motion-safe:duration-150 sm:w-60 pointer-coarse:group-focus/tip:visible pointer-coarse:group-focus/tip:translate-y-0 pointer-coarse:group-focus/tip:opacity-100"
    >
      <span className="absolute bottom-full left-1/2 size-2.5 -translate-x-1/2 translate-y-1/2 rotate-45 rounded-tl-3 border-t border-l border-strong bg-raised" />
      {children}
    </span>
  );
}
