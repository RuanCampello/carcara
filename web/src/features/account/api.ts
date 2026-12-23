export type Account = { name: string; email: string };

/** who is signed in, and whether someone new could create an account */
export type Session = { account: Account | null; can_sign_up: boolean };

export async function fetchSession(signal: AbortSignal): Promise<Session> {
  const response = await fetch("/api/session", { signal });
  if (!response.ok) throw new Error(`GET /api/session answered ${response.status}`);
  return response.json();
}

export function signIn(email: string, password: string) {
  return send("POST", "/api/session", { email, password });
}

export function signUp(account: Account & { password: string }) {
  return send("POST", "/api/account", account);
}

export function signOut() {
  return send("DELETE", "/api/session");
}

export function updateAccount(account: Account) {
  return send("PUT", "/api/account", account);
}

export function changePassword(current: string, password: string) {
  return send("PUT", "/api/account/password", { current, new: password });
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
  422: "Confira o e-mail e use uma senha de pelo menos 8 caracteres.",
};
