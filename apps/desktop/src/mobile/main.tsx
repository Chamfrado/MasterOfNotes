// Second Vite entry (mobile.html, SPEC-017). Imports nothing from @tauri-apps/*: the phone has no Tauri.
import React from "react";
import ReactDOM from "react-dom/client";
import { MobileApp } from "./MobileApp";
import "../styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <MobileApp />
  </React.StrictMode>,
);
