import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import { AppLayout } from "./components/layout/app-layout";
import * as positions from "./routes/positions";
import "./styles/index.css";

const router = createBrowserRouter([
  {
    Component: AppLayout,
    HydrateFallback: () => null,
    children: [
      { path: "/positions", ...positions },
      { path: "*", element: <p className="text-secondary">Esta tela ainda não existe.</p> },
    ],
  },
]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <RouterProvider router={router} />
  </StrictMode>,
);
