import { FileXlsIcon } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { Money } from "@/components/money";
import { formatDate, formatReais } from "@/lib/format";
import { AgreementFields, draftAgreement, parseAgreement, type AgreementDraft } from "./agreement";
import { importStatement, type ImportReport, type TitleAnswer, type UnansweredTitle } from "./api";
import { products } from "./types";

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
  const [drafts, setDrafts] = useState<Record<string, AgreementDraft>>({});
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const titles = report?.titles ?? [];
  const answers = titles.flatMap(({ code, issuer, applied_on }): TitleAnswer[] => {
    const agreement = parseAgreement(drafts[code] ?? draftAgreement(shortIssuer(issuer)), applied_on);
    return agreement ? [{ code, ...agreement }] : [];
  });

  const send = async (file: File, preview: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const sent = await importStatement(file, preview, preview ? [] : answers);
      if (sent === null) {
        setError(
          preview
            ? "Este não é um extrato de negociação ou de movimentação em Excel da B3."
            : "O arquivo não foi aceito. Confira o que você preencheu.",
        );
      } else if (preview) {
        setReport(sent);
      } else {
        await revalidate();
        if (sent.uncovered_tickers.length === report?.uncovered_tickers.length) {
          onClose();
          return;
        }
        // only found out once the titles were answered
        setReport({ ...sent, added: 0, titles: [] });
        setError(`Importado, menos ${sent.uncovered_tickers.join(", ")}.`);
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
    setDrafts({});
    send(file, true);
  };

  const news = report ? report.added + report.lending : 0;
  const ready = report !== null && (news > 0 || answers.length > 0);

  return (
    <Dialog title="Importar da B3" className="w-120" onClose={onClose}>
      <DialogForm onSubmit={() => file && ready && !busy && send(file, false)}>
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
            Negociação para ações, FIIs e ETFs
            <br />
            Movimentação para renda fixa, Tesouro e aluguel de ações
          </span>
          <span className="text-caption text-secondary">investidor.b3.com.br › Extratos › Excel</span>
          <input
            type="file"
            accept=".xlsx"
            className="sr-only"
            onChange={(event) => choose(event.target.files?.[0])}
          />
        </label>
        {report && <Preview report={report} />}
        {titles.length > 0 && (
          <section className="flex flex-col gap-3 motion-safe:animate-unfold">
            <h3 className="font-semibold">Complete o que a B3 não informa</h3>
            <p className="text-caption text-secondary">
              O que ficar em branco não é importado. Deixe assim o que você já lançou.
            </p>
            {titles.map((title) => (
              <Title
                key={title.code}
                title={title}
                draft={drafts[title.code] ?? draftAgreement(shortIssuer(title.issuer))}
                onChange={(draft) => setDrafts((drafts) => ({ ...drafts, [title.code]: draft }))}
              />
            ))}
          </section>
        )}
        <DialogError>{error}</DialogError>
        <DialogActions
          confirm={news > 0 && titles.length === 0 ? `Importar ${news}` : "Importar"}
          disabled={!ready}
          busy={busy}
          onCancel={onClose}
        />
      </DialogForm>
    </Dialog>
  );
}

function Title({
  title: { code, product, applied_on, amount },
  draft,
  onChange,
}: {
  title: UnansweredTitle;
  draft: AgreementDraft;
  onChange: (draft: AgreementDraft) => void;
}) {
  return (
    <div className="flex flex-col gap-4 rounded-6 border border-default bg-app/40 p-4">
      <header className="flex justify-between gap-4 tabular-nums">
        <div>
          <h4 className="font-semibold">{products[product].label}</h4>
          <p className="text-caption text-secondary">{code}</p>
        </div>
        <div className="text-right">
          <p className="font-semibold">
            <Money>{formatReais(Number(amount))}</Money>
          </p>
          <p className="text-caption text-secondary">{formatDate(applied_on)}</p>
        </div>
      </header>
      <AgreementFields
        legend={`Rendimento de ${code}`}
        draft={draft}
        appliedOn={applied_on}
        onChange={onChange}
      />
    </div>
  );
}

function Preview({ report }: { report: ImportReport }) {
  const { added, lending, known, derivatives, listed, since, earlier_sales, earlier } = report;
  const { unknown_tickers, uncovered_tickers, typed, unrecognised } = report;
  const missing = [...new Set([...earlier, ...uncovered_tickers])];

  return (
    <div className="flex flex-col gap-3 motion-safe:animate-unfold">
      <dl className="tabular-nums">
        <Row label="Lançamentos novos">{added}</Row>
        {lending > 0 && <Row label="Aluguéis de ações novos">{lending}</Row>}
        {known > 0 && <Row label="Já registrados">{known}</Row>}
        {listed > 0 && <Row label="De ações e FIIs, que vêm da Negociação">{listed}</Row>}
        {derivatives > 0 && <Row label="Opções e termo, ignorados">{derivatives}</Row>}
        {earlier_sales > 0 && <Row label="Vendas sem a compra, ignoradas">{earlier_sales}</Row>}
        {unknown_tickers.length > 0 && (
          <Row label="Ativos não encontrados">{unknown_tickers.join(", ")}</Row>
        )}
        {unrecognised.length > 0 && (
          <Row label="Movimentações ignoradas">{unrecognised.join(", ")}</Row>
        )}
      </dl>
      {missing.length > 0 && since && (
        <Warning title={`Faltam compras de antes de ${formatDate(since)}`}>
          Importe primeiro o extrato do período anterior e depois este de novo: {missing.join(", ")}.
        </Warning>
      )}
      {typed.length > 0 && (
        <Warning title="Confira para não duplicar">
          Já há lançamentos digitados neste período que não estão no arquivo: {typed.join(", ")}.
        </Warning>
      )}
    </div>
  );
}

function Warning({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="rounded-6 border border-strong bg-raised px-3.5 py-2.5">
      <p className="font-semibold">{title}</p>
      <p className="text-caption text-secondary">{children}</p>
    </div>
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

/** turns "BANCO INTER S/A" into "Banco Inter", and names a broker by what comes before what it does */
function shortIssuer(name: string) {
  return name
    .replace(/\s+(S[./]?A\.?|LTDA\.?|DISTRIBUIDORA|CORRETORA|DTVM|CCTVM)(\s.*)?$/i, "")
    .toLowerCase()
    .replace(/(^|\s)\p{L}/gu, (initial) => initial.toUpperCase())
    .slice(0, 60);
}
