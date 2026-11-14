"""Sync two clips by motion with constrained dynamic time warping (DTW).

Two people shoot at different speeds, so lining clips up by clock time puts your release
next to the pro's dip. DTW instead finds the frame-to-frame matching that makes the two
joint-angle sequences most similar, so release lines up with release.

Unconstrained DTW can "cheat" by matching one frame to dozens of frames in the other
clip. A Sakoe-Chiba band keeps the path within a fixed distance of the diagonal, which
caps how far one clip can be stretched relative to the other. ``max_hold`` on the result
reports the longest stretch that actually happened so it can be checked.
"""

from __future__ import annotations

import math
from dataclasses import dataclass

import numpy as np


@dataclass(frozen=True)
class Alignment:
    path: np.ndarray  # (K, 2) matched (i, j) frame pairs, monotonic, from (0,0) to (n-1,m-1)
    cost: float  # total distance along the path
    n: int
    m: int

    @property
    def normalized_cost(self) -> float:
        return self.cost / len(self.path)

    @property
    def max_hold(self) -> int:
        """Longest run of frames in one clip matched to a single frame of the other."""
        longest = 1
        for axis in (0, 1):
            col = self.path[:, axis]
            run = 1
            for a, b in zip(col[:-1], col[1:], strict=True):
                run = run + 1 if a == b else 1
                longest = max(longest, run)
        return longest

    def map_a_to_b(self, i: int) -> int:
        """Frame in clip B that frame ``i`` of clip A lines up with (median of matches)."""
        js = self.path[self.path[:, 0] == i, 1]
        if js.size == 0:
            raise IndexError(f"frame {i} is outside clip A (0..{self.n - 1})")
        return int(np.median(js))

    def map_b_to_a(self, j: int) -> int:
        """Frame in clip A that frame ``j`` of clip B lines up with (median of matches)."""
        is_ = self.path[self.path[:, 1] == j, 0]
        if is_.size == 0:
            raise IndexError(f"frame {j} is outside clip B (0..{self.m - 1})")
        return int(np.median(is_))


def prepare_features(angles: dict[str, np.ndarray], names: list[str]) -> np.ndarray:
    """Stack named angle series into a (T, d) array ready for DTW.

    Missing values are filled by interpolation (holding the edge values), and each
    channel is z-scored within the clip. Z-scoring removes constant offsets between two
    bodies (for example someone who always bends their knees less), so the alignment
    follows the timing of the motion instead of its absolute size.
    """
    cols = []
    for name in names:
        x = np.asarray(angles[name], dtype=float)
        ok = ~np.isnan(x)
        if not ok.any():
            raise ValueError(f"angle {name!r} is missing in every frame")
        t = np.arange(x.size)
        x = np.interp(t, t[ok], x[ok])
        sd = x.std()
        cols.append((x - x.mean()) / sd if sd > 0 else x - x.mean())
    return np.stack(cols, axis=1)


def dtw(a: np.ndarray, b: np.ndarray, band: float = 0.2) -> Alignment:
    """Align sequences ``a`` (n, d) and ``b`` (m, d) with a Sakoe-Chiba band.

    ``band`` is the half-width of the allowed corridor as a fraction of the longer clip.
    Smaller values allow less stretching. The corridor is always at least wide enough
    for a path to exist.
    """
    a = np.atleast_2d(np.asarray(a, dtype=float).T).T
    b = np.atleast_2d(np.asarray(b, dtype=float).T).T
    n, m = len(a), len(b)
    if n == 0 or m == 0:
        raise ValueError("sequences must be non-empty")
    if np.isnan(a).any() or np.isnan(b).any():
        raise ValueError("sequences must not contain NaN; use prepare_features first")

    dist = np.linalg.norm(a[:, None, :] - b[None, :, :], axis=-1)
    slope = (m - 1) / (n - 1) if n > 1 else 0.0
    width = max(math.ceil(band * max(n, m)), math.ceil(max(slope, 1 / slope if slope else 1)))

    acc = np.full((n, m), np.inf)
    for i in range(n):
        center = i * slope
        lo = max(0, math.floor(center - width))
        hi = min(m - 1, math.ceil(center + width))
        for j in range(lo, hi + 1):
            if i == 0 and j == 0:
                best = 0.0
            else:
                best = min(
                    acc[i - 1, j] if i > 0 else np.inf,
                    acc[i, j - 1] if j > 0 else np.inf,
                    acc[i - 1, j - 1] if i > 0 and j > 0 else np.inf,
                )
            acc[i, j] = dist[i, j] + best

    if not np.isfinite(acc[-1, -1]):
        raise RuntimeError("no path inside the band; widen it")

    # Backtrack from the end.
    i, j = n - 1, m - 1
    path = [(i, j)]
    while (i, j) != (0, 0):
        steps = []
        if i > 0 and j > 0:
            steps.append((acc[i - 1, j - 1], i - 1, j - 1))
        if i > 0:
            steps.append((acc[i - 1, j], i - 1, j))
        if j > 0:
            steps.append((acc[i, j - 1], i, j - 1))
        _, i, j = min(steps)
        path.append((i, j))
    path.reverse()

    return Alignment(path=np.array(path), cost=float(acc[-1, -1]), n=n, m=m)


def alignment_error(alignment: Alignment, event_a: int, event_b: int) -> int:
    """Frames between where the alignment puts ``event_a`` and where it really is in B.

    With hand-labeled release frames in both clips, this is the alignment error from the
    project's metrics table.
    """
    return abs(alignment.map_a_to_b(event_a) - event_b)
