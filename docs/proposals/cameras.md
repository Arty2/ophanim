# Six cameras, and a round map that is one

Asked for on 2026-12-28, with a sketch on paper, and gone on with after the first mockup. Not built. The [mockup](../../design/mockups/cameras.html) shows how the
map, the views and the arrows behave; its boxes stand in for the real objects. Follows [One room](model-space.md), and
replaces what [the map](map-and-petting.md) does now.

## Why the map isn't a camera today

There's no 3D scene that a second camera could be pointed at.

- **A thing's lines are worked out for one view.** Each model carries the view it's seen from (`View` in `core/mesh.rs`,
  only `Front` and `Above`), and `Drawing::aim` turns them all at once. The map makes its own copies from the other side.
- **People, cats, dogs and trees have no body.** They're two flat drawings, one from the front and one from above
  (`is_cutout` in `core/furniture.rs`). Nothing exists from the left or right.
- **Play is flat.** Its physics has two directions, those of the view it began in. Who walks is a pose seen from there, as
  lines. So the map shows the drawing as it was before, moved along, and a blinking dot for each player.
- **Cell and Clay are half bodies.** What's swollen has no back (`Solid::swell`), and what's in front is told by the order
  of things and not by true depth (`order` in `app/lit.rs`). From another side they'd be hollow.

## For and against a real camera

| For | Against |
|---|---|
| One truth: a pose, a door or a raised screen is right in every view, also in Play | People, animals and trees need bodies first, which is most of the work |
| Left, back and right come from the same code as the map | What moves is worked out twice. Things that tumble need their hidden lines anew at each pose |
| No second way of moving things for the map (`standing`, `Played`, the dots) | At the map's size all inner lines run together, as an earlier version did |
| Mistakes in depth are seen, and can be put right | What's drawn by hand is flat: from the side it's only a line |

**Recommended: yes, with its own pen.** The map uses the same bodies in the same pose at the same moment as the big view, but
draws only outlines and the few lines that say what a thing is, as now. The place and pose are exact; the detail suits the size.

## 1. The map

- A circle, seen from above with the wall at the top, or isometrically. Also while the big view is from there: it's the compass for all.
- It has a width in the room, 6 m at first, and keeps whoever is played in its middle, else what's selected, else the
  middle of the room. It stops at the room's edge, and a room that's smaller than the circle stays in the middle.
  With two players it follows the first. It glides there; with *Reduce motion* it's there at once.
- Four short ticks on the diagonals are always there. The two on the right at the bottom and on the left at the top
  do nothing for now.
- Icons show only while the map is pointed at or has the focus. The angles at the bottom, left, top and right look from the
  front, left, back and right. The view that's on is in the accent color.
- **The eye** in the middle goes to what the map shows, from above or isometric. Pressed again, it goes back to the front.
- **Isometric:** in place of the tick at the top right there's Carbon's `chart--3D` then, which makes the map isometric. While it
  is, `floorplan` is there and makes it flat again. If the big view is the one the map shows, it changes along.
- The icons keep their size when the map is made larger or smaller. The edge and the ticks are as wide as the icons' lines,
  at every size; what's in the room is drawn finer. The map is never so small that the icons touch,
  so the least that can be set, 25 % now (`MAP_LEAST`), goes up.
- **Resizing:** the tick at the bottom left is dragged. It stays under the pointer while the map's top right corner stays where it
  is. It's in the accent color when it's pointed at, with the pointer for resizing. A double click goes back to 100 %. It's the
  same size as in Settings (`map_size`), with the same limits, and is saved when it's let go. By touch it needs no first tap.
- **With the map off** the icon in its place, `floorplan` or `chart--3D` if the map was isometric, does what the eye does. So it no
  longer brings the map back: that's Shift+Q, *map* in the Dictionary, or Settings. It fades as it does now.
- By touch, the first tap shows the icons and the second chooses. They're pressed by the remote and a gamepad as by the mouse.
- A click on the map beside the icons does nothing. Its size can still be set in Settings too.
- The eye is Carbon's `view`. The angle is Carbon's `angle` (its `watson-health` folder), and `build.rs` takes the little circle
  away and turns it, as it does with other icons. It points to the middle, as in the sketch.

## 2. The views

| | Goes right | Goes up | Nearer is |
|---|---|---|---|
| Front | x | z | larger y |
| Left | y | z | smaller x |
| Back | −x | z | smaller y |
| Right | −y | z | larger x |
| Above | x | −y | larger z |
| Isometric | from the front left, 45° round and 35.3° down | | |

- **Isometric** is as such drawings are made: lengths along all three directions are true at the scale. The angles on the map stay
  where they are, though the front is at its lower right then.
- **The front stays.** Each camera has its own place, so nothing done in another view moves the front. Today it can: the
  front and the view from above share how far they're moved left and right (`view.origin.x`), and only the height is kept apart.
  Only dragging it on purpose, with Ctrl and the middle button, still moves it, as now.
- **The scale is one for all** and never changes with the camera. If it's changed elsewhere, the front keeps the point at its
  bottom left corner.
- **Fitting:** a camera goes to the middle of the scene and back until all of it is before the lens. Without perspective the
  distance doesn't change any size. With it, things keep their real size at their front, as now. So a scene that's wider than
  the window at this scale isn't made smaller: the arrows are for that.
- The floor is at the same height in the front, left, back and right.
- Going from one to the next, the room turns by quarters in the time it tips over now, the short way round.
- Shift+G goes between above and the side that was last on, or isometric and that side while the map is isometric.

## 3. The arrows

- `<` and `>` at the sides are always there in every view but the front, and never in the front. One goes to the nearest thing
  beyond that side, or a fifth of the window if there's none. Something of the scene always stays in sight.
- Each view keeps where it was moved to, also over a restart, with the canvas that's kept (`core/session.rs`). A new or
  another drawing begins in the middle again. It isn't in the drawing's file, as only looking is no change.

## 4. Drawing and Play in the new views

- Models can be selected, moved, turned and put down from all sides. Dragging from the left or right moves them from and to
  the wall, which so far is only possible from above.
- Isometrically, what's dragged moves along the floor, and what's drawn by hand is on the wall.
- What's drawn by hand, text and pictures stay as they are in the front and above. From the back they're mirrored, as through
  glass; from the left and right they're a line at the wall. The pen and shapes work only in the front and above.
- In Play, changing the camera only changes the look; today it ends Play. What's played goes on as it began: started from the front, left,
  back or right it has gravity, and started from above it's on the floor. Left and right on the controls stay those of the room.

## 5. Steps

Each is a commit that works by itself.

1. **A place for each camera.** A `Camera` with six sides in `core/view.rs`, and a kept place for each; the front no longer moves.
   Tests: going round all six and back leaves the front as it was, to the last bit, also after moving and scaling elsewhere.
2. **The round map**, with its icons, ticks, resizing and following, with the front and above, which exist. The other angles and the isometric icon come with step 3.
3. **Left, back and right** for all that has a mesh: `View` gets three more sides and the isometric one, and dragging, snapping, sizes, order and export
   follow. `model.rs` and `board.rs` have most of the places. The arrows, and the room turning.
4. **Bodies** for people, animals and trees, with a drawing from each side out of the same joints. From the front they look as they do now.
   This is the largest step. Until it's done they're shown from the sides by their front drawing.
5. **Play in every camera.** A pose has joints in the room and not only lines, which the big view and the map both draw. The dots go;
   who's played has their own color instead. What tumbles is turned in all three directions.
6. **Cell and Clay from all sides:** backs for what's swollen, and true depth.

Steps 1 to 3 give all that's in the sketch. Exact people and Play on the map need 4 and 5.

## 6. What to measure

On the largest window, in Play with ten people and falling boxes: how long a frame takes with and without the map. If hidden
lines cost too much, the map gets 12 poses a second, as Cell and Clay have. No figure is known yet.

Done when: a person who waves, sits or climbs, a door, and a box that tumbles are in the same pose at the same moment in
the big view and on the map, from all six cameras, and the front hasn't moved by a pixel.
