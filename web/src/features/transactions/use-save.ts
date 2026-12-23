import { useState } from "react";
import { useRevalidator } from "react-router";

/** sends a trade, then closes the window or tells why it was not saved */
export function useSave(refusal: string, onClose: () => void) {
  const { revalidate } = useRevalidator();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async (send: () => Promise<number>) => {
    if (saving) return;
    setSaving(true);
    setError(null);
    try {
      const status = await send();
      if (status !== 422) await revalidate();
      if (status === 201 || status === 204) {
        onClose();
        return;
      }
      setError(status === 404 ? "Este lançamento não existe mais." : refusal);
    } catch {
      setError("Não foi possível salvar. Tente de novo.");
    }
    setSaving(false);
  };

  return { saving, error, save };
}
