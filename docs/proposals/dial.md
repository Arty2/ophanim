# The dial, shapes, and notes

Asked for on 2026-12-26 and 27. All of it is built. Of 5, nobody has held a real sheet of A4 or a tape against it yet. The
[mockup](../../design/mockups/dial.html) is what was agreed, and shows how each part looks and moves; this says what the
mockup can't. Where they differ, the mockup is right about looks, and this about what things do.

Built in this order, each step a commit that works by itself.

## 1. The dial

One dial of twelve icons takes the place of the three pages. `core/dial.rs` keeps the geometry (which icon, fan, word or
color is at a point), with tests; `app/puck.rs` draws it and acts.

- No button shapes, only icons. What's on has a ring, as thick as the icons' lines. What's pointed at is black on a white
  circle of the ring's size, and never grows.
- The name goes around the outside of the ring, along it and upright, with what it is now in gray: On, Off, a mode, millimeters, RGB.
- The dark ground is behind the ring of icons, and beyond it only behind the wedge that's open: a fan, and its words.
- Clockwise from straight up, with each fan clockwise too:

  | | Fan |
  |---|---|
  | Rectangle | Circle, Hexagon, Triangle |
  | Select | Lasso, Select all |
  | Text | 3D text, Annotate |
  | Dictionary (was Command Palette) | Full screen, Debug, Controls, Calibrate, Settings |
  | Stencil (was Objects) | |
  | Measure | Paper, L-shape, Areas, Dimensions |
  | Canvas (was Show) | Perspective, Render, Lines, Grid, Squares, Snap grid, Snap objects, Forces |
  | Play | |
  | Versions | Clear, New, Next, Previous |
  | File | New, Open…, Export, Save, Save as… |
  | Eraser | Undo, Redo |
  | Pen | Freehand, Auto shapes, Spray |

- Render (was Style) opens the words Line, Cell and Clay; Lines (was Hand-drawn) opens Clean, Wobbly and Jittery.
  Perspective is on or off by itself. With the [round map](cameras.md) all three go from the dial to the map, and Depth comes to Canvas, as
  the mockup shows already.
- The middle is turned 30°, on the line from Pen to Measure: the last tool toward Pen, the other color toward Measure.
  Pressing the tool takes it, and pressing the color swaps it with the one in use, which the line shows. Around them, the line in its color, dashes and weight (a click changes the dashes, a drag
  or the wheel the weight), and the colors, white first, with round ends.
- It works by mouse, touch, pen, the remote and a gamepad. With a finger, the first tap opens a fan.
- The names change everywhere: the Command Palette, Controls, Settings, the README. Saved settings still open.
- Line, Reset view and All displays aren't in the dial. They keep their keys, and All displays its word.

Icons come from Carbon as they are: the names are in the mockup's source, as `i-…`. The grid's, `hinton-plot`, is drawn at
80% so that it's clear of its ring.

Done when: every command the three pages had is in the dial, in a menu, or in the line above; tests cover what's at each
point, at 1× and 2×; and the dial was looked at beside the mockup.

## 2. Shapes

Circle, Hexagon and Triangle are drawn as Rectangle is: dragged between two corners, with Shift for equal sides, with
sizes and snapping. Circle is `Shape::Ellipse` and the others `Shape::Polygon`, so files don't change.

## 3. Top bar and map

- Settings, Calibrate, Controls and Debug at the top left.
- With the map hidden, the plan icon is in its place. It fades after 10 seconds without the pointer moving, and comes back
  when it moves. A hidden icon can't be pressed. The remote, a gamepad and a touch count as the pointer.

## 4. The menu of an object

Narrower, and no row wraps. Arrange, Transform, Picture and Motion open their rows in place.

- Group, Reroll, and the rows that raise a thing or stand it up aren't in the mockup, but weren't taken out either: they
  stay, where they are now.
- Pivot turns about the upright axis, and only furniture has it.
- Seraphim leaves the menu: a selected screen has a link icon in its middle, plain, without text or background.
- Turn view, Fade and Add to objects leave the menu. Objects faded in saved drawings stay as they are, and Shift+F still
  changes them.

## 5. The card, and an L-shaped square

- *Paper* and *L-shape* are apart: each is switched on its own (K, Shift+K). With feet and inches the paper is Letter and the
  square 36 by 18 inches, with a mark every 3.
- The card no longer covers the drawing. It shows a sheet of A4, upright, with a folded corner and "A4" in its middle, and an
  L-shaped square of 1 by 0.5 m with a mark every 100 mm. Both can be dragged. They aren't part of the drawing: not saved,
  exported or undone.
- In Calibrate the same square takes the place of the two bars, standing on its short arm. Dragging the end of an arm
  makes the picture larger or smaller that way, as the bars do now.
- Where 1 m doesn't fit, the square is a smaller one of the same shape: 500 by 250 mm, 200 by 100 and so on, and says so.

Done when: a real sheet of A4 and a tape agree with both after calibrating, on a wall. Only a person can check this.

## 6. Notes

Annotate puts down notes, as sticky ones: 76 × 76 mm at true size, whatever the scale. They're yellow with black text,
which shrinks to fit. The list is called Notes.

- **Placing**: with the tool, a press puts one there, opens the list and starts typing.
- **Dragging**: one whose middle is dropped on an object belongs to it: it moves, turns, is copied and is deleted with it.
  Dropped elsewhere, it's by itself. It stays upright and is always in front of its object.
- **Play**: gravity, kicks and people leave it alone, but it goes along with its object. Fire burns it; a tsunami and a
  tornado carry it off. When Play stops, all is as before, as for anything else.
- **The list** is a sidebar at the right, over the drawing, so nothing on the wall moves. The icon at the bottom right
  opens and closes it. In full screen both are hidden, and a new note is typed on the canvas.
- In the list each has its text, to edit, and where it is: the object's name and number, or how far across and up from
  the floor, in the drawing's units. Pressing that shows the note. Edits are undone as any other.
- **Export** in the list saves a CSV file, which spreadsheets open: number, text, object, its number, across and up. Text
  that starts with `=`, `+`, `-` or `@` is written so that a spreadsheet doesn't run it.
- Drawings exported as PNG or SVG include the notes.

It's a new `Shape::Note { text, at, on: Option<ObjectId> }` in `core/drawing.rs`; `core/notes.rs` holds the list and the
CSV, `app/notes.rs` the sidebar. `SCHEMA_VERSION` becomes 8, and older drawings still open. `ObjectId` is already unique in
a drawing: the list shows it as it is.

Done when: tests cover belonging, moving, copying, deleting, undo, saving, the CSV, and that gravity leaves it while fire
and both floods take it.

## 7. 3D text

Text with depth that stands in the room as furniture does: turned about its upright axis, seen from above, in Line, Cell
and Clay, hiding what's behind it. In Play it's a solid thing that falls.

- Typed as other text is; Edit text in its menu changes it. It's as tall as it's dragged and a fifth of that deep. It starts larger than flat text, or its outlines would run into each other.
- The outlines of the bundled IBM Plex Mono become a solid. `core/form.rs` already holds solids of any shape, from OBJ and
  FBX. Reading outlines takes a font crate; `skrifa` is in `Cargo.lock` already, through others.
- The text itself is saved, and the solid made from it again.

## 8. Remove background

Takes the place of Invert in a picture's menu: a plain color around what's in a picture becomes clear, from the edges
inwards. Pictures inverted in saved drawings stay so. It's last, as it's the least certain: it does nothing for photos of
a busy room, and says so.

## Names and icons

- Annotate, not Post-it, which is a trademark of 3M.
- Carbon has no icon for 3D text: it's `3D-software`, a cube with a plus.
