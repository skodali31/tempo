import numpy as np
import pytest

from mockingbird.angles import joint_angle


def test_right_angle():
    assert joint_angle([1, 0], [0, 0], [0, 1]) == pytest.approx(90.0)


def test_straight_limb():
    assert joint_angle([-1, 0], [0, 0], [1, 0]) == pytest.approx(180.0)


def test_sequence_shape():
    a = np.array([[1, 0], [1, 0]])
    b = np.zeros((2, 2))
    c = np.array([[0, 1], [1, 1]])
    np.testing.assert_allclose(joint_angle(a, b, c), [90.0, 45.0])


def test_zero_length_limb_is_nan():
    assert np.isnan(joint_angle([0, 0], [0, 0], [1, 0]))


def test_angle_series_elbow_and_missing():
    from mockingbird.angles import R_ELBOW, R_SHOULDER, R_WRIST, angle_series

    xy = np.full((2, 33, 2), np.nan)
    xy[:, R_SHOULDER] = [0, 0]
    xy[:, R_ELBOW] = [0, 1]
    xy[0, R_WRIST] = [1, 1]  # frame 0: 90 degrees; frame 1: wrist missing
    out = angle_series(xy, ["right_elbow"])
    assert out["right_elbow"][0] == pytest.approx(90.0)
    assert np.isnan(out["right_elbow"][1])
