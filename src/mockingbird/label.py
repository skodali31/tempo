"""Frame-labeling tool for Weekend 1 ground truth.

Step through a clip frame by frame and mark release frames (shots) or bounce frames
(dribbling). Labels are saved to CSV in ``labels/``; re-labeling a clip replaces its
old rows.

Keys:
    a / d      back / forward 1 frame
    z / c      back / forward 10 frames
    space      play / pause
    m          mark current frame
    x          remove the mark nearest to the current frame
    q          save and quit
    Esc        quit without saving
"""

from __future__ import annotations

import csv
from pathlib import Path

import numpy as np

LABEL_FILES = {"release": "releases.csv", "bounce": "bounces.csv"}


def read_labels(path: str | Path) -> dict[str, list[int]]:
    """Load ``clip_id,frame`` rows into {clip_id: sorted frames}."""
    path = Path(path)
    out: dict[str, list[int]] = {}
    if not path.exists():
        return out
    with path.open(newline="") as f:
        reader = csv.reader(f)
        next(reader, None)  # header
        for row in reader:
            if len(row) >= 2:
                out.setdefault(row[0], []).append(int(row[1]))
    return {k: sorted(v) for k, v in out.items()}


def write_labels(path: str | Path, mode: str, clip_id: str, frames: list[int]) -> None:
    """Replace ``clip_id``'s rows in the label file with ``frames``, keeping other clips."""
    path = Path(path)
    labels = read_labels(path)
    labels[clip_id] = sorted(set(frames))
    if not labels[clip_id]:
        del labels[clip_id]
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["clip_id", f"{mode}_frame"])
        for cid in sorted(labels):
            for fr in labels[cid]:
                w.writerow([cid, fr])


class FrameReader:
    """Random access to video frames; sequential reads stay fast."""

    def __init__(self, path: str | Path):
        import cv2

        self._cv2 = cv2
        self.cap = cv2.VideoCapture(str(path))
        if not self.cap.isOpened():
            raise OSError(f"Could not open video {path}")
        self.num_frames = int(self.cap.get(cv2.CAP_PROP_FRAME_COUNT))
        self.fps = self.cap.get(cv2.CAP_PROP_FPS) or 30.0
        self._next = 0  # index of the frame the next read() returns

    def get(self, i: int) -> np.ndarray:
        i = int(np.clip(i, 0, self.num_frames - 1))
        if i != self._next:
            self.cap.set(self._cv2.CAP_PROP_POS_FRAMES, i)
        ok, frame = self.cap.read()
        if not ok:
            raise OSError(f"Could not read frame {i}")
        self._next = i + 1
        return frame

    def close(self) -> None:
        self.cap.release()


def nearest(marks: list[int], frame: int) -> int | None:
    return min(marks, key=lambda m: abs(m - frame)) if marks else None


def run(video: str | Path, mode: str, labels_dir: str | Path = "labels", width: int = 1280) -> None:
    """Open the labeling window for one clip."""
    import cv2

    if mode not in LABEL_FILES:
        raise ValueError(f"mode must be one of {sorted(LABEL_FILES)}")
    video = Path(video)
    clip_id = video.stem
    label_path = Path(labels_dir) / LABEL_FILES[mode]
    marks = read_labels(label_path).get(clip_id, [])

    reader = FrameReader(video)
    win = f"MockingBird labeler: {clip_id} ({mode})"
    cv2.namedWindow(win, cv2.WINDOW_NORMAL)
    i, playing = 0, False
    try:
        while True:
            frame = reader.get(i)
            scale = width / frame.shape[1]
            view = cv2.resize(frame, None, fx=scale, fy=scale) if scale < 1 else frame.copy()
            _draw_overlay(view, i, reader, marks)
            cv2.imshow(win, view)

            key = cv2.waitKey(int(1000 / reader.fps) if playing else 0) & 0xFF
            if playing and key == 255:  # no key pressed while playing
                i = min(i + 1, reader.num_frames - 1)
                playing = i < reader.num_frames - 1
                continue
            if key == ord("q"):
                write_labels(label_path, mode, clip_id, marks)
                print(f"Saved {len(marks)} {mode} frame(s) for {clip_id} to {label_path}")
                return
            if key == 27:
                print("Quit without saving")
                return
            step = {ord("a"): -1, ord("d"): 1, ord("z"): -10, ord("c"): 10}.get(key)
            if step:
                i = int(np.clip(i + step, 0, reader.num_frames - 1))
            elif key == ord(" "):
                playing = not playing
            elif key == ord("m") and i not in marks:
                marks = sorted([*marks, i])
            elif key == ord("x") and (n := nearest(marks, i)) is not None:
                marks = [m for m in marks if m != n]
    finally:
        reader.close()
        cv2.destroyAllWindows()


def _draw_overlay(view: np.ndarray, i: int, reader: FrameReader, marks: list[int]) -> None:
    import cv2

    marked = " MARKED" if i in marks else ""
    lines = [
        f"frame {i}/{reader.num_frames - 1}  t={i / reader.fps:.2f}s{marked}",
        f"marks: {marks}",
        "a/d +-1  z/c +-10  space play  m mark  x unmark  q save  esc quit",
    ]
    for k, text in enumerate(lines):
        y = 30 + 30 * k
        cv2.putText(view, text, (12, y), cv2.FONT_HERSHEY_SIMPLEX, 0.7, (0, 0, 0), 4)
        color = (0, 0, 255) if (k == 0 and marked) else (255, 255, 255)
        cv2.putText(view, text, (12, y), cv2.FONT_HERSHEY_SIMPLEX, 0.7, color, 2)
