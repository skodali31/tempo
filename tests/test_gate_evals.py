import numpy as np
import pytest

from mockingbird.evals import angle_sensitivity, frame_errors, match_events
from mockingbird.gate import gate, spread


def test_spread():
    s = spread([1.0, 2.0, 3.0, np.nan])
    assert (s.mean, s.n) == (2.0, 3)
    assert s.sd == pytest.approx(1.0)


def test_gate_flags_only_real_differences():
    user = {
        "elbow": [90, 92, 88, 91, 89],  # sd ~1.6, mean 90
        "knee": [120, 130, 110, 125, 115],  # sd ~7.9, mean 120
    }
    ref = {"elbow": 80.0, "knee": 125.0}
    res = {r.metric: r for r in gate(user, ref)}
    assert res["elbow"].flagged
    assert res["elbow"].diff == pytest.approx(10.0)
    assert not res["knee"].flagged  # 5 deg off, but noise is ~8 deg


def test_gate_respects_angle_sensitivity_and_min_shots():
    user = {"elbow": [90, 92, 88, 91, 89]}
    ref = {"elbow": [84.0, 86.0]}  # mean 85 -> diff 5
    assert gate(user, ref)[0].flagged
    assert not gate(user, ref, angle_sensitivity={"elbow": 6.0})[0].flagged
    assert not gate({"elbow": [90, 91]}, ref)[0].flagged


def test_gate_sorts_flagged_by_effect():
    user = {"a": [10, 11, 9, 10, 10], "b": [10, 11, 9, 10, 10], "c": [0, 0.1, 0, 0.1, 0]}
    ref = {"a": 13.0, "b": 20.0, "c": 0.05}
    order = [r.metric for r in gate(user, ref)]
    assert order[:2] == ["b", "a"]
    assert order[-1] == "c"


def test_frame_errors():
    s = frame_errors({"s1": 10, "s2": 15, "s3": 31}, {"s1": 11, "s2": 15, "s3": 25})
    assert s.n == 3
    assert s.median == 1
    assert s.worst == 6
    assert s.within_2 == pytest.approx(2 / 3)


def test_frame_errors_counts_missing_detection():
    s = frame_errors({"s1": 10}, {"s1": 10, "s2": 20})
    assert s.n == 2
    assert s.worst == -1
    assert s.within_2 == 0.5


def test_match_events_one_to_one():
    scores = match_events(detected=[10, 11, 30, 50], labeled=[10, 31, 70], tol=2)
    assert (scores.tp, scores.fp, scores.fn) == (2, 2, 1)
    assert scores.precision == 0.5
    assert scores.recall == pytest.approx(2 / 3)


def test_angle_sensitivity():
    assert angle_sensitivity([90, 100, 80], [93, 99, 85]) == 3.0
