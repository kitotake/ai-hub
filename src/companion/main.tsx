import React from "react";
import ReactDOM from "react-dom/client";
import { CompanionApp } from "./CompanionApp";
import "../styles/companion-window.scss";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <CompanionApp />
  </React.StrictMode>,
);
