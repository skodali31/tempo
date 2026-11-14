"""Joint-angle geometry shared by the pose, metrics, and alignment steps."""

from __future__ import annotations

import numpy as np


def joint_angle(a: np.ndarray, b: np.ndarray, c: np.ndarray) -> np.ndarray:
    """Angle at vertex ``b`` formed by points ``a``-``b``-``c``, in degrees.

    Works on single points of shape ``(D,)`` or on sequences of shape ``(T, D)``,
    where D is 2 (image x, y) or 3. Returns NaN where either limb has zero length
    (for example when a keypoint is missing and was filled with the same value).
    """
    a, b, c = (np.asarray(p, dtype=float) for p in (a, b, c))
    ba = a - b
    bc = c - b
    norms = np.linalg.norm(ba, axis=-1) * np.linalg.norm(bc, axis=-1)
    with np.errstate(invalid="ignore", divide="ignore"):
        cos = np.sum(ba * bc, axis=-1) / norms
    cos = np.clip(cos, -1.0, 1.0)
    return np.where(norms > 0, np.degrees(np.arccos(cos)), np.nan)


# MediaPipe Pose landmark indices used by the metrics.
NOSE = 0
L_SHOULDER, R_SHOULDER = 11, 12
L_ELBOW, R_ELBOW = 13, 14
L_WRIST, R_WRIST = 15, 16
L_INDEX, R_INDEX = 19, 20
L_HIP, R_HIP = 23, 24
L_KNEE, R_KNEE = 25, 26
L_ANKLE, R_ANKLE = 27, 28
L_HEEL, R_HEEL = 29, 30
L_FOOT, R_FOOT = 31, 32

# name -> (a, vertex, c). The angle is measured at the vertex.
ANGLE_DEFS: dict[str, tuple[int, int, int]] = {}
for _side, (sh, el, wr, idx, hip, kn, an, ft) in {
    "left": (L_SHOULDER, L_ELBOW, L_WRIST, L_INDEX, L_HIP, L_KNEE, L_ANKLE, L_FOOT),
    "right": (R_SHOULDER, R_ELBOW, R_WRIST, R_INDEX, R_HIP, R_KNEE, R_ANKLE, R_FOOT),
}.items():
    ANGLE_DEFS[f"{_side}_elbow"] = (sh, el, wr)
    ANGLE_DEFS[f"{_side}_shoulder"] = (hip, sh, el)
    ANGLE_DEFS[f"{_side}_wrist"] = (el, wr, idx)
    ANGLE_DEFS[f"{_side}_hip"] = (sh, hip, kn)
    ANGLE_DEFS[f"{_side}_knee"] = (hip, kn, an)
    ANGLE_DEFS[f"{_side}_ankle"] = (kn, an, ft)


def angle_series(xy: np.ndarray, names: list[str] | None = None) -> dict[str, np.ndarray]:
    """Per-frame joint angles in degrees from a (T, 33, 2) landmark array.

    NaN wherever any of the three landmarks is missing.
    """
    names = names or list(ANGLE_DEFS)
    return {n: joint_angle(*(xy[:, i] for i in ANGLE_DEFS[n])) for n in names}
