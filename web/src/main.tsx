import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <main className="p-4">
      <h1 className="text-titulo">Carcará</h1>
      <section className="mt-4 rounded-10 border border-default bg-card p-4">
        <p className="text-legenda text-secondary">Tokens do Figma</p>
        <button className="mt-3 rounded-6 bg-accent px-3 py-2 text-corpo font-bold text-on-accent">
          + Lançamento
        </button>
      </section>
    </main>
  </StrictMode>,
);
