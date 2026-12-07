import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/fonts.css";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/screens.css";
import { DataProvider } from "./state";
import { App } from "./App";
import { Flyout } from "./screens/Flyout";

declare global {
  interface Window {
    __FETTLE__?: { view: "main" | "flyout"; tab?: string };
  }
}

// The browser preview can show the flyout with ?view=flyout.
const view = window.__FETTLE__?.view ?? new URLSearchParams(location.search).get("view") ?? "main";
document.documentElement.dataset.view = view;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <DataProvider>{view === "flyout" ? <Flyout /> : <App />}</DataProvider>
  </StrictMode>,
);
