import { DownloadSimpleIcon } from "@phosphor-icons/react";
import { useRouteLoaderData } from "react-router";
import { Title } from "@/components/page";
import { AccountSettings } from "@/features/account/account-settings";
import type { Account, Session } from "@/features/account/api";
import { RestoreBackup } from "@/features/preferences/restore";

const outlined =
  "flex h-9 cursor-pointer items-center gap-2 rounded-6 border border-strong px-3.5 font-semibold transition-colors hover:bg-raised";

export function Component() {
  const { account, sends_email, providers } = useRouteLoaderData<
    Pick<Session, "sends_email" | "providers"> & { account: Account }
  >("app")!;

  return (
    <>
      <Title>Preferências</Title>
      <div className="grid grid-cols-1 items-start gap-4 lg:grid-cols-2">
        <AccountSettings account={account} sendsEmail={sends_email} offered={providers} />
        <section className="flex flex-col items-start gap-4 rounded-10 border border-default bg-card p-5">
          <h2 className="text-section">Seus dados</h2>
          <div className="flex flex-wrap gap-2">
            <a href="/api/export" download className={outlined}>
              <DownloadSimpleIcon size={16} weight="bold" />
              Exportar tudo
            </a>
            <RestoreBackup className={outlined} />
          </div>
        </section>
      </div>
    </>
  );
}
