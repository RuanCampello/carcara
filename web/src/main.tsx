import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import {
  AppLayout,
  Unreachable,
  loader as accountLoader,
} from "./components/layout/app-layout";
import { NewTransaction } from "./features/transactions/new-transaction";
import * as analysis from "./routes/analysis";
import * as contributions from "./routes/contributions";
import * as dashboard from "./routes/dashboard";
import * as income from "./routes/income";
import * as login from "./routes/login";
import * as preferences from "./routes/preferences";
import * as positions from "./routes/positions";
import * as scores from "./routes/scores";
import * as transactions from "./routes/transactions";
import { applyAccent } from "./features/preferences/accent";
import "./styles/index.css";

applyAccent();

const router = createBrowserRouter([
  { path: "/login", HydrateFallback: () => null, ErrorBoundary: Unreachable, ...login },
  {
    id: "app",
    loader: accountLoader,
    ErrorBoundary: Unreachable,
    element: <AppLayout actions={<NewTransaction />} />,
    HydrateFallback: () => null,
    children: [
      { path: "/", ...dashboard },
      { path: "/positions", ...positions },
      { path: "/contributions", ...contributions },
      { path: "/income", ...income },
      { path: "/analysis", ...analysis },
      { path: "/scores", ...scores },
      { path: "/transactions", ...transactions },
      { path: "/preferences", ...preferences },
      { path: "*", element: <p className="text-secondary">Esta tela ainda não existe.</p> },
    ],
  },
]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <RouterProvider router={router} />
  </StrictMode>,
);
