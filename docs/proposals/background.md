# Background picture

Asked for on 2026-12-25, for a later version: a picture behind the whole drawing, such as a photo of the
wall, a floor plan or a material.

## What it is

One picture for each drawing, behind everything, which can't be selected, dragged or erased by accident. It fills the
projection, not the canvas, so it stays in place when the view is moved or zoomed.

| | |
|---|---|
| **Fit** | All of it shows, with black around it if its shape differs |
| **Cover** | It fills the projection, and what doesn't fit is cut off evenly |
| **Stretch** | It fills the projection exactly, in the wrong proportions if need be |
| **Tile** | It repeats from the middle outwards, so that the cut ones are the same on opposite sides |

- **Brightness**, from faint to full: lines must stay readable on it, and a projector's black is the wall itself.
- Set from the dial, or with *Use as background* in a picture's menu. *Remove background* turns it back into black.
- Kept in the drawing file like other pictures, once, and read by the same helper process.

## Beside the plan

The plan has *lock and fade* for pictures in the drawing (M4). That one has a real size and moves with the drawing; this one
belongs to the projection. A material to try at real size, such as tiles or wallpaper, needs *Tile* with a real size:
type the width of one tile, and it then follows the view's scale.

## Open

1. One background for all versions A, B, C, or one for each?
2. Should Tile start at its pictures' real size, when it's known?
