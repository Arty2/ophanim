# Six cameras, and a round map that is one

Asked for on 2026-12-28, with a sketch on paper, and gone on with after the first mockup. **Steps 1 to 5 are built (v0.4.0); 6 isn't.** The [mockup](../../design/mockups/cameras.html) shows how the
map, the views and the arrows behave; its boxes stand in for the real objects. Follows [One room](model-space.md), and
replaces what [the map](map-and-petting.md) does now.

## As built, where it says more than the plan

- **From above, perspective has two modes,** none and a *perspective plan*, asked for on 2026-12-28: things stand where they are on
  the plan, and a bit of their height is seen. The eye is 12 m over the middle of the window, and the floor is at real size. The
  choice is kept apart from that of the other views (`plan_perspective`). The map has no perspective.
- **Play from elsewhere** (`core/play/cameras.rs`): it's played on the side it began on, and `Play::seen_from` makes the drawing from
  another one out of the joints. Players keep their numbers on the map, over their heads. Left out from elsewhere: the arrows of
  the forces, a wheelie's tilt, leaves that are stroked, and who's in a car from above. The big view goes to another side at once
  while it plays. A room that recedes still doesn't in Play.
- **The line where wall and floor meet** is seen from above only in the perspective plan, and never on the map.
- Play that's started isometrically goes to the side that was last on first, as there's no gravity on a slope.
- Until step 5, going to another view still ends Play, in Play the receding perspective is as the flat one, and the map shows
  the players as dots.
- From the back, left and right, what's flat can be seen but not selected. Placing something flat goes to the front first.
- **Bodies:** people, cats and dogs are seen from a side out of the joints they have in Play (`core/still.rs`, `core/sight.rs`).
  Straight from the front, from behind and from above they're the drawings made by hand, as before. People who stand become that drawing in the last 20° of a
  turn; who sits changes at once. A tree's clumps have a place in depth, and each looks the same from every side.
- Until step 6, bodies in Cell and Clay are swollen towards who looks from each side. What tumbled over is upright from the left and right.
- From above, how near a thing is is told by its top: a press on what leans out there still takes it.

## Why the map wasn't a camera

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

- A circle that never shows what the big view does:

  | The big view | The map |
  |---|---|
  | Front, left, back or right, in perspective or not | From above, or isometric, whichever was chosen |
  | Isometric | From above |
  | From above | From the front |

- The map itself is never in perspective.
- It has a width in the room, 6 m at first, and keeps whoever is played in its middle, else what's selected, else the
  middle of the room. It stops at the room's edge, and a room that's smaller than the circle stays in the middle.
  With two players it follows the first. It glides there; with *Reduce motion* it's there at once.
- A click on something on the map selects it in the drawing, as a click on it in the big view does, with the same keys to add
  more. A click beside everything selects nothing. In Play nothing is selected.
- Four short ticks are on the diagonals. While the map is pointed at or has the focus, there are icons instead, and those below.
- **The angles** at the bottom, left, top and right look from the front, left, back and right. The view that's on is a
  filled eye, `view--filled`, in the accent color, in place of its angle.
- **The eye** in the middle goes to the view from above, or the isometric one if that was chosen. It's filled in the same way while
  that view is on. Pressed again, it goes back to the front.
- **The corners:**

  | | Icon | Does |
  |---|---|---|
  | Top right | That of the one that's chosen: `floorplan` for from above, `ibm-cloud--vpc-block-storage-snapshots` for isometric | Chooses the other of the two. If the big view is one of the two, it becomes the other |
  | Bottom right | That of the perspective that's on: `table`, turned by 90°, for none, `plan`, the folded map, for flat, `chart--3D` for receding | The next of the three. From above it's on or off. It can't be pressed in the isometric view, which has none |
  | Top left, toward the top | `ibm--data-product-exchange` | Render: the next of Line, Cell and Clay |
  | Top left, toward the left | `ibm--power-vs` | Lines: the next of clean, wobbly and jittery |
  | Bottom left | `auto-scroll`, turned so that it points to the middle | Dragged, it resizes the map |

- The icons keep their size when the map is made larger or smaller. The edge and the ticks are as wide as the icons' lines,
  at every size; what's in the room is drawn finer. The map is never so small that the icons touch,
  so the least that can be set, 25 % now (`MAP_LEAST`), goes up.
- No icon on the map has a ground of its own. Each has an outline around its lines in the map's own black, which clears the
  edge and what's in the room behind it. It's wide enough that no crumbs of the edge stay between an icon's lines: about a
  sixth of the icon's size to each side. It fades in and out with the icon.
- **Resizing:** the icon at the bottom left is dragged. It stays under the pointer while the map's top right corner stays where it
  is. It's white when it's pointed at, never in the accent color, with the pointer for resizing. A double click goes back to 100 %. It's the
  same size as in Settings (`map_size`), with the same limits, and is saved when it's let go. By touch it needs no first tap.
- Render and Lines turn about their middle by 120° each time, always onward, so that after all three they're as they were. With *Reduce
  motion* they're there at once.
- The two at the top left are on both sides of the tick, 44 px apart, or evenly between the angles on a small map.
- **Perspective, Render and Lines** are here in place of the dial. With the map off they're reached by their keys (Shift+P, Shift+R, Shift+B).
- **What's pointed at** has a circle as on the dial: as thick as the icon's lines, at least as far from the icon, and close
  around it. `icons.rs` tells how far each icon goes (`Icon::reach`), and [the dial's mockup](../../design/mockups/dial-like-map.html) shows both.
- **Folding up:** dragged smaller than the least, the map holds at that size while the pointer goes on. At a little over half of it
  the map folds up into the icon that stands in for it. Dragged back, still held, it opens again, a little later than it folded,
  so that it doesn't flicker. Once it's folded and let go, it's off as with Shift+Q, and keeps the size it had before the drag.
- **Opening:** the icon is dragged down and to the left. The map opens at its least size, and grows once the pointer has reached
  its corner. A press that hardly moves is still a click, which changes the view.
- **With the map off** the icon in its place, `floorplan` or the isometric one if that was chosen, does what the eye does. So a click no
  longer brings the map back: that's dragging it, Shift+Q, *map* in the Dictionary, or Settings. It fades as it does now.
- By touch, the first tap shows the icons and the second chooses. They're pressed by the remote and a gamepad as by the mouse.
- Its size can still be set in Settings too.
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
  distance doesn't change any size. With the flat one, things keep their real size at their front, as now. So a scene that's wider than
  the window at this scale isn't made smaller: the arrows are for that.
- The floor is at the same height in the front, left, back and right.
- **Perspective** is one of three, for the front, left, back and right alike:

  | | What it does | At real size |
  |---|---|---|
  | None | Depth isn't seen | Everything |
  | Flat | Each thing by itself is smaller towards its back, as now, but seen from the floor's height | The front of each thing |
  | Receding | The whole room: what's farther is smaller and stands higher, up to where floor and wall meet | Only what's at the front edge of the room |

  Flat has its eye at the floor, not 1600 mm up as now. Seen from up there, the far end of a long thing rises off the floor's line,
  while what's behind it starts on the line again: a table's legs came out below the sofa before it. From the floor, all of
  a thing stays on the line. So tables and seats show their undersides and not their tops, in the front view too.
  Receding keeps its eye at 1600 mm.

  Shift+P goes through the three. The eye can be at the Wii Remote with either, as now with the flat one
  (`Perspective` in `core/eye.rs`, which gets the way apart from whose eye it is; settings from before open as they were).
- **The isometric view follows** what the map does: whoever is played, else what's selected, up to the room's edge. It waits
  while something is dragged, so that nothing slips away under the pointer. The arrows move it aside from there.
- Going from one to the next, the room turns by quarters in the time it tips over now, the short way round.
- Shift+G goes between above and the side that was last on, or isometric and that side while isometric is chosen.

- **Depth:** without perspective, a thing's lines are darker the farther it is, from the front of the room to its end, down to about 40 %.
  In the front, left, back, right and isometric views, not from above, and not on the map. What's selected keeps its color. It's on
  at first, and switched by *Depth*, Carbon's `replicate`, in the dial's fan of Canvas. How dark the farthest may be is to be
  looked at on a projector.

## 3. The arrows

- `<` and `>` at the sides are always there in every view but the front, and never in the front. One goes to the nearest thing
  beyond that side, or a fifth of the window if there's none. Something of the scene always stays in sight.
- Each view keeps where it was moved to, also over a restart, with the canvas that's kept (`core/session.rs`). A new or
  another drawing begins in the middle again. It isn't in the drawing's file, as only looking is no change.

## 4. Drawing and Play in the new views

- Models can be selected, moved, turned and put down from all sides. Dragging from the left or right moves them from and to
  the wall, which so far is only possible from above.
- Isometrically, what's dragged moves along the floor, and what's drawn by hand is on the wall.
- What's drawn by hand and pictures stay as they are in the front and above. From the back they're mirrored, as through
  glass; from the left and right they're a line at the wall. Text always faces the camera, but for 3D text. The pen and shapes work only in the front and above.
- In Play, changing the camera only changes the look; today it ends Play. What's played goes on as it began: started from the front, left,
  back or right it has gravity, and started from above it's on the floor. Left and right on the controls stay those of the room.

## 5. Steps

Each is a commit that works by itself.

1. **A place for each camera.** A `Camera` with six sides in `core/view.rs`, and a kept place for each; the front no longer moves.
   Tests: going round all six and back leaves the front as it was, to the last bit, also after moving and scaling elsewhere.
2. **The round map**, with its icons, ticks, resizing and following, with the front and above, which exist. The other angles and the isometric icon come with step 3.
   Perspective, Render and Lines leave the dial's fan of Canvas in the same step, not before, as they're on the map from then on.
3. **Left, back and right** for all that has a mesh: `View` gets three more sides and the isometric one, and dragging, snapping, sizes, order and export
   follow. `model.rs` and `board.rs` have most of the places. The arrows, the room turning, the receding perspective and Depth.
4. **Bodies** for people, animals and trees, with a drawing from each side out of the same joints. From the front they look as they do now.
5. **Play in every camera.** A pose has joints in the room and not only lines, which the big view and the map both draw. The dots go;
   who's played has their own color instead. What tumbles is turned in all three directions.
6. **Cell and Clay from all sides:** backs for what's swollen, and true depth.

Steps 1 to 3 give all that's in the sketch. Exact people and Play on the map need 4 and 5.

## 6. What to measure

On the largest window, in Play with ten people and falling boxes: how long a frame takes with and without the map. If hidden
lines cost too much, the map gets 12 poses a second, as Cell has. No figure is known yet.

Done when: a person who waves, sits or climbs, a door, and a box that tumbles are in the same pose at the same moment in
the big view and on the map, from all six cameras, and the front hasn't moved by a pixel.
