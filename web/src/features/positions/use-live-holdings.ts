import { useEffect, useState } from "react";
import { fetchHoldings, type Holding } from "./api";

/** how long the server keeps the prices of the coins */
const MINUTE = 60_000;

/** keeps the holdings up to date while there are coins among them and the page is being looked at */
export function useLiveHoldings(loaded: Holding[]) {
  const [refreshed, setRefreshed] = useState({ loaded, holdings: loaded });
  const holdings = refreshed.loaded === loaded ? refreshed.holdings : loaded;
  const live = loaded.some(({ asset }) => asset.class === "crypto");

  useEffect(() => {
    if (!live) return;
    const controller = new AbortController();
    const refresh = () => {
      if (document.hidden) return;
      fetchHoldings(controller.signal).then(
        (holdings) => setRefreshed({ loaded, holdings }),
        // what is shown is still good until the next try
        () => {},
      );
    };
    const timer = setInterval(refresh, MINUTE);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      controller.abort();
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [live, loaded]);

  return holdings;
}
