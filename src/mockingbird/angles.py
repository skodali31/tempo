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
