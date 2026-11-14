# Recording guide

How to film footage the pipeline can use. Bad footage costs a whole weekend, so read
this before the first session and run the test clip first.

## Weekend 1 targets

| What | Target | Why |
|---|---|---|
| Sessions | At least 3, on different days | Shot-to-shot spread has to include day-to-day variation |
| Shots, side view | At least 60 in total (about 20+ per session) | Spread per metric, plus 30 to hand-label releases |
| Dribbling clips | 10, about 10 seconds each | Bounce labels; at 60 fps a 10 s clip already has about 20 bounces to mark |
| Second-angle shots | About 20 shots filmed from two angles at once (optional now, needed by Weekend 5) | Camera-angle sensitivity |
| Reference | A few side-view pro clips (private) plus your best session | Something to compare against |

## Before the first session: 10-second test clip

1. Set the camera up as described below and film 10 seconds of yourself doing a shooting
   motion. A ball isn't needed.
2. Run:
   ```bash
   uv run mockingbird pose ~/mockingbird-private/clips/test.mp4 --out test.npz 2>/dev/null
   ```
3. Look at `missing.any`, the share of frames with a key joint lost. If it's well above
   about 0.1, fix the setup (lighting, framing, clothing) before recording real sessions.

## Phone settings

- **Resolution and frame rate:** 1080p at 60 fps. Use normal video, not Slo-mo, Cinematic,
  or Action mode.
- **iPhone:** Settings → Camera → Formats → **Most Compatible** (H.264), and turn
  **HDR Video off**. OpenCV reads H.264 reliably, while 10-bit HDR/HEVC footage can decode
  with wrong colors or fail outright.
- **Orientation:** landscape.
- **Exposure and focus:** lock them (on iPhone, press and hold on yourself until
  "AE/AF Lock" appears), so the brightness doesn't change mid-shot.
- **Zoom:** 1x lens, no digital zoom. Move the tripod instead.

## Shooting setup (side view)

```
           hoop
            ▲
            │  shooting direction
            │
           (you)  ◄──── 4–6 m ────  [camera, hip height, level]
            ▲
        tape mark
```

- **Camera position:** perpendicular to your shooting direction, on your
  **shooting-arm side** (camera on your right if you shoot right-handed). Your shooting
  elbow and wrist must face the camera; otherwise MediaPipe has to guess where they are.
- **Height:** about hip height (around 1 m), level, not tilted up or down. A tilt
  distorts every angle.
- **Framing:** your whole body in frame at all times, **feet included**, with room above
  your hands at full extension on the jump. Leave a margin on every side; a cropped wrist
  at release ruins that shot's metrics.
- **The same spot every session:** put tape on the floor at your shooting spot and another
  at the tripod's spot, and write down both distances. Metrics only compare well when the
  setup matches.
- **Hoop direction (for foot angle):** at the start of each session, lay a stick or a strip
  of tape on the floor pointing from your spot to the hoop, and film it for 3 seconds. Foot
  angle is hard to see from the side, so this metric may get dropped in Weekend 5; filming
  the reference line keeps the option open.
- **Ball:** keep the ball in frame through the release where you can, since those frames
  train the ball detector. The hoop doesn't need to be in frame.

## Dribbling setup

- Front view (facing you) or side view, about hip height, 3–5 m away.
- Whole body and the floor where the ball bounces in frame.
- **One drill per clip**, about 10 seconds, with the drill in the file name, for example
  pound dribble right hand, pound dribble left hand, or stationary crossover.
- Start each clip with the ball held still for a second, so the first bounce is clean.

## Lighting, clothing, background

- **Light:** even and in front of you or overhead. Never stand with a bright window or the
  sun behind you, since a backlit silhouette loses joints.
- **Clothing:** fitted, in a color that contrasts with the background. Baggy shirts and
  shorts hide elbows and knees (a known MediaPipe failure, listed in the README's limits).
- **Background:** as plain as possible, with **nobody else in frame**. The pose model
  tracks one person and may jump to someone else. Film only people who have agreed to it.

## Second angle (for Weekend 5)

Angle sensitivity needs the **same shots** seen from two angles. The easiest way is a
second phone running at the same time, at about 45° between the side view and the front
view, the same height and distance.

- **Sync:** clap once at the start of every take, in view of both cameras. The clap
  frame lines the two videos up.
- About 20 shots in one session is enough.

## Takes and files

- **Continuous takes are fine:** one recording per 10 or so shots rather than one per shot.
  The labeler can mark several releases in one clip.
- **Folder, outside the repo:**
  ```
  ~/mockingbird-private/
    clips/
      2026-11-15_s1/
        2026-11-15_s1_shoot_side_01.mp4
        2026-11-15_s1_shoot_side45_01.mp4
        2026-11-15_s1_dribble_front_pound-right_01.mp4
    reference/
      pro/      # copyrighted footage: never in the repo, never in a demo
      self/     # your best session, safe to use publicly
  ```
- **File name pattern:** `YYYY-MM-DD_s<session>_<shoot|dribble>_<view>[_<drill>]_<take>.mp4`
- **Log each session** with one row in [`labels/sessions.csv`](../labels/sessions.csv).
  Notes like "tired" or "new shoes" help explain odd sessions later.

## Pro reference clips

- Side view, as close to your camera angle as you can find, with the whole body visible
  and few cuts.
- Clips of one player, so the reference is consistent.
- Keep them in `~/mockingbird-private/reference/pro/` only, and check the terms of
  wherever you got them. For anything public, use your own best session as the reference.

## After each session

1. Copy the clips off the phone into the folder above, and keep the originals as they are.
2. Add the session row to `labels/sessions.csv`.
3. Spot-check one clip with `mockingbird pose` and look at the missing rate.
4. Label releases and bounces with `mockingbird label` (see the README).
