export type Accent = "purple" | "red";

const KEY = "accent";

export function savedAccent(): Accent {
  return localStorage.getItem(KEY) === "red" ? "red" : "purple";
}

/** kept in the browser, so that the right colour is there from the first paint */
export function saveAccent(accent: Accent) {
  localStorage.setItem(KEY, accent);
  applyAccent();
}

export function applyAccent() {
  document.documentElement.dataset.theme = savedAccent();
}
