# PDF plans

Asked for on 2026-12-26, for the version after 0.2.0: drop an architect's PDF on the window and walk through it at real size.

Studios such as [Walk Your Plans](https://wypseattle.com/) and [Walk The Plan](https://walktheplan.in/) project their
clients' plans on the floor at 1:1, and it's what people already have. Until now a plan has to be made into a picture first.

Built for 0.2.1, all three steps. What came out otherwise than below: the box shows one page at a time, large enough to read, instead of all of
them small; the scale is always asked for, and *Set real length* is a button beside it; plans aren't solid while the drawing plays. Colors
still turn with *Invert*, which left the menu since. No architect's PDF was tried yet.

## What it is

1. **Drop a PDF**, or choose it with Open. With more than one page, a box shows them small, to pick one. One page needs no question.
2. **Say its scale.** The box offers 1:20, 1:50, 1:100, 1:200 or one that's typed. A PDF knows the size of its paper, so a plan at 1:50 on A1
   (841 × 594 mm) is 42 × 30 m. This is right only if it was printed to PDF without *Fit to page*.
3. **Or measure it.** *Set real length*, which pictures have already: drag along a door or a dimension and type what it says. It's in the same
   box, and the better choice when the scale isn't known.
4. **The plan lies behind**: locked and faint, white lines on black, and the view from above is switched on. What's drawn over it is as
   usual.

After that it's a picture like any other: move, turn, flip, invert, unlock.

## How it could be built

- **[`hayro-svg`](https://github.com/LaurenzV/hayro)** (Rust, Apache-2.0 or MIT) makes an SVG of a page. From there everything exists: reading, drawing,
  inverting, keeping it in the drawing, export. It has no `unsafe` of its own, builds on Linux, and all it brings has licenses we allow.
- **In the helper**, as with pictures: its makers say that some files still make it run out of time or memory. The helper's limits
  on both are there for that.
- **Only the chosen page** is kept in the drawing, as its SVG.
- The paper's size goes into the SVG in millimetres, times the scale. Nothing new is needed in the file.

Tried on 2026-12-26 with made-up A1 plans, on Linux and outside the app, with text and lines only:

| Lines | PDF | SVG | Made in | Drawn at 4096 pixels in |
|---|---|---|---|---|
| 2,000 | 0.1 MB | 0.7 MB | 10 ms | 0.08 s |
| 150,000 | 5.4 MB | 21 MB | 0.2 s | 1.2 s |

No architect's PDF was tried yet.

## What has to change

- **Sharpness.** A picture is drawn at most 4096 pixels wide, all of it at once. That's enough while it fits on the wall. A plan 42 m wide has
  then only one pixel for each 10 mm, against 3 mm on the largest projection, and its lines are thick and soft. So of a plan larger than the window only the part
  in sight should be drawn, and drawn again when the view has moved. This is the largest part of the work, and also helps large SVGs.
- **Limits.** The denser one above is over today's 16 MB for an SVG. PDFs need a limit of their own, or a message that names the reason.
- **Grays and colors.** Inverting turns pale gray hatching dark, as it should, but colored lines change color too. *Invert* could leave the hue.

## Other ways weighed

| | For | Against |
|---|---|---|
| Windows' own `Windows.Data.Pdf` | Nothing to add; well tried | Gives pixels, not lines. Windows only, so it can't be tried in development |
| PDFium, as in Chrome | Draws nearly everything right | A large C++ library to ship and keep safe |
| MuPDF | Fast and complete | Its AGPL license isn't one we allow |

## Steps

1. One page, *Set real length*, in the background: a plan can be used.
2. Drawing only what's in sight.
3. Picking a page and a scale.

## Left out

DXF and DWG; walls that the plan's lines would become, so that a player bumps into them; the PDF's layers; files with a password, which are refused with a
message.

## Open

1. Should the lines of a plan be solid while it [plays](play.md)? Doors are drawn closed or as arcs, so people would get stuck; tracing the walls that matter may be better.
2. Is the scale asked for each time, or only when *Set real length* wasn't used?
3. Which real plans can be tried? Two or three from different programs would tell more than any made-up one.
