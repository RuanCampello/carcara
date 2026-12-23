import { DownloadSimpleIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { useRouteLoaderData } from "react-router";
import { Title } from "@/components/page";
import { AccountSettings } from "@/features/account/account-settings";
import type { Account } from "@/features/account/api";
import { saveAccent, savedAccent, type Accent } from "@/features/preferences/accent";

const accents: Record<Accent, string> = { purple: "Roxo", red: "Vermelho" };

export function Component() {
  const account = useRouteLoaderData<Account>("app")!;
  const [accent, setAccent] = useState(savedAccent);

  return (
    <>
      <Title>Preferências</Title>
      <div className="grid grid-cols-2 items-start gap-4">
        <AccountSettings account={account} />
        <div className="flex flex-col gap-4">
          <fieldset className="grid grid-cols-2 gap-3 rounded-10 border border-default bg-card p-5">
            <legend className="float-left col-span-2 mb-1 text-section">Cor de destaque</legend>
            {(Object.keys(accents) as Accent[]).map((option) => (
              <label
                key={option}
                className="flex cursor-pointer flex-col gap-2.5 rounded-6 border border-default p-2.5 font-semibold text-secondary transition-colors hover:border-strong has-checked:border-accent has-checked:text-primary has-focus-visible:outline-2 has-focus-visible:outline-accent"
              >
                <input
                  type="radio"
                  name="accent"
                  checked={option === accent}
                  onChange={() => {
                    saveAccent(option);
                    setAccent(option);
                  }}
                  className="sr-only"
                />
                <span data-accent={option} className="h-14 rounded-3 bg-accent" />
                {accents[option]}
              </label>
            ))}
          </fieldset>
          <section className="flex flex-col items-start gap-4 rounded-10 border border-default bg-card p-5">
            <h2 className="text-section">Seus dados</h2>
            <a
              href="/api/export"
              download
              className="flex h-11 items-center gap-2 rounded-6 border border-strong px-4 font-bold transition-colors hover:bg-raised"
            >
              <DownloadSimpleIcon size={16} weight="bold" />
              Exportar tudo
            </a>
          </section>
        </div>
      </div>
    </>
  );
}
