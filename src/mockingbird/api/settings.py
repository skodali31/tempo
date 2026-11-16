"""Service configuration from environment variables (prefix ``MOCKINGBIRD_``) or ``.env``.

Defaults run with no infrastructure at all: SQLite in ``data/`` and jobs processed in
the API process. Docker Compose switches to Postgres and a Redis worker.
"""

from __future__ import annotations

from pathlib import Path
from typing import Literal

from pydantic_settings import BaseSettings, SettingsConfigDict

from mockingbird.pose import DEFAULT_MODEL_PATH


class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_prefix="MOCKINGBIRD_", env_file=".env", extra="ignore")

    database_url: str = "sqlite:///data/mockingbird.db"
    redis_url: str = "redis://localhost:6379/0"
    # "inline" runs jobs in the API process (the plan's no-Redis fallback); "rq" queues them.
    runner: Literal["inline", "rq"] = "inline"
    storage_dir: Path = Path("data/storage")
    model_path: Path = DEFAULT_MODEL_PATH
    max_upload_mb: int = 500
    job_timeout_s: int = 1800
    cors_origins: list[str] = ["http://localhost:5173"]
