# Changelog

What each release brings for the person using Ophanim: what's new, and the fixes that matter (crashes, lost work, things that didn't work at all). Every other fix is in the project's history on GitHub.

## v0.4.9 · unreleased

### New
- The cat is a new model, with a deeper chest, a rounder rump and a pointed head. It looks where it goes, and at you as it is drawn and as it comes towards you
- 3D models in GLB files (glTF 2.0), as Blender and most other programs export them, can be dropped on the canvas or kept in the Stencil folder, beside OBJ and FBX
- People are the same 3D body from the front as from every other side, in drawings and in Play, so they no longer change their shape as they turn to you. A raised arm is bent, with the elbow ahead, goes up before them and slower, and waves from the elbow
- The car is a new model, with two doors, a sloping back, four round headlights, a grille, a spoiler and black wheel arches. Its wheels turn as fast as it's driven
- Until Exit calibration, dragging with the middle button, X on a gamepad or A and B on the Wii Remote moves the view
- On a bicycle in Play, the wheels turn as far as it goes, the pedals go round with the feet on them, and the handlebar is steered to one side and the other on its rear wheel. It swings round with its rider to go the other way, and their far leg is behind it

### Fixed
- A drawing saved in Cell or Clay no longer opens with only faint lines until something in it moves
- The bicycle has a body, with tubes, tires and spokes, rather than only lines, and the Stand has braces between its column and its legs
- There are four people instead of six, for each to be drawn better: the tall, thin one and the short one are gone. In drawings that have them, the usual person stands there, as high
- Lines that were missing from some sides are there: along a leg of the Stand, the lower edge of the Lounge chair, the car's bonnet, and in the outline of the ball
- People look better from the side and as they move: shoulders and ponytails show, long hair flicks out, knees and bottoms are round in a crouch, and an arm has its lines before the face, the hair and the chest. In Cell and Clay, arms and legs go over into the body with no ledge

## v0.4.8 · 2026-12-30

### New
- Monitors, a panel at the right from the icon under the logo or the dial's fan of Stencil, lists every monitor in the scene. Each has its own nickname, proportions and connection to Seraphim
- Each monitor has a number there (i, ii, iii). Identify shows it on the monitor, with the nickname beside it if it has one, facing you from any side, until it's pressed again
- Disconnect all there disconnects every monitor, and becomes Reconnect all once any is disconnected
- A monitor in portrait, or a screen turned on its side, is a portrait one in Seraphim too, and its picture stays upright. Needs Seraphim 0.6.7
- A monitor's nickname is what Seraphim lists it as. A nickname given in Seraphim shows here at once, and then can't be changed here. Needs Seraphim 0.6.7
- A disconnected monitor keeps its place in Seraphim, and connects again without the PIN. It asks for the PIN only if Seraphim no longer knows it, and for the address too if nothing answers there
- The Monitor stands on a new trolley with two columns (Vogel's RISE 5205), and has an 85″ or a 75″ screen: Metamorphose in the Context Ring changes it, and turns it and the Wall monitor to portrait and back, in place of a button of its own. Metamorphose has a place of its own now, at the top of the ring

### Fixed
- The scale no longer changes between a window, maximized and full screen on a calibrated display: a larger window only shows more
- A copy of a joined monitor is a monitor of its own, no longer the same one in Seraphim
- Opening a drawing asks first about what was drawn while the file box was up, instead of dropping it
- Closing while a save fails no longer loses the drawing, and a drawing that can't be compared with its file is never saved over it
- Notes from another drawing's table no longer write over notes here
- An update cut short, by a power cut say, is finished or undone at the next start
- People and children keep their shape and height when they walk, run, sit or turn: whoever moves is the person as drawn from the front, and their outline has no gaps from any side. Each has a head of their own, and the short one has cropped hair. Palms and thumbs show from the side, a raised arm comes down with the elbow first as they walk off, and hips have no corners

## v0.4.7 · 2026-12-29

### New
- Distances to the nearest thing on each side, the floor and the ceiling show beside what's selected or being moved. Click one to type another, and the thing moves
- Exports can be inverted, to print: dark lines on white, with each color in its own hue. Colors in the Export box has it, and so does the fan of File in the dial, with a switch for a transparent background. Pictures stay as they came, and so do bodies in Cell and Clay
- Exports show the size of each thing beside it while Dimensions is on, in SVG and PNG
- The Dictionary knows next version, previous version, duplicate, group, ungroup, lock and unlock, typed in English and Greek or spoken in English
- A wall monitor, a 46″ video wall screen (Samsung UD46C) with no stand, which can show Seraphim. Both monitors turn between landscape and portrait from the Context Ring
- Settings is one window with sections: About, Application, Canvas, Appearance, Play and Debug. Changes count at once, and Reset defaults puts them back
- Updates are checked from About, where you can also take pre-releases. After a crash, Settings has a dot and opens at Debug
- In full screen and in Play, the CPU, RAM and FPS can be shown from Settings
- A rocket takes off only once someone uses it. Right-click in Play keeps something in the middle of the map
- Placed objects fall unless they are fixed to a wall, the spring and dash-dot line are gone, and plain text faces you in every view and has no size
- Freeze also stops fire and other effects, and fire in Play is faster

### Fixed
- What is behind something is picked where it shows, and selection frames fit what is drawn
- People walk past loose things, and dragging in side and top views of Play moves objects
- Pivoted animals are no longer stretched, and paintings stay on their easel in perspective
- Monitors joined to Seraphim show its picture in Cell and Clay too, and a joined screen that's given nothing to show says so

## v0.4.4 · 2026-12-29

### New
- People and children each have a head of their own, with a face, a chin and a back, and keep it while they walk. Long hair has a fringe and frames the face, and a child's tails are ponytails
- In Clay, people end where their lines do: armpits, raised shoulders, hips, ankles and toes have no bumps, steps or notches left, and the arms of whoever sits go over into the chest
- The heavy man stands at ease, with straighter legs, a bent arm and a narrower hand

## v0.4.3 · 2026-12-29

### New
- The two colors in the middle of the dial are as large as its buttons, and the line and colors around them are closer in. The handles that size the dial and the map stay white
- An object's menu is now called the Context Ring. In its Motion, Slides comes after Swings

### Fixed
- The map's edge goes through the middle of its handle
- After a crash the Debug button has a dot, as Calibrate does, and keeps its color
- Opening or beginning another drawing while the Save dialog is still open no longer gives it the first one's file, which the next save then wrote over. Save in the question about unsaved changes waits until that dialog is closed
- A drawing just saved while looking from a side no longer counts as unsaved if something in it turns about a point, and neither does one whose plan was undone
- A stroke is no longer lost when Remove background finishes while it's being drawn
- L-shape always fits in the window, where before it could lie mostly below it, as on a laptop at real size. Drag the dot at the end of either arm for a larger or smaller one
- A newer version that was found stays on offer when a later check gets no answer
- Ophanim loads the Windows libraries it needs only from Windows' own folder, never one with the same name beside it, as in Downloads
- Debug's report no longer has the name of the user's folder, where that's another than the user's name

## v0.4.2 · 2026-12-29

### New
- Versions has Onionskin: the previous version, darker, under this one. Space then switches it, and Page Up and Page Down go through the versions
- Play works from any side and in the receding perspective. The timer in the logo's place pauses and goes on with a click, and two end it. The pointer is a hand over what can be used, and words such as BLAH are smaller and rise evenly
- What's fixed stays in the air in Play, while people and animals drawn there still come down
- Forces shows in red what makes things swing, turn and float. Gravity's Space Station is now Zero G
- Stencil has alike things side by side, by size. Fans, chairs, cars and the like keep their proportions when scaled
- Metamorphose also gives other people and children, and a plant keeps its pot where it stands. People and children are one body from every side: nothing changes as they turn, and whoever sits has their hands on their knees. Those who move have a neck, sloping shoulders, calves and smaller feet, and children look like children
- Jittery lines are finer and cross at the corners. The receding perspective shows where the floor ends from every side
- The menu's ring opens and closes as the dial does, and the way to what fans out is easier
- Clay looks like an architect's model, rough as plaster put on by hand. What's white is white clay, and what has a color is clay of that color, with soft light, and fine lines that are a darker shade of just what they're on. It moves in 24 poses a second. In Cell too, what burns chars, glows and crumbles, and whoever comes or goes does so in bits, rather than turning into lines
- Topology and Hidden lines, two switches in the dial's Canvas, both off at first. Topology shows the edges and corners things are made of, and Hidden lines the edges at their back, dashed. They work in Line, Cell and Clay, and in exports
- Calibration: the corners start at those of the screen, and the picture's width and height can be typed, linked to the screen's shape or set apart

### Fixed
- Settings fit on the screen, and scroll
- A drawing with something in it far too large could be saved and not opened again: such a size is now refused
- Turning things seen from the back or the sides no longer tips them over, and undo takes back one nudged thing at a time
- An OBJ file with a remark that ends in a backslash opens whole

## v0.4.1 · 2026-12-28

### New
- One dial of twelve icons in place of three pages: point at an icon for its name, and at what fans out of it. A fan stays open while the pointer heads for it. Select, Shape, Text and Pen show the tool used last and take it again. New are Select rectangle, Select by color, Color picker (the next click takes a color from the drawing), Import (pictures, plans and 3D models) and the shapes Circle, Hexagon and Triangle; hold Shift for equal sides. The middle has two colors that swap, 13 more, the line (click it for dashes, drag it for width) and the last tool. Drag the corner on the ring to size the dial. Canvas has the Minimap's switch and Play the sound's. The Command Palette is now Dictionary, Objects is Stencil, Style is Render, and Hand-drawn is Lines, now one choice for the whole canvas, whose jittery ones are rougher. Thrown, the dial glides on and slows down. In the Dictionary every word is listed by kind with its key (Ctrl+Shift+P, or All words in its fan), and it works while playing
- Annotations: Annotate, in the fan of Text, sticks yellow notes of 76 mm on the drawing or on an object, which they then go along with. A list at the left, opened by the first button under the logo, has them all to edit, and exports them as a spreadsheet or reads them back from one
- Mouse and keys: right click selects, and again opens the menu; middle click opens the menu or the dial. The view stays put: an arrow at a side goes to what's off it, Ctrl and the wheel zoom, and Ctrl with the middle button moves it. Arrow keys and the D-pad move what's selected, [ and ] change the width, and the pen shows it. The eraser cuts shapes as it does lines, and Shift+E takes all that's connected. A double click where there's nothing fills the screen, and Escape leaves it. In Controls, what's pressed lights up, on the keyboard, the Wii Remote and a gamepad
- One room, seen from the front, left, back, right, above or isometrically. Things can be selected, moved and turned from everywhere: from the left and right to and from the wall, and turning a chair from above turns it on the wall too. The front never moves by itself, and every other view keeps its place, with arrows at its sides. What's in front hides what's behind it, on the wall, on the floor and in exported SVGs. Hidden parts of people, and of what's selected, show as dashed lines Drawing by hand works in the front and above. People, animals and trees have a side and a back too, and who sits has their chair under them from everywhere
- Turn furniture, cars, people and plants about their upright axis: press left or right on the D-pad while dragging them, or the arrow keys, or turn the wheel, the hand or the right stick Snap to the grid, to objects, or to both. Furniture and movable walls snap edge to edge, also when turned, and can still overlap when moved a little further
- Three styles (Shift+R): Line as before, Cell in flat tones with hard shadows, and Clay in soft light. The last two move in 12 poses a second, and an exported PNG shows them
- Perspective (Shift+P): none, flat with each thing at real size at its front, or receding with the whole room getting smaller towards the wall. From above, it shows a bit of how high things are. The eye is that of someone standing or the Wii Remote's (in Settings). Without perspective, what's farther is darker: Depth, in the dial's Canvas, switches that off
- 3D text, in the fan of Text: letters with depth that turn, cast shadows and fall as furniture does. 3D models: drop an OBJ or FBX file and it stands in the room at real size. New objects: Monitor (an 85″ screen on a motorized trolley that can show Seraphim), Easel, Steps on castors, Lounge chair, Stacking chair, Stage riser, Strelitzia and Monstera, and, all on castors, Inox chair, Coffee table, Movable board and another Sofa in place of the one before, whose two seats are taken one by one and on whose back cats jump. The movable wall, trees, cars with windows, the fan and the child are redrawn. Box, ramp and domino are no longer in the tray: draw them
- Play: if someone sits in the drawing, the second player is them. Hold the use button to push furniture; use the easel to paint, the fan to have it blow, and a plant to stroke its leaves. Every third time, a loose box is kicked, and a ball is blown up into a balloon. Forces (Shift+N, or in the dial's Canvas) shows arrows, clearer where stronger, for the air of fans, wind and water, and for gravity and friction on what falls. The mouse picks up and throws what's loose, slides furniture, lifts a cat, and with a click uses a fan, a door, the Monitor or an animal. People walk past what's loose, and push it when they run. What stands on a seesaw tips it. Gravity, in Settings, goes from a space station's to Jupiter's. What's drawn in the air drops to the floor, people and animals walk through each other, steep slopes are walked, and down twice falls through a slope or stair. Who someone is can no longer be changed. Two share a keyboard: W A S D with the left Shift to use and run, Ctrl to crouch and Alt to jump, or the arrows with those on the right. Ctrl+1 or Enter starts the first, Ctrl+2 the second. View on a gamepad starts whoever has it, and Menu opens a menu or stops playing
- People who aren't played wait, wave, talk and use what's near them. Who sits scrolls on a phone or falls asleep, and some take a picture of a cat or dog. Cats and dogs have four legs, turn round, sit down and wag their tails; cats jump onto chairs and rub against legs, and dogs lie down, bark and chase cats. In a fire, an earthquake, a storm or a flood all of them are scared: people duck, look left and right and cover their head, children stamp their feet and cry with their hands at their face, and cats and dogs crouch and shiver. People who wait no longer all do the same
- An object's menu is a ring around the pointer, with each command always at the same place: arrange, transform, draw, delete, duplicate, lock and motion. Hold the right or middle button on an object, slide to a choice and let go. At the right and in the middle is what only some objects have, and the menu stays open for what's often pressed again. New are: Draw, which changes the line style and color of what's selected; Select similar; Make 3D, for a box from a rectangle and a cylinder or a ball from a circle; arrowheads at either end of a line; Replace…, for another picture or video in the same place; Turn on and off, for a fan; Open sides, which uncovers one or both short sides of a movable wall; Animate, for people and animals; Rotate CCW, Rotate CW and Reset, for things in the room; and a middle height for the Monitor. Remove background makes a plain color around what's in a picture clear, and takes the place of Invert. Scale, Rotate and Pivot: choose one, then drag. Motion is what an object does in Play; drag the point it swings or turns about. Levitates takes the place of Flies: it hovers, and the mouse pushes it. A click selects a locked object too, to unlock it. Several things that pivot each turn where they stand, and Seraphim is a link icon in the middle of a selected screen. Lasso (J) selects what it's drawn around, and Group (Ctrl+G, or in the menu) keeps things together
- A round map at the top right looks into the same room from elsewhere, and goes along with whoever is played or what's selected. Click something on it to select it, which shows in the accent color, and drag it with the middle button to look around. Players are 1 and 2 on it. Point at its edge for the sides to look from, for above or isometric, and for perspective, Render and Lines. Drag its lower left corner to resize it, or until it folds up into an icon, and drag that to open it. While it plays, both it and the drawing can look from any side: everyone is seen there as they move, and it goes on. Shift+Q hides and shows it
- A new drawing begins with two people, a cat, a plant in the wind of a fan, and a few objects. No two plants are the same, as with trees; Metamorphose in the menu gives another
- Settings show at once behind their box, with sliders for the scale and the grid, which has large dots every 100 cm and fine ones every 20 cm, or as you set them; Cancel puts everything back. The dial and menus can be made larger or smaller there. Calibrate is a button beside the gear, with an orange dot until it's done, and has an L-shaped square of 1 by 0.5 m, of which one arm is measured. Paper (K) and L-shape (Shift+K) lay a sheet of A4 and the same square over the drawing, to drag about; in feet and inches they are Letter and 36 by 18 inches. Add to objects is gone: put files in the tray's folder instead, which is now called `stencils`: move your own there from `objects`. A button leaves the card after calibrating. The file's name moves the window, and a button beside Close fills the screen. Reduce motion now stops only the dial's opening and the turning between views

### Fixed
- Closing with unsaved changes always asks whether to save them, and Ctrl+W closes too. After Don't save, the next start is a new drawing. Exports have the floor's line where the floor is in sight

## v0.2.1 · unreleased

### New
- Calibration: drag the corners of a grid until it's square on the wall, and make a bar 1 m long by a tape. From then on sizes are real on that display. A check card (K) shows a ruler, a square and an A4 sheet to measure
- Wii Remote: pair it inside Ophanim, align the pointer once, and draw from anywhere in the room. A draws, B erases, both together drag, Home opens the dial. While you write, B erases a letter, and the arrows and A use the keys on the screen. With a Nunchuk, its stick moves a laser pointer while the remote doesn't see the sensor bar. An Xbox gamepad works too: its left stick points, X drags and Y opens the dial
- Play (F5, or 1 on the remote): loose things fall and roll, doors swing, wheels turn, and a person walks, jumps, sits, lies down, drives, cycles, climbs trees, carries and throws with the remote, a gamepad or the keys. A second player can join, each with a gamepad if there are two. Two who face each other talk, and jumping honks in the car and rings on the bicycle. Cats and dogs walk about, meet, and can be stroked and picked up. Stopping puts everything back, or keep it as it is
- Command Palette (Ctrl+Shift+P, or Home twice on the remote): write or, with the microphone, say `chair`, `3 red balls`, `rain` or `night`, and it appears or happens, with sound. Typed words can be Greek too. Keys on the screen, in English and Greek, can be clicked from afar
- Objects (O): 25 ready-made ones to place, each seen from the front or the top, in a row from small to large, and a folder for your own drawings, SVGs and pictures. The chair, table, bed and shelf are drawn after Enzo Mari's plans of 1973. A `.toml` file beside one says what else it's called and what it does
- Export to SVG in millimetres, or PNG, with the background picture, on black or see-through
- Scales from 1:1 to 1:50, or typed, a grid of any size, a floor above the bottom of the window and a ceiling below its top (all in Settings); metres, centimetres, millimetres, feet and inches; areas; a view from above that turns
- Text, and measuring lines that keep their size beside them
- The pen draws by hand (Manual), makes shapes of what nearly is one (a slanting line becomes a stair to walk on), or sprays paint that stays on the object under it (X, or the dial). Lines can look drawn by hand, wobbly or jittery, and move while the drawing plays
- Plans: drop an architect's PDF, pick a page and its scale, and draw over it at real size. Pictures: scale one by a length you know, put it behind everything, lock it or show it faintly to draw over. Animated GIF, WebP and PNG move, and MP4 videos play
- Rectangles become screens with their diagonal in inches, and step through the usual proportions
- Screens join Seraphim as devices and show what it shows: timers, messages, pictures, masks and patterns
- A laser pointer whose trail fades (hold Z, or 2 on the remote), full screen (Ctrl+Enter), and across all displays (Shift+F11)
- All boxes look alike, close with the × at their top right and can be dragged, and an object's menu is short: arranging and pictures have their own
- Colors, line, unit and the puck's place are kept. Settings, Controls (F1) and Debug each have a button at the top left. Controls lists the keys and shows what each button of the remote, the Nunchuk and the gamepad does. How much processor and memory Ophanim takes shows at the top

## v0.1.1 · unreleased

### New
- Drop pictures on the canvas: SVG, PNG, JPEG, GIF, WebP and BMP. Transparent parts stay transparent, and black lines on a transparent background are shown white
- What's on the canvas is still there after a restart, saved or not. Closing no longer asks to save
- Turn an object: hold it with the middle button and turn the wheel, in steps of 15°. Its menu flips it horizontally or vertically
- Shift with the up and down arrows (or W and S) scales the selected object, or the one under the pointer
- The left and right arrows (or A and D) now swap the last two tools; with Shift they change the version
- The canvas fills the whole window, with no title bar. The logo and version are at the top left, the drawing's name in the middle, and the window's buttons at the top right. Resize from any edge or corner. In full screen only the drawing and the puck show
- Updates: a button appears when there's a newer version, which is checked and installed when you click it
- Debug (the bug icon, or F12) shows the version, displays, mice, keyboards and gamepads, and what happened if Ophanim crashed, to copy into a bug report

## v0.1.0 · 2026-12-25

### New
- Draw with the mouse on a black canvas: a pen, rectangles, a person, and a person at a desk. The left button draws, the right one erases, and the middle one drags
- Shapes: a pen stroke that's nearly a line, circle, ellipse, square, rectangle or triangle becomes one. Undo once to get the stroke back
- The puck, a round button you can put anywhere, opens into a dial with the tools, colors, undo and redo. Hold the middle button still to open it at the pointer
- Hold the middle button still on an object to bring it to the front, send it to the back, duplicate or delete it
- Sizes stand beside what you draw, in millimetres, and you can type over them
- Lines are solid, dashed, dotted or dot dash, in any width and color
- Versions A, B, C of a drawing, to compare them on the wall
- A dot grid, snapping, numbered squares, and full screen
- Drawings are saved to a file and opened again
