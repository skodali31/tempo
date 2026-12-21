import { useEffect, useRef, useState } from "react";
import type { Side } from "./tempo";

export type Control = { base: number; bonus: number };
export type Times = Record<Side, number>;
export function formatTime(ms: number) {
  const seconds = Math.ceil(Math.max(0, ms) / 1000);
  return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
}

const presets = [
  [1, 0],
  [2, 1],
  [3, 0],
  [3, 2],
  [5, 0],
  [5, 3],
  [10, 0],
  [15, 10],
];

export function ClockSettings({ control, start }: { control: Control | null; start: (value: Control | null) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const base = (control?.base ?? 300000) / 1000;
  const initial = {
    minutes: String(Math.floor(base / 60)),
    seconds: String(base % 60),
    bonus: String((control?.bonus ?? 2000) / 1000),
  };
  const [draft, setDraft] = useState(initial);
  const field = (name: keyof typeof draft) => ({
    name,
    value: draft[name],
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => setDraft({ ...draft, [name]: e.target.value }),
  });
  return (
    <div className="setting">
      Clock
      <button
        className="btn"
        aria-label="Set chess clock"
        onClick={() => {
          setDraft(initial);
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
          <div className="clock-presets" role="group" aria-label="Time presets">
            {presets.map(([minutes, bonus]) => (
              <button
                type="button"
                className="btn"
                key={minutes + "+" + bonus}
                aria-pressed={
                  draft.minutes === String(minutes) && draft.seconds === "0" && draft.bonus === String(bonus)
                }
                onClick={() => {
                  dialog.current?.querySelector("input")?.setCustomValidity("");
                  setDraft({ minutes: String(minutes), seconds: "0", bonus: String(bonus) });
                }}
              >
                {minutes} + {bonus}
              </button>
            ))}
          </div>
          <p>Each player starts with</p>
          <div className="clock-fields">
            <label>
              Minutes
              <input type="number" min="0" max="999" required {...field("minutes")} />
            </label>
            <label>
              Seconds
              <input type="number" min="0" max="59" required {...field("seconds")} />
            </label>
          </div>
          <label>
            Seconds added after each move
            <input type="number" min="0" max="999" required {...field("bonus")} />
          </label>
          <p>Starting a new game resets the board. The clock starts after your first move.</p>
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
