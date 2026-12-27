# ◎ Ophanim: MVP plan

Ophanim draws at real size on a projected wall or floor. You draw with a Wii Remote or the
mouse, calibrate once with a tape measure, and then a 2.4 m line is 2.4 m on the wall. It's
for prototyping and comparing real sizes: furniture, openings, signs, artwork, rooms.

Status: M0a to M5 are built, but none is tried on Windows, with a remote or with a projector
([`docs/status.md`](docs/status.md)). What "done when" says below is still to be checked by a person.
Figures marked † are from memory or community notes and are checked in M0b.

## 1. What the MVP does

| Area | In the MVP |
|---|---|
| Draw | Freehand pen, line, rectangle; a person, standing and sitting, at real size. White on black by default; three colors and a picker, line width in mm |
| Erase | Rubs out parts of pen strokes and lines; removes other objects whole |
| Edit | Select, move, scale, rotate, flip, type an exact size, duplicate, delete, undo and redo |
| Pictures | PNG, JPEG, WebP, BMP and SVG: drop or choose, then scale by corner, by typed size, or by naming a known length in the picture |
| Text | Short notes at a real height |
| Compare | Versions A, B, C… of a drawing, switched with one button; lock and fade a drawing or picture as a background |
| Real size | Calibrate with a tape measure, and drag the corners to square up a skewed projection; remembered after a restart; a check card (1 m ruler and square) on one key; show at 1:1, 1:2, 1:5, 1:10, 1:20, 1:50 or a typed scale |
| Measure | Sizes stay beside lines and rectangles, or hidden, and can be typed over, also while drawing (length and angle); length, rectangle (width × height, area), free shape (perimeter, area); m, cm, mm, ft/in |
| Guides | Dot grid on/off, snapping on/off (grid, ends, middles, edges), each with a key; numbered squares (A1, B2) to copy by hand; laser pointer whose trail fades |
| View | Vertical (wall) or Plan (floor); full screen; hide all controls |
| Tray | Doors with their swing, windows and walls at standard sizes; reusable shapes and the user's own pictures; save a selection to the tray |
| Files | Save, open, autosave; export SVG (in mm) and PNG |
| Input | Mouse always; Wii Remote or Remote Plus held in the hand |

**Not in the MVP:** gyro tracking (MotionPlus), an infrared pen, several
remotes, joining projectors, layers, editing an imported SVG's paths, DXF/PDF,
controls on a second display.

## 2. The main risk: how the remote points

The remote has no idea where it is. Its front camera reports up to four infrared dots, in
1024 × 768 steps†, and sees about 33° × 23°†. That gives two ways to use it:

| | **In the hand** | **Fixed, with an IR pen** |
|---|---|---|
| Setup | Sensor bar by the projection; you point the remote | Remote on a tripod sees the whole projection; you touch the wall with an infrared LED pen |
| Drawing | From a distance, with buttons | At the wall, at real size; pen lit = drawing |
| Precision | Hand shake, multiplied by distance | About 4 mm steps on a 4 m wide wall, at best |
| Limit | The camera must keep seeing the bar, even when aiming at the far corner | Your body can block the pen |
| Moving about | Calibration holds only near where you stood | Calibration holds until the remote or projector moves |

**Decision (2026-12-25):** the hand-held remote comes first, used from a distance. The fixed mode
shares its path (camera point → four-corner calibration → display pixel) and follows if wanted.

### The largest projection: 11.13 × 3.50 m, 3782 × 1200 pixels

- **Distance.** To reach both sides with one sensor bar in the middle, stand about **19 m** back. From
  there the camera also sees about 3.9 m up and down, so the bar can sit just above or below the picture.
- **The bar is the doubt.** Made for living rooms†, its lights may be too dim at 19 m, and 20 cm apart they are only
  some 19 camera steps apart. Two stronger infrared lights 1 to 2 m apart are the likely answer.
- **Precision.** One camera step is about 11 mm on the wall from 19 m, and a 0.1° tremble moves
  the pointer 33 mm. Smoothing and snapping matter more than they would close by; freehand will be loose.
- **Standing closer** needs the Remote Plus's gyro to carry on where the camera loses the bar. It's the
  first thing after the MVP, and moves into it if M0b shows 19 m doesn't work.
- **Pixels** are 2.94 mm across and 2.92 mm down, so the two directions are calibrated separately.
- 3782 × 1200 looks like two joined projectors. If Windows shows them as two displays, full screen must span both (M2).

### Connecting on Windows

- Windows' own Bluetooth pairing is unreliable with these remotes†. Ophanim gets a Connect
  button that pairs from inside the app; M0 finds out if it works on Windows 11.
- Remote Plus models named `RVL-CNT-01-TR` can switch off when written to, depending on the
  call used and whether they were paired with 1 + 2 or the red Sync button. Use `WriteFile`, pair with Sync.
- A Mayflash DolphinBar, a USB sensor bar that presents remotes as USB devices and needs no pairing†,
  is found like a paired remote (mode 4).

## 3. Two calibrations

They answer different questions and are stored separately, per display and resolution.

**Pointer: where on the display am I pointing?** Four targets appear, slightly in from the
corners; aim (or touch) and press at each. Samples are averaged and give a homography. A fifth target in the middle shows
the error in mm. Redone when the remote, projector or standing place changes.

**Size: how big is a pixel?** Ophanim projects a grid with two bars, one level and one upright.
Each is made longer or shorter until a tape says it is 1 m.

- The bars give pixels per mm across and down.
- The grid's corners can be dragged until it is square on the wall. Everything is then shown
  through that same correction.
- A check step projects a 1 m line to hold a tape against.

**Scale is a multiplier on top.** Objects are always stored in real mm; the view uses
`pixels per mm × scale`. At 1:1 a 900 mm door is 900 mm on the wall; at 1:10 it's 90 mm. Measurements
always read 900 mm. The scale is chosen in Settings. "Not calibrated" shows until it is.

One pixel is about 3 mm on the largest projection, which limits how exact anything can look.

## 4. Vertical and Plan

One setting per drawing. Both look at one room ([proposal](docs/proposals/model-space.md)): what Ophanim brings and
people are the same things in either, seen from the front or from above, and what's drawn by hand is flat in both.

| | Vertical | Plan |
|---|---|---|
| Origin | The bottom of the window is the floor; heights read from it | A corner or any point |
| The other one | A click on the round map, or Shift+G: the room tips over | The same |
| Turning | None | Turn the view in 90° steps, as people stand around it |
| Tray | Everything from the front | The same from above, doors with their swing |

## 5. Stack

From Seraphim, at the same versions, so fixes carry across:

| Purpose | Choice |
|---|---|
| Language | Rust 1.97, edition 2024, the same lints and `cargo deny` rules |
| UI | `eframe`/`egui` 0.37 on `wgpu` (DirectX 12 on Windows), Carbon icons |
| Windows | `windows` 0.62: HID and Bluetooth |
| Pictures | `image`, `resvg` |
| Files | `serde`, `serde_json`, `base64`, `directories`, `rfd` |
| Physics | `rapier2d`, for playing |
| Text | Fluent, English first |
| Errors, logs, tests | `thiserror`, `anyhow`, `tracing`, `proptest` |
| winit | Seraphim's patched copy: it fixes a crash when displays change, which projectors make likely |

Copied over and trimmed: theme, controls, icon build, translations, safe file writing. Code is copied, not
shared: a common crate can wait until both apps need the same change twice. Left out: tray icon, global shortcuts,
remote server, sound, capture. The updater and crash reports came over in 0.1.1. Same licence, GPL-3.0-only.

**No HID crate.** Talking to the remote takes a few Windows calls, and Seraphim's rule keeps
all of those in one crate. `hidapi` stays the way out if M0 shows trouble.

**One difference:** the app also builds on Linux, mouse only. Windows 11 is the only supported system,
but this lets development sessions run the app and take screenshots.

### Crates

- `ophanim-core`: pure Rust, no `unsafe`. Drawing, undo, geometry, snapping, measuring, calibration, smoothing,
  Wii Remote messages, SVG export, files.
- `ophanim-win`: all Windows calls and `unsafe`. Downloads, crash records, displays and devices; from M0b, finding, pairing, reading and writing the remote.
- `ophanim-app`: the UI. Never waits on the remote; a thread sends it events.

## 6. How it works

**Drawing.** A list of objects (stroke, line, rectangle, person, picture, measurement), each with an id,
style and position, in `f64` mm. Undo keeps
whole drawings, which share their unchanged objects, so each step costs little.

**Input.** Mouse and remote both become the same pointer events (position in display pixels, buttons, source).

```
remote report → dots → point → calibration → smoothing → pointer events → tools
mouse ───────────────────────────────────────────────────┘
```

- Smoothing is a One Euro filter: steady when slow, quick when fast. Strokes are simplified when finished.
- If the dots disappear mid-stroke, the stroke ends; it never jumps.
- The remote doesn't move the Windows pointer. Ophanim draws its own and the puck and its dial are
  large enough to hit from afar.
- Raw remote messages can be recorded and replayed, so tests don't need the hardware.

**Buttons** (the owner's choice, 2026-12-25):

| | Remote | Mouse |
|---|---|---|
| Use the tool, press or drag the puck | A | Left |
| Erase | B | Right |
| Erase a letter, while text is written | B | Backspace |
| Go from key to key on the screen, and press one | Arrows, A | Left, on the key |
| Undo, redo | −, + | -, + |
| Swap the last two tools, or turn what's dragged about its upright axis | ←, → | ←, → or A, D |
| Previous, next version | B held, with ←, → | Shift with ←, → or A, D |
| Scale the selected object, or the one pointed at | B held, with ↑, ↓ | Shift with ↑, ↓ or W, S |
| Open the puck at the pointer | Home, or A and B held still where there's no object | Home, or the middle button held still there |
| Order, duplicate or delete an object | A and B held still on it | The middle button held still on it |
| Line thicker, thinner | ↑, ↓ | W, S |
| Laser pointer, while it's held | 2, or the Nunchuk's stick when the bar isn't seen | Z |
| Play, or stop | 1; while playing, 1 and 2 are the players', − and + change them | F5 |
| The Command Palette | Home twice | Ctrl with Shift and P |
| Walk, run, jump, crouch while playing | The Nunchuk's stick, Z, A and C; or the remote held sideways: arrows, A and down | A and D, Shift, Space, Ctrl |
| Turn an object, in steps of 15° | A and B together on it, turning the hand | The wheel while dragging it |
| Drag an object, or the view where there's none | A and B together | Middle, or left and right together |

An Xbox gamepad has the same (the owner's choice, 2026-12-26): its left stick points, slower with LT; A and B as on the remote; X
drags and the right stick turns; Y is Home; LB and RB undo and redo; the cross is the arrows; RT is the laser; Menu plays.

B held with an arrow doesn't erase. The hand's roll comes from the
remote's accelerometer.
A and B together only count at the start of a press, so a slip on B doesn't lose a line half drawn.

**Area.** A free shape closes when its ends meet. If its outline crosses itself, Ophanim says so rather
than show a wrong area.

**Pictures.** Originals are kept in the drawing; SVGs are redrawn sharp at their shown size. An SVG with real units comes in at
that size. Anything else comes in at half the window, and later asks for one known length.

**Export.** SVG is written in mm with pictures embedded. PNG is that same SVG drawn by `resvg`, so
the two always match; choose its resolution, and a black or clear background.

**Files.** A drawing is one JSON file with its pictures inside and a `schema_version`. Calibration belongs to
the display, so it lives in settings.

## 7. Milestones

Each ends in something to try. M0b can run beside M1 and M2, which need only a mouse.

| | Build | Done when |
|---|---|---|
| **M0a Skeleton** | Workspace, CI, lints, `AGENTS.md`, black window | Checks pass; the window opens on Windows and Linux |
| **M0b Remote test** | Small command-line tool: connect, show buttons and dots, record | Your remote connects twice in a row; steadiness and reach are measured in both modes; the sensor bar is tried from 19 m |
| **M1 Draw** | Pen, shapes, erase, select, color, undo, grid, snapping, full screen, save and open | A sketch survives closing and reopening |
| **M2 Real size** | Size calibration with corners to drag, check card, scales, measurements and areas, Vertical and Plan, settings file, full screen across displays | A 1 m line is within 5 mm of a tape on a squared-up projection |
| **M3 Remote** | Connect screen, pointer calibration, hand-held mode, smoothing, buttons, the puck | A whole sketch is drawn, erased and undone without the mouse |
| **M4 Pictures and tray** | Import, scaling by known length, rotating, flipping, lock and fade, tray with doors, windows and walls | A photo of a chair stands at its true height |
| **M5 Export and polish** | Text notes, laser pointer, SVG, PNG, autosave, first-run guide, zip release | The SVG opens at the right size in Inkscape |

If time is short, M0a, M1 and M2 already make a useful mouse-only tool.

**Tests:** geometry, calibration, snapping, areas, undo and file round trips in the core; recorded messages
for the remote; screenshots for the UI. Tape-measure and pointing checks need a person, a projector and a remote.

## 8. After the MVP

1. Gyro (MotionPlus), to keep pointing when the sensor bar is out of view.
2. Video, and lightning that kicks things while the drawing plays.
3. A clean canvas on the projector, with controls on the laptop.
4. Fixed remote with an infrared pen, then two remotes, so one still sees the pen when you block the other.
5. Patterns at real size, layers, DXF. PDF plans and an A4 sheet on the check card are built.

The larger ideas in [`docs/proposals/`](docs/proposals/README.md) are built as far as its table says.

## 9. Answered and open

Answered by the owner on 2026-12-25: drawing is from a distance, with the remote in the hand; there's a sensor bar;
the largest projection is 11.13 × 3.50 m, and one can stand as far back as needed; Windows 11 only is fine.

Open:

1. Is the remote an `RVL-CNT-01-TR` (on its label)?
2. Does Windows show the 3782 × 1200 projection as one display or two?

## Sources

- [WiiBrew: Wii Remote](https://wiibrew.org/wiki/Wii_Remote): messages, camera, `-TR` behavior
- [Wiimote-HIDAPI](https://github.com/jloehr/Wiimote-HIDAPI): `WriteFile` on `-TR` remotes (tested on Windows 7)
- [Wiimote Whiteboard](https://wiki.ubc.ca/MET:Wiimote_Whiteboard): fixed remote with an IR pen
