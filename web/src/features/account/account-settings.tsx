import { useState } from "react";
import { useRevalidator, useSearchParams } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { Field } from "@/components/fields";
import {
  changePassword,
  resendConfirmation,
  unlink,
  updateAccount,
  type Account,
  type Provider,
} from "./api";
import { providers, refusal } from "./providers";
import { useSubmit } from "./use-submit";

const secondary =
  "h-9 cursor-pointer rounded-6 border border-strong px-3.5 font-semibold transition-colors hover:bg-raised";

export function AccountSettings({
  account,
  sendsEmail,
  offered,
}: {
  account: Account;
  sendsEmail: boolean;
  offered: Provider[];
}) {
  const { revalidate } = useRevalidator();
  /** the address that a link was sent to */
  const [sentTo, setSentTo] = useState<string | null>(null);
  const { busy, error, submit } = useSubmit(async () => {
    setCurrent("");
    if (sendsEmail && isNewEmail) {
      setSentTo(email.trim());
      setEmail(account.email);
    }
    await revalidate();
  });
  const confirmation = useSubmit(() => setSentTo(account.email));
  const [current, setCurrent] = useState("");
  const [name, setName] = useState(account.name);
  const [email, setEmail] = useState(account.email);
  const [changing, setChanging] = useState(false);

  const isNewEmail = email.trim().toLowerCase() !== account.email;
  const changed = name.trim() !== account.name || isNewEmail;
  const refused = error ?? confirmation.error;

  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit(() => updateAccount({ name, email, current }));
        }}
        className="flex flex-col gap-4"
      >
        <h2 className="text-section">Sua conta</h2>
        <Field
          label="Nome"
          value={name}
          maxLength={100}
          required
          onChange={(event) => setName(event.target.value)}
        />
        <Field
          label="E-mail"
          type="email"
          value={email}
          required
          onChange={(event) => setEmail(event.target.value)}
        />
        {isNewEmail && account.has_password && (
          <Field
            label="Senha atual"
            type="password"
            autoComplete="current-password"
            value={current}
            required
            onChange={(event) => setCurrent(event.target.value)}
          />
        )}
        {sentTo ? (
          <p role="status" className="wrap-anywhere text-secondary">
            Enviamos um link para <span className="text-primary">{sentTo}</span>.
          </p>
        ) : (
          sendsEmail &&
          !account.email_confirmed &&
          !isNewEmail && (
            <p className="text-secondary">
              E-mail não confirmado.{" "}
              <button
                type="button"
                disabled={confirmation.busy}
                aria-busy={confirmation.busy}
                onClick={() => confirmation.submit(resendConfirmation)}
                className="cursor-pointer text-accent hover:underline disabled:opacity-40"
              >
                Enviar link
              </button>
            </p>
          )
        )}
        <DialogError>{asCurrent(refused)}</DialogError>
        <div className="flex gap-2">
          <button
            type="submit"
            disabled={!changed || busy}
            aria-busy={busy}
            className="h-9 cursor-pointer rounded-6 bg-accent px-3.5 font-semibold text-on-accent transition-opacity disabled:cursor-default disabled:opacity-40"
          >
            Salvar
          </button>
          <button type="button" onClick={() => setChanging(true)} className={secondary}>
            {account.has_password ? "Trocar senha" : "Criar senha"}
          </button>
        </div>
      </form>
      {offered.length > 0 && <Connections account={account} offered={offered} />}
      {changing && (
        <PasswordDialog hasPassword={account.has_password} onClose={() => setChanging(false)} />
      )}
    </section>
  );
}

/** here only the password can be wrong */
function asCurrent(error: string | null) {
  return error?.startsWith("E-mail ou senha") ? "A senha atual não é essa." : error;
}

function Connections({ account, offered }: { account: Account; offered: Provider[] }) {
  const { revalidate } = useRevalidator();
  const { busy, error, submit } = useSubmit(revalidate);
  const [search] = useSearchParams();

  return (
    <div className="mt-5 flex flex-col gap-3">
      <ul className="border-b border-default">
        {offered.map((provider) => {
          const { name, icon: Icon } = providers[provider];
          const linked = account.linked.includes(provider);
          const isLastWayIn = !account.has_password && account.linked.length === 1;
          return (
            <li key={provider} className="flex h-11 items-center gap-2.5 border-t border-default">
              <Icon size={20} weight="bold" />
              <span className="flex-1 font-semibold">{name}</span>
              {linked ? (
                <span data-tip={isLastWayIn ? "Crie uma senha antes" : undefined}>
                  <button
                    type="button"
                    disabled={busy || isLastWayIn}
                    aria-busy={busy}
                    onClick={() => submit(() => unlink(provider))}
                    className="cursor-pointer text-secondary transition-colors enabled:hover:text-primary disabled:pointer-events-none disabled:opacity-40"
                  >
                    Desconectar
                  </button>
                </span>
              ) : (
                <a href={`/api/oauth/${provider}`} className="text-accent hover:underline">
                  Conectar
                </a>
              )}
            </li>
          );
        })}
      </ul>
      <DialogError>{error ?? refusal(search)}</DialogError>
    </div>
  );
}

function PasswordDialog({ hasPassword, onClose }: { hasPassword: boolean; onClose: () => void }) {
  const { revalidate } = useRevalidator();
  const { busy, error, submit } = useSubmit(async () => {
    await revalidate();
    onClose();
  });
  const [current, setCurrent] = useState("");
  const [password, setPassword] = useState("");

  return (
    <Dialog title={hasPassword ? "Trocar senha" : "Criar senha"} className="w-105" onClose={onClose}>
      <DialogForm onSubmit={() => submit(() => changePassword(current, password))}>
        {hasPassword && (
          <Field
            label="Senha atual"
            type="password"
            autoComplete="current-password"
            value={current}
            required
            onChange={(event) => setCurrent(event.target.value)}
          />
        )}
        <Field
          label="Nova senha"
          type="password"
          autoComplete="new-password"
          value={password}
          minLength={8}
          required
          help="Pelo menos 8 caracteres"
          onChange={(event) => setPassword(event.target.value)}
        />
        <DialogError>{asCurrent(error)}</DialogError>
        <DialogActions
          confirm={hasPassword ? "Trocar" : "Criar"}
          disabled={(hasPassword && !current) || password.length < 8}
          busy={busy}
          onCancel={onClose}
        />
      </DialogForm>
    </Dialog>
  );
}
