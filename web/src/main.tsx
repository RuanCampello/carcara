import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Sidebar } from "./components/layout/sidebar";
import "./styles/index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Sidebar />
  </StrictMode>,
);
