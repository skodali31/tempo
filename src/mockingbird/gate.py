"""Variation gate: report a difference only when it is bigger than your own noise.

If your elbow angle at the set point varies by 6 degrees from shot to shot, telling you
that you are 4 degrees off the pro is telling you to fix noise. The gate compares each
difference with your shot-to-shot standard deviation (and, when measured, with how much
the metric moves just from changing the camera angle) and only flags what clears both.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass

import numpy as np


@dataclass(frozen=True)
class Spread:
    mean: float
    sd: float
    n: int


@dataclass(frozen=True)
class GateResult:
    metric: str
    user_mean: float
    user_sd: float
    n: int
    reference: float
    diff: float  # user_mean - reference
    threshold: float
    flagged: bool
    reason: str

    @property
    def effect(self) -> float:
        """Difference in units of your own spread (larger = more clearly real)."""
        return abs(self.diff) / self.user_sd if self.user_sd > 0 else float("inf")


def spread(values: Sequence[float]) -> Spread:
    """Mean and sample standard deviation of one metric across your shots (NaNs dropped)."""
    x = np.asarray(values, dtype=float)
    x = x[~np.isnan(x)]
    if x.size == 0:
        return Spread(float("nan"), float("nan"), 0)
    sd = float(x.std(ddof=1)) if x.size > 1 else float("nan")
    return Spread(float(x.mean()), sd, int(x.size))


def gate(
    user: Mapping[str, Sequence[float]],
    reference: Mapping[str, float | Sequence[float]],
    k: float = 1.0,
    min_shots: int = 5,
    angle_sensitivity: Mapping[str, float] | None = None,
) -> list[GateResult]:
    """Compare per-shot user metrics with reference values.

    ``user`` maps metric name to one value per shot. ``reference`` maps metric name to a
    single value or to per-clip values (their mean is used). A difference is flagged when
    ``|diff| > max(k * user_sd, angle_sensitivity[metric])`` and there are at least
    ``min_shots`` user shots. Results are sorted with flagged metrics first, largest
    effect first.
    """
    angle_sensitivity = angle_sensitivity or {}
    results = []
    for metric, values in user.items():
        if metric not in reference:
            continue
        s = spread(values)
        ref = float(np.nanmean(np.atleast_1d(np.asarray(reference[metric], dtype=float))))
        diff = s.mean - ref
        threshold = max(k * s.sd, angle_sensitivity.get(metric, 0.0))

        if s.n < min_shots:
            flagged, reason = False, f"only {s.n} shots; need {min_shots}"
        elif np.isnan(diff):
            flagged, reason = False, "missing values"
        elif abs(diff) > threshold + 1e-9:  # epsilon: float noise is not a difference
            flagged, reason = True, f"|diff| {abs(diff):.3g} > threshold {threshold:.3g}"
        else:
            flagged, reason = False, f"|diff| {abs(diff):.3g} within threshold {threshold:.3g}"

        results.append(GateResult(metric, s.mean, s.sd, s.n, ref, diff, threshold, flagged, reason))
    results.sort(key=lambda r: (not r.flagged, -r.effect if r.flagged else 0.0))
    return results
