import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ready } from "./tempo";
import "./style.css";

const root = createRoot(document.getElementById("root")!);
ready.then(
  () =>
    root.render(
      <StrictMode>
        <App />
      </StrictMode>,
    ),
  (e) => root.render(<p className="fatal">Couldn't load Tempo: {String(e)}</p>),
);
