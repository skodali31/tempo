import numpy as np
import pytest

from mockingbird.pose import PoseTrack, _runs, clean, fill_gaps, missing_rate, smooth


def make_track(t=20, visibility=1.0):
    xy = np.zeros((t, 33, 2))
    xy[..., 0] = np.arange(t)[:, None]  # x moves 1 px per frame
    return PoseTrack(
        xy=xy,
        z=np.zeros((t, 33)),
        visibility=np.full((t, 33), visibility),
        fps=30.0,
        width=1920,
        height=1080,
    )


def test_runs():
    assert _runs(np.array([0, 1, 1, 0, 1], dtype=bool)) == [(1, 3), (4, 5)]


def test_fill_short_gap_linear():
    x = np.array([0.0, 1.0, np.nan, np.nan, 4.0, 5.0])
    np.testing.assert_allclose(fill_gaps(x, max_gap=2), [0, 1, 2, 3, 4, 5])


def test_long_gap_and_edges_stay_missing():
    x = np.array([np.nan, 1.0, np.nan, np.nan, np.nan, 5.0, np.nan])
    out = fill_gaps(x, max_gap=2)
    assert np.isnan(out[[0, 2, 3, 4, 6]]).all()


def test_smooth_keeps_line_and_reduces_noise():
    rng = np.random.default_rng(0)
    t = np.arange(100, dtype=float)
    np.testing.assert_allclose(smooth(t, 7, 2), t, atol=1e-9)
    noisy = np.sin(t / 10) + rng.normal(0, 0.1, t.size)
    err_before = np.abs(noisy - np.sin(t / 10)).mean()
    err_after = np.abs(smooth(noisy, 9, 2) - np.sin(t / 10)).mean()
    assert err_after < err_before


def test_smooth_skips_nan_and_short_runs():
    x = np.array([1.0, 2.0, np.nan, 3.0, 4.0, 5.0])
    out = smooth(x, 5, 2)
    np.testing.assert_array_equal(np.isnan(out), np.isnan(x))
    np.testing.assert_allclose(out[[0, 1, 3, 4, 5]], x[[0, 1, 3, 4, 5]])


def test_smooth_rejects_even_window():
    with pytest.raises(ValueError):
        smooth(np.zeros(10), 4)


def test_missing_rate_counts_low_visibility():
    track = make_track(10)
    vis = track.visibility.copy()
    vis[:3, 13] = 0.1  # left elbow invisible in 3 of 10 frames
    track = PoseTrack(track.xy, track.z, vis, track.fps, track.width, track.height)
    rates = missing_rate(track, joints=[13, 14])
    assert rates["any"] == pytest.approx(0.3)
    assert rates["13"] == pytest.approx(0.3)
    assert rates["14"] == 0.0


def test_clean_fills_brief_dropout():
    track = make_track(20)
    vis = track.visibility.copy()
    vis[10, :] = 0.0
    track = PoseTrack(track.xy, track.z, vis, track.fps, track.width, track.height)
    cleaned = clean(track, max_gap=3)
    assert not np.isnan(cleaned.xy).any()
    np.testing.assert_allclose(cleaned.xy[10, 0, 0], 10.0, atol=1e-6)


def test_save_load_roundtrip(tmp_path):
    track = make_track(5)
    path = tmp_path / "pose.npz"
    track.save(path)
    loaded = PoseTrack.load(path)
    np.testing.assert_array_equal(loaded.xy, track.xy)
    assert (loaded.fps, loaded.width, loaded.height) == (30.0, 1920, 1080)
