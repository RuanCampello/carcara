import { FileArrowUpIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { restoreBackup, type RestoreReport } from "./api";

export function RestoreBackup({ className }: { className: string }) {
  const [open, setOpen] = useState(false);

  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className={className}>
        <FileArrowUpIcon size={16} weight="bold" />
        Restaurar
      </button>
      {open && <RestoreDialog onClose={() => setOpen(false)} />}
    </>
  );
}

/** shows what a backup has before it replaces anything */
function RestoreDialog({ onClose }: { onClose: () => void }) {
  const { revalidate } = useRevalidator();
  const [file, setFile] = useState<File | null>(null);
  const [report, setReport] = useState<RestoreReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const send = async (file: File, preview: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const report = await restoreBackup(file, preview);
      if (report === null) {
        setError("Este não é um backup do Carcará.");
      } else if (preview) {
        setReport(report);
      } else {
        await revalidate();
        onClose();
        return;
      }
    } catch {
      setError("Não foi possível ler o arquivo. Tente de novo.");
    }
    setBusy(false);
  };

  const choose = (file: File | undefined) => {
    if (!file || busy) return;
    setFile(file);
    setReport(null);
    send(file, true);
  };

  const ready = report !== null && report.unknown_assets.length === 0;

  return (
    <Dialog title="Restaurar backup" className="w-120" onClose={onClose}>
      <DialogForm onSubmit={() => file && ready && !busy && send(file, false)}>
        <label
          onDragOver={(event) => event.preventDefault()}
          onDrop={(event) => {
            event.preventDefault();
            choose(event.dataTransfer.files[0]);
          }}
          className="flex cursor-pointer flex-col items-center gap-2 rounded-6 border border-dashed border-strong bg-app px-4 py-7 text-center transition-colors hover:border-accent has-focus-visible:border-accent"
        >
          <FileArrowUpIcon size={28} className="text-accent" />
          <span className="max-w-full truncate font-semibold">
            {file?.name ?? "Escolha ou solte o carcara.json aqui"}
          </span>
          <input
            type="file"
            accept=".json"
            className="sr-only"
            onChange={(event) => choose(event.target.files?.[0])}
          />
        </label>
        {report && (
          <dl className="tabular-nums motion-safe:animate-unfold">
            <Row label="Lançamentos">{report.trades}</Row>
            <Row label="Critérios">{report.criteria}</Row>
            {report.unknown_assets.length > 0 && (
              <Row label="Ativos não encontrados">{report.unknown_assets.join(", ")}</Row>
            )}
            {report.unknown_events.length > 0 && (
              <Row label="Bonificações não encontradas">{report.unknown_events.join(", ")}</Row>
            )}
          </dl>
        )}
        {ready && <DialogError>Tudo o que está registrado hoje será substituído.</DialogError>}
        <DialogError>{error}</DialogError>
        <DialogActions confirm="Restaurar" disabled={!ready} busy={busy} onCancel={onClose} />
      </DialogForm>
    </Dialog>
  );
}

function Row({ label, children }: { label: string; children: string | number }) {
  return (
    <div className="flex justify-between gap-6 border-t border-default py-2.5">
      <dt className="shrink-0 text-secondary">{label}</dt>
      <dd className="text-right font-semibold">{children}</dd>
    </div>
  );
}
