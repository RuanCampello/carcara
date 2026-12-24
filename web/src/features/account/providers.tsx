import { GithubLogoIcon, GoogleLogoIcon, type Icon } from "@phosphor-icons/react";
import type { Provider } from "./api";

export const providers: Record<Provider, { name: string; icon: Icon }> = {
  github: { name: "GitHub", icon: GithubLogoIcon },
  google: { name: "Google", icon: GoogleLogoIcon },
};

/** why the server sent someone back, from the address it sent them to */
export function refusal(search: URLSearchParams) {
  const code = search.get("refused");
  return code && (refusals[code] ?? refusals.failed);
}

const refusals: Record<string, string> = {
  failed: "Não deu para entrar. Tente de novo.",
  closed: "Este servidor não aceita novas contas.",
  taken: "Já existe uma conta com este e-mail. Entre com a senha e conecte em Preferências.",
  no_email: "Essa conta não tem um e-mail verificado.",
  linked: "Essa conta já está conectada a outra pessoa, ou você já conectou outra.",
};
