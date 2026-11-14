# labels

Hand labels for evaluation (Weekend 1). Small CSVs only, never video.

- `releases.csv`: `clip_id,release_frame` for at least 30 shots
- `bounces.csv`: `clip_id,bounce_frame` for 10 dribbling clips
- `sessions.csv`: one row per filming session (see [docs/RECORDING.md](../docs/RECORDING.md))

`clip_id` is the video's filename without its extension. The videos themselves live
outside the repo.
