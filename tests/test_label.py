import cv2
import numpy as np
import pytest

from mockingbird.label import FrameReader, nearest, read_labels, write_labels


def test_write_replaces_clip_and_keeps_others(tmp_path):
    path = tmp_path / "releases.csv"
    write_labels(path, "release", "shot_a", [40, 12])
    write_labels(path, "release", "shot_b", [7])
    write_labels(path, "release", "shot_a", [15])
    assert read_labels(path) == {"shot_a": [15], "shot_b": [7]}
    assert path.read_text().splitlines()[0] == "clip_id,release_frame"


def test_write_empty_removes_clip(tmp_path):
    path = tmp_path / "bounces.csv"
    write_labels(path, "bounce", "drib", [1, 2])
    write_labels(path, "bounce", "drib", [])
    assert read_labels(path) == {}


def test_nearest():
    assert nearest([10, 20, 30], 24) == 20
    assert nearest([], 5) is None


@pytest.fixture
def synthetic_video(tmp_path):
    """30-frame video where frame i is a flat gray of brightness 8*i."""
    path = tmp_path / "clip.avi"
    writer = cv2.VideoWriter(str(path), cv2.VideoWriter_fourcc(*"MJPG"), 30, (64, 48))
    for i in range(30):
        writer.write(np.full((48, 64, 3), 8 * i, dtype=np.uint8))
    writer.release()
    return path


def test_frame_reader_random_access(synthetic_video):
    reader = FrameReader(synthetic_video)
    assert reader.num_frames == 30
    for i in [0, 1, 2, 17, 5, 29, 28]:
        assert abs(int(reader.get(i).mean()) - 8 * i) <= 3
    assert abs(int(reader.get(99).mean()) - 8 * 29) <= 3  # clamped to last frame
    reader.close()
