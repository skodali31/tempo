import numpy as np
import pytest

from mockingbird.align import alignment_error, dtw, prepare_features


def bump(n, peak):
    """A smooth 'shot' curve that peaks at frame ``peak``."""
    t = np.arange(n)
    return np.exp(-((t - peak) ** 2) / (2 * (n / 10) ** 2))


def test_identical_sequences_align_on_diagonal():
    x = bump(50, 25)
    al = dtw(x, x)
    np.testing.assert_array_equal(al.path[:, 0], al.path[:, 1])
    assert al.cost == pytest.approx(0.0)
    assert al.max_hold == 1


def test_path_is_monotonic_and_covers_both_ends():
    al = dtw(bump(40, 10), bump(60, 40))
    assert tuple(al.path[0]) == (0, 0)
    assert tuple(al.path[-1]) == (39, 59)
    steps = np.diff(al.path, axis=0)
    assert ((steps >= 0) & (steps <= 1)).all()
    assert (steps.sum(axis=1) >= 1).all()


def test_peaks_line_up_across_speeds():
    # Clip A: 60 frames, release at 30. Clip B is slower: 90 frames, release at 60.
    a = bump(60, 30)
    b = bump(90, 60)
    al = dtw(a, b, band=0.3)
    assert alignment_error(al, 30, 60) <= 2


def test_band_limits_stretch():
    a = bump(60, 10)
    b = bump(60, 50)
    loose = dtw(a, b, band=1.0)
    tight = dtw(a, b, band=0.05)
    assert tight.max_hold < loose.max_hold


def test_multichannel_features_and_nan_fill():
    elbow = 90 + 60 * bump(50, 30)
    knee = 150 - 40 * bump(50, 20)
    elbow[5] = np.nan
    feats = prepare_features({"elbow": elbow, "knee": knee}, ["elbow", "knee"])
    assert feats.shape == (50, 2)
    assert not np.isnan(feats).any()
    np.testing.assert_allclose(feats.mean(axis=0), 0, atol=1e-9)


def test_map_round_trip_on_equal_clips():
    x = bump(30, 15)
    al = dtw(x, x)
    assert al.map_a_to_b(12) == 12
    assert al.map_b_to_a(12) == 12


def test_rejects_nan():
    with pytest.raises(ValueError):
        dtw(np.array([1.0, np.nan]), np.array([1.0, 2.0]))
