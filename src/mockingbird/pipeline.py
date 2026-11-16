"""End-to-end analysis: pose track -> shots and phases -> metrics -> alignment -> gate.

``compare`` is what the CLI, and later the API worker, call. Its report is plain JSON:
per-shot phases and metrics for both sides, the gated differences, and the frame-by-frame
alignment between a representative user shot and a representative reference shot (which
the web player uses to keep the two videos in sync).
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from dataclasses import asdict, dataclass
from pathlib import Path

import numpy as np

from mockingbird.align import dtw, prepare_features
from mockingbird.angles import angle_series
from mockingbird.gate import gate
from mockingbird.metrics import ShotPhases, Side, dribble_metrics, shot_metrics
from mockingbird.phases import bounces_from_wrists, detect_shots
from mockingbird.pose import DEFAULT_MODEL_PATH, PoseTrack, clean, extract_pose


@dataclass(frozen=True)
class ShotResult:
    track: int  # index of the clip this shot came from
    start: int
    end: int
    phases: ShotPhases
    metrics: dict[str, float]


def load_track(path: str | Path, model_path: str | Path = DEFAULT_MODEL_PATH) -> PoseTrack:
    """Load a saved .npz pose track, or run pose extraction and cleanup on a video."""
    path = Path(path)
    if path.suffix == ".npz":
        return PoseTrack.load(path)
    return clean(extract_pose(path, model_path))


def analyze_shots(
    tracks: Sequence[PoseTrack],
    side: Side = "right",
    hoop_direction: Sequence[float] | None = None,
) -> list[ShotResult]:
    results = []
    for ti, track in enumerate(tracks):
        for shot in detect_shots(track.xy, track.fps, side):
            m = shot_metrics(track.xy, shot.phases, track.fps, side, hoop_direction=hoop_direction)
            results.append(ShotResult(ti, shot.start, shot.end, shot.phases, m))
    return results


def analyze_dribble(track: PoseTrack) -> dict:
    """Bounces and dribble metrics. Problems with the footage (no person found, too few
    bounces) come back as an ``error`` message rather than an exception."""
    try:
        bounces = bounces_from_wrists(track.xy, track.fps)
    except ValueError:
        return {"bounces": [], "metrics": {}, "error": "no person found: nose and feet not visible"}
    if len(bounces) < 2:
        return {"bounces": bounces, "metrics": {}, "error": "fewer than 2 bounces detected"}
    return {"bounces": bounces, "metrics": dribble_metrics(track.xy, bounces, track.fps)}


def representative(shots: Sequence[ShotResult]) -> int:
    """Index of the shot closest to the average shot (z-scored over all metrics)."""
    keys = sorted(set.intersection(*(set(s.metrics) for s in shots)))
    m = np.array([[s.metrics[k] for k in keys] for s in shots], dtype=float)
    sd = np.nanstd(m, axis=0)
    z = (m - np.nanmean(m, axis=0)) / np.where(sd > 0, sd, 1.0)
    return int(np.nanargmin(np.nansum(z**2, axis=1)))


def _shot_window(track: PoseTrack, shot: ShotResult, pad_s: float) -> tuple[int, int]:
    pad = round(pad_s * track.fps)
    return max(0, shot.phases.gather - pad), min(track.num_frames, shot.phases.release + pad + 1)


def align_shots(
    user_track: PoseTrack,
    user_shot: ShotResult,
    ref_track: PoseTrack,
    ref_shot: ShotResult,
    side: Side = "right",
    band: float = 0.2,
    pad_s: float = 0.5,
) -> dict:
    """DTW-align two shots on their joint-angle curves.

    Returns the path in absolute frame numbers of each clip, plus how far the alignment
    puts the user's release from the reference's detected release.
    """
    names = [f"{side}_elbow", f"{side}_shoulder", f"{side}_knee", f"{side}_hip"]
    (u0, u1), (r0, r1) = (
        _shot_window(user_track, user_shot, pad_s),
        _shot_window(ref_track, ref_shot, pad_s),
    )
    fu = prepare_features(angle_series(user_track.xy[u0:u1], names), names)
    fr = prepare_features(angle_series(ref_track.xy[r0:r1], names), names)
    al = dtw(fu, fr, band=band)
    mapped = al.map_a_to_b(user_shot.phases.release - u0) + r0
    return {
        "user_window": [u0, u1 - 1],
        "ref_window": [r0, r1 - 1],
        "path": (al.path + [u0, r0]).tolist(),
        "release_gap_frames": abs(mapped - ref_shot.phases.release),
        "max_hold_frames": al.max_hold,
        "normalized_cost": al.normalized_cost,
    }


def compare(
    user_tracks: Sequence[PoseTrack],
    ref_tracks: Sequence[PoseTrack],
    side: Side = "right",
    hoop_direction: Sequence[float] | None = None,
    k: float = 1.0,
    min_shots: int = 5,
    angle_sensitivity: Mapping[str, float] | None = None,
) -> dict:
    user = analyze_shots(user_tracks, side, hoop_direction)
    ref = analyze_shots(ref_tracks, side, hoop_direction)
    report: dict = {
        "side": side,
        "user": {"num_shots": len(user), "shots": [asdict(s) for s in user]},
        "reference": {"num_shots": len(ref), "shots": [asdict(s) for s in ref]},
        "gate": [],
        "alignment": None,
    }
    if not user or not ref:
        report["error"] = "no shots detected in " + ("your clips" if not user else "the reference")
        return _jsonable(report)

    metric_names = user[0].metrics.keys()
    gated = gate(
        {m: [s.metrics[m] for s in user] for m in metric_names},
        {m: [s.metrics[m] for s in ref] for m in metric_names},
        k=k,
        min_shots=min_shots,
        angle_sensitivity=angle_sensitivity,
    )
    report["gate"] = [asdict(g) | {"effect": g.effect} for g in gated]

    ui, ri = representative(user), representative(ref)
    report["alignment"] = {"user_shot": ui, "ref_shot": ri} | align_shots(
        user_tracks[user[ui].track], user[ui], ref_tracks[ref[ri].track], ref[ri], side
    )
    return _jsonable(report)


def _jsonable(obj):
    """Convert numpy types to plain Python and NaN/inf to None, recursively."""
    if isinstance(obj, dict):
        return {k: _jsonable(v) for k, v in obj.items()}
    if isinstance(obj, list | tuple):
        return [_jsonable(v) for v in obj]
    if isinstance(obj, np.generic):
        obj = obj.item()
    if isinstance(obj, float) and not math.isfinite(obj):
        return None
    return obj
