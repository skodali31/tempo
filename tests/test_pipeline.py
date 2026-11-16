import json

import numpy as np
import pytest

from mockingbird.cli import main
from mockingbird.pipeline import analyze_dribble, compare
from mockingbird.pose import PoseTrack
from mockingbird.synth import dribble_take, shot_take


def track(xy, fps=30.0):
    t = xy.shape[0]
    return PoseTrack(xy, np.zeros((t, 33)), np.ones((t, 33)), fps, 1920, 1080)


@pytest.fixture
def user_and_ref():
    # You fold your elbow 20 degrees less at the set point, with ~3 degrees of spread.
    user_xy, _ = shot_take(num_shots=6, set_elbow_offset=20.0, jitter=3.0, seed=1)
    ref_xy, _ = shot_take(num_shots=3, seed=2)
    return track(user_xy), track(ref_xy)


def test_compare_flags_the_planted_difference(user_and_ref):
    user, ref = user_and_ref
    report = compare([user], [ref])
    assert report["user"]["num_shots"] == 6
    assert report["reference"]["num_shots"] == 3

    gated = {g["metric"]: g for g in report["gate"]}
    elbow = gated["elbow_at_set_deg"]
    assert elbow["flagged"]
    assert elbow["diff"] == pytest.approx(20.0, abs=3.0)
    # A more open elbow also lifts the wrist at the set point, so that is a real
    # difference too; the two should be the top two flagged metrics.
    top_two = {g["metric"] for g in report["gate"][:2]}
    assert top_two == {"elbow_at_set_deg", "set_height_ratio"}
    for name in ["knee_min_deg", "gather_to_release_s", "release_height_ratio"]:
        assert not gated[name]["flagged"], name


def test_alignment_lines_up_releases(user_and_ref):
    user, ref = user_and_ref
    a = compare([user], [ref])["alignment"]
    assert a["release_gap_frames"] <= 1
    u0, u1 = a["user_window"]
    r0, r1 = a["ref_window"]
    assert a["path"][0] == [u0, r0]
    assert a["path"][-1] == [u1, r1]


def test_compare_pools_multiple_clips(user_and_ref):
    user, ref = user_and_ref
    report = compare([user, user], [ref])
    assert report["user"]["num_shots"] == 12
    assert {s["track"] for s in report["user"]["shots"]} == {0, 1}


def test_compare_reports_missing_shots():
    still = track(shot_take(num_shots=0)[0])
    ref = track(shot_take(num_shots=2)[0])
    report = compare([still], [ref])
    assert "no shots detected in your clips" in report["error"]


def test_report_is_valid_json(user_and_ref):
    user, ref = user_and_ref
    json.dumps(compare([user], [ref]), allow_nan=False)


def test_analyze_dribble():
    xy, truth = dribble_take(num_bounces=8, hands="RL")
    result = analyze_dribble(track(xy))
    assert result["bounces"] == truth
    assert result["metrics"]["hand_switch_rate_hz"] > 0


def test_cli_compare_end_to_end(tmp_path, user_and_ref, capsys):
    user, ref = user_and_ref
    user.save(tmp_path / "me.npz")
    ref.save(tmp_path / "ref.npz")
    out = tmp_path / "report.json"
    main(
        [
            "compare",
            "--user",
            str(tmp_path / "me.npz"),
            "--ref",
            str(tmp_path / "ref.npz"),
            "--out",
            str(out),
        ]
    )
    printed = capsys.readouterr().out
    assert "Shots found: you 6, reference 3" in printed
    assert "elbow_at_set_deg" in printed
    assert json.loads(out.read_text())["gate"]


def test_analyze_dribble_reports_footage_problems():
    empty = track(np.full((60, 33, 2), np.nan))
    assert analyze_dribble(empty)["error"].startswith("no person found")
    still = track(dribble_take(num_bounces=0)[0])
    assert analyze_dribble(still)["error"] == "fewer than 2 bounces detected"
