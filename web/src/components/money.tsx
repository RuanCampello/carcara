import type { ReactNode } from "react";

/** an amount that disappears when the user hides values in the header */
export function Money({ children }: { children: ReactNode }) {
  return <span className="group-data-[values=hidden]/app:invisible">{children}</span>;
}
