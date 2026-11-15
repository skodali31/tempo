import numpy as np
import pytest

from mockingbird.evals import frame_errors, match_events
from mockingbird.phases import bounces_from_wrists, detect_shots, find_bounces, raised_segments
from mockingbird.pose import smooth
from mockingbird.synth import dribble_take, shot_take


def test_finds_every_shot_in_a_take():
    xy, truths = shot_take(num_shots=4)
    shots = detect_shots(xy, fps=30.0)
    assert len(shots) == 4
    for shot, truth in zip(shots, truths, strict=True):
        assert shot.phases.set_point == truth.set_point
        assert abs(shot.phases.release - truth.release) <= 1
        assert abs(shot.phases.gather - truth.gather) <= 1
        assert shot.start <= shot.phases.release <= shot.end


@pytest.mark.parametrize("fps", [30.0, 60.0])
def test_release_error_with_noise(fps):
    rng = np.random.default_rng(1)
    xy, truths = shot_take(num_shots=6, fps=fps, jitter=4.0)
    xy = smooth(xy + rng.normal(0, 2.0, xy.shape), window=7 if fps == 30 else 11)
    shots = detect_shots(xy, fps=fps)
    assert len(shots) == len(truths)
    detected = {i: s.phases.release for i, s in enumerate(shots)}
    labeled = {i: t.release for i, t in enumerate(truths)}
    summary = frame_errors(detected, labeled)
    assert summary.worst <= round(2 * fps / 30)


def test_ignores_arm_raise_below_head():
    xy, _ = shot_take(num_shots=1)
    # Squash the wrist so it never gets above the nose (e.g. a pass from the chest).
    xy[:, 16, 1] = np.maximum(xy[:, 16, 1], 300)
    assert raised_segments(xy, 30.0) == []
    assert detect_shots(xy, 30.0) == []


def test_brief_dropout_does_not_split_a_shot():
    xy, _ = shot_take(num_shots=1)
    seg = raised_segments(xy, 30.0)
    assert len(seg) == 1
    start, end = seg[0]
    xy[start + 6, 16] = np.nan  # wrist lost for one frame mid-shot
    assert len(raised_segments(xy, 30.0)) == 1


def test_find_bounces_on_clean_signal():
    t = np.arange(120)
    y = 750 + 50 * np.cos(2 * np.pi * (t - 10) / 20)  # lowest points every 20 frames
    assert find_bounces(y, fps=30.0) == [10, 30, 50, 70, 90, 110]


@pytest.mark.parametrize("hands", ["R", "RL", "RRLL"])
def test_bounces_from_wrists(hands):
    xy, truth = dribble_take(num_bounces=10, hands=hands)
    found = bounces_from_wrists(xy, fps=30.0)
    scores = match_events(found, truth, tol=1)
    assert scores.precision == 1.0
    assert scores.recall == 1.0


def test_bounce_lag_shift():
    xy, truth = dribble_take(num_bounces=5)
    found = bounces_from_wrists(xy, fps=30.0, lag_frames=2)
    assert found == [b + 2 for b in truth]
