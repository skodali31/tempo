import { useEffect, useRef, useState } from "react";
import type { Side } from "./tempo";

export type Control = { base: number; bonus: number };
export type Times = Record<Side, number>;
export function formatTime(ms: number) {
  const seconds = Math.ceil(Math.max(0, ms) / 1000);
  return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
}

export function ClockSettings({ control, start }: { control: Control | null; start: (value: Control | null) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const base = (control?.base ?? 300000) / 1000;
  return (
    <div className="setting">
      Clock
      <button
        className="btn"
        aria-label="Set chess clock"
        onClick={() => {
          dialog.current?.querySelector("form")?.reset();
          dialog.current?.querySelector("input")?.setCustomValidity("");
          dialog.current?.showModal();
        }}
      >
        {control ? formatTime(control.base) + " + " + control.bonus / 1000 + "s" : "Off"} ›
      </button>
      <dialog className="clock-dialog" ref={dialog} aria-label="Chess clock">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const data = new FormData(e.currentTarget);
            const seconds = Number(data.get("minutes")) * 60 + Number(data.get("seconds"));
            if (!seconds) {
              const input = e.currentTarget.querySelector("input")!;
              input.setCustomValidity("Choose at least one second.");
              input.reportValidity();
              return;
            }
            dialog.current?.close();
            start({ base: seconds * 1000, bonus: Number(data.get("bonus")) * 1000 });
          }}
          onInput={(e) => e.currentTarget.querySelector("input")!.setCustomValidity("")}
        >
          <h2>Chess clock</h2>
          <p>Each player starts with</p>
          <div className="clock-fields">
            <label>
              Minutes
              <input type="number" min="0" max="999" required name="minutes" defaultValue={Math.floor(base / 60)} />
            </label>
            <label>
              Seconds
              <input type="number" min="0" max="59" required name="seconds" defaultValue={base % 60} />
            </label>
          </div>
          <label>
            Seconds added after each move
            <input
              type="number"
              min="0"
              max="999"
              required
              name="bonus"
              defaultValue={(control?.bonus ?? 2000) / 1000}
            />
          </label>
          <p>Starting a new game resets the board. The clock starts immediately.</p>
          <button className="btn" type="submit">
            Start timed game
          </button>
          {control && (
            <button
              className="btn"
              type="button"
              onClick={() => {
                dialog.current?.close();
                start(null);
              }}
            >
              Start untimed game
            </button>
          )}
          <button className="btn" type="button" onClick={() => dialog.current?.close()}>
            Cancel
          </button>
        </form>
      </dialog>
    </div>
  );
}

export function ClockFace({ side, time, started }: { side: Side; time: number; started: number | null }) {
  const [now, tick] = useState(performance.now());
  useEffect(() => {
    if (started === null) return;
    const timer = setInterval(() => tick(performance.now()), 100);
    return () => clearInterval(timer);
  }, [started]);
  const left = time - (started === null ? 0 : Math.max(0, now - started));
  return (
    <span className="clock-face" role="timer" aria-label={side + " clock"} data-running={started !== null}>
      {formatTime(left)}
    </span>
  );
}
