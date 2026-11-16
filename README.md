# MockingBird

Compare your basketball shooting and dribbling film to a reference player's, side by side,
lined up by motion phase, and get three tips backed by measured numbers.

> Status: early setup. Nothing below the "Results" heading has been measured yet.

## How it works

1. **Pose.** MediaPipe Pose finds 33 body keypoints per frame, which are then smoothed.
2. **Ball.** A fine-tuned YOLOv8 model tracks the ball, and its height finds dribble bounces.
3. **Phases.** Rules on joint-angle curves find the gather, set point, release, and follow-through.
4. **Align.** Constrained dynamic time warping on joint-angle sequences syncs your clip with the reference.
5. **Compare.** The app measures angles and body-height ratios, not pixels. A difference is
   reported only if it is larger than your own shot-to-shot spread.
6. **Tips.** An LLM writes three tips from the differences and retrieved drill notes. A checker
   rejects any tip whose numbers don't match the comparison.

## Repo layout

```
src/mockingbird/   pipeline package; api/ holds the FastAPI service and job worker
tests/             pytest suite
labels/            hand labels for evaluation (CSV only, no video)
web/               React + TypeScript front end (later)
docs/              notes and design docs
```

## Setup

Requires [uv](https://docs.astral.sh/uv/).

```bash
uv sync
uv run pytest
uv run ruff check .
```

## Usage

Before filming, read the [recording guide](docs/RECORDING.md).

```bash
# Hand-label release frames (or --mode bounce) for one clip; writes labels/releases.csv
uv run mockingbird label ~/mockingbird-private/clips/shot_001.mp4 --mode release

# One-time: download the MediaPipe pose model (~30 MB) into models/
uv run mockingbird download-model

# Extract, gap-fill, and smooth pose landmarks; prints the missing-keypoint rate
uv run mockingbird pose ~/mockingbird-private/clips/shot_001.mp4 --out shot_001.npz

# Compare your shots with a reference: finds shots, phases, metrics, gated
# differences, and the DTW alignment. Accepts videos or saved .npz pose files.
uv run mockingbird compare --user take1.mp4 take2.mp4 --ref ref.mp4 --out report.json

# Dribble bounces and metrics for one clip
uv run mockingbird dribble dribble_01.mp4
```

## Service

A FastAPI service stores clips and runs analysis jobs: upload clips, start a job, then
poll it for the report. Interactive docs are at `/docs`.

| Endpoint | Purpose |
|---|---|
| `POST /clips` | Upload a video or `.npz` pose file (`role`: user/reference, `kind`: shoot/dribble) |
| `GET /clips`, `GET /clips/{id}`, `DELETE /clips/{id}` | List, read, delete clips |
| `GET /clips/{id}/video` | Stream the clip (supports range requests for the player) |
| `POST /jobs/compare` | Compare user clips with reference clips |
| `POST /jobs/dribble` | Bounces and dribble metrics for one clip |
| `GET /jobs/{id}` | Job status, report, timing, or error |
| `GET /stats` | Processing speed: seconds per minute of video, p95 job time |

Pose extraction runs once per clip and is cached.

**Full stack (Postgres + pgvector, Redis, API, worker):**

```bash
uv run mockingbird download-model   # once
docker compose up --build           # API on http://localhost:8010 (MOCKINGBIRD_PORT to change)
docker compose down                 # stop; add -v to also delete the database and uploads
```

**Without Docker** (SQLite, jobs run inside the API process):

```bash
uv run uvicorn mockingbird.api.app:app --reload
```

Configuration is through `MOCKINGBIRD_*` environment variables; see
[.env.example](.env.example).

## Footage and rights

- Pro game footage is copyrighted. Keep pro clips **outside this repo** (for example
  `~/mockingbird-private/`) and never in a hosted demo.
- Public examples use only my own clips or footage I have the rights to.
- Film only people who agree to it.

## Results

All numbers come from real measurements, with the number of shots and clips next to each.

| Metric | How it's measured | Result |
|---|---|---|
| Release-frame error | Detected vs hand-labeled release frame, median and worst case | TBD |
| Missing keypoint rate | Share of frames with lost key joints, by camera angle | TBD |
| Alignment error | Frame gap between aligned release moments in labeled pairs | TBD |
| Metric spread | Shot-to-shot standard deviation per metric | TBD |
| Angle sensitivity | Change in each metric between two camera angles | TBD |
| Usable metrics | Metrics whose spread is small enough to report | TBD |
| Dribble bounce detection | Precision and recall vs hand labels | TBD |
| Tip faithfulness | Share of tips whose numbers all match, plus planted errors caught | TBD |
| Tip usefulness | Ratings from 3 people on 20 tips, 1 to 5 | TBD |
| Processing speed | Seconds per minute of video, p95 job time | TBD |

## Limits

- One camera view per session and a small number of clips.
- Pose estimation can fail with baggy clothes or a blocked view.
- The pro reference comes from different footage conditions.
- A difference from a pro is not proof that copying it will help you, because bodies differ.
  Tips are suggestions, not prescriptions.
- No medical or injury advice.

## How AI-generated code was verified

Kept up to date during the build: which parts I wrote by hand, which were AI-assisted,
and how each was checked (tests, labeled data, manual review).
