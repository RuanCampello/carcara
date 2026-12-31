import type { ReactNode } from "react";
import { Money } from "@/components/money";
import { localToday } from "@/lib/day";
import { formatDate, formatDecimal, formatQuantity, formatReais, formatShortDate } from "@/lib/format";
import { byAssetAndDay, kindLabels, nameOf, sumNet, type Payment } from "./income";

const UPCOMING = 6;

export function MonthSummary({ paid, payments }: { paid: Payment[]; payments: Payment[] }) {
  const today = localToday();
  const received = sumNet(paid.filter(({ pay_date }) => pay_date! <= today));
  const total = sumNet(paid);
  const upcoming = byAssetAndDay(
    payments.filter(({ pay_date }) => pay_date === null || pay_date > today),
  )
    // the ones still without a day come last
    .sort((a, b) => (a.date ?? "9999").localeCompare(b.date ?? "9999"));

  return (
    <>
      <p className="pt-5 text-secondary">Total do mês</p>
      <p className="pt-2 pb-3 text-title tabular-nums">
        <Money>{formatReais(total)}</Money>
      </p>
      <dl>
        <Row label="Já recebido">{formatReais(received)}</Row>
        <Row label="Previsto">{formatReais(total - received)}</Row>
      </dl>
      {upcoming.length > 0 && (
        <>
          <h3 className="pt-5 pb-3 text-section">Próximos</h3>
          <dl>
            {upcoming.slice(0, UPCOMING).map(({ name, date, net }) => (
              <Row
                key={`${date} ${name}`}
                label={`${date ? formatShortDate(date) : "Sem data"}  ${name}`}
              >
                {formatReais(net)}
              </Row>
            ))}
          </dl>
        </>
      )}
    </>
  );
}

export function DayDetail({
  date,
  paid,
  recorded,
  onClose,
}: {
  date: string;
  paid: Payment[];
  recorded: Payment[];
  onClose: () => void;
}) {
  return (
    <>
      <header className="sticky top-0 z-10 flex items-center justify-between bg-card pt-5 pb-3">
        <h3 className="text-section">{formatDate(date)}</h3>
        <button
          type="button"
          onClick={onClose}
          className="cursor-pointer text-caption font-medium text-accent"
        >
          Ver o mês
        </button>
      </header>
      {paid.map((payment, index) => (
        <Detail key={index} payment={payment} title={kindLabels[payment.kind]}>
          {Number(payment.tax) > 0 && <Row label="Imposto retido">{formatReais(Number(payment.tax))}</Row>}
          <Row label="Você recebe">{formatReais(payment.net)}</Row>
        </Detail>
      ))}
      {recorded.map((payment, index) => (
        <Detail key={index} payment={payment} title={`Data com de ${kindLabels[payment.kind]}`}>
          <dd className="border-t border-default py-2.5 text-secondary">
            {payment.settled
              ? "Pago depois, em dia não informado"
              : payment.pay_date
                ? `Pagamento em ${formatDate(payment.pay_date)}`
                : "Pagamento ainda sem data"}
          </dd>
        </Detail>
      ))}
    </>
  );
}

function Detail({
  payment,
  title,
  children,
}: {
  payment: Payment;
  title: string;
  children: ReactNode;
}) {
  return (
    <div className="pb-4 motion-safe:animate-unfold">
      <p className="font-semibold">{nameOf(payment)}</p>
      <p className="text-caption text-secondary last-of-type:pb-2.5">{title}</p>
      {payment.per_unit !== null && (
        <p className="pb-2.5 text-caption text-secondary tabular-nums">
          <Money mask="••••">{formatQuantity(Number(payment.quantity))}</Money> × R${" "}
          {formatDecimal(Number(payment.per_unit))}
        </p>
      )}
      <dl>{children}</dl>
    </div>
  );
}

function Row({ label, children }: { label: string; children: string }) {
  return (
    <div className="flex justify-between gap-3 border-t border-default py-2.5 tabular-nums">
      <dt className="truncate whitespace-pre text-secondary">{label}</dt>
      <dd className="font-semibold">
        <Money>{children}</Money>
      </dd>
    </div>
  );
}
