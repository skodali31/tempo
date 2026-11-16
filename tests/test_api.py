import io

import numpy as np
import pytest
from fastapi.testclient import TestClient

from mockingbird.api.app import create_app
from mockingbird.api.settings import Settings
from mockingbird.pose import PoseTrack
from mockingbird.synth import dribble_take, shot_take


def npz_bytes(xy, fps=30.0) -> bytes:
    t = xy.shape[0]
    buf = io.BytesIO()
    track = PoseTrack(xy, np.zeros((t, 33)), np.ones((t, 33)), fps, 1920, 1080)
    np.savez_compressed(
        buf,
        xy=track.xy,
        z=track.z,
        visibility=track.visibility,
        meta=np.array([fps, 1920, 1080], dtype=float),
    )
    return buf.getvalue()


@pytest.fixture
def settings(tmp_path):
    return Settings(
        database_url=f"sqlite:///{tmp_path}/test.db",
        storage_dir=tmp_path / "storage",
        runner="inline",
        model_path=tmp_path / "no-model.task",
    )


@pytest.fixture
def client(settings):
    with TestClient(create_app(settings)) as c:
        yield c


def upload(client, data: bytes, name: str, role="user", kind="shoot"):
    r = client.post(
        "/clips",
        files={"file": (name, data, "application/octet-stream")},
        data={"role": role, "kind": kind},
    )
    assert r.status_code == 201, r.text
    return r.json()


@pytest.fixture
def shot_clips(client):
    user_xy, _ = shot_take(num_shots=6, set_elbow_offset=20.0, jitter=3.0, seed=1)
    ref_xy, _ = shot_take(num_shots=3, seed=2)
    return upload(client, npz_bytes(user_xy), "me.npz"), upload(
        client, npz_bytes(ref_xy), "ref.npz", role="reference"
    )


def test_health(client):
    assert client.get("/health").json() == {"status": "ok", "runner": "inline"}


def test_upload_and_list(client, shot_clips):
    me, ref = shot_clips
    assert me["role"] == "user" and ref["role"] == "reference"
    assert me["duration_s"] > 0
    ids = {c["id"] for c in client.get("/clips").json()}
    assert ids == {me["id"], ref["id"]}
    assert client.get(f"/clips/{me['id']}").json()["filename"] == "me.npz"


def test_compare_job_end_to_end(client, shot_clips):
    me, ref = shot_clips
    r = client.post(
        "/jobs/compare", json={"user_clip_ids": [me["id"]], "ref_clip_ids": [ref["id"]]}
    )
    assert r.status_code == 202
    job_id = r.json()["id"]

    # Inline runner: the job runs as a background task before the test client returns.
    job = client.get(f"/jobs/{job_id}").json()
    assert job["status"] == "done", job["error"]
    assert job["result"]["user"]["num_shots"] == 6
    flagged = {g["metric"] for g in job["result"]["gate"] if g["flagged"]}
    assert "elbow_at_set_deg" in flagged
    assert job["processing_s"] > 0
    assert job["video_s"] == pytest.approx(me["duration_s"] + ref["duration_s"])

    stats = client.get("/stats").json()
    assert stats["jobs_done"] == 1
    assert stats["seconds_per_video_minute"] > 0


def test_dribble_job(client):
    xy, truth = dribble_take(num_bounces=8, hands="RL")
    clip = upload(client, npz_bytes(xy), "drib.npz", kind="dribble")
    job_id = client.post("/jobs/dribble", json={"clip_id": clip["id"]}).json()["id"]
    job = client.get(f"/jobs/{job_id}").json()
    assert job["status"] == "done", job["error"]
    assert job["result"]["bounces"] == truth


def test_failed_job_records_error(client):
    # Not a real video, and no pose model: processing must fail cleanly.
    clip = upload(client, b"not a video", "broken.mp4")
    job_id = client.post(
        "/jobs/compare", json={"user_clip_ids": [clip["id"]], "ref_clip_ids": [clip["id"]]}
    ).json()["id"]
    job = client.get(f"/jobs/{job_id}").json()
    assert job["status"] == "failed"
    assert job["error"]
    assert client.get("/stats").json()["jobs_failed"] == 1


def test_rejects_wrong_kind_and_missing_clip(client, shot_clips):
    me, _ = shot_clips
    r = client.post("/jobs/dribble", json={"clip_id": me["id"]})
    assert r.status_code == 422
    assert "shoot clip" in r.json()["detail"]
    r = client.post("/jobs/compare", json={"user_clip_ids": ["nope"], "ref_clip_ids": [me["id"]]})
    assert r.status_code == 404
    r = client.post("/jobs/compare", json={"user_clip_ids": [], "ref_clip_ids": [me["id"]]})
    assert r.status_code == 422
    assert client.get("/jobs/nope").status_code == 404


def test_rejects_bad_extension(client):
    r = client.post("/clips", files={"file": ("notes.txt", b"hi", "text/plain")})
    assert r.status_code == 415


def test_rejects_oversized_upload(settings):
    settings.max_upload_mb = 0
    with TestClient(create_app(settings)) as c:
        r = c.post("/clips", files={"file": ("big.mp4", b"x" * 10, "video/mp4")})
        assert r.status_code == 413
        assert c.get("/clips").json() == []
        assert not any((settings.storage_dir / "clips").glob("*"))


def test_video_supports_range_requests(client):
    data = bytes(range(256)) * 40
    clip = upload(client, data, "clip.mp4")
    full = client.get(f"/clips/{clip['id']}/video")
    assert full.status_code == 200
    assert full.headers["content-type"] == "video/mp4"
    assert full.content == data
    part = client.get(f"/clips/{clip['id']}/video", headers={"Range": "bytes=100-199"})
    assert part.status_code == 206
    assert part.content == data[100:200]


def test_delete_clip_removes_file(client, settings):
    clip = upload(client, b"abc", "x.mp4")
    path = settings.storage_dir / "clips" / f"{clip['id']}.mp4"
    assert path.exists()
    assert client.delete(f"/clips/{clip['id']}").status_code == 204
    assert not path.exists()
    assert client.get(f"/clips/{clip['id']}").status_code == 404


def test_video_clip_pose_is_extracted_once_and_cached(client, settings, monkeypatch):
    # Stand in for MediaPipe: count how often pose extraction runs on a video clip.
    xy, truth = dribble_take(num_bounces=6)
    t = xy.shape[0]
    calls = []

    def fake_load_track(path, model_path):
        calls.append(path)
        return PoseTrack(xy, np.zeros((t, 33)), np.ones((t, 33)), 30.0, 1920, 1080)

    monkeypatch.setattr("mockingbird.api.jobs.load_track", fake_load_track)
    clip = upload(client, b"fake video bytes", "drib.mp4", kind="dribble")
    for _ in range(2):
        job_id = client.post("/jobs/dribble", json={"clip_id": clip["id"]}).json()["id"]
        job = client.get(f"/jobs/{job_id}").json()
        assert job["status"] == "done", job["error"]
        assert job["result"]["bounces"] == truth

    assert len(calls) == 1  # second job used the cached pose file
    assert (settings.storage_dir / "poses" / f"{clip['id']}.npz").exists()
    assert client.get(f"/clips/{clip['id']}").json()["duration_s"] == pytest.approx(t / 30.0)
