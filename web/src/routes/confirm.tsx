import { useLocation, useNavigate } from "react-router";
import { DialogError } from "@/components/dialog";
import { confirmEmail } from "@/features/account/api";
import { AccountFrame, SubmitButton } from "@/features/account/frame";
import { useSubmit } from "@/features/account/use-submit";

/** waits for a click, as some mail services open every link before the person does */
export function Component() {
  const token = useLocation().hash.slice(1);
  const navigate = useNavigate();
  const { busy, error, submit } = useSubmit(() => navigate("/preferences", { replace: true }));

  return (
    <AccountFrame onSubmit={() => submit(() => confirmEmail(token))}>
      <h1 className="text-display">Confirmar e-mail</h1>
      <DialogError>{error}</DialogError>
      <SubmitButton busy={busy}>Confirmar</SubmitButton>
    </AccountFrame>
  );
}
