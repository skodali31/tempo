"""FastAPI app: upload clips, start analysis jobs, read reports.

Run locally (SQLite, jobs in-process):
    uv run uvicorn mockingbird.api.app:app --reload
"""

from __future__ import annotations

import mimetypes
import uuid
from collections.abc import Iterator
from datetime import datetime
from pathlib import Path
from typing import Annotated, Literal

import numpy as np
from fastapi import (
    BackgroundTasks,
    Depends,
    FastAPI,
    File,
    Form,
    HTTPException,
    Request,
    UploadFile,
    status,
)
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse
from pydantic import BaseModel, ConfigDict, Field
from sqlalchemy import select
from sqlalchemy.orm import Session

from mockingbird.api.db import Clip, Job, make_engine, make_sessionmaker
from mockingbird.api.jobs import InlineRunner, RQRunner
from mockingbird.api.settings import Settings
from mockingbird.api.storage import LocalStorage, UploadTooLarge

ALLOWED_EXTENSIONS = {".mp4", ".mov", ".m4v", ".avi", ".npz"}


# ---- schemas ----


class ClipOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)
    id: str
    filename: str
    role: str
    kind: str
    size_bytes: int
    duration_s: float | None
    created_at: datetime


class CompareRequest(BaseModel):
    user_clip_ids: list[str] = Field(min_length=1)
    ref_clip_ids: list[str] = Field(min_length=1)
    side: Literal["right", "left"] = "right"
    hoop_direction: tuple[float, float] | None = None
    k: float = Field(1.0, gt=0)


class DribbleRequest(BaseModel):
    clip_id: str


class JobOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)
    id: str
    type: str
    status: str
    params: dict
    result: dict | None
    error: str | None
    created_at: datetime
    started_at: datetime | None
    finished_at: datetime | None
    processing_s: float | None
    video_s: float | None


# ---- dependencies ----
# Module level, not inside create_app: with ``from __future__ import annotations``
# FastAPI resolves annotations from module globals.


def get_session(request: Request) -> Iterator[Session]:
    with request.app.state.sessions() as session:
        yield session


SessionDep = Annotated[Session, Depends(get_session)]


def get_clip(session: Session, clip_id: str) -> Clip:
    clip = session.get(Clip, clip_id)
    if clip is None:
        raise HTTPException(status.HTTP_404_NOT_FOUND, f"clip {clip_id} not found")
    return clip


# ---- app ----


def create_app(settings: Settings | None = None) -> FastAPI:
    settings = settings or Settings()
    app = FastAPI(title="MockingBird", version="0.1.0")
    app.add_middleware(
        CORSMiddleware,
        allow_origins=settings.cors_origins,
        allow_methods=["*"],
        allow_headers=["*"],
    )

    engine = make_engine(settings.database_url)
    app.state.settings = settings
    app.state.sessions = make_sessionmaker(engine)
    app.state.storage = LocalStorage(settings.storage_dir)
    app.state.runner = (
        RQRunner(settings.redis_url, settings.job_timeout_s)
        if settings.runner == "rq"
        else InlineRunner(app.state.sessions, app.state.storage, settings.model_path)
    )

    @app.get("/health")
    def health() -> dict:
        return {"status": "ok", "runner": settings.runner}

    # ---- clips ----

    @app.post("/clips", status_code=status.HTTP_201_CREATED, response_model=ClipOut)
    def upload_clip(
        session: SessionDep,
        file: Annotated[UploadFile, File()],
        role: Annotated[Literal["user", "reference"], Form()] = "user",
        kind: Annotated[Literal["shoot", "dribble"], Form()] = "shoot",
    ) -> Clip:
        ext = Path(file.filename or "").suffix.lower()
        if ext not in ALLOWED_EXTENSIONS:
            raise HTTPException(
                status.HTTP_415_UNSUPPORTED_MEDIA_TYPE,
                f"unsupported file type {ext!r}; use one of {sorted(ALLOWED_EXTENSIONS)}",
            )
        clip_id = uuid.uuid4().hex
        key = f"clips/{clip_id}{ext}"
        # Write the file first so a row never exists without its file.
        try:
            size = app.state.storage.save(key, file.file, settings.max_upload_mb * 1024 * 1024)
        except UploadTooLarge as exc:
            raise HTTPException(status.HTTP_413_CONTENT_TOO_LARGE, str(exc)) from exc
        duration = None
        if ext == ".npz":
            try:
                with np.load(app.state.storage.path(key)) as f:
                    duration = f["xy"].shape[0] / float(f["meta"][0])
            except Exception as exc:
                app.state.storage.delete(key)
                raise HTTPException(
                    status.HTTP_422_UNPROCESSABLE_CONTENT, "not a MockingBird pose file"
                ) from exc
        clip = Clip(
            id=clip_id,
            filename=Path(file.filename).name,
            role=role,
            kind=kind,
            storage_key=key,
            size_bytes=size,
            duration_s=duration,
        )
        session.add(clip)
        session.commit()
        return clip

    @app.get("/clips", response_model=list[ClipOut])
    def list_clips(session: SessionDep) -> list[Clip]:
        return list(session.scalars(select(Clip).order_by(Clip.created_at.desc())))

    @app.get("/clips/{clip_id}", response_model=ClipOut)
    def read_clip(clip_id: str, session: SessionDep) -> Clip:
        return get_clip(session, clip_id)

    @app.get("/clips/{clip_id}/video")
    def clip_video(clip_id: str, session: SessionDep) -> FileResponse:
        clip = get_clip(session, clip_id)
        path = app.state.storage.path(clip.storage_key)
        media_type = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
        return FileResponse(path, media_type=media_type, filename=clip.filename)

    @app.delete("/clips/{clip_id}", status_code=status.HTTP_204_NO_CONTENT)
    def delete_clip(clip_id: str, session: SessionDep) -> None:
        clip = get_clip(session, clip_id)
        for key in (clip.storage_key, clip.pose_key):
            if key:
                app.state.storage.delete(key)
        session.delete(clip)
        session.commit()

    # ---- jobs ----

    def submit(session: Session, background: BackgroundTasks, job: Job) -> Job:
        session.add(job)
        session.commit()
        app.state.runner.submit(job.id, background)
        return job

    def check_clips(session: Session, ids: list[str], kind: str) -> None:
        for clip_id in ids:
            clip = get_clip(session, clip_id)
            if clip.kind != kind:
                raise HTTPException(
                    status.HTTP_422_UNPROCESSABLE_CONTENT,
                    f"clip {clip_id} is a {clip.kind} clip; this job needs {kind} clips",
                )

    @app.post("/jobs/compare", status_code=status.HTTP_202_ACCEPTED, response_model=JobOut)
    def start_compare(req: CompareRequest, session: SessionDep, background: BackgroundTasks) -> Job:
        check_clips(session, req.user_clip_ids + req.ref_clip_ids, "shoot")
        return submit(session, background, Job(type="compare", params=req.model_dump()))

    @app.post("/jobs/dribble", status_code=status.HTTP_202_ACCEPTED, response_model=JobOut)
    def start_dribble(req: DribbleRequest, session: SessionDep, background: BackgroundTasks) -> Job:
        check_clips(session, [req.clip_id], "dribble")
        return submit(session, background, Job(type="dribble", params=req.model_dump()))

    @app.get("/jobs", response_model=list[JobOut])
    def list_jobs(session: SessionDep, limit: int = 50) -> list[Job]:
        return list(session.scalars(select(Job).order_by(Job.created_at.desc()).limit(limit)))

    @app.get("/jobs/{job_id}", response_model=JobOut)
    def read_job(job_id: str, session: SessionDep) -> Job:
        job = session.get(Job, job_id)
        if job is None:
            raise HTTPException(status.HTTP_404_NOT_FOUND, f"job {job_id} not found")
        return job

    # ---- stats ----

    @app.get("/stats")
    def stats(session: SessionDep) -> dict:
        """Processing speed for the README: seconds per minute of video and p95 job time."""
        jobs = list(session.scalars(select(Job)))
        done = [j for j in jobs if j.status == "done" and j.processing_s is not None]
        times = np.array([j.processing_s for j in done])
        video = sum(j.video_s or 0.0 for j in done)
        return {
            "jobs_done": len(done),
            "jobs_failed": sum(j.status == "failed" for j in jobs),
            "jobs_pending": sum(j.status in ("queued", "running") for j in jobs),
            "seconds_per_video_minute": (times.sum() / video * 60) if video else None,
            "p95_job_seconds": float(np.percentile(times, 95)) if len(times) else None,
        }

    return app


def __getattr__(name: str):
    # ``uvicorn mockingbird.api.app:app`` builds the app on first access, so importing
    # this module (e.g. in tests) doesn't touch the default database.
    if name == "app":
        return create_app()
    raise AttributeError(name)
