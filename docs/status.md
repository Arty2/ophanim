# Status

## Now

M0a to M5 of the [plan](../PLAN.md) and most of the [proposals](proposals/README.md) are built (0.4.5). **None of it has
run on Windows, with a real Wii Remote or with a projector.**

| Part | Where |
|---|---|
| The dial: what's at each place, and what it opens; drawing it, and what it does | `core/dial.rs`; `app/puck.rs` |
| Drawing, undo, snapping, versions, the menu's commands | `core/board.rs`, `core/drawing.rs` |
| An object's menu: where everything is on its ring; what it offers, and drawing it | `core/ring.rs`; `app/menu.rs` |
| Arrowheads | `core/heads.rs` |
| What people and animals do when asked to in the menu | `core/play/liven.rs` |
| The pen's modes; paint sprayed on objects | `core/board.rs`; `core/paint.rs`, `core/erase.rs`, `app/canvas.rs` |
| Size calibration: corners, the picture's width and height (linked or apart) or a square to measure, squaring up; that square and a sheet of paper (A4 or Letter), each on its own | `core/calibrate.rs`, `app/calibrate.rs`; `core/square.rs`, `app/real.rs`; which display it is: `app/screen.rs` |
| Pointer calibration: four targets and a fifth to check | `core/aim.rs`, `app/aiming.rs` |
| Wii Remote: its messages and buttons, a thread that finds and reads it, finding and pairing | `core/remote.rs`, `app/remote.rs`, `win/remote.rs`, `win/pairing.rs` |
| Writing with the remote: the keys on the screen, B as Backspace | `app/keyboard.rs`, `app/remote.rs` |
| Laser pointer, also steered by the Nunchuk | `app/laser.rs` |
| Playing, the figure, gamepads | `core/play.rs`, `core/play/settling.rs` (who's drawn in the air comes down), `core/play/walker.rs`, `core/play/deeds.rs` (carrying, doors, talking), `core/play/animals.rs` (cats and dogs; how they move: `core/beast.rs`, which also draws dogs; cats are drawn from `cat.glb`: `core/cat.rs`), `core/play/antics.rs` (what they're up to together: chases, barking, rubbing against legs), `core/play/manners.rs` (keeping off who sits), `core/fear.rs` (being scared of a fire or a storm; which events are scary: `Event::is_scary`), `core/build.rs` (whom one can be), `core/body.rs` (how it moves), `core/bones.rs` (the pose: how each bone is turned, as VRM has them), `core/rig.rs` (the person as drawn from the front, with joints: the one body for all that moves), `core/front.rs` (seen from the front), `app/playing.rs`, `win/gamepad.rs`; whose gamepad is whose: `core/seats.rs` |
| Gamepads as a pointer: their buttons, the thread that reads them | `core/pad.rs`, `app/pad.rs` |
| The Dictionary: words, and what they make happen | `core/words.rs`, `core/events.rs`, `app/wordbox.rs`, `app/happening.rs` |
| Text on the canvas and the words that are heard in Play, in the bundled IBM Plex Mono | `assets/fonts/`, `app/theme.rs`, `app/canvas.rs`, `Play::words` in `core/play.rs` |
| Fire: how the flames flow, what burns and what puts it out | `core/fire.rs`, `app/burning.rs` |
| Tsunami and tornado: how the water flows, and where things are swept | `core/water.rs`, `core/sweep.rs`, `app/sweeping.rs` |
| The controls, with the remote and the gamepad drawn from lines traced from 3D models | `app/controls.rs`, `app/outlines.rs` |
| Greek words; sounds, made as they're needed | `core/greek.rs`; `core/sound.rs`, `win/sound.rs` |
| Speaking words: the phrases listened for, Windows' offline recognizer (SAPI) | `core/speech.rs`, `win/speech.rs`, `app/wordbox.rs` |
| Topology: the edges and corners of things' sides; and Hidden lines: what they hide of themselves | `core/topology.rs`, `Mesh::net` and `Mesh::hidden` in `core/mesh.rs`, `app/canvas.rs` |
| The room: solids and which lines show, the furniture, people, plants, and how they stand, turn and snap | `core/mesh.rs`, `core/furniture.rs`, `core/grown.rs`, `core/sight.rs`, `core/people.rs` (people's bodies from `assets/models`, bent by bones), `core/figure.rs`, `core/flesh.rs` and `core/still.rs` (people, animals and trees from any side), `core/build.rs` (who they can be), `core/model.rs`, `core/snap.rs` |
| Removing a picture's plain background | `core/cutout.rs`, `app/cutting.rs`, in the helper: `app/helper.rs` |
| 3D text: from a font's outlines to a solid | `core/letters.rs`, `core/model.rs`, `app/typing.rs` |
| Notes: what they go along with, their list, the CSV | `core/notes.rs`, `core/drawing.rs`, `core/board.rs`, `app/notes.rs` |
| How the room looks: the styles, bodies for them, the graphics card's part; the eye | `core/solid.rs`, `core/eye.rs`, `app/lit.rs` |
| 3D models from OBJ, FBX and GLB files | `core/form.rs`, `core/form/`, `app/helper.rs` |
| Things of Ophanim's own made in a 3D program: furniture, monitors, the stand, the car, the bicycle, the balls, the rocket and the fan. Plants, trees, animals, blocks and cylinders are still made in code | `core/made.rs`, `core/form/glb.rs`, `assets/models/` |
| What hides what | `core/scene.rs`, `app/canvas.rs`, `core/export.rs` |
| Kicking, balloons, the Monitor's lift; who isn't played; the easel; the fan and its cone of air | `core/play/toys.rs`; `bystanders.rs`; `paintings.rs`; `fans.rs` |
| Play looked at from another side than it's played on, on the map too | `core/play/cameras.rs`, `Body::seen_from` in `core/body.rs`, `core/sight.rs` |
| What the mouse does in Play; what stands on a seesaw | `core/play/touching.rs`; `core/play/tilting.rs` |
| Arrows for the forces: the field, gravity and friction on what falls, and what makes things swing, turn and float | `core/field.rs`, `core/play/pulls.rs`, `app/forces.rs` |
| What a new drawing begins with; the round map: what it shows, and what's on its edge | `core/start.rs`; `core/minimap.rs`, `app/minimap.rs` |
| The six views: what's seen from each, where each was looked at, and the room turning between them | `core/mesh.rs` (`View`), `core/view.rs` (`Cameras`), `core/tipping.rs`, `app/app.rs` |
| Perspective, and what's farther being darker | `core/eye.rs`, `app/canvas.rs` |
| Arrows to what's off the window's sides | `app/beyond.rs` |
| Lasso and groups | `core/board.rs`, `core/drawing.rs`, `app/menu.rs` |
| The Stencil: objects, Ophanim's and the user's | `core/catalog.rs`, `app/tray.rs`; the `.toml` beside one: `core/about.rs` |
| Screens that join Seraphim: what's said, what a screen shows, the private connection, the box and the threads | `core/link.rs`, `core/show.rs`, `win/link.rs`, `app/link.rs` |
| The Monitors panel, nicknames and who may change them, Identify | `core/monitors.rs`, `app/monitors.rs`; `Links::rename` in `app/link.rs` |
| How far things are from their neighbors | `core/gaps.rs`, `app/sizes.rs` |
| Units, scales, areas, Plan, the floor and ceiling | `core/units.rs`, `core/view.rs`, `core/area.rs`, `app/canvas.rs` |
| Pictures, moving ones, PNG export, in a helper process | `app/pictures.rs`, `app/helper.rs` |
| Plans from PDFs: sizes and scales, a page as an SVG (hayro, in the helper), the box | `core/plan.rs`, `app/helper.rs`, `app/render.rs`, `app/plans.rs` |
| The part in sight of a very large picture, drawn sharply | `core/part.rs`, `app/pictures.rs` |
| Videos: decoding (Media Foundation), the helper that streams frames, showing them | `win/video.rs`, `app/video.rs` |
| SVG export | `core/export.rs`, `app/exporting.rs` |
| Settings, the canvas kept over a restart | `core/settings.rs`, `app/keeper.rs` |
| Updater, crash reports, Debug, all from Seraphim | `core/update/`, `core/crash.rs`, `app/updater.rs`, `app/data.rs`, `app/debug.rs` |
| Settings: the window with its sections, About and the report inside it | `app/preferences.rs` |

## Verification

- Core: unit and property tests, among them the remote's messages, calibration, playing and words.
- The app was run on Linux with software drawing and a scripted mouse and keys. The remote was played from made-up
  recordings of its messages (`OPHANIM_REMOTE=file`, debug builds only): drawing, aligning, the Nunchuk's laser, walking, sitting and calling both players, and writing with the keys on the screen.
- Monitors: on Linux against Seraphim's `demo` server, with a scripted mouse and keys: three monitors joined at once, nicknames given
  before and after joining, one given in Seraphim that then can't be changed here, disconnecting one and connecting it again without the PIN
  (renamed here meanwhile, named in Seraphim, with a Seraphim that no longer knew it, and with none that answered), turning one to portrait, a restart, Identify from the front, a side and behind, Disconnect all and Reconnect all, and a screen on its side that's a portrait
  one in the `demo` server. Not with Seraphim itself.
- The scale in a window, maximized and full screen: a window that's resized without a calibration was seen on Linux to keep it. With
  one, only unit tests (`a_window_shows_its_part_of_the_squared_up_display`), as displays are only told apart on Windows.
- The dial: looked at beside the mockup on Linux, at 1× and 2×; its line, colors and some of its fans were used with a mouse,
  and so were its size, the last tool, the tool each icon remembers, Select rectangle, Select by color and the color picker. Import's
  dialog, and Maximize and Full screen in Canvas, weren't: files that are imported go the way of dropped ones.
  What's at each point is tested for all of them. By touch only its rule for the first tap was tested, not a real screen.
- The smaller colors in the dial's middle, the white handles, the map's edge through its handle, Slides after Swings and
  Debug's dot after a made-up crash report: looked at on Linux at 2×, with a scripted mouse.
- 0.4.5: the settings window's About, Application, Canvas and Debug were looked at on Linux. Not looked at: paintings,
  the rocket's gas, plain text from the sides, dotted lines, the fall of placed things, tracking and depth drags in
  Play, and the readout in full screen. Updates can't be tried in a test build.
- The row under the logo, the dial's opening, Minimap and Action sounds in its fans, the lasso, the extinguisher, Ctrl+W and what's asked
  before closing: looked at with a scripted mouse and keys on Linux. The two new choices weren't clicked, and the floor in
  an export, jittery lines and Reduce motion were only in unit tests or not checked at all.
- Moving the view until Exit calibration with the middle button, X or A and B without Ctrl: unit tests of the board only.
- Right click to select and again for the menu, the middle click's dial, arrows moving what's selected, the arrows at the sides,
  Ctrl with the middle button, annotations on the left, Exit calibration and the pen's ring: tried on Linux with a
  scripted mouse and keys. Falling in Play, steep slopes, erasing connected shapes and the D-pad only in unit tests or not at all.
- The Wall monitor, and turning monitors to portrait: the trolley's was turned from its ring with a scripted mouse on Linux,
  and the wall one's ring looked at. Seraphim on an upright screen, and both in Play, the other views and the other styles,
  weren't tried.
- 0.4.8: three reviews of the whole app, not only what changed, found lost work round opening, saving, notes tables and
  updates cut short; all fixed with tests where Linux can run them. A video whose size changes part-way
  (`ophanim-win/src/video.rs`) and updating itself (`update/install.rs`) want a try on Windows.
- 0.4.8: the Monitor's new trolley was looked at on Linux from the front, back, left, above and isometrically, in Line and
  Clay, beside its drawing. That has no view from above: its round corners are read from the lines where they begin, and how
  wide the frame's sides are is a guess. Metamorphose was clicked at its new
  place on the ring, through both screens either way up, and a chair has a dot there. Its lift in Play and Seraphim on the 75″ screen weren't tried.
- An object's menu, the ring: opened by clicks and by holding the right button, and tried with a scripted mouse on Linux for a
  rectangle, circle, line, screen, monitor, person, plant, fan, picture and text. The file dialog of Replace…, a real touch screen
  and the Wii Remote's button weren't tried; what replacing does is only in unit tests. Nothing of it ran on Windows yet.
- Calibration's corners starting at the screen's corners, a dragged one kept after saving, Exit calibration at the top left and
  the alignment box keeping its place on the check step: looked at on Linux, with a made-up recording for the remote.
- Width and height: typing them, unlinking, dragging the upright arm, saving and reopening were tried with a scripted mouse and
  keys on Linux. With pixels that aren't square, pictures and shapes are squashed to fit, but letters written on the canvas
  keep their own shape. Not tried on a projector that stretches its picture.
- Scaling by a drag, and what most motions do in Play: only in unit tests.
- The grid's two kinds of dots: looked at with a mouse on Linux. What levitates
  and is pushed, and calibrations and hand-drawn lines from earlier
  versions only in unit tests. Calibrating by one arm only: not tried.
- The paper and the L-shaped square: showing and dragging them, Letter, and the square's sizes by the ends of its arms, in windows of three sizes, with a mouse on Linux. Whether they're as large as real ones only a person
  with a tape can check.
- Notes: putting them down, writing in the list and in full screen, dropping one on an object, dragging that, the menu, the view from
  above, Play and a tsunami were tried with a mouse on Linux. Burning and what's in the CSV only in unit tests; choosing where to
  save it, and opening it in a spreadsheet, not at all.
- The mouse in Play: throwing a ball, sliding a chair with who sits on it, the phone and the Gravity row were looked at on Linux.
  Lifting a cat, clicking a fan or the Monitor, and what tips a seesaw only in unit tests; falling asleep, taking pictures and
  the other gravities weren't looked at.
- Play from another side: walking, sitting, a phone, a cat, a fan and the map were looked at on Linux from all six sides in lines, from the
  left and from behind in Cell, and once begun from above. From behind, a raised arm stands a little off the shoulder. Doors only in a unit
  test; cars, bicycles, balloons, carrying and Clay from there not at all, nor how long a frame takes.
- 3D text: typing it, its menu, turning it, all styles, the view from above, perspective and Play were tried with a mouse on Linux.
  Every letter of IBM Plex Mono, and the Greek ones of Hack, which stands in for it, are tested to be closed.
- People turned about out of how they're drawn from the front, and sitting from the side, and the other people and children: looked at on
  Linux as pictures made by the core, in lines, and some in the app. Onionskin, the floor's line from every side and the Timer in Play
  were tried on Linux, as were the arrows for swinging, turning, floating and sliding.
- Being scared: the poses of people, a child, who sits, a cat and a dog, and of people from above, were looked at as pictures made by the
  core on Linux, in lines only; the rest only in unit tests. So were the ways people wait.
- Another drawing opened while the Save dialog is open, and a background removed during a stroke: only read and compiled, never tried
  in the app. That what's saved from a side counts as saved is unit tested, and was tried on random drawings.
- Loading Windows' libraries only from its own folder: a flag for the linker, which Rust's own linker takes and writes into an exe on
  Linux. That Ophanim's exe has it, and starts with it, is to be seen on Windows.
- Removing a background: tried on Linux with made-up pictures: a figure on white, lines on white and one with no background. No
  real photograph was tried.
- The six views and the round map: every view, its icons, resizing, folding up and opening, selecting on it, the three perspectives and the
  one from above, Depth, moving things from the front, left and isometrically, and playing from the left were tried with a mouse on
  Linux. By touch, with the remote, and the sizes of the icons on a projector: not tried.
- People, animals and trees from the sides and isometrically: looked at on Linux, from the left and right in lines and Cell, and
  isometrically in Cell and Clay. That the front and above are as they were was compared with the version before, line by line.
- The icon in place of a hidden map: that it fades, comes back and is pressed was tried with a mouse on Linux. The remote, a gamepad and
  touch were not tried with it.
- Gamepad: played from a made-up script (`OPHANIM_PAD=file`, debug builds only), on Linux: pointing, drawing, dragging, turning, undo, the
  dial, the laser, playing, joining, walking. Two at once only in unit tests.
- Seraphim: joined, listened to and drawn from its own `demo` server, on Linux and in the clear. The encrypted connection and locking the token ran under Wine, against the same server behind TLS 1.2; never on Windows.
- Seraphim in Cell and Clay: a joined monitor's picture is painted before the bodies and seen through a hole in its body (`lit.rs`, `glasses`); while Seraphim isn't there it's an ordinary monitor. Seen on Linux with the `demo` server.
- Plans: made-up PDFs were placed by scale and by a real length on Linux, and 400 damaged and 15 hostile ones ended within the helper's limits.
  No architect's PDF was tried yet.
- Video: played, paused and kept over a restart on Linux, where `ffmpeg` stands in for Media Foundation. Under Wine, Media
  Foundation opened, decoded and rewound a file, but Wine can't turn frames into RGB, so that step is untried.
- Styles: looked at on Linux with a software graphics card, whose speed says nothing but that shadows as seen from the light cost
  a third less in Cell and a fifth less in Clay than before. **Not measured:** Clay at 3782 × 1200 on a laptop's graphics. Debug's report has a line
  *Style* with how long the card takes: aim for at most 16 ms while something moves.
  Someone who sits has a near and a far leg there, and an arm that grows out of the shoulder. Each standing person and child and the one who sits is one body from every side, measured in their drawing, and in Cell and Clay from the drawn side too: looked at on Linux all the way round, level and isometrically, not on Windows. People who move were looked at in 20 poses and all builds, and everybody was taken through 34 things they do, frame by frame and in stills, but not in Play itself.
  From the front that body ends where the lines do: measured for every person and child in a unit test, and compared as pictures made by the core, from the front, aside and isometrically. Each head has a face, a chin and a back of its own, looked at from four sides, and keeps it while they walk. Long hair has a fringe and falls beside the face.
- People from the front as the 3D body, no longer the drawing (`Model::seen_still`, `Body::layers`): compared with the drawing in pictures made by the
  core. A grown person's lines are at most 2 cm off, standing or waving in Play. A child's are too, but for up to 5 cm at an armpit and under a raised arm. Who sits
  is within 2.5 cm, but the line of the near arm ends 8 cm lower at the shoulder. Looked at in the app on Linux: one adult and who sits, in Line, Cell and Clay, and
  in Play in lines, waiting, walking off and stopping. **Not looked at:** the children in the app, and anything on Windows. Someone who waits takes 0.8 ms to
  draw in place of 0.03 ms; who walks takes 2 ms.
  The raised arm, ahead to the elbow and up and a little back from there, how it waves from the elbow, the shoulder that goes along with it, no notch at the armpit on its way up, how it goes up before them, and the hip without a notch: looked at on Linux in films made by the core of
  all four people and four children, from four sides, not in the app. All other things and animals were compared with those before: the same from every view.
- Clay as a white model, and Topology: looked at on Linux from the front and isometrically, with furniture, a plant and people, white and in colors, and as they walk,
  sway, turn, burn down, come back and are swept away by a tsunami; jumping, cars and animals but for a cat weren't looked at closely. Topology in
  lines, Cell and Clay, and in Play. Topology with a 3D model from a file wasn't looked at, and in an exported file only in a unit test.
- People's pose as bones: every pose that the tests go through, some 6,000, was compared with the rig before it, corner by corner: the
  same to 2 mm, but for an elbow's bend that differs by up to 7 mm in someone who runs. Bending the back at the ribs, turning at the hips and bending a hand: only in
  unit tests, as no movement does them yet.
- People's bodies from GLB files, bent by their bones (`core/people.rs`), in drawings, in Play and in Cell and Clay, where they're no longer
  swollen from flat pieces: looked at on Linux in films and pictures made by the core of all eight, waving, turning, walking, and the drawn
  person jumping, crouching and sitting too. Lines are within 6 cm of the drawing's, but 9 between the thighs,
  which part lower. The shoulders, the raised arm and how it goes up and waves were compared with the body before it, line by line: the arm is the same once
  it's up, and shoulders have no fold in Cell and Clay, up or down. On its way down there's no crease between the chest and the arm: seen lit in pictures made by the core of all eight, not in the app. An elbow bends in one place, and the forearm stays straight. How long that takes to draw wasn't measured again. **Still off:** the line of a hanging hand can break where it's close before the hip, and a wide-hipped person's front foot
  is up to 1 cm above the floor. In the app on Linux the drawn
  person was looked at in Line, Cell and Clay, and in Play in lines, waiting, turning and waving. **Not looked at:** the others in the app, Play in Cell and
  Clay there, and anything on Windows.
- GLB: the fan from its file was compared with the one that was in code, in lines from four sides at three angles: the same to a twentieth of a
  millimetre. In the app on Linux it was looked at in Line, Cell and Clay, and turning in Play. Two boxes exported by trimesh came in at their size. Bodies with bones weren't tried.
- Furniture and all else with a set shape, from files: compared line by line with what was in code, at six turns from the front, above and
  isometrically, lifts and portrait included: the same to 1.5 mm, but for lines that code had left out by mistake. As quick to draw. All of
  them went through Blender 5.3 (import, export) and came back the same. In the app on Linux 15 were compared with the version before in Clay,
  and some were looked at in Line. **Not looked at:** Topology with them in the app, and anything on Windows.
- The bicycle is solid and the Stand has braces from its column to its legs: looked at on Linux in Line, Cell and Clay. In Play there, in Line and Clay, someone got on
  the bicycle and into the car and went off; ringing and the wheelie in both, the car's turn on the spot only in Line. Other things from files weren't tried in Play.
- A ridden bicycle (`core/play/riding.rs`): its wheels turn as far as it goes, checked to 4 cm over half a second both ways in a test; the pedals go with the chain, with the
  rider's feet on them; it's steered as it turns round and, to one side and then the other, on its rear wheel, with a hand on each end of the bar. Looked at on Linux in Line and
  Clay, from its side and at an angle. A frame of it takes about 1 ms to work out there. It swings round past who looks with its rider, in about a third of
  a second, and isn't mirrored for that any more. The rider's far arm and leg are behind it: by their
  parts in Line, by how near each spot is in Cell and Clay. Both looked at in Line, Cell and Clay slowed down ten times. In Line, while it looks right at who looks, the rider is before all of it. Someone shorter than about 1.5 m doesn't reach the lower pedal. **Not looked at:** the map's other sides, perspective, and anything on Windows.
- The car is a new model with two doors, whose wheels turn by how far it's driven (`Mover::rolled` in `core/play.rs`, `Model::rolled`): seen on Linux in the app standing, and driven both ways in Line and Clay. **Not looked
  at:** Cell, its turn on the spot with the wheels, driving seen from another side, and anything on Windows. While it's driven its lines are worked out at every frame.
- A drawing saved in Clay or Cell showed only faint lines when it was opened, until something in it moved: egui drops what's to be drawn when the window isn't ready
  for a picture, and the bodies were taken for drawn. They're now sent to the card at once (`graphics.rs`). Seen fixed on Linux, with software drawing; **not looked at on Windows.**
- 3D models: a chair, a car and a head from Blender 5.3 (OBJ both ways up, FBX), and the chair and car as OBJ from trimesh came in at the same size. FBX was
  compared with the OBJ beside it in the files that test the `ufbx` library: the about 100 that nothing bends have the same shape, from Maya, 3ds Max 6 to 2023,
  MotionBuilder, Revit, ZBrush and Blender. What bones or blend shapes bend stands as it was modelled; curved NURBS surfaces and
  big-endian files aren't read. 9,000 damaged files, GLB among them, were read without a crash. What's on bones is placed by them, at rest; tried only with
  a small file made by a test, not with a character from a program.
- The `.toml` beside a stencil: 20,000 damaged ones, and some as deep, long or full as 64 KB allows, were read without a crash. One that
  isn't understood, is too large or isn't a file counts as none, and the log says only which line, not what's in it.
- The eye at the Wii Remote: in the app on Linux, with made-up recordings of a remote in the middle, to the left and right, near and low. Not yet with a real one.
- The furniture from a SketchUp file (movable wall and board, sofa, Inox chair, coffee table): measured in the file, looked at in lines and
  Clay on Linux, and a wall's *Open sides* clicked through in the menu's earlier list, not yet in the ring. Sitting on the sofa's two seats and cats on its back only in unit tests.
- Stand (`Kind::Stand`): rendered from front, 3/4, side, and top views, lowered/mid/raised (70–118 cm plate center), and next to a person and chair on Linux (lines only); not yet viewed inside the app window.
- People who move, made of the drawing from the front: everyone was looked at on Linux as pictures and films made by the core, in lines only,
  while standing, walking, running, jumping, crouching and sitting, and all the way round. That they stay as tall and that the outline is whole is
  unit tested. In the app, on Linux with software drawing at a few frames a second, in Cell and Clay: the adults and two of the children
  were looked at standing, and one adult in Play walking off from the raised hand, turning, walking and greeting someone. Not looked at there:
  running, jumping, crouching and sitting, and the other two children. Cats and dogs are as before.
- Cats drawn from `cat.glb` (`core/cat.rs`): unit tested, and looked at in pictures of 15 poses made by the core, and on
  Linux standing in a drawing, in Line; in Cell and Clay before the last change to the pieces that hide what's behind it.
  Not seen moving in the app, not tried on Windows, and the file was not opened in Blender. A new drawing of a cat
  takes about 5 ms in a release build; the last 16 are kept.
  Their palms go along the way they look, with a thumb, and each has a head of their own (`Build::skull`).
  The hanging hands and the line between the legs: unit tested, and looked
  at on Linux in Play, in Cell and in Clay, with one adult each walking off, turning and greeting. Running and crouching only in pictures made by the core. The long hair with its flicked ends, and round
  knees and bottoms: unit tested, and looked at in pictures made by the core. So
  are the shoulders from the side and the chest's line before the far arm. The four people and four children there are now (`Build`): the narrower
  heads and palms of children, tails from the side, the heavy man's back, and an arm's line before the face were looked at in pictures made by
  the core. How they look has no tests of its own, only that their outlines are whole and never jump. Drawings with the two people who are gone
  (`Model::without_gone`) open with the usual person, looked at in Clay. The heavy man and three children were looked at in Play in Cell, on Linux.
- Distances to neighbors: shown while dragging and while selected, and typed, with a mouse and keys on Linux, from the front with flat
  shapes. From above, from the sides, in perspective and with a ceiling only in unit tests or not at all; not with the remote.
- Dimensions in exports, and inverted ones: unit tested, and SVGs made by the core were looked at in a browser. The row in the Export
  box and the two switches in the dial were clicked on Linux. No file was exported from the app itself, nor a PNG, nor Cell or Clay inverted. The words for versions, copies, groups and locks: only in unit tests, not spoken.
- Windows: lints pass for the Windows target.
- The pivots' dots, clicking what's locked, the annotations panel, the Dictionary's list, the
  selection and the players on the map, the Controls panel with keys lighting up, and two players on one keyboard from Ctrl+2 were tried
  with a scripted mouse and keys on Linux. Throwing the dial, dragging the map, reading notes from a CSV and starting with View are only in unit
  tests or not checked, and so are both Alt keys, which Windows may take for itself.
- **Not tried anywhere:** speech recognition, hearing the sounds, pairing, Bluetooth and HID with a real remote, real gamepads, file dialogs, dropping files, resizing by the
  edges, several displays, crash records, a real update.

## To check with hardware (M0b)

1. Pair in Ophanim (Wii Remote panel); turn the remote off and on: does it connect again by itself?
2. Plug a Nunchuk in and out while connected: does its line in the panel follow?
3. Stand 19 m back: are both ends of the bar seen? How much does it shake (the panel says)?
4. Calibrate, then hold a tape against the L-shaped square: is 1 m within 5 mm (or, where the window is too small for that, 50 cm within 2.5 mm)? Does a sheet of A4 fit the one that's shown?
5. Say `three red balls` in the Dictionary: is it written? Is English speech on the PC?
6. If something's off, *Record* writes to `%LOCALAPPDATA%\Ophanim\recordings`; that file replays on any PC.
7. Two Xbox gamepads while playing: does each move its own player, also after one is switched off and on?
8. An Xbox gamepad while drawing: is the pointer's speed right, and exact enough with LT?
9. A Logitech Spotlight, which acts as a mouse: does holding its pointer button move the pointer, can a line be drawn, and what do Next
   and Back do?

## Left out

Speaking Greek, texts in other languages, sound in videos, a second Wii Remote, and what the plan has under *After the MVP*.

## Next action

The [plan for the next session](proposals/next-session.md) comes first: batch 1 is built, and it says what's next. Then:

1. M0b's checks above, on a Windows 11 PC, and how smoothly Clay runs there.
2. Try [the dial, shapes, and notes](proposals/dial.md) there too, with a finger, the remote and a gamepad: all of it is built.
3. Go on with [six cameras](proposals/cameras.md): steps 1 to 5 are built. Next is Cell and Clay from all sides (step 6).
