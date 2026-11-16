"""File storage for uploaded clips and cached pose tracks.

Local disk for now. An S3 backend only needs the same four methods.
"""

from __future__ import annotations

import shutil
from pathlib import Path
from typing import BinaryIO


class UploadTooLarge(Exception):
    pass


class LocalStorage:
    def __init__(self, root: str | Path):
        self.root = Path(root)
        self.root.mkdir(parents=True, exist_ok=True)

    def path(self, key: str) -> Path:
        p = (self.root / key).resolve()
        if self.root.resolve() not in p.parents:
            raise ValueError(f"invalid storage key {key!r}")
        return p

    def save(self, key: str, src: BinaryIO, max_bytes: int | None = None) -> int:
        """Stream ``src`` to ``key``; returns bytes written. Deletes the partial file if
        it exceeds ``max_bytes``."""
        dest = self.path(key)
        dest.parent.mkdir(parents=True, exist_ok=True)
        written = 0
        with dest.open("wb") as out:
            while chunk := src.read(1 << 20):
                written += len(chunk)
                if max_bytes is not None and written > max_bytes:
                    out.close()
                    dest.unlink(missing_ok=True)
                    raise UploadTooLarge(f"file is larger than {max_bytes} bytes")
                out.write(chunk)
        return written

    def exists(self, key: str) -> bool:
        return self.path(key).exists()

    def delete(self, key: str) -> None:
        p = self.path(key)
        if p.is_dir():
            shutil.rmtree(p)
        else:
            p.unlink(missing_ok=True)
