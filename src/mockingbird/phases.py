"""Find shots in a continuous take and their phases; find dribble bounces.

Shot rules (side view, cleaned landmarks, y grows downward):

1. **Segment.** A shot is a run of frames where the shooting wrist is above the shoulder,
   lasting at least ``min_raise_s``, whose highest point goes above the nose. Short dips
   below the shoulder (under ``merge_gap_s``) are bridged so jitter doesn't split a shot.
2. **Set point.** The smallest shooting-elbow angle from ``lookback_s`` before the arm
   came up until the wrist's highest point: the arm is most folded, ball loaded.
3. **Release.** The first frame after the set point where the elbow is within
   ``release_tol_deg`` of its straightest angle in the segment: extension is done.
4. **Gather.** The deepest knee bend (smallest mean knee angle) in the ``dip_window_s``
   before the set point.

These thresholds are first guesses. Tune them against hand-labeled release frames with
``evals.frame_errors`` (the Weekend 3 check).

Bounces: the frames where a height signal (the lower wrist, or the ball once it's
tracked) reaches a local lowest point on screen.
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np
from scipy.signal import find_peaks

from mockingbird.angles import (
    ANGLE_DEFS,
    L_SHOULDER,
    L_WRIST,
    NOSE,
    R_SHOULDER,
    R_WRIST,
    joint_angle,
)
from mockingbird.metrics import ShotPhases, Side, body_scale
from mockingbird.pose import _runs

_WRIST = {"left": L_WRIST, "right": R_WRIST}
_SHOULDER = {"left": L_SHOULDER, "right": R_SHOULDER}


@dataclass(frozen=True)
class DetectedShot:
    phases: ShotPhases
    start: int  # first frame of the raised-arm segment
    end: int  # last frame of the raised-arm segment (inclusive)


def _angle(xy: np.ndarray, name: str) -> np.ndarray:
    a, b, c = ANGLE_DEFS[name]
    return joint_angle(xy[:, a], xy[:, b], xy[:, c])


def raised_segments(
    xy: np.ndarray,
    fps: float,
    side: Side = "right",
    min_raise_s: float = 0.15,
    merge_gap_s: float = 0.1,
) -> list[tuple[int, int]]:
    """Half-open [start, end) runs where the shooting wrist is above the nose at its peak
    and above the shoulder throughout."""
    wrist_y = xy[:, _WRIST[side], 1]
    raised = wrist_y < xy[:, _SHOULDER[side], 1]  # NaN compares False

    # Bridge short gaps.
    gap = max(1, round(merge_gap_s * fps))
    for start, end in _runs(~raised):
        if start > 0 and end < len(raised) and end - start <= gap:
            raised[start:end] = True

    segments = []
    for start, end in _runs(raised):
        if end - start < round(min_raise_s * fps):
            continue
        if np.nanmin(wrist_y[start:end]) < np.nanmedian(xy[start:end, NOSE, 1]):
            segments.append((int(start), int(end)))
    return segments


def detect_shots(
    xy: np.ndarray,
    fps: float,
    side: Side = "right",
    lookback_s: float = 0.3,
    dip_window_s: float = 1.0,
    release_tol_deg: float = 8.0,
    **segment_kwargs,
) -> list[DetectedShot]:
    """Find every shot in a take and its gather, set point, and release frames."""
    elbow = _angle(xy, f"{side}_elbow")
    knee = np.nanmean([_angle(xy, "left_knee"), _angle(xy, "right_knee")], axis=0)
    wrist_y = xy[:, _WRIST[side], 1]

    shots = []
    prev_end = 0
    for start, end in raised_segments(xy, fps, side, **segment_kwargs):
        peak = start + int(np.nanargmin(wrist_y[start:end]))

        lo = max(prev_end, start - round(lookback_s * fps))
        if np.isnan(elbow[lo : peak + 1]).all():
            continue
        set_point = lo + int(np.nanargmin(elbow[lo : peak + 1]))

        after = elbow[set_point:end]
        straightest = np.nanmax(after)
        release = set_point + int(np.flatnonzero(after >= straightest - release_tol_deg)[0])

        g_lo = max(prev_end, set_point - round(dip_window_s * fps))
        window = knee[g_lo : set_point + 1]
        gather = g_lo + int(np.nanargmin(window)) if not np.isnan(window).all() else set_point

        shots.append(DetectedShot(ShotPhases(gather, set_point, release), start, end - 1))
        prev_end = end
    return shots


def find_bounces(
    y: np.ndarray,
    fps: float,
    min_interval_s: float = 0.15,
    min_prominence: float = 10.0,
) -> list[int]:
    """Frames where ``y`` (pixel row, larger = lower on screen) hits a local low point.

    ``min_interval_s`` rules out double-counting one bounce; ``min_prominence`` (pixels)
    ignores small wobbles.
    """
    y = np.asarray(y, dtype=float)
    ok = ~np.isnan(y)
    if ok.sum() < 3:
        return []
    t = np.arange(y.size)
    filled = np.interp(t, t[ok], y[ok])
    peaks, _ = find_peaks(
        filled, distance=max(1, round(min_interval_s * fps)), prominence=min_prominence
    )
    return [int(p) for p in peaks]


def bounces_from_wrists(
    xy: np.ndarray,
    fps: float,
    prominence_ratio: float = 0.04,
    lag_frames: int = 0,
    **kwargs,
) -> list[int]:
    """Bounce frames estimated from whichever wrist is lower, until the ball is tracked.

    The hand bottoms out slightly before the ball hits the floor; ``lag_frames`` shifts
    the estimate later once that delay is measured against hand labels. Prominence is a
    share of body height so it works at any camera distance.
    """
    lower_wrist_y = np.fmax(xy[:, L_WRIST, 1], xy[:, R_WRIST, 1])
    scale = body_scale(xy, slice(None))
    found = find_bounces(
        lower_wrist_y, fps, min_prominence=prominence_ratio * scale.height, **kwargs
    )
    return [min(b + lag_frames, len(xy) - 1) for b in found]
