import type { ReactNode } from "react";
import { Title } from "@/components/page";
import { Skeleton } from "@/components/skeleton";

const screens: Record<string, { title: string; body: ReactNode }> = {
  "/": {
    title: "Dashboard",
    body: (
      <>
        <Columns className="xl:grid-cols-[minmax(0,1fr)_320px]" heights={["h-110", "h-110"]} />
        <Columns className="lg:grid-cols-2" heights={["h-90", "h-90", "h-80", "h-80"]} />
      </>
    ),
  },
  "/positions": {
    title: "Posições",
    body: (
      <>
        <Card className="h-52" />
        <Rows />
      </>
    ),
  },
  "/contributions": {
    title: "Aportes",
    body: (
      <>
        <Card className="h-110" />
        <Columns className="lg:grid-cols-2" heights={["h-80", "h-80"]} />
      </>
    ),
  },
  "/income": {
    title: "Proventos",
    body: (
      <>
        <Card className="h-180" />
        <Card className="h-90" />
      </>
    ),
  },
  "/analysis": {
    title: "Análises",
    body: (
      <>
        <Columns className="xl:grid-cols-[minmax(0,1fr)_320px]" heights={["h-110", "h-110"]} />
        <Columns className="lg:grid-cols-2" heights={["h-80", "h-80"]} />
      </>
    ),
  },
  "/scores": {
    title: "Notas",
    body: <Columns className="lg:grid-cols-[320px_minmax(0,1fr)]" heights={["h-130", "h-130"]} />,
  },
  "/transactions": { title: "Lançamentos", body: <Rows /> },
};

const stock = (
  <>
    <Card className="h-17" />
    <Columns className="xl:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]" heights={["h-95", "h-95"]} />
    <Columns className="xl:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]" heights={["h-90", "h-90"]} />
    <Columns className="xl:grid-cols-3" heights={["h-75", "h-75", "h-75"]} />
  </>
);

/** the outline of a screen that is still loading */
export function ScreenSkeleton({ path }: { path: string }) {
  const ticker = path.match(/^\/(?:stocks|funds)\/([^/]+)/)?.[1];
  const screen = ticker ? { title: ticker, body: stock } : screens[path];
  if (!screen) return null;

  return (
    <div role="status" aria-label={`Carregando ${screen.title}`} className="flex flex-col gap-4">
      <Title>{screen.title}</Title>
      {screen.body}
    </div>
  );
}

function Columns({ className, heights }: { className: string; heights: string[] }) {
  return (
    <div className={`grid grid-cols-1 gap-4 ${className}`}>
      {heights.map((height, index) => (
        <Card key={index} className={height} />
      ))}
    </div>
  );
}

function Card({ className }: { className: string }) {
  return (
    <div className={`flex flex-col gap-5 rounded-10 border border-default bg-card p-5 ${className}`}>
      <Skeleton className="h-3.5 w-36" />
      <Skeleton className="flex-1 rounded-6 opacity-50" />
    </div>
  );
}

function Rows() {
  return (
    <div className="rounded-10 border border-default bg-card px-5">
      {Array.from({ length: 12 }, (_, index) => (
        <div
          key={index}
          className="flex h-9 items-center justify-between gap-6 border-default not-last:border-b"
        >
          <Skeleton className="h-3.5 w-40" />
          <Skeleton className="h-3.5 w-20 max-sm:hidden" />
          <Skeleton className="h-3.5 w-24 max-md:hidden" />
          <Skeleton className="h-3.5 w-24" />
        </div>
      ))}
    </div>
  );
}
