"""Background job processing.

``process_job`` does the work: load (or extract and cache) pose tracks for each clip,
run the pipeline, and store the report and timing on the job row. Two runners decide
where it happens:

- ``RQRunner`` queues the job in Redis for a separate ``rq worker`` process.
- ``InlineRunner`` runs it in the API process after the response is sent (no Redis
  needed; the plan's fallback if the queue gets cut).
"""

from __future__ import annotations

import time
import traceback
from datetime import UTC, datetime
from pathlib import Path

from fastapi import BackgroundTasks
from sqlalchemy.orm import Session, sessionmaker

from mockingbird.api.db import Clip, Job, make_engine, make_sessionmaker
from mockingbird.api.settings import Settings
from mockingbird.api.storage import LocalStorage
from mockingbird.pipeline import analyze_dribble, compare, load_track
from mockingbird.pose import PoseTrack


def get_track(session: Session, storage: LocalStorage, clip: Clip, model_path: Path) -> PoseTrack:
    """Pose track for a clip, extracted once and cached as .npz next to the video."""
    if clip.pose_key and storage.exists(clip.pose_key):
        return PoseTrack.load(storage.path(clip.pose_key))
    track = load_track(storage.path(clip.storage_key), model_path)
    if not clip.storage_key.endswith(".npz"):
        clip.pose_key = f"poses/{clip.id}.npz"
        dest = storage.path(clip.pose_key)
        dest.parent.mkdir(parents=True, exist_ok=True)
        track.save(dest)
    clip.duration_s = track.num_frames / track.fps
    session.commit()
    return track


def process_job(session: Session, storage: LocalStorage, model_path: Path, job_id: str) -> None:
    job = session.get(Job, job_id)
    if job is None:
        return
    job.status, job.started_at = "running", datetime.now(UTC)
    session.commit()
    t0 = time.perf_counter()
    try:
        p = job.params

        def tracks(ids: list[str]) -> list[PoseTrack]:
            return [get_track(session, storage, session.get(Clip, i), model_path) for i in ids]

        if job.type == "compare":
            user, ref = tracks(p["user_clip_ids"]), tracks(p["ref_clip_ids"])
            all_tracks = user + ref
            job.result = compare(
                user,
                ref,
                side=p.get("side", "right"),
                hoop_direction=p.get("hoop_direction"),
                k=p.get("k", 1.0),
            )
        elif job.type == "dribble":
            all_tracks = tracks([p["clip_id"]])
            job.result = analyze_dribble(all_tracks[0])
        else:
            raise ValueError(f"unknown job type {job.type!r}")

        job.video_s = sum(t.num_frames / t.fps for t in all_tracks)
        job.status = "done"
    except Exception as exc:  # report any failure on the job instead of losing it
        session.rollback()
        job = session.get(Job, job_id)
        job.status = "failed"
        job.error = f"{type(exc).__name__}: {exc}\n{traceback.format_exc(limit=5)}"
    job.processing_s = time.perf_counter() - t0
    job.finished_at = datetime.now(UTC)
    session.commit()


def run_job(job_id: str) -> None:
    """RQ entry point: builds its own DB session and storage from settings."""
    settings = Settings()
    sessions = make_sessionmaker(make_engine(settings.database_url))
    with sessions() as session:
        process_job(session, LocalStorage(settings.storage_dir), settings.model_path, job_id)


class InlineRunner:
    def __init__(self, sessions: sessionmaker, storage: LocalStorage, model_path: Path):
        self.sessions, self.storage, self.model_path = sessions, storage, model_path

    def submit(self, job_id: str, background: BackgroundTasks) -> None:
        background.add_task(self._run, job_id)

    def _run(self, job_id: str) -> None:
        with self.sessions() as session:
            process_job(session, self.storage, self.model_path, job_id)


class RQRunner:
    def __init__(self, redis_url: str, timeout_s: int):
        from redis import Redis
        from rq import Queue

        self.queue = Queue("mockingbird", connection=Redis.from_url(redis_url))
        self.timeout_s = timeout_s

    def submit(self, job_id: str, background: BackgroundTasks) -> None:
        self.queue.enqueue(
            "mockingbird.api.jobs.run_job", job_id, job_id=job_id, job_timeout=self.timeout_s
        )
