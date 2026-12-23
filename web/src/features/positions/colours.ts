export type Palette = "variable" | "fixed" | "crypto";

/** from the largest subclass to the smallest, each with the text colour that reads well on it */
const fades: Record<Palette, string[]> = {
  variable: [
    "bg-accent text-on-accent",
    "bg-accent-70 text-primary",
    "bg-accent-45 text-primary",
    "bg-accent-45/75 text-primary",
    "bg-accent-45/50 text-primary",
  ],
  fixed: [
    "bg-class-fixed-post text-on-accent",
    "bg-class-fixed-pre text-on-accent",
    "bg-class-fixed-inflation text-on-accent",
  ],
  crypto: ["bg-class-crypto text-primary"],
};

export function colourBySize(palette: Palette, rank: number) {
  return fades[palette][rank];
}
