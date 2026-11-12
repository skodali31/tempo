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
