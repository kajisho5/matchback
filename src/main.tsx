import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { settle, start } from "./api";
import { Help } from "./parts/Help";
import "./app.css";

// 右クリックの「再読み込み」などは、アプリには要らない
if (!import.meta.env.DEV) window.addEventListener("contextmenu", (e) => !(e.target instanceof HTMLInputElement) && e.preventDefault());

// ヘルプの窓は index.html#help/項目 で開かれる
const help = location.hash.match(/^#help\/?(.*)$/);
// 言葉が決まってから描く
void settle().finally(() => {
  if (!help) void start();
  createRoot(document.getElementById("root")!).render(<StrictMode>{help ? <Help first={help[1]} /> : <App />}</StrictMode>);
});
