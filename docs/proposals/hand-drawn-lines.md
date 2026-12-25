# Hand-drawn lines

Asked for on 2026-12-25, for the next version: lines that look drawn by hand, and move like old
animation.

## What it is

A second choice next to the dash (solid, dashed, dotted, dot dash), so that any two can go together:

| | |
|---|---|
| **Clean** | As now |
| **Wobbly** | Long, soft waves of an even weight, as from a slow, unsure hand |
| **Jittery** | Short, sharp shakes, rougher, and the weight varies a bit along the line, as from a dry pen |

When the drawing [plays](play.md), wobbly and jittery lines come alive: they are drawn anew some 8 times a
second, as in old cartoons, where each frame was traced again by hand ("line boil"). Otherwise they stand still.

## How it could work

- Only the look changes. The object keeps its exact shape: sizes, snapping, erasing and hitting it use the clean line.
- The line is cut into short pieces and each point is moved sideways by smooth noise: waves of about 150 mm for
  wobbly and 25 mm for jittery, moved by a little more than the line's width. Corners stay where they are, so a rectangle
  still closes. Jittery also varies the width by up to a third, from the same noise.
- The noise comes from the object's id, so a line looks the same each time it's opened and on each PC. Playing goes through
  three or four fixed drawings of it in turn, as the cartoons did.
- Saved with the style as `hand`, with a new `schema_version`. SVG export writes the moved line.
- The dial's line style button cycles the dash; a button like it beside it cycles this one, with a Carbon icon.

## Open

1. Should people and desks wobble too?
2. How strong: fixed, or a setting?
