// "Install": makes Tempo an app with its own window and Dock icon, which also works
// offline. Chrome and Edge can install straight away; Safari does it from its own menu,
// so there the button says where to look.
import { useEffect, useState } from "react";

interface InstallPrompt extends Event {
  prompt(): Promise<void>;
  userChoice: Promise<{ outcome: "accepted" | "dismissed" }>;
}

declare global {
  interface Window {
    /** Saved by main.tsx, since the browser may offer it before this button exists. */
    tempoInstall?: InstallPrompt | null;
  }
}

const installed = () =>
  matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;

/** Where to find "install" in browsers that don't offer it to the page. */
function howTo(): string {
  const ua = navigator.userAgent;
  const apple = /Macintosh|iPhone|iPad/.test(ua);
  const safari = apple && /Safari/.test(ua) && !/Chrome|CriOS|Edg|Firefox|FxiOS/.test(ua);
  const touch = navigator.maxTouchPoints > 1;
  if (safari && touch) return "In Safari, tap the Share button, then Add to Home Screen.";
  if (safari) return "In Safari, choose File › Add to Dock. Tempo then opens in its own window and works offline.";
  if (/Firefox/.test(ua)) return "Firefox can't install web apps. Open this page in Safari, Chrome or Edge to get Tempo as an app.";
  return "Use the install button at the right of the address bar, or Install Tempo in the browser's menu.";
}

export function Install({ onNote }: { onNote(text: string): void }) {
  const [offer, setOffer] = useState<InstallPrompt | null>(() => window.tempoInstall ?? null);
  const [done, setDone] = useState(installed);

  useEffect(() => {
    const ready = (e: Event) => {
      e.preventDefault();
      window.tempoInstall = e as InstallPrompt;
      setOffer(e as InstallPrompt);
    };
    const finished = () => setDone(true);
    window.addEventListener("beforeinstallprompt", ready);
    window.addEventListener("appinstalled", finished);
    return () => {
      window.removeEventListener("beforeinstallprompt", ready);
      window.removeEventListener("appinstalled", finished);
    };
  }, []);

  if (done) return null;

  const install = async () => {
    if (!offer) {
      onNote(howTo());
      return;
    }
    await offer.prompt();
    const { outcome } = await offer.userChoice;
    window.tempoInstall = null;
    setOffer(null);
    if (outcome === "accepted") setDone(true);
  };

  return (
    <button className="btn install" onClick={install} title="Get Tempo as an app with its own window">
      Install
    </button>
  );
}
