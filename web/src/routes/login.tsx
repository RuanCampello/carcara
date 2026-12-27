import { useState } from "react";
import {
  redirect,
  useLoaderData,
  useNavigate,
  useSearchParams,
  type LoaderFunctionArgs,
} from "react-router";
import { DialogError } from "@/components/dialog";
import { Field } from "@/components/fields";
import { fetchSession, requestReset, signIn, signUp } from "@/features/account/api";
import { AccountFrame, SubmitButton } from "@/features/account/frame";
import { PasswordField } from "@/features/account/password-field";
import { providers as details, refusal } from "@/features/account/providers";
import { useSubmit } from "@/features/account/use-submit";

type Mode = "entering" | "creating" | "forgetting";

const titles: Record<Mode, string> = {
  entering: "Entrar",
  creating: "Criar conta",
  forgetting: "Esqueci minha senha",
};
const link = "cursor-pointer text-accent hover:underline";

export async function loader({ request: { signal } }: LoaderFunctionArgs) {
  const session = await fetchSession(signal);
  return session.account ? redirect("/") : session;
}

export function Component() {
  const { can_sign_up, sends_email, providers } = useLoaderData<typeof loader>();
  const navigate = useNavigate();
  const [search] = useSearchParams();
  const [mode, setMode] = useState<Mode>(() => {
    if (sends_email && search.has("forgot")) return "forgetting";
    return can_sign_up && !search.has("refused") ? "creating" : "entering";
  });
  /** where a link was sent to */
  const [sentTo, setSentTo] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const { busy, error, clear, submit } = useSubmit(() =>
    mode === "forgetting" ? setSentTo(email) : navigate("/"),
  );

  const go = (mode: Mode) => {
    setMode(mode);
    setSentTo(null);
    clear();
  };
  const send = () => {
    if (mode === "creating") return signUp({ name, email, password });
    return mode === "entering" ? signIn(email, password) : requestReset(email);
  };

  if (sentTo) {
    return (
      <AccountFrame onSubmit={() => go("entering")}>
        <h1 className="text-display">Veja seu e-mail</h1>
        <p className="text-secondary">
          Se <span className="wrap-anywhere text-primary">{sentTo}</span> tiver uma conta, o link
          chega em alguns minutos. Olhe também o spam.
        </p>
        <SubmitButton busy={false}>Voltar</SubmitButton>
      </AccountFrame>
    );
  }

  return (
    <AccountFrame welcoming={mode === "creating"} onSubmit={() => submit(send)}>
      <h1 className="text-display">{titles[mode]}</h1>
      {mode === "creating" && (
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
        key={mode}
        label="E-mail"
        type="email"
        autoComplete="username"
        value={email}
        required
        autoFocus={mode !== "creating"}
        onChange={(event) => setEmail(event.target.value)}
      />
      {mode !== "forgetting" && (
        <PasswordField
          label="Senha"
          isNew={mode === "creating"}
          value={password}
          onChange={setPassword}
        />
      )}
      {mode === "entering" && sends_email && (
        <button type="button" onClick={() => go("forgetting")} className={`self-start ${link}`}>
          Esqueci minha senha
        </button>
      )}
      <DialogError>{error ?? refusal(search)}</DialogError>
      <SubmitButton busy={busy}>{mode === "forgetting" ? "Enviar link" : titles[mode]}</SubmitButton>
      {mode === "forgetting" ? (
        <button type="button" onClick={() => go("entering")} className={`self-start ${link}`}>
          Voltar
        </button>
      ) : (
        <>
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
              {mode === "creating" ? "Já tem conta?" : "Não tem conta?"}{" "}
              <button
                type="button"
                onClick={() => go(mode === "creating" ? "entering" : "creating")}
                className={link}
              >
                {mode === "creating" ? "Entrar" : "Criar conta"}
              </button>
            </p>
          )}
        </>
      )}
    </AccountFrame>
  );
}
