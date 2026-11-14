"""Pose extraction and cleanup.

Runs MediaPipe Pose Landmarker on every frame of a clip, then turns the raw output into
something the rest of the pipeline can trust:

1. Landmarks are converted from normalized coordinates to pixels. Normalized x and y are
   scaled by width and height separately, so angles measured in normalized space are
   distorted on any non-square video.
2. Low-visibility points are marked missing (NaN) rather than trusted.
3. Short gaps are filled by linear interpolation; long gaps stay missing.
4. Each run of valid frames is smoothed with a Savitzky-Golay filter, which removes
   jitter while keeping peaks (like the elbow angle at release) sharper than a moving
   average would.
"""

from __future__ import annotations

from dataclasses import dataclass, replace
from pathlib import Path

import numpy as np
from scipy.signal import savgol_filter

NUM_LANDMARKS = 33

MODEL_URL = (
    "https://storage.googleapis.com/mediapipe-models/pose_landmarker/"
    "pose_landmarker_heavy/float16/latest/pose_landmarker_heavy.task"
)
DEFAULT_MODEL_PATH = Path("models/pose_landmarker_heavy.task")


@dataclass(frozen=True)
class PoseTrack:
    """Per-frame body landmarks for one clip.

    xy: (T, 33, 2) pixel coordinates, NaN where missing. y grows downward.
    z: (T, 33) MediaPipe relative depth (rough; not used for metrics).
    visibility: (T, 33) MediaPipe visibility score in [0, 1], 0 where no pose found.
    """

    xy: np.ndarray
    z: np.ndarray
    visibility: np.ndarray
    fps: float
    width: int
    height: int

    @property
    def num_frames(self) -> int:
        return self.xy.shape[0]

    def save(self, path: str | Path) -> None:
        np.savez_compressed(
            path,
            xy=self.xy,
            z=self.z,
            visibility=self.visibility,
            meta=np.array([self.fps, self.width, self.height], dtype=float),
        )

    @classmethod
    def load(cls, path: str | Path) -> PoseTrack:
        with np.load(path) as f:
            fps, width, height = f["meta"]
            return cls(
                xy=f["xy"],
                z=f["z"],
                visibility=f["visibility"],
                fps=float(fps),
                width=int(width),
                height=int(height),
            )


def extract_pose(
    video_path: str | Path,
    model_path: str | Path = DEFAULT_MODEL_PATH,
    min_confidence: float = 0.5,
) -> PoseTrack:
    """Run MediaPipe Pose Landmarker on every frame of ``video_path``."""
    import cv2
    import mediapipe as mp
    from mediapipe.tasks.python import BaseOptions, vision

    model_path = Path(model_path)
    if not model_path.exists():
        raise FileNotFoundError(
            f"Pose model not found at {model_path}. Download it with `mockingbird download-model`."
        )

    cap = cv2.VideoCapture(str(video_path))
    if not cap.isOpened():
        raise OSError(f"Could not open video {video_path}")
    fps = cap.get(cv2.CAP_PROP_FPS) or 30.0
    width = int(cap.get(cv2.CAP_PROP_FRAME_WIDTH))
    height = int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT))

    options = vision.PoseLandmarkerOptions(
        base_options=BaseOptions(model_asset_path=str(model_path)),
        running_mode=vision.RunningMode.VIDEO,
        num_poses=1,
        min_pose_detection_confidence=min_confidence,
        min_pose_presence_confidence=min_confidence,
        min_tracking_confidence=min_confidence,
    )

    xy, z, vis = [], [], []
    with vision.PoseLandmarker.create_from_options(options) as landmarker:
        frame_idx = 0
        while True:
            ok, frame = cap.read()
            if not ok:
                break
            rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            image = mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb)
            # VIDEO mode needs strictly increasing timestamps in milliseconds.
            ts = int(round(frame_idx * 1000.0 / fps))
            result = landmarker.detect_for_video(image, ts)
            fxy, fz, fvis = _frame_arrays(result, width, height)
            xy.append(fxy)
            z.append(fz)
            vis.append(fvis)
            frame_idx += 1
    cap.release()

    if not xy:
        raise ValueError(f"No frames decoded from {video_path}")
    return PoseTrack(
        xy=np.stack(xy),
        z=np.stack(z),
        visibility=np.stack(vis),
        fps=float(fps),
        width=width,
        height=height,
    )


def _frame_arrays(result, width: int, height: int) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    xy = np.full((NUM_LANDMARKS, 2), np.nan)
    z = np.full(NUM_LANDMARKS, np.nan)
    vis = np.zeros(NUM_LANDMARKS)
    if result.pose_landmarks:
        for k, lm in enumerate(result.pose_landmarks[0]):
            xy[k] = (lm.x * width, lm.y * height)
            z[k] = lm.z
            vis[k] = lm.visibility if lm.visibility is not None else 1.0
    return xy, z, vis


def missing_mask(track: PoseTrack, min_visibility: float = 0.5) -> np.ndarray:
    """(T, 33) boolean array, True where a landmark is absent or not visible enough."""
    return np.isnan(track.xy).any(axis=-1) | (track.visibility < min_visibility)


def missing_rate(
    track: PoseTrack,
    joints: list[int] | None = None,
    min_visibility: float = 0.5,
) -> dict[str, float]:
    """Share of frames where key joints are lost.

    Returns ``any`` (share of frames missing at least one of ``joints``) and one entry
    per joint index.
    """
    mask = missing_mask(track, min_visibility)
    if joints is not None:
        mask = mask[:, joints]
    else:
        joints = list(range(NUM_LANDMARKS))
    rates = {"any": float(mask.any(axis=1).mean())}
    rates.update({str(j): float(mask[:, i].mean()) for i, j in enumerate(joints)})
    return rates


def fill_gaps(values: np.ndarray, max_gap: int) -> np.ndarray:
    """Linearly interpolate NaN runs of length <= ``max_gap`` along axis 0.

    Leading/trailing NaNs and longer gaps are left as NaN: inventing several frames of
    motion is worse than admitting the joint was lost.
    """
    out = np.array(values, dtype=float, copy=True)
    flat = out.reshape(out.shape[0], -1)
    t = np.arange(flat.shape[0])
    for c in range(flat.shape[1]):
        col = flat[:, c]
        nan = np.isnan(col)
        if not nan.any() or nan.all():
            continue
        for start, end in _runs(nan):
            if start == 0 or end == len(col) or end - start > max_gap:
                continue
            col[start:end] = np.interp(t[start:end], [start - 1, end], [col[start - 1], col[end]])
    return out


def smooth(values: np.ndarray, window: int = 7, polyorder: int = 2) -> np.ndarray:
    """Savitzky-Golay smoothing along axis 0, applied separately to each NaN-free run.

    Runs shorter than ``window`` are left unsmoothed. ``window`` must be odd.
    """
    if window % 2 == 0:
        raise ValueError("window must be odd")
    out = np.array(values, dtype=float, copy=True)
    flat = out.reshape(out.shape[0], -1)
    for c in range(flat.shape[1]):
        col = flat[:, c]
        for start, end in _runs(~np.isnan(col)):
            if end - start >= window:
                col[start:end] = savgol_filter(col[start:end], window, polyorder)
    return out


def clean(
    track: PoseTrack,
    min_visibility: float = 0.5,
    max_gap: int = 5,
    window: int = 7,
    polyorder: int = 2,
) -> PoseTrack:
    """Mask low-visibility points, fill short gaps, and smooth."""
    xy = track.xy.copy()
    xy[missing_mask(track, min_visibility)] = np.nan
    xy = smooth(fill_gaps(xy, max_gap), window, polyorder)
    return replace(track, xy=xy)


def _runs(mask: np.ndarray) -> list[tuple[int, int]]:
    """Half-open [start, end) index ranges where a 1-D boolean mask is True."""
    padded = np.concatenate([[False], mask, [False]])
    edges = np.flatnonzero(np.diff(padded.astype(int)))
    return list(zip(edges[::2], edges[1::2], strict=True))
