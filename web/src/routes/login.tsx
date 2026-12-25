import { EyeIcon, EyeSlashIcon } from "@phosphor-icons/react";
import { useState } from "react";
import {
  redirect,
  useLoaderData,
  useNavigate,
  useSearchParams,
  type LoaderFunctionArgs,
} from "react-router";
import { DialogError } from "@/components/dialog";
import { Field, FieldBox } from "@/components/fields";
import { fetchSession, signIn, signUp } from "@/features/account/api";
import { providers as details, refusal } from "@/features/account/providers";
import { useSubmit } from "@/features/account/use-submit";
import { Woodcut } from "@/features/account/woodcut";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const session = await fetchSession(signal);
  return session.account ? redirect("/") : session;
}

export function Component() {
  const { can_sign_up, providers } = useLoaderData<typeof loader>();
  const navigate = useNavigate();
  const [search] = useSearchParams();
  const { busy, error, submit } = useSubmit(() => navigate("/"));
  const [creating, setCreating] = useState(can_sign_up && !search.has("refused"));
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [visible, setVisible] = useState(false);
  const Eye = visible ? EyeIcon : EyeSlashIcon;

  return (
    <div className="grid h-dvh md:grid-cols-2">
      <main className="relative flex overflow-y-auto px-6 py-20">
        <p className="absolute top-9 left-6 text-section md:left-10">Carcará</p>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            submit(() =>
              creating ? signUp({ name, email, password }) : signIn(email, password),
            );
          }}
          className="m-auto flex w-full max-w-88 flex-col gap-4 motion-safe:animate-unfold"
        >
          <h1 className="text-display">{creating ? "Criar conta" : "Entrar"}</h1>
          {creating && (
            <Field
              label="Nome"
              value={name}
              maxLength={100}
              required
              autoFocus
              onChange={(event) => setName(event.target.value)}
            />
          )}
          <Field
            label="E-mail"
            type="email"
            autoComplete="username"
            value={email}
            required
            autoFocus={!creating}
            onChange={(event) => setEmail(event.target.value)}
          />
          <FieldBox label="Senha" help={creating && "Pelo menos 8 caracteres"}>
            <input
              type={visible ? "text" : "password"}
              autoComplete={creating ? "new-password" : "current-password"}
              value={password}
              minLength={creating ? 8 : undefined}
              required
              onChange={(event) => setPassword(event.target.value)}
              className="h-full min-w-0 flex-1 outline-none"
            />
            <button
              type="button"
              aria-label={visible ? "Ocultar senha" : "Mostrar senha"}
              onClick={() => setVisible(!visible)}
              className="-mr-2 cursor-pointer rounded-6 p-2 text-secondary transition-colors hover:text-primary"
            >
              <Eye size={20} weight="bold" />
            </button>
          </FieldBox>
          <DialogError>{error ?? refusal(search)}</DialogError>
          <button
            type="submit"
            disabled={busy}
            aria-busy={busy}
            className="h-9 cursor-pointer rounded-6 bg-accent font-semibold text-on-accent transition-opacity disabled:cursor-default disabled:opacity-40"
          >
            {creating ? "Criar conta" : "Entrar"}
          </button>
          {providers.length > 0 && (
            <>
              <p className="flex items-center gap-3 text-caption text-secondary before:h-px before:flex-1 before:bg-raised after:h-px after:flex-1 after:bg-raised">
                ou
              </p>
              <div className="flex gap-2">
                {providers.map((provider) => {
                  const { name, icon: Icon } = details[provider];
                  return (
                    <a
                      key={provider}
                      href={`/api/oauth/${provider}`}
                      className="flex h-9 flex-1 items-center justify-center gap-2 rounded-6 border border-strong font-semibold transition-colors hover:bg-raised"
                    >
                      <Icon size={18} weight="bold" />
                      {name}
                    </a>
                  );
                })}
              </div>
            </>
          )}
          {can_sign_up && (
            <p className="text-secondary">
              {creating ? "Já tem conta?" : "Não tem conta?"}{" "}
              <button
                type="button"
                onClick={() => setCreating(!creating)}
                className="cursor-pointer text-accent hover:underline"
              >
                {creating ? "Entrar" : "Criar conta"}
              </button>
            </p>
          )}
        </form>
      </main>
      <div className="m-3 ml-0 hidden flex-col overflow-hidden rounded-t-10 bg-accent text-on-accent md:flex">
        <div className="grid max-w-174 px-12 pt-13 text-display text-balance">
          <Phrase shown={!creating}>Resiliente como carcará, paciente como mandacaru.</Phrase>
          <Phrase shown={creating}>Comprar, guardar e esperar a chuva.</Phrase>
        </div>
        <Woodcut className="min-h-0 w-full flex-1" />
      </div>
    </div>
  );
}

/** the hidden phrase keeps its room, so that the drawing below never changes size */
function Phrase({ shown, children }: { shown: boolean; children: string }) {
  return (
    <p
      aria-hidden={!shown}
      className="col-start-1 row-start-1 aria-hidden:invisible motion-safe:not-aria-hidden:animate-unfold"
    >
      {children}
    </p>
  );
}
