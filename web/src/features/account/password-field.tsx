import { EyeIcon, EyeSlashIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { FieldBox } from "@/components/fields";

export function PasswordField({
  label,
  isNew,
  value,
  autoFocus,
  onChange,
}: {
  label: string;
  /** being chosen now, and not typed to come in */
  isNew: boolean;
  value: string;
  autoFocus?: boolean;
  onChange: (value: string) => void;
}) {
  const [visible, setVisible] = useState(false);
  const Eye = visible ? EyeIcon : EyeSlashIcon;

  return (
    <FieldBox label={label} help={isNew && "Pelo menos 8 caracteres"}>
      <input
        type={visible ? "text" : "password"}
        autoComplete={isNew ? "new-password" : "current-password"}
        value={value}
        minLength={isNew ? 8 : undefined}
        required
        autoFocus={autoFocus}
        onChange={(event) => onChange(event.target.value)}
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
  );
}
