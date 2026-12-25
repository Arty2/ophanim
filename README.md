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

The bottom of the window is the floor. Press <kbd>F11</kbd> for full screen. The window has no
title bar: drag it by the logo at the top left, and resize it from any edge or corner.

In full screen only the drawing and the puck are shown. <kbd>F11</kbd> leaves it.

What is on the canvas is still there the next time Ophanim starts, saved to a file or not.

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

### Place pictures

Drop pictures on the window to place them. Ophanim takes SVG, PNG, JPEG, GIF, WebP and BMP. An SVG
that gives its size in millimetres, centimetres or inches is placed at that size, and other pictures
at about half the height or width of the window. Transparent parts stay transparent. Black lines on
a transparent background are shown in white, as a projector can't show black; the object's menu has
**Invert** to change this. Of an animated GIF, only the first picture is shown.

### Turn and scale

While dragging an object with the middle button, turn the wheel to rotate it in steps of 15°.
<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>Shift</kbd>+<kbd>↓</kbd> make the selected object larger or
smaller, or the one under the pointer when none is selected.

### Use an object's menu

Holding the middle button still on an object opens a menu for that object. It can be brought
to the front, sent to the back, or moved one step past the next object it overlaps. It can also
be flipped horizontally or vertically, duplicated or deleted there. This works with any tool.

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

### Updates and Debug

Ophanim asks GitHub once at each start whether there is a newer version, and shows a button at the
top of the window if there is. It downloads and installs an update only when that button is
clicked, and checks first that the download was built from this project. If the new version does
not start, the old one is put back.

The bug icon opens **Debug**, which lists the version, the displays, the mice, keyboards and
gamepads connected, and what happened if the last run crashed. The text can be copied into a bug
report. It contains no names of people, computers or drawings. The check for updates can be turned
off there.

## Keys

| | |
| --- | --- |
| Tools | <kbd>V</kbd> select, <kbd>P</kbd> pen, <kbd>L</kbd> line, <kbd>R</kbd> rectangle, <kbd>F</kbd> person, <kbd>T</kbd> person at a desk, <kbd>E</kbd> eraser |
| Lines | <kbd>W</kbd> or <kbd>↑</kbd> thicker, <kbd>S</kbd> or <kbd>↓</kbd> thinner, <kbd>B</kbd> next line style, <kbd>X</kbd> Shapes on or off |
| Last two tools | <kbd>←</kbd>, <kbd>→</kbd>, <kbd>A</kbd> or <kbd>D</kbd> swaps them |
| Versions | <kbd>C</kbd> new, <kbd>Shift</kbd>+<kbd>←</kbd> or <kbd>Shift</kbd>+<kbd>A</kbd> previous, <kbd>Shift</kbd>+<kbd>→</kbd> or <kbd>Shift</kbd>+<kbd>D</kbd> next |
| Scale | <kbd>Shift</kbd>+<kbd>↑</kbd> or <kbd>Shift</kbd>+<kbd>W</kbd> larger, <kbd>Shift</kbd>+<kbd>↓</kbd> or <kbd>Shift</kbd>+<kbd>S</kbd> smaller |
| Edit | <kbd>−</kbd> undo, <kbd>+</kbd> redo, <kbd>Ctrl</kbd>+<kbd>D</kbd> duplicate, <kbd>Ctrl</kbd>+<kbd>A</kbd> select all, <kbd>Del</kbd> delete |
| Flip | <kbd>Shift</kbd>+<kbd>H</kbd> horizontally, <kbd>Shift</kbd>+<kbd>V</kbd> vertically, for the selection |
| Order | <kbd>]</kbd> to front, <kbd>[</kbd> to back, <kbd>Ctrl</kbd>+<kbd>]</kbd> forward, <kbd>Ctrl</kbd>+<kbd>[</kbd> backward, for the selection |
| Show or hide | <kbd>M</kbd> sizes, <kbd>G</kbd> grid, <kbd>Q</kbd> numbered squares, <kbd>H</kbd> puck and labels |
| View | Wheel to zoom, <kbd>Space</kbd> and drag to move, <kbd>Ctrl</kbd>+<kbd>0</kbd> to reset, <kbd>F11</kbd> full screen |
| While drawing | <kbd>Shift</kbd> for steps of 15°, squares, or to keep proportions; <kbd>N</kbd> turns snapping on or off |
| Files | <kbd>Ctrl</kbd>+<kbd>N</kbd> new, <kbd>Ctrl</kbd>+<kbd>O</kbd> open, <kbd>Ctrl</kbd>+<kbd>S</kbd> save, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> save as |
| Debug | <kbd>F12</kbd> |

## Limitations

- There is no calibration yet, so nothing is at its real size on the wall.
- The Wii Remote does not work yet. Text, and export to SVG and PNG, are also planned.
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
