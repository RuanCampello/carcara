import { FileXlsIcon } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { importStatement, type ImportReport } from "./api";

export function ImportTransactions() {
  const [open, setOpen] = useState(false);

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="h-9 cursor-pointer rounded-6 border border-strong px-3.5 font-semibold text-primary transition-colors hover:bg-raised"
      >
        Importar da B3
      </button>
      {open && <ImportDialog onClose={() => setOpen(false)} />}
    </>
  );
}

/** shows what a file would add before anything is saved */
function ImportDialog({ onClose }: { onClose: () => void }) {
  const { revalidate } = useRevalidator();
  const [file, setFile] = useState<File | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const send = async (file: File, preview: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const report = await importStatement(file, preview);
      if (report === null) {
        setError("Este não é o extrato de negociação em Excel da B3.");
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

  return (
    <Dialog title="Importar da B3" className="w-120" onClose={onClose}>
      <DialogForm onSubmit={() => file && report && !busy && send(file, false)}>
        <label
          onDragOver={(event) => event.preventDefault()}
          onDrop={(event) => {
            event.preventDefault();
            choose(event.dataTransfer.files[0]);
          }}
          className="flex cursor-pointer flex-col items-center gap-2 rounded-6 border border-dashed border-strong bg-app px-4 py-7 text-center transition-colors hover:border-accent has-focus-visible:border-accent"
        >
          <FileXlsIcon size={28} className="text-accent" />
          <span className="max-w-full truncate font-semibold">
            {file?.name ?? "Escolha ou solte o extrato aqui"}
          </span>
          <span className="text-caption text-secondary">
            investidor.b3.com.br › Extratos › Negociação › Excel
          </span>
          <input
            type="file"
            accept=".xlsx"
            className="sr-only"
            onChange={(event) => choose(event.target.files?.[0])}
          />
        </label>
        {report && <Preview report={report} />}
        <DialogError>{error}</DialogError>
        <DialogActions
          confirm={report?.added ? `Importar ${report.added}` : "Importar"}
          disabled={!report?.added}
          busy={busy}
          onCancel={onClose}
        />
      </DialogForm>
    </Dialog>
  );
}

function Preview({ report }: { report: ImportReport }) {
  const { added, known, derivatives, earlier_sales, unknown_tickers, uncovered_tickers } = report;

  return (
    <dl className="tabular-nums motion-safe:animate-unfold">
      <Row label="Lançamentos novos">{added}</Row>
      {known > 0 && <Row label="Já registrados">{known}</Row>}
      {derivatives > 0 && <Row label="Opções e termo, ignorados">{derivatives}</Row>}
      {earlier_sales > 0 && (
        <Row label="Vendas de compras antigas, ignoradas">{earlier_sales}</Row>
      )}
      {uncovered_tickers.length > 0 && (
        <Row label="Faltam compras anteriores">{uncovered_tickers.join(", ")}</Row>
      )}
      {unknown_tickers.length > 0 && (
        <Row label="Ativos não encontrados">{unknown_tickers.join(", ")}</Row>
      )}
    </dl>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex justify-between gap-6 border-t border-default py-2.5">
      <dt className="shrink-0 text-secondary">{label}</dt>
      <dd className="text-right font-semibold">{children}</dd>
    </div>
  );
}
