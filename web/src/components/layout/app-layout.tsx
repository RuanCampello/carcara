import { useState, type ReactNode } from "react";
import { Outlet, redirect, useLoaderData, type LoaderFunctionArgs } from "react-router";
import { Header } from "@/components/layout/header";
import { Sidebar } from "@/components/layout/sidebar";
import { Notice, RetryButton } from "@/components/page";
import { fetchSession } from "@/features/account/api";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const { account, providers } = await fetchSession(signal);
  return account ? { account, providers } : redirect("/login");
}

export function AppLayout({ actions }: { actions: ReactNode }) {
  const { account } = useLoaderData<typeof loader>();
  const [valuesHidden, setValuesHidden] = useState(false);

  return (
    <div data-values={valuesHidden ? "hidden" : "shown"} className="group/app flex">
      <Sidebar />
      <div className="min-w-0 flex-1">
        <Header
          valuesHidden={valuesHidden}
          onToggleValues={() => setValuesHidden((hidden) => !hidden)}
          actions={actions}
          account={account}
        />
        <main className="flex flex-col gap-4 px-4 py-5 md:px-6 xl:px-9 xl:py-7">
          <Outlet />
        </main>
      </div>
    </div>
  );
}

export function Unreachable() {
  return (
    <div className="flex h-dvh items-center justify-center p-6">
      <Notice>
        Não foi possível falar com o servidor.
        <RetryButton />
      </Notice>
    </div>
  );
}
