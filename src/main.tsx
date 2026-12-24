import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { start } from "./api";
import "./app.css";

// 右クリックの「再読み込み」などは、アプリには要らない
if (!import.meta.env.DEV) window.addEventListener("contextmenu", (e) => !(e.target instanceof HTMLInputElement) && e.preventDefault());

void start();
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
