import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import { AppLayout } from "./components/layout/app-layout";
import { NewTransaction } from "./features/transactions/new-transaction";
import * as positions from "./routes/positions";
import * as transactions from "./routes/transactions";
import "./styles/index.css";

const router = createBrowserRouter([
  {
    element: <AppLayout actions={<NewTransaction />} />,
    HydrateFallback: () => null,
    children: [
      { path: "/positions", ...positions },
      { path: "/transactions", ...transactions },
      { path: "*", element: <p className="text-secondary">Esta tela ainda não existe.</p> },
    ],
  },
]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <RouterProvider router={router} />
  </StrictMode>,
);
