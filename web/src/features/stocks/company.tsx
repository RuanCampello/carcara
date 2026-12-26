import { formatQuantity, formatShare, formatShortDate } from "@/lib/format";
import type { Stock } from "./api";
import { Card, Fact, REST, shadeOf } from "./card";
import { quarterLabel } from "./indicators";

type About = NonNullable<Stock["about"]>;

const compact = new Intl.NumberFormat("pt-BR", { notation: "compact", maximumFractionDigits: 3 });
/** how many are named, the largest first */
const HOLDERS = 5;
const DOCUMENTS = 5;

/** who owns it, what it is and what it told its shareholders, showing only what is known */
export function Company({ about }: { about: About }) {
  const { shareholders, free_float, documents } = about;
  const facts = [
    { label: "Setor", value: about.subsector },
    { label: "Fundação", value: about.founded_on?.slice(0, 4) },
    { label: "Funcionários", value: about.employees && formatQuantity(about.employees) },
    { label: "Ações emitidas", value: about.shares && compact.format(about.shares) },
    { label: "Em circulação", value: free_float && formatShare(free_float / 100) },
    { label: "Último balanço", value: about.reported_on && quarterLabel(about.reported_on) },
  ].filter(({ value }) => value);

  return (
    <div className="grid gap-4 lg:grid-flow-col lg:auto-cols-fr">
      {shareholders.length > 0 && <Shareholders about={about} />}
      {facts.length > 0 && (
        <Card title="Empresa">
          <dl className="-my-2">
            {facts.map(({ label, value }) => (
              <Fact key={label} label={label}>
                {value}
              </Fact>
            ))}
          </dl>
        </Card>
      )}
      {documents.length > 0 && (
        <Card title="Documentos">
          <ul className="-my-2">
            {documents.slice(0, DOCUMENTS).map(({ url, subject, delivered_on }) => (
              <li key={url} className="border-default not-last:border-b">
                <a
                  href={url}
                  target="_blank"
                  rel="noreferrer"
                  className="group flex items-center gap-4 py-2.5"
                >
                  <span className="w-10 shrink-0 text-secondary tabular-nums">
                    {formatShortDate(delivered_on)}
                  </span>
                  <span data-tip={subject} className="truncate group-hover:underline">
                    {subject}
                  </span>
                </a>
              </li>
            ))}
          </ul>
        </Card>
      )}
    </div>
  );
}

function Shareholders({ about }: { about: About }) {
  const { shareholders, investors, corporate_investors, institutional_investors } = about;
  const named = shareholders
    .slice(0, HOLDERS)
    .map(({ name, percent }, index) => ({ label: name, percent, colour: shadeOf(index) }));
  const rest = 100 - named.reduce((sum, { percent }) => sum + percent, 0);
  const parts =
    rest > 0.05
      ? [...named, { label: "Outros", percent: rest, colour: REST }]
      : named;

  const counts = [
    { label: "Pessoas físicas", count: investors ?? 0 },
    { label: "Empresas", count: corporate_investors ?? 0 },
    { label: "Institucionais", count: institutional_investors ?? 0 },
  ];
  const everyone = counts.reduce((sum, { count }) => sum + count, 0);

  return (
    <Card title="Acionistas">
      <div aria-hidden className="flex h-3 gap-0.5">
        {parts.map(({ label, percent, colour }) => (
          <span
            key={label}
            style={{ flexGrow: percent }}
            data-tip={`${label}: ${formatShare(percent / 100)}`}
            className={`min-w-0.5 basis-0 rounded-3 bg-current ${colour}`}
          />
        ))}
      </div>
      <dl className="-my-2">
        {parts.map(({ label, percent }) => (
          <Fact key={label} label={label}>
            {formatShare(percent / 100)}
          </Fact>
        ))}
      </dl>
      {everyone > 0 && (
        <div className="border-t border-strong pt-4">
          <h3 className="pb-1 text-caption text-secondary">
            {formatQuantity(everyone)} investidores
          </h3>
          <dl className="-mb-2">
            {counts.map(({ label, count }) => (
              <Fact key={label} label={label}>
                <span className="pr-3 font-normal text-secondary">{formatQuantity(count)}</span>
                <span className="inline-block min-w-12 text-right">
                  {formatShare(count / everyone)}
                </span>
              </Fact>
            ))}
          </dl>
        </div>
      )}
    </Card>
  );
}
