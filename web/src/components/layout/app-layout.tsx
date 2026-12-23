import { useState, type ReactNode } from "react";
import { Outlet } from "react-router";
import { Header } from "@/components/layout/header";
import { Sidebar } from "@/components/layout/sidebar";

export function AppLayout({ actions }: { actions: ReactNode }) {
  const [valuesHidden, setValuesHidden] = useState(false);

  return (
    <div data-values={valuesHidden ? "hidden" : "shown"} className="group/app flex">
      <Sidebar />
      <div className="min-w-0 flex-1">
        <Header
          valuesHidden={valuesHidden}
          onToggleValues={() => setValuesHidden((hidden) => !hidden)}
          actions={actions}
        />
        <main className="flex flex-col gap-4 px-6 py-5 xl:px-9 xl:py-7">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
