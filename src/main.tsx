import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./estilo.css";

// O app avisa que a janela tem o fundo Mica. No navegador, `?mica` mostra as cores dele.
if ("MICA" in window || (import.meta.env.DEV && location.search.includes("mica"))) document.documentElement.classList.add("mica");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
