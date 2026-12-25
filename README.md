# ◎ OPHANIM

**Ophanim** is a drawing app for Windows 11 that works at real size. A projector shows the
drawing on a wall or a floor, and a line of 2,400 mm is meant to be 2,400 mm long in the room.

It is used to try out and compare the sizes of things before they are made or bought, such as
furniture, doors, signs, artworks and whole rooms. Drawings are made with the mouse, in white
or colored lines on a black background, because a projector shows black as nothing. Drawing
from a distance with a Wii Remote is planned.

[Download](https://github.com/Arty2/ophanim/releases) ·
[What's new](CHANGELOG.md) ·
[Plan](PLAN.md)

> [!IMPORTANT]
> Ophanim is in early development. **Sizes are not real yet:** until calibration is added, one
> pixel counts as 3 mm. It has not been tested on Windows yet either.

<p align="center"><a href="./docs/screenshots/drawing.png"><img src="./docs/screenshots/drawing.png" width="820" alt="A drawing on a black wall: a door of 900 by 2100 mm, a standing person with a raised hand, a person writing at a desk, a red rectangle, a dashed line and a dotted yellow circle, each with its size beside it"></a></p>

| The dial | A stroke as drawn, and as a shape |
| --- | --- |
| <a href="./docs/screenshots/dial.png"><img src="./docs/screenshots/dial.png" width="300" alt="The dial: colors in a ring around the middle, tools around them, and the rectangle tool lit up by the pointer"></a> | <a href="./docs/screenshots/shapes.png"><img src="./docs/screenshots/shapes.png" width="480" alt="Above, a circle, a square and a triangle drawn unevenly by hand; below, the same three made regular, with their sizes"></a> |

## Get started

Download the zip, unpack it into an empty folder, and run `ophanim.exe`. There is no
installer. If no release is listed yet, [CONTRIBUTING.md](CONTRIBUTING.md) says how to get a
test build. Ophanim needs Windows 11 24H2 or later.

The bottom of the window is the floor. Press <kbd>F11</kbd> for full screen.

## What it does

### Draw

The left mouse button draws, the right one erases, and the middle one drags. Pressing left and
right together also drags. The tools are a pen, a rectangle, an eraser, a pointer for selecting,
and two figures for scale: a standing person, 1.83 m tall, and a person at a desk.

With **Shapes** on, a pen stroke that is nearly a regular shape becomes that shape. Ophanim
recognizes lines, circles, ellipses, squares, rectangles, triangles and other four-sided shapes.
Undo once to get the stroke back as it was drawn.

Lines can be solid, dashed, dotted or dot dash, in any width and color.

### Use the dial

The puck is a small round button that can be dragged anywhere. Clicking it opens the dial, which
has the colors in a ring and the tools around them. The middle shows the size of the object and
the width of the line. Click either to type a new one, or turn the wheel to change the width.

Holding the middle button still on an empty spot, or pressing <kbd>Home</kbd> anywhere, opens the
dial at the pointer.

### Put things in front or behind

Holding the middle button still on an object opens a menu for that object. It can be brought
to the front, sent to the back, or moved one step past the next object it overlaps. It can also
be duplicated or deleted there. This works with any tool.

### Work with sizes

Sizes stand beside lines and shapes, in millimetres. To change one, click it with the Select
tool and type. Sizes can also be typed while drawing:

| Type | To get |
| --- | --- |
| `2400` | A line 2,400 mm long |
| `2400 @ 45` | The same, at an angle of 45° |
| `900x2100` | A rectangle, width by height |
| `2.4m` or `240cm` | Other units |

A dot grid and snapping help to line things up. Numbered squares (A1, B2) help to copy a drawing
onto the wall by hand.

### Compare versions

A drawing can have several versions, named A, B, C and so on. A new version starts as a copy of
the one shown. Switching between them shows each in the same place on the wall.

## Keys

| | |
| --- | --- |
| Tools | <kbd>V</kbd> select, <kbd>P</kbd> pen, <kbd>L</kbd> line, <kbd>R</kbd> rectangle, <kbd>F</kbd> person, <kbd>T</kbd> person at a desk, <kbd>E</kbd> eraser |
| Lines | <kbd>W</kbd> or <kbd>↑</kbd> thicker, <kbd>S</kbd> or <kbd>↓</kbd> thinner, <kbd>B</kbd> next line style, <kbd>X</kbd> Shapes on or off |
| Versions | <kbd>C</kbd> new, <kbd>A</kbd> or <kbd>←</kbd> previous, <kbd>D</kbd> or <kbd>→</kbd> next |
| Edit | <kbd>−</kbd> undo, <kbd>+</kbd> redo, <kbd>Ctrl</kbd>+<kbd>D</kbd> duplicate, <kbd>Ctrl</kbd>+<kbd>A</kbd> select all, <kbd>Del</kbd> delete |
| Order | <kbd>]</kbd> to front, <kbd>[</kbd> to back, <kbd>Ctrl</kbd>+<kbd>]</kbd> forward, <kbd>Ctrl</kbd>+<kbd>[</kbd> backward, for the selection |
| Show or hide | <kbd>M</kbd> sizes, <kbd>G</kbd> grid, <kbd>Q</kbd> numbered squares, <kbd>H</kbd> puck and labels |
| View | Wheel to zoom, <kbd>Space</kbd> and drag to move, <kbd>Ctrl</kbd>+<kbd>0</kbd> to reset, <kbd>F11</kbd> full screen |
| While drawing | <kbd>Shift</kbd> for steps of 15°, squares, or to keep proportions; <kbd>N</kbd> turns snapping on or off |
| Files | <kbd>Ctrl</kbd>+<kbd>N</kbd> new, <kbd>Ctrl</kbd>+<kbd>O</kbd> open, <kbd>Ctrl</kbd>+<kbd>S</kbd> save, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> save as |

## Limitations

- There is no calibration yet, so nothing is at its real size on the wall.
- The Wii Remote does not work yet. Pictures, text, and export to SVG and PNG are also planned.
- Settings, such as the last colors and the place of the puck, are not kept after closing.
- Windows only, 11 24H2 or later, x64.
- Windows may say the program is unknown, as it isn't signed: choose <kbd>More info</kbd>, then
  <kbd>Run anyway</kbd>.

[docs/status.md](docs/status.md) has the details.

## Development

Ophanim is written in Rust, and shares its design and much of its foundation with
[Seraphim](https://github.com/Arty2/seraphim). [CONTRIBUTING.md](CONTRIBUTING.md) says how to
build it, report a bug or send a change, and [AGENTS.md](AGENTS.md) holds the project's rules,
for people and coding agents alike.

## Credit and license

Copyright © 2026 Heracles Papatheodorou. Ophanim is free software: you can redistribute
it and/or modify it under the terms of the [GNU General Public License, version 3](LICENSE).
It comes with no warranty. Bundled icons: IBM Carbon (Apache-2.0).

*Dialectic Acheiropoieton of Heracles Papatheodorou and Claude.*
