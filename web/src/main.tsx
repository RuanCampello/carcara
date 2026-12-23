import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import { AppLayout } from "./components/layout/app-layout";
import { NewTransaction } from "./features/transactions/new-transaction";
import * as contributions from "./routes/contributions";
import * as dashboard from "./routes/dashboard";
import * as income from "./routes/income";
import * as positions from "./routes/positions";
import * as scores from "./routes/scores";
import * as transactions from "./routes/transactions";
import "./styles/index.css";

const router = createBrowserRouter([
  {
    element: <AppLayout actions={<NewTransaction />} />,
    HydrateFallback: () => null,
    children: [
      { path: "/", ...dashboard },
      { path: "/positions", ...positions },
      { path: "/contributions", ...contributions },
      { path: "/income", ...income },
      { path: "/scores", ...scores },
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
