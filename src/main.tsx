import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { setLanguage, systemLanguage } from "./i18n";
import { knownLanguage } from "./lib/language";
import "./styles.css";

const draw = () =>
  ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );

setLanguage(systemLanguage());
// The screen comes in the language somebody chose, and does not change it before their eyes. But it comes: if the
// settings take long to be read, it is in that of the system until they are.
void Promise.race([knownLanguage(), new Promise((done) => setTimeout(done, 1500))]).then(draw);
