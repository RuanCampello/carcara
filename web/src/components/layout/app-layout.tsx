import { useState, type ReactNode } from "react";
import {
  Outlet,
  redirect,
  useLoaderData,
  useLocation,
  useNavigation,
  useRevalidator,
  type LoaderFunctionArgs,
} from "react-router";
import { Header } from "@/components/layout/header";
import { Sidebar } from "@/components/layout/sidebar";
import { Notice, RetryButton } from "@/components/page";
import { Tooltip } from "@/components/tooltip";
import { fetchSession } from "@/features/account/api";
import { isKept } from "@/lib/kept-loads";
import { ScreenSkeleton } from "./screen-skeleton";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const { account, sends_email, providers } = await fetchSession(signal);
  return account ? { account, sends_email, providers } : redirect("/login");
}

export function AppLayout({ actions }: { actions: ReactNode }) {
  const { account } = useLoaderData<typeof loader>();
  const [valuesHidden, setValuesHidden] = useState(false);
  const navigation = useNavigation();
  const { state } = useRevalidator();
  const { pathname } = useLocation();
  const next = navigation.location?.pathname;
  const waits = next !== undefined && next !== pathname && !isKept(next);

  return (
    <div data-values={valuesHidden ? "hidden" : "shown"} className="group/app flex">
      <Progress busy={navigation.state !== "idle" || state === "loading"} />
      <Sidebar />
      <div className="min-w-0 flex-1">
        <Header
          valuesHidden={valuesHidden}
          onToggleValues={() => setValuesHidden((hidden) => !hidden)}
          actions={actions}
          account={account}
        />
        <main className="flex flex-col gap-4 px-4 py-5 md:px-6 xl:px-9 xl:py-7">
          {waits ? <ScreenSkeleton path={next} /> : <Outlet />}
        </main>
      </div>
      <Tooltip />
    </div>
  );
}

/** the app while it finds out who is there */
export function Loading() {
  const { pathname } = useLocation();

  return (
    <div className="flex">
      <Sidebar />
      <div className="min-w-0 flex-1">
        <div className="h-14 border-b border-default" />
        <main className="px-4 py-5 md:px-6 xl:px-9 xl:py-7">
          <ScreenSkeleton path={pathname} />
        </main>
      </div>
    </div>
  );
}

/** a line on top of everything, only when something takes long enough to be noticed */
function Progress({ busy }: { busy: boolean }) {
  return (
    <div
      aria-hidden
      data-busy={busy || undefined}
      className="pointer-events-none fixed inset-x-0 top-0 z-30 h-0.5 overflow-hidden opacity-0 transition-opacity data-busy:opacity-100 data-busy:delay-200"
    >
      <div className="h-full w-2/5 bg-accent motion-safe:animate-wait motion-reduce:w-full" />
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
