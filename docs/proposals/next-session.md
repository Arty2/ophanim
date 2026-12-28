# Next session

The owner's list of 2026-12-28, as a plan. No compatibility with earlier files or settings is needed. Paths are short for
`crates/ophanim-core/src` (`core/`) and `crates/ophanim-app/src` (`app/`).

## How to work through it

- Order: batch 6 is next. Play in every camera ([cameras](cameras.md), step 5) is built. Batches 3 and 7
  (stencils and the hen) are for a session of their own. Each batch ends with the checks in `AGENTS.md`, a look at it running
  on Linux, and its own draft pull request.
- New UI is sketched in `design/mockups/` and agreed before it's built.
- Update `CHANGELOG.md`, `docs/status.md`, `README.md` and `assets/i18n`.
- Icons are taken from Carbon (`@carbon/icons` on the npm registry).

## 1. Small changes and fixes

Built, but for the keys entry in the Dictionary's fan. Perspective and Canvas keep the icons
they had in the latest version, as the owner chose.

## 2. Drawing, menus and panels

Built. [The object's menu as a dial](../../design/mockups/object-dial.html) is still to be compared with the list that was built.

Still to do: **text**, but for 3D text, always faces the camera, from every side, as annotations do. So it has no Pivot. Today it's
mirrored from the back and only a line from the left and right. (`core/scene.rs`, `app/canvas.rs`)

## 3. Stencils

- **Scaling**: stencils can't be scaled, except people (height, within limits), plants (the plant, not the pot) and trees
  (crown and trunk), neither of the last two stretched. Drawn shapes, pictures and models still scale.
- **People**: Reroll in their menu goes through the avatars, as − and + do.
- **Seesaw**: one model, seen from the front and from above. The Spring stencil is removed, with `thing-spring-plan`; lines can still be set to Springs.
- **Ball**: a basketball, 24 cm across (today 22 cm), with its seams.
- **Strelitzia**: leaves point in varied directions around the stem.
- **Trees** move as plants do: leaves and branches sway, no wobble.
- **Stacking chairs** dropped on one another stack.
- **Chairs** made together face the same way, out from the row, not along it. Near each other, a row shows its count "(3)"
  instead of sizes.
- **Movable walls** made together stand side by side and show their total size and count.
- **Risers**: several stand touching. `riser 3x2` in the Dictionary makes 3 across and 2 deep; the sizes shown are the
  whole's. They rise like the Monitor, on legs of 10 to 80 cm.

## 4. Play: controls

Built, with the keys, View and Menu as in the Controls panel. egui tells left from right modifiers, and winit leaves out the
Ctrl that Windows sends with AltGr. Neither was tried on Windows.

## 5. Play: the room and what moves in it

Built.

- Characters walk through objects unless they interact with them; their hands are at the right side of what they use.
- The mouse can interact with plants, monitors, risers, trees, animals, fans and the rest.
- Animals, plants and other things act on the seesaw by their weight, for instance when they fall on it.
- **Gravity** setting, a slider with its value and stops at Jupiter (2.53 g), Earth (1 g), Moon (0.17 g) and Space Station
  (0 g). It sets `Forces::gravity` in `core/play.rs`.
- Sitting idle: a phone, scrolling, instead of the book. Rarer: falling asleep, with the bed's Z Z Z.
- With animals, one time in three someone takes out their phone and takes a picture.

## 6. Events and styles

- Fire starts on an object, not at a random place. Nothing invisible is left after it or any other effect.
- Rain and snow land on outlines, not on bounding boxes (`Scene::tops` in `core/events.rs`).
- **Clay** is an architect's white model: grayscale, smooth, no claymotion.

## 7. Hen

A new animal (`core/beast.rs`, `core/play/animals.rs`, a stencil and words in English and Greek).

- Idle: pecks at the ground; more rarely flaps its wings. Says COT COT COT.
- Now and then lays an egg, which fades after a while. Stepped on, it breaks. (Read from "can be stepped on and break my
  other animals" as: other animals break it too.)
- People can pick it up. A third interaction: held overhead, it flaps and both fly, farther than a jump.

## 8. Readme

Done: the Action Ring, Contextual Options (an object's menu) and the Minimap are side by side. The picture of Contextual Options is
of its [mockup](../../design/mockups/object-dial.html), so take a new one when it's built, before this goes to `main`. Left: another way
to show the Dictionary, whose picture is still in `docs/screenshots/`, and new pictures where the look changes.

## Not in this list

- A Stand stencil (the tripod table in the owner's two pictures): the owner adds it another way.
- The list ended with an empty bullet: anything missing from it?

## Verification

Unit tests in `core/` for dial reach, pivot, scaling rules, row counts and sizes, riser grids, weather landing, hen and
egg. Menus, panels, the minimap, two-player keys and full screen are tried on Linux with a scripted mouse and keys. Gamepad
buttons, AltGr and calibration need Windows hardware.
