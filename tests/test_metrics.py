import math

import numpy as np
import pytest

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
from mockingbird.metrics import (
    ShotPhases,
    body_scale,
    dribble_hands,
    dribble_metrics,
    foot_angle,
    shot_metrics,
)

FLOOR = 1000.0
NOSE_Y = 250.0  # nose height above floor = 750 px


def standing_frame():
    """Stick figure standing straight, both sides on top of each other. y grows down."""
    f = np.full((33, 2), np.nan)
    pts = {
        NOSE: (500, NOSE_Y),
        (L_SHOULDER, R_SHOULDER): (500, 350),
        (L_ELBOW, R_ELBOW): (500, 500),
        (L_WRIST, R_WRIST): (500, 600),
        (L_HIP, R_HIP): (500, 600),
        (L_KNEE, R_KNEE): (500, 800),
        (L_ANKLE, R_ANKLE): (500, 980),
        (L_HEEL, R_HEEL): (500, FLOOR),
        (L_FOOT, R_FOOT): (530, FLOOR),
    }
    for idx, p in pts.items():
        f[list(idx) if isinstance(idx, tuple) else idx] = p
    return f


def bend_knees(f, knee_deg):
    """Move both hips so the knee angle (hip-knee-ankle) equals ``knee_deg``."""
    off = math.radians(180 - knee_deg)  # how far the thigh tilts from straight up
    hip = f[L_KNEE] + 200 * np.array([math.sin(off), -math.cos(off)])
    f[[L_HIP, R_HIP]] = hip


def make_shot(t=30, gather=10, set_point=18, release=22):
    xy = np.stack([standing_frame() for _ in range(t)])
    for frame, knee in {gather - 2: 140, gather - 1: 130, gather: 120, gather + 1: 135}.items():
        bend_knees(xy[frame], knee)
    # Set point: upper arm straight up, forearm horizontal -> 90 deg elbow, wrist at y=250.
    xy[set_point, R_ELBOW] = (500, 250)
    xy[set_point, R_WRIST] = (600, 250)
    # Release: arm straight up, wrist at y=100.
    xy[release, R_ELBOW] = (500, 250)
    xy[release, R_WRIST] = (500, 100)
    return xy, ShotPhases(gather, set_point, release)


def test_body_scale():
    xy = np.stack([standing_frame() for _ in range(5)])
    s = body_scale(xy, slice(None))
    assert s.floor_y == FLOOR
    assert s.height == FLOOR - NOSE_Y


def test_shot_metrics_values():
    xy, phases = make_shot()
    m = shot_metrics(xy, phases, fps=30.0, side="right")
    assert m["elbow_at_set_deg"] == pytest.approx(90.0)
    assert m["elbow_at_release_deg"] == pytest.approx(180.0)
    assert m["knee_min_deg"] == pytest.approx(120.0, abs=1e-6)
    assert m["release_height_ratio"] == pytest.approx((FLOOR - 100) / 750)
    assert m["set_height_ratio"] == pytest.approx((FLOOR - 250) / 750)
    assert m["gather_to_release_s"] == pytest.approx(12 / 30)
    assert m["set_to_release_s"] == pytest.approx(4 / 30)
    assert "foot_angle_deg" not in m


def test_release_ratio_ignores_camera_distance():
    # Same shot filmed from twice as far away: every pixel distance halves.
    xy, phases = make_shot()
    near = shot_metrics(xy, phases, fps=30.0)
    far = shot_metrics(xy * 0.5, phases, fps=30.0)
    for k in near:
        assert far[k] == pytest.approx(near[k])


def test_ratios_survive_jumping():
    # Feet leave the floor at release; the floor comes from frames before the gather.
    xy, phases = make_shot()
    xy[phases.release, [L_HEEL, R_HEEL, L_FOOT, R_FOOT], 1] -= 80
    m = shot_metrics(xy, phases, fps=30.0)
    assert m["release_height_ratio"] == pytest.approx((FLOOR - 100) / 750)


def test_phases_must_be_ordered():
    with pytest.raises(ValueError):
        ShotPhases(gather=20, set_point=10, release=25)


def test_foot_angle():
    xy, _ = make_shot()
    assert foot_angle(xy, 0, (1, 0)) == pytest.approx(0.0)  # toes point at hoop
    assert foot_angle(xy, 0, (1, -1)) == pytest.approx(45.0)
    m = shot_metrics(xy, ShotPhases(10, 18, 22), fps=30.0, hoop_direction=(1, -1))
    assert m["foot_angle_deg"] == pytest.approx(45.0)


def make_dribble(pattern, period=10, fps=30.0):
    """Hands alternate per ``pattern`` (e.g. 'RRLL'); one bounce every ``period`` frames.

    Within each dribble the dribbling wrist starts near y=700 (catching) and pushes down
    to y=800 at the bounce. The resting wrist stays at hip height (y=600), so the
    dribbling wrist is always the lower one on screen (larger y).
    """
    t = period * len(pattern) + 1
    xy = np.stack([standing_frame() for _ in range(t)])
    bounces = []
    for k, hand in enumerate(pattern):
        b = period * (k + 1)
        bounces.append(b)
        wrist = R_WRIST if hand == "R" else L_WRIST
        for f in range(b - period + 1, b + 1):
            phase = (f - (b - period)) / period  # 0..1 through this dribble
            xy[f, wrist, 1] = 700 + 100 * phase  # rises to catch, pushes down to bounce
    return xy, bounces, fps


def test_dribble_hands_and_rates():
    xy, bounces, fps = make_dribble("RRLLRL")
    assert dribble_hands(xy, bounces) == list("RRLLRL")
    m = dribble_metrics(xy, bounces, fps)
    duration = (bounces[-1] - bounces[0]) / fps  # 50 frames
    assert m["bounce_rate_hz"] == pytest.approx(5 / duration)
    assert m["hand_switch_rate_hz"] == pytest.approx(3 / duration)  # R->L, L->R, R->L
    assert m["num_bounces"] == 6


def test_dribble_height_from_wrist_and_ball():
    xy, bounces, fps = make_dribble("RRRR")
    m = dribble_metrics(xy, bounces, fps)
    # Highest dribbling-wrist point between bounces is y=710 (first frame after a bounce).
    assert m["dribble_height_ratio"] == pytest.approx((FLOOR - 710) / 750)

    ball_y = np.full(xy.shape[0], 900.0)
    ball_y[[15, 25, 35]] = 640.0  # ball apex between each pair of bounces
    m = dribble_metrics(xy, bounces, fps, ball_y=ball_y)
    assert m["dribble_height_ratio"] == pytest.approx((FLOOR - 640) / 750)


def test_dribble_needs_two_bounces():
    xy, bounces, fps = make_dribble("R")
    with pytest.raises(ValueError):
        dribble_metrics(xy, bounces, fps)
