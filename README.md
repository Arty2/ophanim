# ◎ OPHANIM

**Ophanim** is a drawing app for Windows 11 that works at real size. A projector shows the
drawing on a wall or a floor, and after calibrating it with a tape measure, a line of 2,400 mm
is 2,400 mm long in the room.

It is used to try out and compare the sizes of things before they are made or bought, such as
furniture, doors, signs, artworks and whole rooms. Drawings are made with the mouse, or from a
distance with a Wii Remote, in white or colored lines on a black background, because a projector
shows black as nothing.

[Download](https://github.com/Arty2/ophanim/releases) ·
[What's new](CHANGELOG.md) ·
[Plan](PLAN.md)

> [!IMPORTANT]
> Ophanim is in early development. It has not been tested on Windows yet, and neither calibration
> nor the Wii Remote has been tried with a real projector and a real remote.

<p align="center"><a href="./docs/screenshots/window.png"><img src="./docs/screenshots/window.png" width="820" alt="The whole window with the first drawing, in white lines on black: a fan, a plant with a ball before its pot, a person sitting on a chair, a cat, and a person with a raised hand before an easel. The map and the dial's button are at the top right"></a></p>

| Line | Cell | Clay |
| --- | --- | --- |
| <a href="./docs/screenshots/style-line.webp"><img src="./docs/screenshots/style-line.webp" width="270" alt="A cat, a person and an easel, in white lines"></a> | <a href="./docs/screenshots/style-cell.webp"><img src="./docs/screenshots/style-cell.webp" width="270" alt="The same with bodies in a few flat tones, with dark lines and hard shadows"></a> | <a href="./docs/screenshots/style-clay.webp"><img src="./docs/screenshots/style-clay.webp" width="270" alt="The same as if made of clay, in soft light"></a> |

| The dial | A stroke as drawn, and as a shape |
| --- | --- |
| <a href="./docs/screenshots/dial.png"><img src="./docs/screenshots/dial.png" width="300" alt="The dial: the two colors, the line and all colors in the middle, twelve icons around them, and four more fanned out of the pen"></a> | <a href="./docs/screenshots/shapes.png"><img src="./docs/screenshots/shapes.png" width="480" alt="Above, a circle, a square and a triangle drawn unevenly by hand; below, the same three made regular, with their sizes"></a> |

## Get started

Download the zip, unpack it into an empty folder, and run `ophanim.exe`. There is no
installer. If no release is listed yet, [CONTRIBUTING.md](CONTRIBUTING.md) says how to get a
test build. Ophanim needs Windows 11 24H2 or later.

The bottom of the window is the floor, unless it is raised in Settings. Press <kbd>F11</kbd> or <kbd>Ctrl</kbd>+<kbd>Enter</kbd> for full screen. The window has no
title bar: drag it by the logo at the top left, and resize it from any edge or corner.

In full screen only the drawing and the puck are shown. The same key leaves it.

Until the projection is calibrated, one pixel counts as 3 mm, and the calibrate button at the top left has an
orange dot.

A new drawing begins with two people and a few objects at real size, to see how large things are. Delete
them with <kbd>Ctrl</kbd>+<kbd>A</kbd> and <kbd>Del</kbd>.

What is on the canvas is still there the next time Ophanim starts, saved to a file or not.

## Calibrate the size

Press <kbd>Ctrl</kbd>+<kbd>K</kbd>, or click the calibrate button beside the gear at the top left. The window fills the display and shows a grid and an L-shaped square.

1. Drag the grid's corners until it is square on the wall. The arrow keys move the chosen corner by
   one pixel. This also corrects a projector that stands at an angle.
2. Hold a tape against the short arm of the L-shaped square, and press <kbd>−</kbd> or <kbd>+</kbd> until it is as long as it
   says: 500 mm where that fits. <kbd>↑</kbd> and <kbd>↓</kbd> do the same, faster with <kbd>Shift</kbd>, and
   the arm's end can be dragged. The size of a pixel is shown as it changes. If the long arm is
   not right then, click its end and correct it in the same way.
3. After saving, a sheet of A4 and the same square lie over the drawing at real size. Hold a tape and a sheet of paper
   against them. Both can be dragged, and are not part of the drawing. <kbd>K</kbd>, or **Card** on the dial, shows and hides them.

Each display keeps its own calibration. Calibrate again when the projector is moved.

## Use a Wii Remote

It needs a sensor bar, or two other infrared lights such as candles, above or below the projection.

1. Choose **Connect** beside **Wii Remote** in Settings, then **Pair**, and press the red
   button behind the remote's battery cover. This is needed once. Later, any button on the remote
   connects it. A Mayflash DolphinBar set to mode 4 should work without pairing.
2. Choose **Align**, point at the four targets in turn, and press <kbd>A</kbd> at each.
   A fifth target shows how far off the pointer is. Align it again when you stand somewhere else.

The panel shows live what the remote sees, which buttons are held, and the battery.

| Remote | |
| --- | --- |
| <kbd>A</kbd>, <kbd>B</kbd> | Draw, erase |
| <kbd>A</kbd> and <kbd>B</kbd> together | Drag. Turning the hand turns the object. Held still, opens the object's menu or the dial |
| <kbd>−</kbd>, <kbd>+</kbd> | Undo, redo. While playing, who the player is |
| <kbd>←</kbd> or <kbd>→</kbd> | Swap the last two tools. While dragging a chair, a person or the like, turn it to face another way |
| <kbd>↑</kbd>, <kbd>↓</kbd> | Thicker, thinner line |
| <kbd>B</kbd> held, with an arrow | Previous or next version, larger or smaller |
| <kbd>1</kbd> | Play |
| <kbd>2</kbd> held | Laser pointer. While playing, the second player |
| <kbd>Home</kbd> | The dial. Twice, the Dictionary |

While text is being written, <kbd>B</kbd> erases the letter before the cursor. In the Dictionary, which has keys on the screen, the
arrows move from key to key and <kbd>A</kbd> presses the one they are on. Pointing somewhere else makes <kbd>A</kbd> click there again.

When the remote does not see the sensor bar, the stick of a Nunchuk moves the pointer, which then
shows as a red laser dot. The mouse keeps working: the pointer follows whichever moved last.

## Use a gamepad

An Xbox gamepad moves the pointer too. It needs no sensor bar and no aligning, but freehand lines are
rougher than with the mouse. It is only read while Ophanim is the window in front, or plays.

| Gamepad | |
| --- | --- |
| Left stick | Moves the pointer. With <kbd>LT</kbd> held, slowly |
| <kbd>A</kbd>, <kbd>B</kbd> | Draw, erase |
| <kbd>X</kbd> held | Drag. The right stick turns the object. Held still, opens the object's menu or the dial |
| <kbd>Y</kbd> | The dial. Twice, the Dictionary |
| <kbd>LB</kbd>, <kbd>RB</kbd> | Undo, redo |
| <kbd>←</kbd> or <kbd>→</kbd> | Swap the last two tools. While dragging a chair, a person or the like, turn it to face another way |
| <kbd>↑</kbd>, <kbd>↓</kbd> | Thicker, thinner line |
| <kbd>RT</kbd> held | Laser pointer |
| <kbd>Menu</kbd> | Play |

While the drawing plays, the gamepads move the players instead.

## What it does

### Draw

The left mouse button draws, the right one erases, and the middle one drags. Pressing left and
right together also drags. The tools are a pen, a rectangle, a circle, a hexagon, a triangle, text, a measuring line, an eraser, a
pointer and a lasso for selecting, and two figures for scale: a standing person, 1.83 m tall, and one
sitting on a chair. Rectangles, circles, hexagons and triangles are dragged from one corner to the other; with
<kbd>Shift</kbd> held, all sides are equal.

The pen has three modes. They fan out of the pen on the dial. <kbd>X</kbd> takes the pen and then goes through them:

- **Freehand** keeps the stroke as it was drawn.
- **Auto shapes** turns a stroke that is nearly a regular shape into that shape. Ophanim
  recognizes lines, circles, ellipses, squares, rectangles, triangles and other four-sided shapes.
  In a drawing seen from the front, a slanting line becomes a stair with steps of a usual size, which
  players can walk up and down.
  Undo once to get the stroke back as it was drawn.
- **Spray** sprays dots of the pen's color on the frontmost object under the pointer. The paint
  shows only inside the object's outline, and moves, turns and scales with it, also while the drawing
  plays. Beside objects, and on lines, open strokes and locked objects, it does nothing. An eraser
  stroke that starts on paint rubs out only paint.

Lines can be solid, dashed, dotted or dot dash, in any width and color. They can also look drawn by
hand, wobbly or jittery.

### Use the dial

The puck is a small round button that can be dragged anywhere. Clicking it opens the dial, which
has twelve icons around the colors. Pointing at an icon shows its name, and what it is set to. Most icons fan out into
more: tools, files, versions, and what the canvas shows. With a finger, the first tap opens the fan and the second one chooses.
A tool closes the dial, and what is switched on and off leaves it open.

The middle has the color in use and the one before it, which swap with a click. The line around them shows how lines look: a
click changes its dashes, and dragging along it, or turning the wheel, changes its width. Below it are white and all other colors.

Holding the middle button still on an empty spot, or pressing <kbd>Home</kbd> anywhere, opens the
dial at the pointer.

### Write in 3D

**3D text**, in the fan of **Text** on the dial, asks what to write and puts it where you pressed, as solid letters. They are a
fifth as deep as high. They turn as furniture does, and fall in Play. **Edit text** in the menu changes what they say. One text
has at most 100 letters.

### Put down notes

**Annotate**, in the fan of **Text** on the dial, puts a yellow note where you press, 76 mm wide and high at any scale. Type its
text in the list at the right. The more you write, the smaller the text on the note.

Drag a note onto an object, and it moves, turns, is copied and is deleted with it. In Play nothing pushes it, but it can burn.

The icon at the bottom right opens and closes the list. Under each note is where it is: press that to see it in the drawing.
**Export** saves them all as a CSV file, which spreadsheets open. In full screen there is no list: type on the note itself,
and press beside it when done.

### Place pictures

Drop pictures on the window to place them. Ophanim takes SVG, PNG, JPEG, GIF, WebP and BMP. An SVG
that gives its size in millimetres, centimetres or inches is placed at that size, and other pictures
at about half the height or width of the window. Transparent parts stay transparent. Black lines on
a transparent background are shown in white, as a projector can't show black. Animated GIF, WebP and PNG pictures move.

MP4 and MOV videos can be dropped too. They repeat without sound, and a click with the Select tool pauses one or plays it
again. Up to three play at once. The drawing keeps the first clear picture of a video and the place of its file, not the video itself: if
the file is moved, the picture is shown. The file must be on the same computer.

**Picture > Remove background** in a picture's menu makes a plain color around what's in it transparent, from the edges
inwards. A photo of a busy room has no such color: nothing is removed, and Ophanim says so. Animated pictures, videos and SVGs
are left as they are too.

In the same menu, **Picture > Set real length** scales it: drag along something in it whose real length
you know, and type that length. **Use as background**, beside it, makes it the background of the projection.

### Place a plan

Drop a PDF on the window, or choose it with **Open**, to draw over an architect's plan at real size.

1. **Previous** and **Next** go to another page.
2. Pick the scale the plan was drawn at, or type one. A PDF states the size of its paper, so Ophanim shows how large the plan
   comes out. This is wrong if the PDF was made with *Fit to page*.
3. **Place** lays the page behind the drawing, faint and locked, and switches to the view from above. Dark lines on light paper are shown
   light on black.

If the scale is not known, choose **Set real length** instead, drag along something whose length you know, such as a door, and type that
length. A PDF that needs a password cannot be read. The drawing keeps only the chosen page.

### Place objects

<kbd>O</kbd> opens the Stencil, with 30 ready-made objects at usual sizes. Furniture, cars, plants, people and most other
objects are the same thing on the wall and on the floor: from the front they stand on the wall, and in the view
from above they lie as a plan. What is in front hides what is behind it. The hidden part of a person is
dashed. Every tree and plant that is placed looks different, and **Reroll** in its menu gives it another shape. Trees and plants sway in wind, rain and
earthquakes. Now and then a breeze stirs a few leaves. For objects of your own, put files in the
folder that the Stencil opens: `.ophanim` drawings, SVGs, pictures, and OBJ and FBX models. A height at the end of a name,
as in `poster 700mm.png`, sets the size.

A text file of the same name, such as `shelf.toml` beside `shelf.svg`, can say more:

```toml
words = ["rack", "bookcase"]  # other words for the Dictionary
floor = true                  # stands on the floor when it appears by a word
play = "stand"                # falls, swings, turns, slides, flies, behind or stand
```

With `behind`, people pass in front of it; with `stand`, they can also jump onto it.

### Place 3D models

Drop an OBJ or FBX file on the window, and the model stands on the floor. It can be turned, hides what is behind it, and is drawn
in each of the styles below. Its outline and its sharp edges become the lines. Colors, pictures and lights in the file are left out,
and so are curved NURBS surfaces. A figure with bones stands as it was modelled.

If the file does not state its unit, Ophanim takes the likeliest of metres, centimetres and millimetres. Click the size to type another
one. If the model lies on its side, choose **Stand up another way** in its menu until it stands. A model with more than 20,000 sides
is made coarser. The model is kept in the drawing. In Play it is a solid block.

### Choose how things are rendered

<kbd>Shift</kbd>+<kbd>R</kbd>, or **Render** in Settings, changes how the things in the room look. Each drawing keeps its own style.

- **Line** shows their lines.
- **Cell** paints them in flat tones with hard shadows, like an animated cartoon.
- **Clay** shows them as clay, with soft light.

In Cell and Clay, things move in 12 poses a second while the drawing plays. What is drawn by hand, text and pictures look the same in all
three. An SVG is always exported in lines; a PNG has the style of the window.

### See it in perspective

<kbd>Shift</kbd>+<kbd>P</kbd>, or **Perspective** in Settings, shows the room as it looks to a person who stands 5 m from the wall.
Everything keeps its place on the floor, and what is farther away is not drawn higher up. With **Wii Remote**, the eye is where the
remote is, and the room changes as the remote moves. It is off at first, and does not apply to the view from above.

### Dictionary

<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> opens it. Write what should appear, such as `chair`,
`3 red balls` or `table 1.8m`, or what should happen, such as `rain`, `snow`, `night`, `earthquake`
or `fireworks`. Commands such as `grid`, `play` and `export` work too, and `help` lists all of it.
The keys on the screen write too, for use without a keyboard. The globe key switches between English
and Greek. Words can be written in English or Greek, such as `3 κόκκινες μπάλες` or `βροχή`. Rain, thunder and other
events have sounds, which can be turned off in Settings.

The microphone at the end of the line listens for one phrase in English, such as "three red balls" or
"heavy rain", and writes it. <kbd>Enter</kbd> then does it. Windows' own speech recognition is used. It
runs on the computer, and nothing that is said is sent or stored.

### Play

<kbd>F5</kbd> plays the drawing. What each object does is set under **Motion** in its menu: it stays, falls, swings,
turns, slides or flies, and lines can be springs or ropes. The selected person walks, or else
the one nearest to the middle:

| | Walk | Run | Jump | Crouch | Use |
| --- | --- | --- | --- | --- | --- |
| Keyboard | <kbd>A</kbd> <kbd>D</kbd>, arrows | <kbd>Shift</kbd> | <kbd>Space</kbd> | <kbd>Ctrl</kbd> | <kbd>Enter</kbd> |
| Remote with a Nunchuk | Stick | Stick pushed fully, <kbd>Z</kbd> | <kbd>A</kbd> | <kbd>C</kbd> | <kbd>B</kbd> |
| Remote held sideways | Arrows | | <kbd>A</kbd> | Down | <kbd>B</kbd> |
| Xbox gamepad | Left stick, arrows | <kbd>X</kbd> | <kbd>A</kbd> | Stick down, <kbd>LT</kbd> | <kbd>B</kbd> |

People pass in front of trees, doors, walls and furniture, and can jump onto furniture. Lines, ramps
and rooms that you draw stay in the way. Beds and sofas are springy, and running into a small thing kicks
it. **Use** does what is nearest:

- Sits on a chair, a stool or a sofa, lies on a bed, drives the car or rides the bicycle, and gets up
  or out again.
- Picks up a loose thing no larger than 70 cm, such as the ball or a rectangle set to fall. Again, it throws it;
  while crouching, it puts it down. Every third time, a rectangle is kicked instead, and a ball is blown up
  until it rises like a balloon, pops and comes back.
- Climbs a tree and sits in it, and climbs down again. In the tree, <kbd>W</kbd> and <kbd>S</kbd> go up and
  down, and jumping leaps off.
- Paints at the easel, one picture after the other. Walking away leaves the picture as it is.
- Strokes the leaves of a plant.
- Turns the fan on or off. It turns from side to side, moves the leaves of plants it blows at, and pushes balloons and small loose things.
- Raises or lowers the screen of the Monitor.
- Opens or closes a door, slaps hands with another person who stands, or waves at one who sits.
- Strokes the cat or the dog. The third time picks it up, and once more puts it down.

Held beside a movable wall, the steps or other furniture, **Use** pushes and pulls it until the button is let go.

In the car, the jump button honks instead, and on the bicycle it rings. The words show above the driver, as the
words of people who talk do.

Cats and dogs walk about when they are left alone, come to a person who looks at them, and greet each other. They turn round through the front, sit down, and wag their tails. A cat now and then jumps onto a chair, a table or something else that is flat and near, stays there for a while and jumps down again. A dog lies down and rests its head on its paws. Sometimes a dog barks at a cat, the cat hisses, and the dog chases it until the cat jumps onto something or both stop. A dog may also jump up and bark in front of a standing person, and a cat may walk in and out between their legs. A player who stops right before someone who sits takes a step aside. People who
are not played wait, each in their own way, look about, use things near them, read a book while they sit, and wave at a player who comes near. Two people
who are close and face each other start to talk. To talk with a child, a grown-up kneels or leans down.

In a fire, a flood, an earthquake, a thunderstorm, a tsunami or a tornado, and in heavy rain, snow or wind, people and animals who have nothing else
to do are scared until it is over. People tremble, look left and right, duck with their arms over their head, and draw up one leg and then the other. Children stamp their feet, shiver, and cry with their hands at their face. Cats and dogs crouch and shiver. Lightning throws loose things about.

<kbd>2</kbd>, on the keyboard or the remote, or <kbd>Menu</kbd> on the gamepad brings a second
player. If someone sits in the drawing, that is the second player: they get up and wave, and their chair is free. With two gamepads, each player has one, and <kbd>Menu</kbd> is for its own player. A single one is
the second player's. Without one, they have the keyboard if the first has the remote, or
else the arrow keys and <kbd>Enter</kbd>, and the first then uses things with <kbd>E</kbd>. Pressing <kbd>1</kbd> or <kbd>2</kbd> again makes that
player wave. Held, it fills the player with air until they burst and are gone.

<kbd>−</kbd> and <kbd>+</kbd> change who the player is: six people, taller and shorter, heavier and
thinner, men and women. They change whoever <kbd>1</kbd> or <kbd>2</kbd> called last. On the gamepad,
<kbd>LB</kbd> and <kbd>RB</kbd> change its own player. The choice is remembered.

Stopping puts everything back where it was. <kbd>Shift</kbd>+<kbd>F5</kbd> stops too, but
keeps the new places, as one step that can be undone.

### Turn and scale

While dragging an object with the middle button, turn the wheel to rotate it in steps of 15°.
Furniture, cars, plants and people turn about their upright axis, so on the wall they show another side. <kbd>←</kbd> and
<kbd>→</kbd> do the same.
<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>Shift</kbd>+<kbd>↓</kbd> make the selected object larger or
smaller, or the one under the pointer when none is selected.

### Select and group

The lasso, <kbd>J</kbd> or on the dial, selects everything it is drawn around or across. **Group** in the menu, or
<kbd>Ctrl</kbd>+<kbd>G</kbd>, keeps what is selected together: from then on it is picked, moved, turned and scaled as one.
**Ungroup**, or the same keys again, takes it apart.

### Use an object's menu

Holding the middle button still on an object opens a menu for that object. This works with any tool, and on locked objects too. A click on a row with an arrow opens
more rows under it:

- **Arrange** brings the object to the front, sends it to the back, or moves it one step past the next object it overlaps.
- **Transform** flips it. **Scale**, **Rotate** and, for furniture and people, **Pivot** wait for a drag: press anywhere, and drag.
  Pivot turns about the upright axis. With <kbd>Shift</kbd> held, it turns in steps of 15°. <kbd>Esc</kbd> leaves it as it was.
- **Motion** sets what the object does while the drawing plays.

An object can also be locked, duplicated or deleted there, and the Monitor raised and lowered. A
rectangle can become a screen, with its diagonal in inches.

### Show Seraphim in a screen

A screen or a Monitor can show what [Seraphim](https://github.com/Arty2/seraphim) shows, on the same PC or on another one in the
same network. Turn on **Devices** in Seraphim, select the screen, click the link icon in its middle, and enter
the address and PIN that Seraphim shows. For another PC, Ophanim also shows the fingerprint of the
certificate it met, to compare with the one in Seraphim.

To make a screen, draw a rectangle and choose **Make a screen** in its menu. It is listed in Seraphim as a device, where another screen can be chosen for it. It
shows timers, messages, pictures, masks and patterns. Videos show as a still picture, and a live desktop as a small
picture, twice a second. It connects again by itself after a restart. A click on the icon again ends it. Up to 8
can connect.

### Work with sizes

Sizes stand beside lines and shapes, in the unit chosen with <kbd>U</kbd>. Circles, balls and other round things have their diameter, as `Ø 220`. To change one, click it with the Select
tool and type. Sizes can also be typed while drawing:

| Type | To get |
| --- | --- |
| `2400` | A line 2,400 mm long |
| `2400 @ 45` | The same, at an angle of 45° |
| `900x2100` | A rectangle, width by height |
| `2.4m`, `240cm` or `8'` | Other units |

<kbd>Shift</kbd>+<kbd>M</kbd> writes the area and the way around in closed shapes.

The drawing can be shown smaller. **Scale** in Settings is a slider from 1:1 to 1:100, with a field beside it where any
scale can be typed, such as 1:25. Sizes always read
as they are in the real world. For a projection on the floor, <kbd>Shift</kbd>+<kbd>G</kbd> switches
to a view from above and back, and <kbd>Shift</kbd>+<kbd>T</kbd> turns it by a quarter.

The map at the top right shows the whole drawing from the other side: from above, or from the front while the drawing is
seen from above. Click on the map to switch between the two; the room tips over, or changes at once with **Reduce motion**. If the drawing
plays, this stops it. **Map** in Settings makes the map smaller or larger, and 0 hides it. <kbd>Shift</kbd>+<kbd>Q</kbd> shows or hides it.
While it's hidden, an icon in its place brings it back. The icon fades after 10 seconds without the pointer moving.

A dot grid and snapping help to line things up. Furniture snaps edge to edge. Numbered squares (A1, B2) help to copy a drawing
onto the wall by hand.

### Compare versions

A drawing can have several versions, named A, B, C and so on. A new version starts as a copy of
the one shown. Switching between them shows each in the same place on the wall.

### Export

<kbd>Ctrl</kbd>+<kbd>E</kbd> exports the version shown to an SVG in millimetres, or to a PNG, on black,
on the background picture, or on a transparent background.

### Settings

The gear at the top left opens the settings: calibration and the Wii Remote; units, the scale, the grid, the floor and the ceiling; the style, the perspective and the map; and switches for sounds, less motion and the check for updates.
Changes show at once behind the box. **OK** keeps them, and **Cancel** puts everything back to how it was when the box was opened.

**Floor** is how far the floor is above the bottom of the window, and **Ceiling** how far the ceiling is below its top. Both
are 0 at first. Measure them on the wall and type them, or move the slider, which goes up to 1 m in steps of 1 cm. The floor moves with the view, as the drawing
does, and `Ctrl+0` puts it back. The ceiling stays where it is. Neither is used in the view from above.

**Grid** is how far apart the grid's dots are. The slider goes from 5 cm to 1 m in steps of 5 cm, and any other length can be typed. **Auto** follows the view. When a grid of your own size
would be too dense to see, only some of its dots are shown.

What is drawn snaps to a ceiling that is lowered. While the drawing plays, what flies or jumps stops there, except what is
higher than the room, starts above the ceiling or hangs on something.

**Action sounds**
turns the sounds of rain, thunder and other events on or off. **Reduce motion** stops leaves from stirring, earthquakes from shaking, scared people and animals from trembling, lightning from
flashing, and hand-drawn lines from moving while the drawing plays. The view from above then comes at once.

The question mark at the top left opens **Controls**. It lists the keys, and shows what each button of the Wii Remote, the
Nunchuk and a gamepad does: white while drawing, and in the accent color while the drawing plays.

Under the drawing's name is how much of the processor and memory Ophanim uses.

A box can be moved by its title, or from anywhere on it with the middle button, or with <kbd>A</kbd> and <kbd>B</kbd> held on the
remote. While text is being written, press <kbd>A</kbd> first.

### Updates and Debug

Ophanim asks GitHub once at each start whether there is a newer version, unless this is turned off in Settings, and shows a button at the
top of the window if there is. It downloads and installs an update only when that button is
clicked, and checks first that the download was built from this project. If the new version does
not start, the old one is put back.

The bug icon opens **Debug**, which lists the version, the displays, the mice, keyboards and
gamepads connected, and what happened if the last run crashed. The text can be copied into a bug
report. It contains no names of people, computers or drawings.

## Keys

| | |
| --- | --- |
| Tools | <kbd>V</kbd> select, <kbd>J</kbd> lasso, <kbd>P</kbd> pen, <kbd>L</kbd> line, <kbd>R</kbd> rectangle, <kbd>F</kbd> person, <kbd>T</kbd> sitting person, <kbd>E</kbd> eraser |
| More tools | <kbd>I</kbd> text, <kbd>Y</kbd> measure, <kbd>O</kbd> objects, <kbd>Z</kbd> held for the laser pointer |
| Real size | <kbd>Ctrl</kbd>+<kbd>K</kbd> calibrate, <kbd>K</kbd> card, <kbd>U</kbd> units |
| Lines | <kbd>W</kbd> or <kbd>↑</kbd> thicker, <kbd>S</kbd> or <kbd>↓</kbd> thinner, <kbd>B</kbd> next line style, <kbd>Shift</kbd>+<kbd>B</kbd> drawn by hand, <kbd>X</kbd> next pen mode |
| Last two tools | <kbd>←</kbd>, <kbd>→</kbd>, <kbd>A</kbd> or <kbd>D</kbd> swaps them. While dragging, they turn what can be turned |
| Versions | <kbd>C</kbd> new, <kbd>Shift</kbd>+<kbd>←</kbd> or <kbd>Shift</kbd>+<kbd>A</kbd> previous, <kbd>Shift</kbd>+<kbd>→</kbd> or <kbd>Shift</kbd>+<kbd>D</kbd> next |
| Scale | <kbd>Shift</kbd>+<kbd>↑</kbd> or <kbd>Shift</kbd>+<kbd>W</kbd> larger, <kbd>Shift</kbd>+<kbd>↓</kbd> or <kbd>Shift</kbd>+<kbd>S</kbd> smaller |
| Edit | <kbd>−</kbd> undo, <kbd>+</kbd> redo, <kbd>Ctrl</kbd>+<kbd>D</kbd> duplicate, <kbd>Ctrl</kbd>+<kbd>A</kbd> select all, <kbd>Ctrl</kbd>+<kbd>G</kbd> group or ungroup, <kbd>Del</kbd> delete |
| Flip | <kbd>Shift</kbd>+<kbd>H</kbd> horizontally, <kbd>Shift</kbd>+<kbd>V</kbd> vertically, for the selection |
| Order | <kbd>]</kbd> to front, <kbd>[</kbd> to back, <kbd>Ctrl</kbd>+<kbd>]</kbd> forward, <kbd>Ctrl</kbd>+<kbd>[</kbd> backward, for the selection |
| Lock, fade | <kbd>Shift</kbd>+<kbd>L</kbd>, <kbd>Shift</kbd>+<kbd>F</kbd>, for the selection |
| Play | <kbd>F5</kbd> play or stop, <kbd>Shift</kbd>+<kbd>F5</kbd> stop and keep |
| Dictionary | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> |
| Show or hide | <kbd>M</kbd> dimensions, <kbd>Shift</kbd>+<kbd>M</kbd> areas, <kbd>G</kbd> grid, <kbd>Q</kbd> numbered squares, <kbd>Shift</kbd>+<kbd>Q</kbd> map, <kbd>H</kbd> puck and labels |
| Look | <kbd>Shift</kbd>+<kbd>R</kbd> next way to render, <kbd>Shift</kbd>+<kbd>P</kbd> perspective |
| View | Wheel to zoom, <kbd>Space</kbd> and drag to move, <kbd>Ctrl</kbd>+<kbd>0</kbd> to reset, <kbd>Shift</kbd>+<kbd>G</kbd> from above, <kbd>Shift</kbd>+<kbd>T</kbd> turn, <kbd>F11</kbd> or <kbd>Ctrl</kbd>+<kbd>Enter</kbd> full screen, <kbd>Shift</kbd>+<kbd>F11</kbd> all displays |
| While drawing | <kbd>Shift</kbd> for steps of 15°, squares, or to keep proportions; <kbd>N</kbd> turns snapping on or off |
| Files | <kbd>Ctrl</kbd>+<kbd>N</kbd> new, <kbd>Ctrl</kbd>+<kbd>O</kbd> open, <kbd>Ctrl</kbd>+<kbd>S</kbd> save, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> save as, <kbd>Ctrl</kbd>+<kbd>E</kbd> export |
| Help | <kbd>F1</kbd> controls, <kbd>Ctrl</kbd>+<kbd>,</kbd> settings, <kbd>F12</kbd> Debug |

## Limitations

- Nothing has been tried on Windows, with a real remote or with a real projector yet. If the remote
  does not connect or points badly, **Record** in its panel saves a file that helps to
  find out why.
- The remote points only while it sees the sensor bar. There is no tracking by its gyroscope.
- In Cell and Clay, a picture cannot be in front of one thing in the room and behind another where these overlap.
- Exports show a video as a still picture. Which videos play depends on what Windows can decode; MP4 with H.264 does.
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
It comes with no warranty. Bundled icons: IBM Carbon (Apache-2.0). Bundled font: IBM Plex Mono (OFL-1.1).

*Dialectic Acheiropoieton of Heracles Papatheodorou and Claude.*
