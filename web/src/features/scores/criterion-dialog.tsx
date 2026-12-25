import { useState } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { Choices, Field } from "@/components/fields";
import type { AssetClass } from "@/features/positions/api";
import { createCriteria, deleteCriterion, updateCriterion, type Criterion } from "./api";

const weights = { "1": "1", "2": "2", "3": "3", "4": "4", "5": "5" };

export function CriterionDialog({
  assetClass,
  editing,
  onClose,
}: {
  assetClass: AssetClass;
  editing: Criterion | null;
  onClose: () => void;
}) {
  const { revalidate } = useRevalidator();
  const [label, setLabel] = useState(editing?.label ?? "");
  const [weight, setWeight] = useState(String(editing?.weight ?? 1) as keyof typeof weights);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const send = async (request: () => Promise<void>) => {
    if (saving) return;
    setSaving(true);
    setError(null);
    try {
      await request();
      await revalidate();
      onClose();
    } catch {
      setError("Não foi possível salvar. Tente de novo.");
      setSaving(false);
    }
  };

  const save = () => {
    const wording = { label: label.trim(), weight: Number(weight) };
    if (wording.label === "") return;
    return send(() =>
      editing
        ? updateCriterion({ ...editing, ...wording })
        : createCriteria([{ class: assetClass, ...wording }]),
    );
  };

  return (
    <Dialog title={editing ? "Editar critério" : "Novo critério"} className="w-120" onClose={onClose}>
      <DialogForm onSubmit={save}>
        <Field
          label="Uma pergunta de sim ou não"
          placeholder="Lucro em 5 anos seguidos"
          autoFocus
          maxLength={60}
          value={label}
          onChange={(event) => setLabel(event.target.value)}
        />
        <Choices
          legend="Peso na nota"
          showLegend
          options={weights}
          value={weight}
          onChange={setWeight}
        />

        <DialogError>{error}</DialogError>

        <div className="flex items-center justify-between">
          {editing && (
            <button
              type="button"
              disabled={saving}
              onClick={() => send(() => deleteCriterion(editing.id))}
              className="h-9 cursor-pointer text-secondary hover:text-primary transition-colors"
            >
              Apagar critério
            </button>
          )}
          <div className="ml-auto">
            <DialogActions
              confirm="Salvar"
              disabled={label.trim() === ""}
              busy={saving}
              onCancel={onClose}
            />
          </div>
        </div>
      </DialogForm>
    </Dialog>
  );
}
