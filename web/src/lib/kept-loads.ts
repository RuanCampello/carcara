import type { DataRouter, LoaderFunction, LoaderFunctionArgs } from "react-router";

/** the last data of each screen, by its path */
const kept = new Map<string, unknown>();
let navigating = false;
/** whether the current screen was opened with kept data */
let stale = false;
let refreshing = false;

/** opens a screen with the data of its last visit, which `refreshKept` then brings up to date */
export function keepLoad(path: string, load: LoaderFunction): LoaderFunction {
  return async (args: LoaderFunctionArgs) => {
    const last = kept.get(path);
    if (navigating && last !== undefined) {
      stale = true;
      return last;
    }
    // asked for after a change, which the other screens may show too
    if (!navigating && !refreshing) kept.clear();

    try {
      const data = await load(args);
      if (data instanceof Response || args.request.signal.aborted) return data;
      // the same object keeps the charts from being drawn again
      const current = JSON.stringify(data) === JSON.stringify(last) ? last : data;
      kept.set(path, current);
      return current;
    } catch (error) {
      if (refreshing && last !== undefined) return last;
      throw error;
    }
  };
}

/** whether a screen opens at once, instead of after loading */
export function isKept(path: string) {
  return kept.has(path);
}

export function refreshKept(router: DataRouter) {
  router.subscribe(({ navigation, location }) => {
    navigating = navigation.state !== "idle";
    // whoever signs in next may be someone else
    if (location.pathname === "/login") kept.clear();
    if (navigating || !stale) return;

    stale = false;
    setTimeout(async () => {
      refreshing = true;
      await router.revalidate();
      refreshing = false;
    });
  });
}
