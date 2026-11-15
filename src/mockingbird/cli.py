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

    p = sub.add_parser("compare", help="compare your shots with a reference")
    p.add_argument("--user", nargs="+", required=True, help="your clips (.mp4/.mov or .npz)")
    p.add_argument("--ref", nargs="+", required=True, help="reference clips (.mp4/.mov or .npz)")
    p.add_argument("--side", choices=["right", "left"], default="right", help="shooting arm")
    p.add_argument("--hoop", nargs=2, type=float, metavar=("DX", "DY"), default=None)
    p.add_argument("--k", type=float, default=1.0, help="gate threshold in your spreads")
    p.add_argument("--model", default=None)
    p.add_argument("--out", default=None, help="write the full JSON report here")

    p = sub.add_parser("dribble", help="detect bounces and dribble metrics in a clip")
    p.add_argument("clip", help=".mp4/.mov or .npz")
    p.add_argument("--model", default=None)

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

    elif args.command == "compare":
        from mockingbird.pipeline import compare, load_track
        from mockingbird.pose import DEFAULT_MODEL_PATH

        model = args.model or DEFAULT_MODEL_PATH
        report = compare(
            [load_track(p, model) for p in args.user],
            [load_track(p, model) for p in args.ref],
            side=args.side,
            hoop_direction=args.hoop,
            k=args.k,
        )
        if args.out:
            Path(args.out).write_text(json.dumps(report, indent=2))
        print(_summary(report))

    elif args.command == "dribble":
        from mockingbird.pipeline import analyze_dribble, load_track
        from mockingbird.pose import DEFAULT_MODEL_PATH

        result = analyze_dribble(load_track(args.clip, args.model or DEFAULT_MODEL_PATH))
        print(json.dumps(result, indent=2))


def _summary(report: dict) -> str:
    lines = [
        f"Shots found: you {report['user']['num_shots']}, "
        f"reference {report['reference']['num_shots']}"
    ]
    if "error" in report:
        return "\n".join([*lines, report["error"]])
    lines.append("")
    lines.append(f"{'metric':<26}{'you':>10}{'ref':>10}{'diff':>10}{'spread':>10}  flagged")
    for g in report["gate"]:
        sd = "n/a" if g["user_sd"] is None else f"{g['user_sd']:.3g}"
        lines.append(
            f"{g['metric']:<26}{g['user_mean']:>10.2f}{g['reference']:>10.2f}"
            f"{g['diff']:>+10.2f}{sd:>10}  {'YES' if g['flagged'] else '-  ' + g['reason']}"
        )
    a = report["alignment"]
    lines.append("")
    lines.append(
        f"Aligned shot {a['user_shot']} with reference shot {a['ref_shot']}: release gap "
        f"{a['release_gap_frames']} frames, longest hold {a['max_hold_frames']} frames"
    )
    return "\n".join(lines)


if __name__ == "__main__":
    main()
