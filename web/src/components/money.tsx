/** an amount that turns into dots, always the same number of them, while values are hidden */
export function Money({ mask = "R$\u00a0••••", children }: { mask?: string; children: string }) {
  return (
    <>
      <span className="group-data-[values=hidden]/app:hidden">{children}</span>
      <span className="hidden group-data-[values=hidden]/app:inline">{mask}</span>
    </>
  );
}
