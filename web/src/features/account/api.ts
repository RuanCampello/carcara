/** a way in without a password */
export type Provider = "github" | "google";

type Profile = { name: string; email: string };

export type Account = Profile & {
  email_confirmed: boolean;
  has_password: boolean;
  linked: Provider[];
};

/** who is signed in, and whether someone new could create an account */
export type Session = {
  account: Account | null;
  can_sign_up: boolean;
  /** whether a forgotten password can be recovered */
  sends_email: boolean;
  /** the ones this server has keys for */
  providers: Provider[];
};

export async function fetchSession(signal: AbortSignal): Promise<Session> {
  const response = await fetch("/api/session", { signal });
  if (!response.ok) throw new Error(`GET /api/session answered ${response.status}`);
  return response.json();
}

export function signIn(email: string, password: string) {
  return send("POST", "/api/session", { email, password });
}

export function signUp(account: Profile & { password: string }) {
  return send("POST", "/api/account", account);
}

export function signOut() {
  return send("DELETE", "/api/session");
}

/** a new e-mail also takes the password, and waits to be confirmed if the server sends e-mails */
export function updateAccount(account: Profile & { current: string }) {
  return send("PUT", "/api/account", account);
}

export function resendConfirmation() {
  return send("POST", "/api/account/confirmation");
}

export function confirmEmail(token: string) {
  return send("PUT", "/api/account/confirmation", { token });
}

export function requestReset(email: string) {
  return send("POST", "/api/password-reset", { email });
}

export function resetPassword(token: string, password: string) {
  return send("PUT", "/api/password-reset", { token, password });
}

export function changePassword(current: string, password: string) {
  return send("PUT", "/api/account/password", { current, new: password });
}

export function unlink(provider: Provider) {
  return send("DELETE", `/api/oauth/${provider}`);
}

/** answers null when it went well, or why it did not */
async function send(method: string, path: string, body?: unknown): Promise<string | null> {
  const response = await fetch(path, {
    method,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (response.ok) return null;
  return refusals[response.status] ?? "Algo deu errado. Tente de novo.";
}

const refusals: Record<number, string> = {
  401: "E-mail ou senha incorretos.",
  403: "Este servidor não aceita novas contas.",
  409: "Já existe uma conta com este e-mail.",
  410: "Este link já foi usado ou venceu. Peça outro.",
  429: "Muitas tentativas. Espere alguns minutos e tente de novo.",
  502: "Não foi possível enviar o e-mail. Tente de novo mais tarde.",
  422: "Confira o e-mail e use uma senha de pelo menos 8 caracteres.",
};
