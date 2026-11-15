"""Synthetic stick-figure shooter for tests and for building the UI before real footage.

Produces a (T, 33, 2) pixel landmark array of someone taking jump shots from a side
view, plus the true gather / set point / release frames, so detectors can be scored
exactly. Real footage is messier; these clips only check that the logic is right.
"""

from __future__ import annotations

import math

import numpy as np

from mockingbird.angles import (
    L_ANKLE,
    L_ELBOW,
    L_FOOT,
    L_HEEL,
    L_HIP,
    L_KNEE,
    L_SHOULDER,
    L_WRIST,
    NOSE,
    R_ANKLE,
    R_ELBOW,
    R_FOOT,
    R_HEEL,
    R_HIP,
    R_KNEE,
    R_SHOULDER,
    R_WRIST,
)
from mockingbird.metrics import ShotPhases

FLOOR_Y = 1000.0
SHOULDER = np.array([500.0, 350.0])
UPPER_ARM, FOREARM = 150.0, 100.0

# Shooting arm as (shoulder flexion, elbow angle) in degrees. Flexion 0 = arm hanging
# down, 90 = pointing at the hoop, 180 = straight up. Elbow 180 = straight arm.
ARM_REST = np.array([0.0, 180.0])
ARM_SET = np.array([100.0, 70.0])
ARM_RELEASE = np.array([160.0, 175.0])


def arm_positions(flexion: float, elbow: float) -> tuple[np.ndarray, np.ndarray]:
    """Elbow and wrist pixel positions for a side view facing +x (toward the hoop)."""
    th = math.radians(flexion)
    e = SHOULDER + UPPER_ARM * np.array([math.sin(th), math.cos(th)])
    tf = th + math.radians(180.0 - elbow)  # forearm folds up toward the head
    w = e + FOREARM * np.array([math.sin(tf), math.cos(tf)])
    return e, w


def standing_pose() -> np.ndarray:
    """Upright figure with both sides overlapping, as seen from the side."""
    e, w = arm_positions(*ARM_REST)
    f = np.full((33, 2), np.nan)
    pts = {
        (NOSE,): (500, 250),
        (L_SHOULDER, R_SHOULDER): tuple(SHOULDER),
        (L_ELBOW, R_ELBOW): tuple(e),
        (L_WRIST, R_WRIST): tuple(w),
        (L_HIP, R_HIP): (500, 600),
        (L_KNEE, R_KNEE): (500, 800),
        (L_ANKLE, R_ANKLE): (500, 980),
        (L_HEEL, R_HEEL): (500, FLOOR_Y),
        (L_FOOT, R_FOOT): (530, FLOOR_Y),
    }
    for idx, p in pts.items():
        f[list(idx)] = p
    return f


def set_knee_angle(frame: np.ndarray, knee_deg: float) -> None:
    """Tilt both thighs so the hip-knee-ankle angle equals ``knee_deg``."""
    tilt = math.radians(180.0 - knee_deg)
    frame[[L_HIP, R_HIP]] = frame[L_KNEE] + 200 * np.array([math.sin(tilt), -math.cos(tilt)])


def _lerp(a, b, n: int) -> list:
    """``n`` evenly spaced steps from a (exclusive) to b (inclusive)."""
    return [a + (b - a) * (k / n) for k in range(1, n + 1)]


def shot_take(
    num_shots: int = 3,
    fps: float = 30.0,
    set_elbow_offset: float = 0.0,
    jitter: float = 0.0,
    rest_frames: int = 20,
    seed: int = 0,
) -> tuple[np.ndarray, list[ShotPhases]]:
    """A continuous take of ``num_shots`` jump shots with rest between them.

    ``set_elbow_offset`` changes the elbow angle at the set point (degrees). ``jitter``
    adds per-shot random variation to it (standard deviation, degrees) so the shooter has
    a nonzero shot-to-shot spread. Timing is defined in frames at 30 fps and stretched
    for other frame rates.
    """
    rng = np.random.default_rng(seed)

    def n(frames: int) -> int:
        return max(1, round(frames * fps / 30.0))

    knee: list[float] = []
    arm: list[np.ndarray] = []
    truths = []

    def hold(k: float, a: np.ndarray, frames: int) -> None:
        knee.extend([k] * frames)
        arm.extend([a] * frames)

    hold(180.0, ARM_REST, n(rest_frames))
    for _ in range(num_shots):
        offset = set_elbow_offset + (rng.normal(0, jitter) if jitter else 0.0)
        arm_set = ARM_SET + np.array([0.0, offset])
        arm_mid = ARM_REST + 0.3 * (arm_set - ARM_REST)

        # Dip: knees bend to 120 deg; the arm starts rising near the bottom.
        dip, still = n(8), n(5)
        knee.extend(_lerp(180.0, 120.0, dip))
        arm.extend([ARM_REST] * still + _lerp(ARM_REST, arm_mid, dip - still))
        gather = len(knee) - 1

        # Rise: knees extend while the arm reaches the set point.
        rise = n(8)
        knee.extend(_lerp(120.0, 180.0, rise))
        arm.extend(_lerp(arm_mid, arm_set, rise))
        set_point = len(knee) - 1

        # Shot: the elbow extends to release.
        shot = n(4)
        knee.extend([180.0] * shot)
        arm.extend(_lerp(arm_set, ARM_RELEASE, shot))
        release = len(knee) - 1

        hold(180.0, ARM_RELEASE, n(6))  # follow-through
        back = n(10)
        knee.extend([180.0] * back)
        arm.extend(_lerp(ARM_RELEASE, ARM_REST, back))
        hold(180.0, ARM_REST, n(rest_frames))

        truths.append(ShotPhases(gather, set_point, release))

    xy = np.stack([standing_pose() for _ in knee])
    for t, (k, a) in enumerate(zip(knee, arm, strict=True)):
        set_knee_angle(xy[t], k)
        xy[t, R_ELBOW], xy[t, R_WRIST] = arm_positions(*a)
    return xy, truths


def dribble_take(
    num_bounces: int = 10,
    fps: float = 30.0,
    period_frames: int = 12,
    hands: str = "R",
) -> tuple[np.ndarray, list[int]]:
    """Stationary dribbling. ``hands`` cycles over bounces, e.g. "RL" for crossovers.

    The dribbling wrist follows a smooth up-and-down path whose lowest point is the
    bounce frame. Returns the landmarks and the true bounce frames.
    """
    period = max(2, round(period_frames * fps / 30.0))
    t_total = period * (num_bounces + 1)
    xy = np.stack([standing_pose() for _ in range(t_total)])
    bounces = [period * (k + 1) for k in range(num_bounces)]
    for k, b in enumerate(bounces):
        wrist = R_WRIST if hands[k % len(hands)] == "R" else L_WRIST
        for t in range(b - period // 2, min(b + period // 2, t_total)):
            phase = (t - b) / (period / 2)  # -1..1, 0 at the bounce
            xy[t, wrist, 1] = 700 + 100 * math.cos(phase * math.pi / 2)
    return xy, bounces
