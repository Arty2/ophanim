# ◎ OPHANIM

**Ophanim** is an interactive canvas to prototype stage setups at real size. Use with a projector and a Wii Remote against a
real wall.

It is used to try out and compare the sizes of things before they are made or bought, such as
furniture, doors, signs, artworks and whole rooms. Drawings are made with the mouse, or from a
distance with a Wii Remote, in white or colored lines on a black background, because a projector
shows black as nothing.

[Download](https://github.com/Arty2/ophanim/releases) ·
[What's new](CHANGELOG.md) ·
[Project page](https://heracl.es/ophanim)

> [!IMPORTANT]
> Ophanim is in early development. It has not been tested on Windows yet, and neither calibration
> nor the Wii Remote has been tried with a real projector and a real remote.

<p align="center"><a href="./docs/screenshots/window.png"><img src="./docs/screenshots/window.png" width="820" alt="The whole window with the first drawing, in white lines on black: a fan, a plant with a ball before its pot, a person sitting on a chair, a cat, and a person with a raised hand before an easel. The map and the dial's button are at the top right"></a></p>

| Line | Cell | Clay |
| --- | --- | --- |
| <a href="./docs/screenshots/style-line.webp"><img src="./docs/screenshots/style-line.webp" width="270" alt="A cat, a person and an easel, in white lines"></a> | <a href="./docs/screenshots/style-cell.webp"><img src="./docs/screenshots/style-cell.webp" width="270" alt="The same with bodies in a few flat tones, with dark lines and hard shadows"></a> | <a href="./docs/screenshots/style-clay.webp"><img src="./docs/screenshots/style-clay.webp" width="270" alt="The same as an architect's white model, rough as plaster, with soft light and fine gray lines"></a> |

| Action Ring | Context Ring | Minimap |
| --- | --- | --- |
| <a href="./docs/screenshots/dial.png"><img src="./docs/screenshots/dial.png" width="250" alt="The Action Ring: two colors, the line, 13 more colors, the last tool and a color picker in the middle, twelve icons and a handle to resize it by on a ring around them, and three more icons fanned out of the pen"></a> | <a href="./docs/screenshots/context-ring.png"><img src="./docs/screenshots/context-ring.png" width="250" alt="The Context Ring of an object: nine icons on a ring, two in the middle that raise it halfway and connect it to Seraphim, and its motions fanned out, with the one it has in color"></a> | <a href="./docs/screenshots/minimap.png"><img src="./docs/screenshots/minimap.png" width="250" alt="The round minimap with the room seen isometrically. On its edge are the four sides to look from, the kind of view, perspective, render, lines, and a handle to resize it by"></a> |

Ophanim is fully usable with just a mouse and keyboard, or with a gamepad. A Wii Remote is optional.

## Get started

Download the zip, unpack it into an empty folder and run `ophanim.exe`. There is no installer. If no release is listed yet,
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to get a test build.

The keys and buttons of the keyboard, the Wii Remote and a gamepad are listed in the app, under the question mark at the top
left.

## Calibration

Before calibration, sizes on the wall are not real. The calibrate button at the top left shows a grid and an L-shaped square
over the whole display.

1. **Square the grid.** Its corners start at those of the screen. Drag them until the grid is square on the wall. This also corrects a projector that stands at
   an angle.
2. **Set the size.** Type the width or height of the picture, or hold a tape measure against the lit arm of the square and
   drag the arm's end until it is as long as the screen says. Width and height keep the shape of the screen. The link
   button beside them sets them apart, for a picture whose pixels are not square.
3. **Check it.** After saving, a sheet of A4 and the same square are shown over the drawing at real size, to compare with a
   tape measure and a real sheet of paper. With feet and inches as the unit, they are a Letter sheet and a square in inches.
   Until **Exit calibration**, dragging with the middle button, with X on a gamepad or with A and B on the Wii Remote
   moves the view.

Each display keeps its own calibration. A projector that has been moved must be calibrated again.

A Wii Remote needs a sensor bar above or below the projection. It is paired once in Settings, and then aligned
by pointing at four targets in turn. A fifth target shows how far off the pointer is. The remote is aligned again when the
person holding it stands somewhere else.

## What it does

Lines and shapes can be drawn freehand or made regular, and their sizes are shown beside them. Exact lengths can also be
typed. The distances from a selected object to what is around it are shown too. The app comes with ready-made objects at usual sizes, such as furniture, plants, cars and people. Pictures, videos,
3D models and PDF plans can be placed too. A drawing can have several versions, and can be exported as
SVG or PNG. It can be seen from the front, left, back and right, from above and isometrically, with or without perspective.

### Words

Objects and events can be called up by writing or saying their names, in English or Greek. The words act on the drawing
itself: what is named appears in it, and what happens there affects the things already drawn.

### Play

A drawing can be set in motion. Objects then fall, swing or move, and a drawn person can be steered through the scene.
Simulated people and animals also act on their own. They interact with each other and with most objects. When play stops,
everything returns to where it was.

## Limitations

- Ophanim runs only on Windows 11 24H2 or later, on x64 computers.
- The remote points only while it sees the sensor bar.
- Windows may warn that the program is unknown, because it is not signed.

[docs/status.md](docs/status.md) has the details.

## Development

Ophanim is written in Rust, and shares its design and much of its foundation with
[Seraphim](https://github.com/Arty2/seraphim). [CONTRIBUTING.md](CONTRIBUTING.md) says how to
build it, report a bug or send a change, and [AGENTS.md](AGENTS.md) holds the project's rules,
for people and coding agents alike.

## Credit and license

Copyright © 2026 Heracles Papatheodorou. Ophanim is free software: you can redistribute
it and/or modify it under the terms of the [GNU General Public License, version 3](LICENSE).
It comes with no warranty. Bundled icons: IBM Carbon (Apache-2.0). Bundled font: IBM Plex Mono (OFL-1.1).

*Dialectic Acheiropoieton of Heracles Papatheodorou and Claude.*
