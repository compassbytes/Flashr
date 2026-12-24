import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { fitWindow } from "./fit";

// Zelfde maten als in tauri.conf.json
if (location.hash === "#splash") fitWindow(660, 240, 660, 240);
else fitWindow(1208, 788, 1068, 728);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
