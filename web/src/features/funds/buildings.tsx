import { useState } from "react";
import { Select } from "@/components/select";
import { Card, Fact } from "@/features/stocks/card";
import { Labelled, selectClass } from "@/features/stocks/sector";
import { formatShare } from "@/lib/format";
import type { Building, Fund } from "./api";
import { quarterOf, sumOf } from "./numbers";
import { buildingName, formatArea, ShareBars, UNKNOWN } from "./parts";
import { tilesOf } from "./treemap";

type Size = "share" | "area";

const sizes: { value: Size; label: string }[] = [
  { value: "share", label: "Aluguel" },
  { value: "area", label: "Área" },
];
const ALL = "Todos";
/** the smaller ones share a tile */
const TILES = 24;
/** about how much wider than high the map is */
const RATIO = 1.75;
const EMPTIEST = 4;

/** each building as large as what it brings, with its vacant part striped */
export function Buildings({ fund }: { fund: Fund }) {
  const quarters = fund.quarters
    .filter(({ buildings }) => buildings.length > 0)
    .map(({ ends_on, buildings }) => ({ ends_on, buildings: ofRent(buildings, fund.ticker) }));
  const [shownQuarter, setQuarter] = useState<string | null>(null);
  const [size, setSize] = useState<Size>("share");
  const [state, setState] = useState(ALL);
  const [selected, setSelected] = useState<string | null>(null);

  const quarter =
    quarters.find(({ ends_on }) => ends_on === shownQuarter) ?? quarters[quarters.length - 1];
  if (!quarter) return null;

  const tellsShares = sumOf(quarter.buildings, ({ share }) => share) > 0;
  const by = tellsShares ? size : "area";
  const states = [...new Set(quarter.buildings.map(({ state }) => state ?? UNKNOWN))].sort();
  const place = states.includes(state) ? state : ALL;
  const buildings = quarter.buildings
    .filter((building) => place === ALL || (building.state ?? UNKNOWN) === place)
    .sort((a, b) => b[by] - a[by]);
  const total = sumOf(buildings, (building) => building[by]);
  const tellsVacancy = quarter.buildings.some(({ vacancy }) => vacancy !== null);

  const small = buildings.length > TILES + 1 ? buildings.slice(TILES) : [];
  const rest: Building | null =
    small.length > 0
      ? {
          name: `Outros ${small.length}`,
          address: "",
          state: null,
          area: sumOf(small, ({ area }) => area),
          share: sumOf(small, ({ share }) => share),
          vacancy: tellsVacancy ? vacancyOf(small) : null,
          tenants: small.flatMap(({ tenants }) => tenants),
        }
      : null;
  const shown = rest ? [...buildings.slice(0, TILES), rest] : buildings;
  const ranks = new Map(buildings.map((building, index) => [building, index]));
  const tiles = tilesOf(shown, (building) => building[by], RATIO);
  const detailed = shown.find((building) => keyOf(building) === selected) ?? shown[0];
  const vacant = buildings
    .filter(({ vacancy }) => vacancy !== null && vacancy > 0.0005)
    .sort((a, b) => b.vacancy! - a.vacancy!)
    .slice(0, EMPTIEST);

  return (
    <Card
      title="Imóveis"
      aside={
        <div className="flex flex-wrap gap-1.5">
          {tellsShares && (
            <Labelled label="Tamanho">
              <Select
                label="Tamanho"
                options={sizes}
                value={size}
                onChange={setSize}
                className={selectClass}
              />
            </Labelled>
          )}
          {states.length > 1 && (
            <Labelled label="Estado">
              <Select
                label="Estado"
                options={[ALL, ...states].map((state) => ({ value: state, label: state }))}
                value={place}
                onChange={setState}
                className={selectClass}
              />
            </Labelled>
          )}
        </div>
      }
    >
      <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_290px]">
        <div className="relative h-110">
          {tiles.map(({ item, x, y, width, height }) => (
            <button
              key={keyOf(item)}
              type="button"
              aria-pressed={item === detailed}
              aria-label={`${item.name}, ${formatShare(item[by] / total)}`}
              data-tip={
                width < 9 || height < 11
                  ? `${item.name}: ${formatShare(by === "share" ? item.share : item.area / total)}`
                  : undefined
              }
              onClick={() => setSelected(keyOf(item))}
              style={{ left: `${x}%`, top: `${y}%`, width: `${width}%`, height: `${height}%` }}
              className="group absolute cursor-pointer p-0.5 outline-none transition-[left,top,width,height] duration-300 motion-reduce:transition-none"
            >
              <span
                className={`relative flex size-full flex-col overflow-hidden rounded-6 px-2 py-1.5 text-left text-caption tabular-nums outline-offset-0 transition-[filter] group-hover:brightness-110 group-focus-visible:outline-2 group-focus-visible:outline-accent group-aria-pressed:outline-2 group-aria-pressed:outline-(--surface-inverse) ${shadeOfRank(ranks.get(item))}`}
              >
                {width >= 9 && height >= 11 && (
                  <>
                    <span className="truncate">{item.name}</span>
                    <strong className="font-semibold">
                      {formatShare(by === "share" ? item.share : item.area / total)}
                    </strong>
                  </>
                )}
                {item.vacancy !== null && item.vacancy > 0 && (
                  <span
                    aria-hidden
                    style={{ height: `${Math.min(item.vacancy, 1) * 100}%` }}
                    className="absolute inset-x-0 bottom-0 min-h-1 bg-hatched"
                  />
                )}
              </span>
            </button>
          ))}
        </div>
        <div className="flex min-w-0 flex-col gap-5">
          <Detail building={detailed} />
          {vacant.length > 0 && (
            <div className="flex flex-col gap-3">
              <h3 className="font-semibold">Onde há vacância</h3>
              <ShareBars
                hatched
                parts={vacant.map((building) => ({
                  label: building.name,
                  share: building.vacancy!,
                }))}
              />
            </div>
          )}
        </div>
      </div>
      <ul className="flex flex-wrap gap-x-4 gap-y-1 text-caption text-secondary">
        <li className="flex items-center gap-2">
          <span className="h-0.75 w-3 rounded-3 bg-accent" />
          Alugado
        </li>
        <li className="flex items-center gap-2">
          <span className="h-2.5 w-4 rounded-3 bg-hatched" />
          {tellsVacancy ? "Vago" : "Vago, sem dado confiável por imóvel"}
        </li>
      </ul>
      {quarters.length > 1 && (
        <Timeline
          quarters={quarters.map(({ ends_on }) => ends_on)}
          value={quarter.ends_on}
          onChange={setQuarter}
        />
      )}
    </Card>
  );
}

/** out of the rent, as the funds tell them out of all they earn */
export function ofRent(buildings: Building[], ticker: string) {
  const total = sumOf(buildings, ({ share }) => share) || 1;
  return buildings.map((building) => ({
    ...building,
    name: buildingName(building.name, ticker),
    share: building.share / total,
  }));
}

/** two buildings of a fund may have the same name */
function keyOf({ name, address }: Building) {
  return `${name} ${address}`;
}

function shadeOfRank(rank: number | undefined) {
  if (rank === 0) return "bg-accent text-on-accent";
  if (rank !== undefined && rank < 4) return "bg-accent-70";
  return rank !== undefined && rank < 12 ? "bg-accent-45" : "bg-accent-20";
}

/** by area */
export function vacancyOf(buildings: Building[]) {
  const area = sumOf(buildings, ({ area }) => area);
  return area > 0 ? sumOf(buildings, ({ area, vacancy }) => area * (vacancy ?? 0)) / area : 0;
}

function Detail({ building }: { building: Building }) {
  const { name, address, area, share, vacancy, tenants } = building;
  const sectors = [...new Set(tenants.flatMap(({ sector }) => sector ?? []))];

  return (
    <div>
      <h3 className="text-section">{name}</h3>
      {address && <p className="line-clamp-2 pb-1 text-caption text-secondary">{address}</p>}
      <dl>
        <Fact label="Do aluguel">{share > 0 ? formatShare(share) : "–"}</Fact>
        <Fact label="Área">{formatArea(area)}</Fact>
        <Fact label="Vago">
          {vacancy === null ? "–" : `${formatArea(area * vacancy)} (${formatShare(vacancy)})`}
        </Fact>
        <Fact label="Inquilinos">{tenants.length || "–"}</Fact>
      </dl>
      {sectors.length > 0 && (
        <p className="line-clamp-2 text-caption text-secondary">{sectors.join(", ")}</p>
      )}
    </div>
  );
}

function Timeline({
  quarters,
  value,
  onChange,
}: {
  quarters: string[];
  value: string;
  onChange: (quarter: string) => void;
}) {
  return (
    <div role="radiogroup" aria-label="Trimestre" className="relative flex justify-between">
      <span aria-hidden className="absolute inset-x-4 top-2 h-1 rounded-3 bg-accent" />
      {quarters.map((quarter) => (
        <button
          key={quarter}
          type="button"
          role="radio"
          aria-checked={quarter === value}
          onClick={() => onChange(quarter)}
          className="group relative flex w-10 cursor-pointer flex-col items-center gap-2 text-caption text-secondary outline-none hover:text-primary aria-checked:text-primary"
        >
          <span className="flex size-5 items-center justify-center">
            <span className="size-2.5 rounded-full bg-accent-45 outline-3 outline-(--bg-card) transition-[scale,background-color] group-hover:bg-inverse group-focus-visible:bg-inverse group-aria-checked:scale-140 group-aria-checked:bg-inverse" />
          </span>
          <span className="max-sm:group-even:hidden max-sm:group-aria-checked:block">
            {quarterOf(quarter)}
          </span>
        </button>
      ))}
    </div>
  );
}
