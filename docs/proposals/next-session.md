# Next session

The owner's list of 2026-12-28, as a plan. No compatibility with earlier files or settings is needed. Paths are short for
`crates/ophanim-core/src` (`core/`) and `crates/ophanim-app/src` (`app/`).

## How to work through it

- Batches 1 to 8 in order. Each one ends with the checks in `AGENTS.md`, a look at it running on Linux, and its own commit.
- New UI is sketched in `design/mockups/` and agreed before it's built: the fly-out menu, the dial's animation, the Dictionary's keys page, the
  Controls panel's two-player picture and the annotations panel. Sketch these first, together.
- Bump the version once (0.3.4 → 0.3.5), update `CHANGELOG.md`, `docs/status.md`, `README.md` and `assets/i18n`.
- Icons are taken from Carbon (`@carbon/icons` on the npm registry).

## 1. Small changes and fixes

| Change | Where |
|---|---|
| Ctrl+W closes the window, but not while playing: there it's Left Ctrl (crouch) with W (up) | `app/app.rs` |
| Every close with unsaved changes asks: Save, Don't save, Cancel. Today it doesn't, as the canvas is kept over a restart | `leave` in `app/app.rs` |
| "Squares" is renamed "Sectors", also as a word | `.ftl`, `core/words.rs`, `core/greek.rs`, `core/speech.rs` |
| The objects folder is renamed to stencils | `app/tray.rs`, `.ftl` |
| Swap the icons of Clear and Erase connected, which is renamed "Erase Groups" | `items` in `app/puck.rs` |
| Icons: `chart--3d` for Perspective, `visual-inspection` for Canvas, `text--creation` for 3D text, `TXT` for text | `assets/icons/carbon/`, `app/icons.rs`, `app/puck.rs` |
| The minimap's switch fans out of Canvas; mute and unmute fans out of Play | `app/puck.rs`, `core/dial.rs` |
| A keys entry fans out of Dictionary | `app/puck.rs` |
| Toolbar below the logo and wordmark; the annotations panel's button left of Settings | `app/chrome.rs`, `app/notes.rs` |
| Buttons on the canvas have no background; hovered, they take the accent color | `app/theme.rs`, `app/dialog.rs`, `app/chrome.rs` |
| Reduce motion covers only the dial's animation and the tipping between front and top view | `calm` in `app/` |
| The dial opens with an animation | `app/puck.rs` |
| Sound words in capitals: WOOF, HISS, BLAH | `core/play/animals.rs`, `core/play/deeds.rs` |
| The lasso shows only what was drawn, not the closing line | `app/canvas.rs` |
| The Seraphim icon stays in the middle of the screen itself, also when a Monitor lifts (today: the middle of the whole object) | `link_place` in `app/menu.rs`, `glass` in `core/furniture.rs` |
| The stencil's tree is shown shorter, so the rest is larger | `app/tray.rs` |
| Exports include the floor line | `core/export.rs` |
| Jittery lines are more pronounced | `core/hand.rs` |
| The extinguisher sits on the pointer and is drawn small, at a real extinguisher's size | `app/burning.rs`, `core/fire.rs` |

## 2. Drawing, menus and panels

- **Lines** (clean, wobbly, jittery) become a setting of the whole canvas, like Render, not of each line. `Style::hand` goes.
- **Grid**: two levels, primary 100 cm and secondary 20 cm, both set in Settings.
- **Calibration**: pixels are square. One size per pixel; dragging either arm changes width and height together. The corners
  still square up the picture. (`core/calibrate.rs`, `app/calibrate.rs`)
- **Menu of an object**: rows fly out to the right (to the left at the window's edge) instead of opening in place, so the
  others don't move. Reroll comes after Transform. (`app/menu.rs`)
- **Locked objects** can be selected by an ordinary click, to unlock them; they still don't move.
- **Pivot** with several selected turns each about its own middle (`turn_about` in `core/board.rs`).
- **Motion** is off for people and animals. "Flies" becomes "Levitates": it floats as in zero gravity and the mouse can push it.
- **Swings**: today the pivot is where the menu was opened, if that's on the object, else its middle, and nothing shows it.
  Show it as a dot on the selected object, to be dragged. The same for Turns.
- **Puck**: thrown, it glides and slows down. (That moving to an outer fan doesn't close the first is built: `Dial::follow` in
  `core/dial.rs`.)
- **Post-its** keep their place on the thing or spot they're on while the room tips between front and top view
  (`core/tipping.rs`).
- **Annotations panel**: title level with the export button; an import button left of it (the CSV it exports); a post-it
  button at the bottom right.
- **Controls panel**: a pressed key lights up in the accent color; no labels overlap; "A and B together" becomes "A + B";
  every action shows its button or D-pad direction; a picture of the two players' keys.
- **Minimap**: dragged with the middle button or A + B; the selection is in the accent color; players are ① and ② in the
  art's line width; who's using something is shown there, also if that isn't their x, y; animals the same.
- **Dictionary**: a hovered result is underlined. It works while playing. `keys` (today: the Controls panel) opens the
  Dictionary without the keyboard, with everything grouped: objects, actions, events, colors, settings.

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

| | Player 1 | Player 2 |
|---|---|---|
| Start (also starts Play) | Ctrl+1, Enter | Ctrl+2 |
| Move | WASD | Arrows |
| Action | Left Shift | Right Shift |
| Crouch | Left Ctrl | Right Ctrl |
| Jump | Left Alt | Right Alt |
| Gamepad | View, on the first gamepad | View, on the second |

- Menu on a gamepad opens the menu, or leaves Play.
- **To check first:** egui may not tell left from right modifiers; if not, read them in `ophanim-win` or from winit.
- **To check first:** on Greek and other European layouts Right Alt is AltGr, which Windows sends with a Left Ctrl. Player
  2's jump must not make Player 1 crouch.
- Share isn't used: XInput, which `win/gamepad.rs` reads, doesn't report it. View starts whoever the gamepad belongs to
  (`core/seats.rs`).
- While playing, Ctrl with letters does nothing else (select all, save).
- A double click on empty canvas goes to full screen; Escape leaves it first, then Play.

## 5. Play: the room and what moves in it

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

Done: the Dictionary's picture is in place of Shape Detection's. Left: new pictures where the look changes.

## Not in this list

- A Stand stencil (the tripod table in the owner's two pictures): the owner adds it another way.
- The list ended with an empty bullet: anything missing from it?

## Verification

Unit tests in `core/` for dial reach, pivot, scaling rules, row counts and sizes, riser grids, weather landing, hen and
egg. Menus, panels, the minimap, two-player keys and full screen are tried on Linux with a scripted mouse and keys. Gamepad
buttons, AltGr and calibration need Windows hardware.
