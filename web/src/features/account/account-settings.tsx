import { useState } from "react";
import { useRevalidator } from "react-router";
import { Dialog, DialogActions, DialogError, DialogForm } from "@/components/dialog";
import { Field } from "@/components/fields";
import { changePassword, updateAccount, type Account } from "./api";
import { useSubmit } from "./use-submit";

const secondary =
  "h-11 cursor-pointer rounded-6 border border-strong px-4 font-bold transition-colors hover:bg-raised";

export function AccountSettings({ account }: { account: Account }) {
  const { revalidate } = useRevalidator();
  const { busy, error, submit } = useSubmit(revalidate);
  const [name, setName] = useState(account.name);
  const [email, setEmail] = useState(account.email);
  const [changing, setChanging] = useState(false);

  const changed = name.trim() !== account.name || email.trim() !== account.email;

  return (
    <section className="rounded-10 border border-default bg-card p-5">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit(() => updateAccount({ name, email }));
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
        <DialogError>{error}</DialogError>
        <div className="flex gap-2">
          <button
            type="submit"
            disabled={!changed || busy}
            className="h-11 cursor-pointer rounded-6 bg-accent px-4 font-bold text-on-accent transition-opacity disabled:cursor-default disabled:opacity-40"
          >
            Salvar
          </button>
          <button type="button" onClick={() => setChanging(true)} className={secondary}>
            Trocar senha
          </button>
        </div>
      </form>
      {changing && <PasswordDialog onClose={() => setChanging(false)} />}
    </section>
  );
}

function PasswordDialog({ onClose }: { onClose: () => void }) {
  const { busy, error, submit } = useSubmit(onClose);
  const [current, setCurrent] = useState("");
  const [password, setPassword] = useState("");

  return (
    <Dialog title="Trocar senha" className="w-105" onClose={onClose}>
      <DialogForm onSubmit={() => submit(() => changePassword(current, password))}>
        <Field
          label="Senha atual"
          type="password"
          autoComplete="current-password"
          value={current}
          required
          onChange={(event) => setCurrent(event.target.value)}
        />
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
        <DialogError>
          {error?.startsWith("E-mail") ? "A senha atual não é essa." : error}
        </DialogError>
        <DialogActions
          confirm="Trocar"
          disabled={!current || password.length < 8 || busy}
          onCancel={onClose}
        />
      </DialogForm>
    </Dialog>
  );
}
