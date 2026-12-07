import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { applyTheme, readCachedTheme } from "./lib/theme";
import "./index.css";

applyTheme(readCachedTheme());

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
