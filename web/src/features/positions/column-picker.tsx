import { DotsSixVerticalIcon, LockSimpleIcon, XIcon } from "@phosphor-icons/react";
import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { Checkbox } from "@/components/checkbox";
import { Dialog } from "@/components/dialog";
import { columnGroups, columnKeys, columns, models, type ColumnKey } from "./columns";

/** chooses the columns of the table and their order, which change behind it right away */
export function ColumnPicker({
  chosen,
  onChange,
  onClose,
}: {
  chosen: ColumnKey[];
  onChange: (chosen: ColumnKey[]) => void;
  onClose: () => void;
}) {
  const toggle = (key: ColumnKey) =>
    onChange(chosen.includes(key) ? chosen.filter((other) => other !== key) : [...chosen, key]);

  return (
    <Dialog
      title="Colunas da tabela"
      className="max-h-[calc(100dvh-2rem)] w-190 max-w-[calc(100vw-2rem)]"
      onClose={onClose}
    >
      <div className="-mx-5 grid border-y border-default sm:h-[min(560px,calc(100dvh-13rem))] sm:grid-cols-[minmax(0,1fr)_250px]">
        <div className="flex flex-col gap-4 px-2.5 py-4 scheme-dark sm:overflow-y-auto">
          <div className="flex flex-col gap-1">
            <p className="px-2.5 text-caption text-secondary">Modelos prontos</p>
            <div className="flex flex-wrap">
              {models.map(({ label, keys }) => (
                <button
                  key={label}
                  type="button"
                  aria-pressed={keys.join() === chosen.join()}
                  onClick={() => onChange(keys)}
                  className="h-8 cursor-pointer rounded-6 px-2.5 text-secondary transition-colors hover:bg-raised hover:text-primary aria-pressed:bg-raised aria-pressed:font-semibold aria-pressed:text-primary"
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
          {columnGroups.map((group) => (
            <fieldset key={group}>
              <legend className="px-2.5 pb-1 text-section">{group}</legend>
              <div className="grid grid-cols-2 gap-x-2">
                {columnKeys
                  .filter((key) => columns[key].group === group)
                  .map((key) => (
                    <Checkbox
                      key={key}
                      checked={chosen.includes(key)}
                      hint={columns[key].hint}
                      onChange={() => toggle(key)}
                    >
                      {columns[key].label}
                    </Checkbox>
                  ))}
              </div>
            </fieldset>
          ))}
        </div>
        <div className="flex flex-col gap-1 bg-app p-4 scheme-dark max-sm:border-t max-sm:border-default sm:overflow-y-auto">
          <p className="px-1 pb-1 text-section">Na tabela</p>
          {["Ativo", "Saldo", "Atual e ideal"].map((label) => (
            <p key={label} className="flex h-8 shrink-0 items-center gap-2.5 px-2.5 text-secondary">
              <LockSimpleIcon size={14} />
              {label}
            </p>
          ))}
          <Chosen chosen={chosen} onChange={onChange} onRemove={toggle} />
        </div>
      </div>
      <footer className="flex items-center justify-between">
        <p className="text-secondary">
          <span className="font-bold text-primary">{chosen.length}</span>{" "}
          {chosen.length === 1 ? "coluna opcional" : "colunas opcionais"}
        </p>
        <button
          type="button"
          onClick={onClose}
          className="h-9 cursor-pointer rounded-6 bg-accent px-3.5 font-semibold text-on-accent"
        >
          Concluir
        </button>
      </footer>
    </Dialog>
  );
}

/** put in order by dragging, or with the arrow keys on the handle */
function Chosen({
  chosen,
  onChange,
  onRemove,
}: {
  chosen: ColumnKey[];
  onChange: (chosen: ColumnKey[]) => void;
  onRemove: (key: ColumnKey) => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  const [dragged, setDragged] = useState<ColumnKey | null>(null);

  const move = (key: ColumnKey, to: number) => {
    const place = Math.max(0, Math.min(to, chosen.length - 1));
    if (chosen[place] === key) return;
    onChange(chosen.filter((other) => other !== key).toSpliced(place, 0, key));
  };
  const drag = (event: PointerEvent) => {
    if (!dragged || !list.current) return;
    const { top, height } = list.current.getBoundingClientRect();
    move(dragged, Math.floor(((event.clientY - top) / height) * chosen.length));
  };
  const step = (event: KeyboardEvent, key: ColumnKey) => {
    const by = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    move(key, chosen.indexOf(key) + by);
  };

  return (
    <ul
      ref={list}
      onPointerMove={drag}
      onPointerUp={() => setDragged(null)}
      onPointerCancel={() => setDragged(null)}
    >
      {chosen.map((key) => (
        <li
          key={key}
          data-dragged={key === dragged || undefined}
          onPointerDown={(event) => {
            if (event.button !== 0 || (event.target as Element).closest("[data-remove]")) return;
            // the list keeps following the pointer after it leaves the window
            list.current?.setPointerCapture(event.pointerId);
            setDragged(key);
          }}
          className="group cursor-grab py-0.5 data-dragged:cursor-grabbing"
        >
          <div className="flex h-8 items-center gap-2.5 rounded-6 bg-raised pr-1 pl-2.5 transition-colors group-data-dragged:bg-accent-45">
            <button
              type="button"
              aria-label={`Mover ${columns[key].label}`}
              onKeyDown={(event) => step(event, key)}
              className="cursor-[inherit] touch-none rounded-3 text-secondary"
            >
              <DotsSixVerticalIcon size={16} weight="bold" />
            </button>
            <span className="min-w-0 flex-1 truncate">{columns[key].label}</span>
            <button
              type="button"
              data-remove
              aria-label={`Tirar ${columns[key].label}`}
              onClick={() => onRemove(key)}
              className="flex size-6 cursor-pointer items-center justify-center rounded-3 text-secondary transition-colors hover:bg-track hover:text-primary"
            >
              <XIcon size={12} weight="bold" />
            </button>
          </div>
        </li>
      ))}
    </ul>
  );
}
