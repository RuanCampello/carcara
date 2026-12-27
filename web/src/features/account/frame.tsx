import type { ReactNode } from "react";
import { Woodcut } from "./woodcut";

/** the pages of who is not signed in: a form beside the woodcut */
export function AccountFrame({
  welcoming = false,
  onSubmit,
  children,
}: {
  /** to someone new */
  welcoming?: boolean;
  onSubmit: () => void;
  children: ReactNode;
}) {
  return (
    <div className="grid h-dvh md:grid-cols-2">
      <main className="relative flex overflow-y-auto px-6 py-20">
        <p className="absolute top-9 left-6 text-section md:left-10">Carcará</p>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            onSubmit();
          }}
          className="m-auto flex w-full max-w-88 flex-col gap-4 motion-safe:animate-unfold"
        >
          {children}
        </form>
      </main>
      <div className="m-3 ml-0 hidden flex-col overflow-hidden rounded-t-10 bg-accent text-on-accent md:flex">
        <div className="grid max-w-174 px-12 pt-13 text-display text-balance">
          <Phrase shown={!welcoming}>Resiliente como carcará, paciente como mandacaru.</Phrase>
          <Phrase shown={welcoming}>Comprar, guardar e esperar a chuva.</Phrase>
        </div>
        <Woodcut className="min-h-0 w-full flex-1" />
      </div>
    </div>
  );
}

export function SubmitButton({ busy, children }: { busy: boolean; children: string }) {
  return (
    <button
      type="submit"
      disabled={busy}
      aria-busy={busy}
      className="h-9 cursor-pointer rounded-6 bg-accent font-semibold text-on-accent transition-opacity disabled:cursor-default disabled:opacity-40"
    >
      {children}
    </button>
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
