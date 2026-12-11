import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ready } from "./tempo";
import "./style.css";
import "./Install";

// The browser may offer to install Tempo before the page has drawn its Install button.
window.addEventListener("beforeinstallprompt", (e) => {
  e.preventDefault();
  window.tempoInstall = e as typeof window.tempoInstall;
});

// Keep a copy of the page so the installed app works offline. Only for the built site:
// in development it would serve stale files.
if (import.meta.env.PROD && "serviceWorker" in navigator) {
  navigator.serviceWorker.register("./sw.js").catch(() => {
    // Without it the site works the same, just not offline.
  });
}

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
