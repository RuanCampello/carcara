import { useState } from "react";
import { Link, useLocation, useNavigate } from "react-router";
import { DialogError } from "@/components/dialog";
import { resetPassword } from "@/features/account/api";
import { AccountFrame, SubmitButton } from "@/features/account/frame";
import { PasswordField } from "@/features/account/password-field";
import { useSubmit } from "@/features/account/use-submit";

/** where the link of a forgotten password leads, with its token after the # */
export function Component() {
  const token = useLocation().hash.slice(1);
  const navigate = useNavigate();
  const { busy, error, submit } = useSubmit(() => navigate("/", { replace: true }));
  const [password, setPassword] = useState("");

  return (
    <AccountFrame onSubmit={() => submit(() => resetPassword(token, password))}>
      <h1 className="text-display">Nova senha</h1>
      <PasswordField label="Nova senha" isNew autoFocus value={password} onChange={setPassword} />
      <DialogError>{error}</DialogError>
      <SubmitButton busy={busy}>Salvar e entrar</SubmitButton>
      <Link to="/login?forgot" className="self-start text-accent hover:underline">
        Pedir outro link
      </Link>
    </AccountFrame>
  );
}
