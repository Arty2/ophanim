# Moving pictures

Asked for on 2026-12-25, for the version after 0.1.1: animated GIFs, and video that loops, or plays and
pauses with a tap.

## How it could work

- **GIF and animated WebP or PNG.** `image` already reads their frames. A thread decodes a few ahead and the canvas shows
  the one that's due, so a long GIF never sits in memory whole. They always loop.
- **Video.** Windows' own Media Foundation decodes MP4 (H.264, and HEVC where Windows has it), in `ophanim-win`. No player
  to bundle. Seraphim already reads frames this way for its previews. Silent at first.
- **Play and pause.** A tap on a video with the Select tool. A small play sign shows while it's paused. A setting for each
  object: loop, or stop at the end.
- **Files.** A GIF goes into the drawing like a picture. Video is too large for that: the drawing keeps the file's path
  and one still picture, which shows when the file is gone.

## Limits to set

- At most 1080p for each video, and only a few playing at once; the rest wait on their still.
- Playing keeps the app drawing all the time, unlike now. When nothing moves it must rest again.

## Open

1. Does video need sound? Built without.
2. Should all videos start together, or each when tapped? Built so that each starts when it's placed, and a tap pauses it.
