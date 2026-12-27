import React from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Bar } from "./Bar";
import "./style.css";
import "./bar.css";

const bar = new URLSearchParams(location.search).has("indicator");
// The bar's window is transparent; bar.css clears the page background for it.
document.documentElement.classList.toggle("bar-page", bar);

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{bar ? <Bar /> : <App />}</React.StrictMode>,
);
