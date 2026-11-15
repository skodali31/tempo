"""Per-phase shooting and dribbling metrics.

Every metric is an angle, a time, or a ratio to body size, never a raw pixel distance,
because bodies and camera distances differ between you and the reference.

Inputs are a cleaned (T, 33, 2) landmark array in pixels (y grows downward) plus the
phase frames found by ``phases.py``.

Body size: MediaPipe has no top-of-head point, so "body height" here is the height of the
nose above the floor while standing, measured from frames before the shot starts. It is
a consistent yardstick for comparing ratios, not your real height.

Assumes a level camera. A tilted camera skews heights and the floor line.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from typing import Literal

import numpy as np

from mockingbird.angles import (
    ANGLE_DEFS,
    L_FOOT,
    L_HEEL,
    L_WRIST,
    NOSE,
    R_FOOT,
    R_HEEL,
    R_WRIST,
    joint_angle,
)

Side = Literal["left", "right"]
_WRIST = {"left": L_WRIST, "right": R_WRIST}
_HEEL = {"left": L_HEEL, "right": R_HEEL}
_FOOT = {"left": L_FOOT, "right": R_FOOT}
_FEET = [L_HEEL, R_HEEL, L_FOOT, R_FOOT]


@dataclass(frozen=True)
class ShotPhases:
    """Frame indices for one shot. ``gather`` is the deepest point of the dip."""

    gather: int
    set_point: int
    release: int

    def __post_init__(self):
        if not self.gather <= self.set_point <= self.release:
            raise ValueError(f"phases out of order: {self}")


@dataclass(frozen=True)
class BodyScale:
    floor_y: float  # pixel row of the floor (feet while standing)
    height: float  # nose height above the floor while standing, in pixels


def body_scale(xy: np.ndarray, frames: Sequence[int] | slice) -> BodyScale:
    """Estimate the floor line and body height from frames where you stand on the floor."""
    window = xy[frames]
    floor_y = float(np.nanmedian(np.nanmax(window[:, _FEET, 1], axis=1)))
    height = float(np.nanmedian(floor_y - window[:, NOSE, 1]))
    if not np.isfinite(height) or height <= 0:
        raise ValueError("could not measure body height; are the nose and feet visible?")
    return BodyScale(floor_y, height)


def _angle_at(xy: np.ndarray, name: str, frame: int) -> float:
    a, b, c = ANGLE_DEFS[name]
    return float(joint_angle(xy[frame, a], xy[frame, b], xy[frame, c]))


def _height_ratio(y: float, scale: BodyScale) -> float:
    return (scale.floor_y - y) / scale.height


def shot_metrics(
    xy: np.ndarray,
    phases: ShotPhases,
    fps: float,
    side: Side = "right",
    scale: BodyScale | None = None,
    hoop_direction: Sequence[float] | None = None,
    standing_frames: int = 5,
) -> dict[str, float]:
    """Metrics for one shot.

    ``side`` is the shooting arm. ``scale`` defaults to the ``standing_frames`` frames
    before the gather. ``hoop_direction`` is an image-plane (dx, dy) vector pointing from
    the shooter's spot toward the hoop, marked once per session; foot angle is skipped
    without it.
    """
    if scale is None:
        start = max(0, phases.gather - standing_frames)
        scale = body_scale(xy, slice(start, max(phases.gather, start + 1)))

    g, s, r = phases.gather, phases.set_point, phases.release
    knees = [ANGLE_DEFS["left_knee"], ANGLE_DEFS["right_knee"]]
    knee_curve = np.nanmean(
        [joint_angle(xy[g : r + 1, a], xy[g : r + 1, b], xy[g : r + 1, c]) for a, b, c in knees],
        axis=0,
    )

    out = {
        "elbow_at_set_deg": _angle_at(xy, f"{side}_elbow", s),
        "elbow_at_release_deg": _angle_at(xy, f"{side}_elbow", r),
        "shoulder_at_release_deg": _angle_at(xy, f"{side}_shoulder", r),
        "knee_min_deg": float(np.nanmin(knee_curve)),
        "release_height_ratio": _height_ratio(float(xy[r, _WRIST[side], 1]), scale),
        "set_height_ratio": _height_ratio(float(xy[s, _WRIST[side], 1]), scale),
        "gather_to_release_s": (r - g) / fps,
        "set_to_release_s": (r - s) / fps,
    }
    if hoop_direction is not None:
        out["foot_angle_deg"] = foot_angle(xy, g, hoop_direction, side)
    return out


def foot_angle(
    xy: np.ndarray, frame: int, hoop_direction: Sequence[float], side: Side = "right"
) -> float:
    """Angle in degrees between the foot (heel to toe) and the hoop direction at ``frame``.

    This is a 2D projection. From a pure side view the foot is foreshortened, so check
    this metric's camera-angle sensitivity before trusting it.
    """
    foot = xy[frame, _FOOT[side]] - xy[frame, _HEEL[side]]
    hoop = np.asarray(hoop_direction, dtype=float)
    return float(joint_angle(foot, np.zeros(2), hoop))


def dribble_hands(
    xy: np.ndarray, bounces: Sequence[int], lookback: int = 3
) -> list[Literal["L", "R"]]:
    """Guess which hand pushed the ball down for each bounce.

    Uses whichever wrist is lower (closer to the floor) on average over the ``lookback``
    frames before the bounce. Replace with ball-to-wrist distance once the ball
    detector exists.
    """
    hands: list[Literal["L", "R"]] = []
    for b in bounces:
        lo = max(0, b - lookback)
        window = xy[lo : b + 1]
        left_y = np.nanmean(window[:, L_WRIST, 1])
        right_y = np.nanmean(window[:, R_WRIST, 1])
        hands.append("L" if left_y > right_y else "R")
    return hands


def dribble_metrics(
    xy: np.ndarray,
    bounces: Sequence[int],
    fps: float,
    scale: BodyScale | None = None,
    ball_y: np.ndarray | None = None,
) -> dict[str, float]:
    """Metrics for one dribbling clip.

    ``bounces`` are the frames where the ball hits the floor. Dribble height is the top of
    each dribble (ball apex if ``ball_y`` is given, otherwise the dribbling wrist's
    highest point) between consecutive bounces, as a share of body height; the median is
    reported. ``scale`` defaults to the whole clip, since feet stay planted.
    """
    bounces = sorted(bounces)
    if len(bounces) < 2:
        raise ValueError("need at least 2 bounces")
    scale = scale or body_scale(xy, slice(None))
    hands = dribble_hands(xy, bounces)
    duration = (bounces[-1] - bounces[0]) / fps

    heights = []
    for (b0, b1), hand in zip(zip(bounces[:-1], bounces[1:], strict=True), hands[1:], strict=True):
        if ball_y is not None:
            top_y = np.nanmin(ball_y[b0 : b1 + 1])
        else:
            wrist = L_WRIST if hand == "L" else R_WRIST
            top_y = np.nanmin(xy[b0 : b1 + 1, wrist, 1])
        heights.append(_height_ratio(float(top_y), scale))

    switches = sum(a != b for a, b in zip(hands[:-1], hands[1:], strict=True))
    return {
        "bounce_rate_hz": (len(bounces) - 1) / duration,
        "hand_switch_rate_hz": switches / duration,
        "dribble_height_ratio": float(np.median(heights)),
        "num_bounces": float(len(bounces)),
    }
