import { useState } from "react";

/** runs a request that answers why it was refused, and goes on when it was not */
export function useSubmit(onDone: () => unknown) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (send: () => Promise<string | null>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const refusal = await send();
      if (refusal === null) await onDone();
      setError(refusal);
    } catch {
      setError("Não foi possível falar com o servidor.");
    }
    setBusy(false);
  };

  return { busy, error, clear: () => setError(null), submit };
}
