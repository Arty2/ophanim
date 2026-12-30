# The dial, shapes, and notes

Asked for on 2026-12-26 and 27. All of it is built. Of 5, nobody has held a real sheet of A4 or a tape against it yet. The
[mockup](../../design/mockups/dial.html) is what was agreed, and shows how each part looks and moves; this says what the
mockup can't. The dial was drawn again afterwards, as the round map is: [its mockup](../../design/mockups/dial-like-map.html)
takes the first one's place for part 1, but for Size, which went onto the ring since, and Color picker in its place. Where they differ, the mockup is right about looks, and this about what things do.

Built in this order, each step a commit that works by itself.

## 1. The dial

One dial of twelve icons takes the place of the three pages. `core/dial.rs` keeps the geometry (which icon, fan or
color is at a point), with tests; `app/puck.rs` draws it and acts.

- No button shapes and no ground, but for black behind the middle. A line goes through the ring of icons, and one through a
  fan from the middle of its first icon to that of its last. Lines and icons have black around them, which clears what's behind.
- What's on is in the accent color. What's pointed at has a circle close around it, as thick as the icons' lines and at
  least as far from them. The rest is dimmed by its color, as what's behind would show through.
- The name goes around the outside of the ring, along it and upright, with what it is now in gray: On, Off, a mode, millimeters, RGB.
- Clockwise from straight up, with each fan clockwise too:

  | | Fan |
  |---|---|
  | Select | Select rectangle, **Select**, Lasso, Select by color |
  | Shape | Circle, **Rectangle**, Triangle, Hexagon |
  | Text | 3D text, **Text**, Annotate |
  | Dictionary (was Command Palette) | Debug, Controls, Calibrate, Settings |
  | Stencil (was Objects) | |
  | Measure | Paper, L-shape, Areas, Dimensions |
  | Play | Action sounds |
  | Canvas (was Show) | Depth, Topology, Hidden lines, Grid, Sectors, Snap grid, Snap objects, Forces, Minimap, Maximize, Full screen |
  | Versions | Clear, New, Next, Previous |
  | File | New, Open…, Import, Export, Save, Save as… |
  | Eraser | Undo, Redo, Erase groups |
  | Pen | Auto shapes, **Manual** (first called Freehand), Spray |

- The usual tool of a fan, in bold, is straight out from its icon. The icon on the ring becomes that of the tool used last,
  stays so with another tool in hand, and takes that tool again.
- Select rectangle always draws a rectangle, even from on top of an object; a click picks what's there. Select by color
  takes everything in the color of what's clicked, but for what's locked. Select all has its key (Ctrl+A) and its words.
- The way to a fan leads over other icons. While each stretch of 6 units heads into a triangle from where it began to both
  sides of a choice, the fan stays open. It gives way at once to any other move or a press, and after a quarter of a second's rest.
- Perspective, Render (was Style) and Lines (was Hand-drawn) are on the [round map](cameras.md), and Depth is in Canvas, as
  the first mockup showed already.
- The middle is turned 30°: the color in use toward Pen, the other across from it. Pressing the other swaps them.
  Around them, the line in its color, dashes and weight (a click changes the dashes, a drag or the wheel the weight), and
  the colors in 13 steps, white first, with round ends.
- Beside the two colors, toward Text, is the last tool: its own icon, and a pen's mode counts as a tool. At first there's none yet.
- Across from it is Color picker: the next press takes the color of what's there, and the tool and what's selected stay. A ring
  around the pointer shows the color. Where there's nothing it goes on, until Escape or another tool.
- Size is on the ring at the lower left, as on the map, in a place of its own: the ring has 13, 27.7° apart. Dragged outward it
  makes the dial and menus larger, and a double click goes back to 100 %.
- It works by mouse, touch, pen, the remote and a gamepad. With a finger, the first tap opens a fan.
- The names change everywhere: the Command Palette, Controls, Settings, the README. Saved settings still open.
- Line, Reset view and All displays aren't in the dial. They keep their keys, and All displays its word.

Icons come from Carbon as they are: the names are in the mockup's source, as `i-…`. The grid's, `hinton-plot`, is drawn at
80%, as it's square to its corners.

Done when: every command the three pages had is in the dial, in a menu, or in the line above; tests cover what's at each
point, at 1× and 2×; and the dial was looked at beside the mockup.

## 2. Shapes

Circle, Hexagon and Triangle are drawn as Rectangle is: dragged between two corners, with Shift for equal sides, with
sizes and snapping. Circle is `Shape::Ellipse` and the others `Shape::Polygon`, so files don't change.

## 3. Top bar and map

- Annotations, Settings, Calibrate, Controls and Debug at the top left, in a row under the logo. Buttons on the canvas have no
  background, and take the accent color when pointed at.
- With the map hidden, the plan icon is in its place. It fades after 10 seconds without the pointer moving, and comes back
  when it moves. A hidden icon can't be pressed. The remote, a gamepad and a touch count as the pointer.

## 4. The menu of an object

Built as a ring, called the Context Ring, after [its mockup](../../design/mockups/object-dial.html).

- Nine places, always the same: Metamorphose at the top, Arrange, Transform, what only this object has, Draw, Delete,
  Duplicate, Lock and Motion. A dot marks a place with nothing to do. It opens around the pointer, moved only as far as it
  needs to fit.
- The fourth place is Picture, Pivot, Make 3D or, for a screen, its Ratio.
- Metamorphose is for what there are others of: people, plants, trees, and monitors: the one on its trolley has an
  85″ or a 75″ screen, either way up, and the one on the wall turns.
- In the middle are one or two actions, often pressed several times over: the lift, standing it up another way, Seraphim,
  a fan's switch, Animate, Edit text, pausing, making a screen or a ball, and arrowheads. The menu stays open for them.
- Holding a button on the object, sliding and letting go chooses; what's in the middle needs a click of its own.
- Draw changes the selection only, not what's drawn next.
- A selected screen has a link icon in its middle too, plain, without text or background, while the menu is closed.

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
