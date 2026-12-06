import React from "react";
import ReactDOM from "react-dom/client";
import { TvApp } from "./TvApp";
import "../styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <TvApp />
  </React.StrictMode>,
);
