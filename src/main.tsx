import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./sizes.css";
import { fitWindow } from "./fit";

// Zelfde maten als in tauri.conf.json
if (location.hash === "#splash") fitWindow(660, 240, 660, 240);
else fitWindow(1208, 788, 900, 560, true);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
