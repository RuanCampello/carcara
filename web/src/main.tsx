import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter, type LoaderFunction } from "react-router";
import { RouterProvider } from "react-router/dom";
import {
  AppLayout,
  Loading,
  Unreachable,
  loader as accountLoader,
} from "./components/layout/app-layout";
import { NewTransaction } from "./features/transactions/new-transaction";
import * as analysis from "./routes/analysis";
import * as confirm from "./routes/confirm";
import * as contributions from "./routes/contributions";
import * as dashboard from "./routes/dashboard";
import * as fund from "./routes/fund";
import * as income from "./routes/income";
import * as login from "./routes/login";
import * as preferences from "./routes/preferences";
import * as positions from "./routes/positions";
import * as reset from "./routes/reset";
import * as scores from "./routes/scores";
import * as stock from "./routes/stock";
import * as transactions from "./routes/transactions";
import { keepLoad, refreshKept } from "./lib/kept-loads";
import "./styles/index.css";

/** a screen that opens at once from its second visit on */
function keptScreen(path: string, screen: { loader: LoaderFunction }) {
  return { path, ...screen, loader: keepLoad(path, screen.loader) };
}

/** each stock or fund is a screen of its own */
function keepEach(loader: LoaderFunction): LoaderFunction {
  return (args) => keepLoad(new URL(args.request.url).pathname, loader)(args, undefined);
}

const router = createBrowserRouter([
  { path: "/login", HydrateFallback: () => null, ErrorBoundary: Unreachable, ...login },
  { path: "/reset", ...reset },
  { path: "/confirm", ...confirm },
  {
    id: "app",
    loader: keepLoad("app", accountLoader),
    ErrorBoundary: Unreachable,
    element: <AppLayout actions={<NewTransaction />} />,
    HydrateFallback: Loading,
    children: [
      keptScreen("/", dashboard),
      keptScreen("/positions", positions),
      keptScreen("/contributions", contributions),
      keptScreen("/income", income),
      keptScreen("/analysis", analysis),
      keptScreen("/scores", scores),
      keptScreen("/transactions", transactions),
      { path: "/stocks/:ticker", ...stock, loader: keepEach(stock.loader) },
      { path: "/funds/:ticker", ...fund, loader: keepEach(fund.loader) },
      { path: "/preferences", ...preferences },
      { path: "*", element: <p className="text-secondary">Esta tela ainda não existe.</p> },
    ],
  },
]);

refreshKept(router);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <RouterProvider router={router} />
  </StrictMode>,
);
