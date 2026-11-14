"""Measurements behind the README results table.

These compare what the pipeline detects with your hand labels, so every number on the
resume comes from a function here rather than from eyeballing.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass

import numpy as np


@dataclass(frozen=True)
class FrameErrorSummary:
    n: int
    median: float
    worst: int
    within_2: float  # share of events detected within 2 frames


def frame_errors(
    detected: Mapping[str, int | None], labeled: Mapping[str, int]
) -> FrameErrorSummary:
    """Release-frame error: |detected - labeled| per clip, over clips that have a label.

    A clip with no detection counts as a miss and is reported as the worst case
    (``worst = -1`` means at least one labeled clip had no detection at all).
    """
    errs, misses = [], 0
    for clip, truth in labeled.items():
        found = detected.get(clip)
        if found is None:
            misses += 1
        else:
            errs.append(abs(int(found) - int(truth)))
    n = len(errs) + misses
    if not errs:
        return FrameErrorSummary(n, float("nan"), -1, 0.0)
    arr = np.array(errs)
    return FrameErrorSummary(
        n=n,
        median=float(np.median(arr)),
        worst=-1 if misses else int(arr.max()),
        within_2=float((arr <= 2).sum() / n),
    )


@dataclass(frozen=True)
class EventScores:
    tp: int
    fp: int
    fn: int

    @property
    def precision(self) -> float:
        return self.tp / (self.tp + self.fp) if self.tp + self.fp else float("nan")

    @property
    def recall(self) -> float:
        return self.tp / (self.tp + self.fn) if self.tp + self.fn else float("nan")


def match_events(detected: Sequence[int], labeled: Sequence[int], tol: int = 2) -> EventScores:
    """Precision/recall for events like dribble bounces.

    Each labeled event can be matched by at most one detection within ``tol`` frames.
    Closest pairs are matched first.
    """
    pairs = sorted(
        (abs(d - t), di, ti)
        for di, d in enumerate(detected)
        for ti, t in enumerate(labeled)
        if abs(d - t) <= tol
    )
    used_d, used_t = set(), set()
    for _, di, ti in pairs:
        if di not in used_d and ti not in used_t:
            used_d.add(di)
            used_t.add(ti)
    tp = len(used_d)
    return EventScores(tp=tp, fp=len(detected) - tp, fn=len(labeled) - tp)


def angle_sensitivity(view_a: Sequence[float], view_b: Sequence[float]) -> float:
    """Median absolute change in a metric between two camera angles of the same shots."""
    a = np.asarray(view_a, dtype=float)
    b = np.asarray(view_b, dtype=float)
    if a.shape != b.shape:
        raise ValueError("both views must have one value per shot, in the same order")
    return float(np.nanmedian(np.abs(a - b)))
