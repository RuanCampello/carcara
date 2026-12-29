import { useState } from "react";
import { Link, useRevalidator } from "react-router";
import { Choices } from "@/components/fields";
import type { AssetClass } from "@/features/positions/api";
import type { Subclass } from "@/features/positions/portfolio";
import { createTrades } from "@/features/transactions/api";
import {
  PRICE_LIMIT,
  QUANTITY_LIMIT,
  quantityDecimals,
} from "@/features/transactions/fields";
import { localToday } from "@/lib/day";
import { parseDecimal } from "@/lib/decimal";
import { formatDecimal, formatQuantity, formatReais, formatShare } from "@/lib/format";
import { appearsAfter } from "@/lib/sliding-rows";
import type { Purchase } from "./plan";
import { WeightBar } from "./weight-bar";

const shortcuts = { "1.000": "1.000", "2.500": "2.500", "5.000": "5.000", "10.000": "10.000" };

const kinds: Record<AssetClass, string> = {
  stock: "Ação",
  etf: "ETF",
  fii: "FII",
  bdr: "BDR",
  fund: "Fundo",
  fixed_post: "Pós-fixado",
  fixed_pre: "Prefixado",
  fixed_inflation: "Inflação",
  crypto: "Criptomoeda",
};

const unitNames: Partial<Record<AssetClass, string>> = {
  stock: "ações",
  fixed_post: "títulos",
  fixed_pre: "títulos",
  fixed_inflation: "títulos",
  crypto: "",
};

/** what the user typed over a suggestion, by asset */
export type Edits = Record<number, Edit>;

type Edit = { quantity?: string; price?: string };

/** a suggestion with what was typed over it, or null amounts when that cannot be read */
export type Line = {
  suggested: Purchase;
  subclass: Subclass;
  typed: Edit;
  quantity: string | null;
  price: string | null;
  total: number;
};

export function applyEdits(suggested: Purchase, subclass: Subclass, edits: Edits): Line {
  const typed = edits[suggested.position.id] ?? {};
  const { units, price, total } = suggested;
  const quantity =
    typed.quantity === undefined
      ? // a tiny part of a coin would come out as 1e-7
        (units?.toFixed(quantityDecimals(subclass.class)) ?? String(total))
      : parseDecimal(
          typed.quantity || "0",
          units === null ? 2 : quantityDecimals(subclass.class),
          QUANTITY_LIMIT,
        );
  const paid =
    typed.price === undefined ? String(price) : parseDecimal(typed.price, 8, PRICE_LIMIT);
  return { suggested, subclass, typed, quantity, price: paid, total: Number(quantity) * Number(paid) };
}

export function Purchases({
  amount,
  onAmount,
  lines,
  portfolioValue,
  onEdit,
}: {
  amount: string;
  onAmount: (text: string) => void;
  lines: Line[];
  portfolioValue: number;
  onEdit: (id: number, edit: Edit) => void;
}) {
  const { revalidate } = useRevalidator();
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "failed">("idle");

  const spent = lines.reduce((sum, { total }) => sum + total, 0);
  const whole = portfolioValue + spent;
  const left = Number(parseDecimal(amount, 2, PRICE_LIMIT)) - spent;
  const bought = lines.filter(({ quantity }) => Number(quantity) > 0);
  const valid = lines.every(({ quantity, price }) => quantity !== null && price !== null);
  const scale =
    1.1 *
    Math.max(
      ...lines.map(({ suggested: { position }, total }) =>
        Math.max((position.value + total) / whole, position.ideal ?? 0),
      ),
    );
  const groups = [
    { label: "Bolsa", lines: lines.filter(({ suggested }) => suggested.units !== null) },
    { label: "Renda fixa", lines: lines.filter(({ suggested }) => suggested.units === null) },
  ].filter(({ lines }) => lines.length > 0);

  const register = async () => {
    setStatus("saving");
    try {
      const saved = await createTrades(
        bought.map(({ suggested, quantity, price }) => ({
          asset_id: suggested.position.id,
          side: "buy",
          traded_on: localToday(),
          quantity: quantity!,
          price: price!,
          fees: "0",
        })),
      );
      if (saved !== 201) throw new Error(`the purchases were refused with ${saved}`);
      onAmount("");
      setStatus("saved");
      await revalidate();
    } catch {
      setStatus("failed");
    }
  };

  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <header className="flex flex-wrap items-center justify-between gap-y-3">
        <h2 className="text-number">Onde aportar</h2>
        <div className="flex flex-wrap items-center gap-2">
          <Choices<string>
            legend="Valores comuns"
            options={shortcuts}
            value={amount}
            onChange={(text) => {
              onAmount(text);
              setStatus("idle");
            }}
          />
          <label className="flex h-11 w-48 items-center gap-1.5 rounded-6 border border-strong bg-app px-4 text-number focus-within:border-accent">
            R$
            <input
              aria-label="Valor do aporte"
              inputMode="decimal"
              autoComplete="off"
              placeholder="0"
              value={amount}
              onChange={(event) => {
                onAmount(event.target.value);
                setStatus("idle");
              }}
              className="min-w-0 flex-1 tabular-nums outline-none placeholder:text-secondary"
            />
          </label>
        </div>
      </header>

      {groups.map((group) => (
        <div key={group.label} className="mt-4 overflow-x-auto scheme-dark">
          <table
            className="w-full min-w-230 table-fixed border-separate border-spacing-0 text-left tabular-nums"
          >
            <colgroup>
              <col />
              <col className="w-45" />
              <col className="w-48" />
              <col className="w-30" />
              <col className="w-[31%]" />
            </colgroup>
            <thead className="text-caption text-secondary">
              <tr className="h-8 *:border-b *:border-default *:font-normal">
                <th className="text-body font-bold! text-primary">{group.label}</th>
                {group.label === "Bolsa" ? (
                  <>
                    <th>Quantidade</th>
                    <th className="pl-3">Preço</th>
                  </>
                ) : (
                  <th colSpan={2}>Valor aplicado</th>
                )}
                <th className="text-right">Total</th>
                <th className="pl-3">Peso na carteira</th>
              </tr>
            </thead>
            <tbody>
              {group.lines.map((line, index) => (
                <PurchaseRow
                  key={line.suggested.position.id}
                  line={line}
                  order={index}
                  whole={whole}
                  scale={scale}
                  onEdit={onEdit}
                />
              ))}
            </tbody>
          </table>
        </div>
      ))}

      {lines.length === 0 && (
        <p role="status" className="py-10 text-center text-secondary">
          {status === "saved" ? (
            <>
              Compras registradas.{" "}
              <Link to="/transactions" className="font-medium text-accent">
                Ver em Lançamentos
              </Link>
            </>
          ) : Number(parseDecimal(amount, 2, PRICE_LIMIT)) > 0 ? (
            "Este valor não chega para uma unidade do que está abaixo do ideal."
          ) : (
            "Diga quanto vai aportar para ver o que comprar."
          )}
        </p>
      )}

      {status === "failed" && (
        <p role="alert" className="mt-4 rounded-6 border border-strong bg-raised px-3.5 py-2.5">
          Não foi possível registrar, e nenhuma compra foi salva. Tente de novo.
        </p>
      )}

      {lines.length > 0 && (
        <footer className="mt-4 flex flex-wrap items-end justify-between gap-y-4 border-t border-strong pt-4">
          <ul className="flex gap-4 text-caption text-secondary">
            <LegendItem colour="w-3 rounded-3 bg-accent-45">hoje</LegendItem>
            <LegendItem colour="w-3 rounded-3 bg-inverse">com o aporte</LegendItem>
            <LegendItem colour="w-0.75 rounded-full bg-accent">ideal</LegendItem>
          </ul>
          <div className="flex items-center gap-4 text-right tabular-nums">
            <p className="flex flex-col">
              <span className="text-section">{formatReais(spent)}</span>
              <span className="text-caption text-secondary">
                {left < -0.005 ? `passou ${formatReais(-left)}` : `sobram ${formatReais(Math.max(left, 0))}`}
              </span>
            </p>
            <button
              type="button"
              disabled={!valid || bought.length === 0 || status === "saving"}
              aria-busy={status === "saving"}
              onClick={register}
              className="h-9 cursor-pointer rounded-6 bg-accent px-3.5 font-semibold text-on-accent disabled:cursor-default disabled:opacity-40"
            >
              Registrar {bought.length} {bought.length === 1 ? "compra" : "compras"}
            </button>
          </div>
        </footer>
      )}
    </section>
  );
}

function PurchaseRow({
  line: { suggested, subclass, typed, quantity, price, total },
  order,
  whole,
  scale,
  onEdit,
}: {
  line: Line;
  order: number;
  whole: number;
  scale: number;
  onEdit: (id: number, edit: Edit) => void;
}) {
  const { position, units } = suggested;
  const ideal = position.ideal ?? 0;

  return (
    <tr
      style={appearsAfter(order)}
      className="*:border-default *:py-3 not-last:*:border-b last:*:pb-0 motion-safe:animate-unfold motion-safe:[animation-delay:var(--delay)]"
    >
      <th className="pr-4 font-normal">
        <span className="flex items-center gap-3">
          <span className={`size-3 shrink-0 rounded-3 ${subclass.colour}`} />
          <span className="flex min-w-0 flex-col">
            <span data-tip={position.name} className="truncate font-semibold">
              {position.label}
            </span>
            <span className="text-caption text-secondary">{kinds[subclass.class]}</span>
          </span>
        </span>
      </th>
      {units === null ? (
        <td colSpan={2}>
          <Entry
            label={`Valor aplicado em ${position.label}`}
            prefix="R$"
            text={typed.quantity ?? formatDecimal(suggested.total)}
            invalid={quantity === null}
            onChange={(quantity) => onEdit(position.id, { quantity })}
          />
        </td>
      ) : (
        <>
          <td>
            <Entry
              label={`Quantidade de ${position.label}`}
              suffix={unitNames[subclass.class] ?? "cotas"}
              text={typed.quantity ?? formatQuantity(units)}
              invalid={quantity === null}
              onChange={(quantity) => onEdit(position.id, { quantity })}
            />
          </td>
          <td className="pl-3">
            <Entry
              label={`Preço de ${position.label}`}
              prefix="R$"
              text={typed.price ?? formatDecimal(suggested.price)}
              invalid={price === null}
              onChange={(price) => onEdit(position.id, { price })}
            />
          </td>
        </>
      )}
      <td className="text-right">{formatReais(total)}</td>
      <td className="pl-3">
        <WeightBar
          today={position.value / whole}
          added={total / whole}
          ideal={ideal}
          scale={scale}
        />
        <p className="flex justify-between pt-1.5 text-caption">
          <span>{formatShare((position.value + total) / whole)}</span>
          <span className="text-secondary">ideal {formatShare(ideal)}</span>
        </p>
      </td>
    </tr>
  );
}

function Entry({
  label,
  prefix,
  suffix,
  text,
  invalid,
  onChange,
}: {
  label: string;
  prefix?: string;
  suffix?: string;
  text: string;
  invalid: boolean;
  onChange: (text: string) => void;
}) {
  return (
    <span className="flex h-9 w-40 items-center gap-1.5 rounded-6 border border-strong bg-app px-3 focus-within:border-accent has-aria-invalid:border-primary">
      {prefix && <span className="text-secondary">{prefix}</span>}
      <input
        aria-label={label}
        aria-invalid={invalid || undefined}
        inputMode="decimal"
        autoComplete="off"
        value={text}
        onChange={(event) => onChange(event.target.value)}
        className="min-w-0 flex-1 outline-none"
      />
      {suffix && <span className="text-caption text-secondary">{suffix}</span>}
    </span>
  );
}

function LegendItem({ colour, children }: { colour: string; children: string }) {
  return (
    <li className="flex items-center gap-2">
      <span className={`h-3 ${colour}`} />
      {children}
    </li>
  );
}
