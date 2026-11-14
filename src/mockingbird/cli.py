"""Command-line entry point: ``uv run mockingbird <command>``."""

from __future__ import annotations

import argparse
import json
import urllib.request
from pathlib import Path


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(prog="mockingbird")
    sub = parser.add_subparsers(dest="command", required=True)

    p = sub.add_parser("label", help="hand-label release or bounce frames in a clip")
    p.add_argument("video")
    p.add_argument("--mode", choices=["release", "bounce"], required=True)
    p.add_argument("--labels-dir", default="labels")

    p = sub.add_parser("download-model", help="download the MediaPipe pose model")
    p.add_argument("--out", default=None)

    p = sub.add_parser("pose", help="extract and clean pose landmarks from a clip")
    p.add_argument("video")
    p.add_argument("--out", required=True, help="output .npz path")
    p.add_argument("--model", default=None)
    p.add_argument("--raw", action="store_true", help="skip gap filling and smoothing")

    args = parser.parse_args(argv)

    if args.command == "label":
        from mockingbird.label import run

        run(args.video, args.mode, args.labels_dir)

    elif args.command == "download-model":
        from mockingbird.pose import DEFAULT_MODEL_PATH, MODEL_URL

        out = Path(args.out or DEFAULT_MODEL_PATH)
        out.parent.mkdir(parents=True, exist_ok=True)
        print(f"Downloading {MODEL_URL}\n  -> {out}")
        urllib.request.urlretrieve(MODEL_URL, out)
        print(f"Done ({out.stat().st_size / 1e6:.1f} MB)")

    elif args.command == "pose":
        from mockingbird.angles import (
            L_ANKLE,
            L_ELBOW,
            L_KNEE,
            L_WRIST,
            R_ANKLE,
            R_ELBOW,
            R_KNEE,
            R_WRIST,
        )
        from mockingbird.pose import DEFAULT_MODEL_PATH, clean, extract_pose, missing_rate

        track = extract_pose(args.video, args.model or DEFAULT_MODEL_PATH)
        key = [L_ELBOW, R_ELBOW, L_WRIST, R_WRIST, L_KNEE, R_KNEE, L_ANKLE, R_ANKLE]
        report = {"frames": track.num_frames, "fps": track.fps, "missing": missing_rate(track, key)}
        if not args.raw:
            track = clean(track)
        track.save(args.out)
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
