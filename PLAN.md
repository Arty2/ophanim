# Ophanim: MVP plan

Ophanim draws at real size on a projected wall or floor. You draw with a Wii Remote or the
mouse, calibrate once with a tape measure, and then a 2.4 m line is 2.4 m on the wall. It's
for prototyping and comparing real sizes: furniture, openings, signs, artwork, rooms.

Status: plan only, nothing is built. Figures marked † are from memory or community notes and
are checked in M0.

## 1. What the MVP does

| Area | In the MVP |
|---|---|
| Draw | Freehand pen, line, rectangle, ellipse. White on black by default; color picker, recent colors, line width in mm |
| Erase | Rubs out parts of pen strokes and lines; removes other objects whole |
| Edit | Select, move, scale, rotate, type an exact size, duplicate, delete, undo and redo |
| Pictures | PNG, JPEG, WebP, BMP and SVG: drop or choose, then scale by corner, by typed size, or by naming a known length in the picture |
| Real size | Calibrate with a tape measure; show at 1:1, 1:2, 1:5, 1:10, 1:20, 1:50 or a typed scale |
| Measure | Length, rectangle (width × height, area), free shape (perimeter, area); m, cm, mm, ft/in |
| Guides | Dot grid on/off, snapping on/off (grid, ends, middles, edges), each with a key |
| View | Vertical (wall) or Plan (floor); full screen; hide all controls |
| Tray | Reusable shapes and the user's own pictures; save a selection to the tray |
| Files | Save, open, autosave; export SVG (in mm) and PNG |
| Input | Mouse always; Wii Remote or Remote Plus held in the hand, or fixed and watching an IR pen |

**Not in the MVP:** correcting a skewed projection, gyro tracking (MotionPlus), several
remotes, joining projectors, layers, text, editing an imported SVG's paths, DXF/PDF,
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

For a 4 × 2.5 m wall and a bar in the middle, the hand-held remote must be about **7 m** away
to reach the sides. With the bar at the top edge, reaching the bottom takes about **12 m**. The
fixed remote also needs about 7 m, but the person drawing doesn't.

**Decision:** build both. They share one path (camera point → four-corner calibration → display
pixel), so the second mode adds little. Expect the pen to suit big walls and floors, and
the hand-held remote to suit smaller projections, or picking and moving things from afar.
M0 tests this before the rest of the remote work is built.

### Connecting on Windows

- Windows' own Bluetooth pairing is unreliable with these remotes†. Ophanim gets a Connect
  button that pairs from inside the app; M0 finds out if it works on Windows 11.
- Remote Plus models named `RVL-CNT-01-TR` can switch off when written to, depending on the
  call used and whether they were paired with 1 + 2 or the red Sync button. Use `WriteFile`, pair with Sync.
- **Fallback:** a Mayflash DolphinBar, a USB sensor bar that presents remotes as USB devices
  and needs no pairing†.

## 3. Two calibrations

They answer different questions and are stored separately, per display and resolution.

**Pointer: where on the display am I pointing?** Four targets appear, slightly in from the
corners; aim (or touch) and press at each. Samples are averaged and give a homography. A fifth target in the middle shows
the error in mm. Redone when the remote, projector or standing place changes.

**Size: how big is a pixel?** Ophanim projects a large rectangle. You measure its width, height and
both diagonals, and type them in.

- Width and height give pixels per mm across and down.
- Unequal diagonals or edges mean the projection is skewed. No single scale is then right
  everywhere, so Ophanim says how far off it is and asks you to straighten the projector.
- A check step projects a 1 m line to hold a tape against.

**Scale is a multiplier on top.** Objects are always stored in real mm; the view uses
`pixels per mm × scale`. At 1:1 a 900 mm door is 900 mm on the wall; at 1:10 it's 90 mm. Measurements
always read 900 mm. The current scale stays visible, with a clear "Not calibrated" until it is.

One pixel is about 2 mm on a 4 m wide Full HD projection, which limits how exact anything can look.

## 4. Vertical and Plan

One setting per drawing. It changes what's around the drawing, not the objects:

| | Vertical | Plan |
|---|---|---|
| Origin | A floor line you can place; heights read from it | A corner or any point |
| Turning | None | Turn the view in 90° steps, as people stand around it |
| Tray | People, doors, windows, chairs from the front | Doors with swing, tables, beds, cars from above |

## 5. Stack

From Seraphim, at the same versions, so fixes carry across:

| Purpose | Choice |
|---|---|
| Language | Rust 1.97, edition 2024, the same lints and `cargo deny` rules |
| UI | `eframe`/`egui` 0.37 on `wgpu` (DirectX 12 on Windows), Carbon icons |
| Windows | `windows` 0.62: HID and Bluetooth |
| Pictures | `image`, `resvg` |
| Files | `serde`, `toml` (settings), `serde_json` (drawings), `base64`, `directories`, `rfd` |
| Text | Fluent, English first |
| Errors, logs, tests | `thiserror`, `anyhow`, `tracing`, `proptest` |
| winit | Seraphim's patched copy: it fixes a crash when displays change, which projectors make likely |

Copied over and trimmed: theme, controls, icon build, translations, safe file writing. Code is copied, not
shared: a common crate can wait until both apps need the same change twice. Left out: tray icon, global shortcuts,
remote server, updater, sound, capture. Same licence, GPL-3.0-only.

**No HID crate.** Talking to the remote takes a few Windows calls, and Seraphim's rule keeps
all of those in one crate. `hidapi` stays the way out if M0 shows trouble.

**One difference:** the app also builds on Linux, mouse only. Windows 11 is the only supported system,
but this lets development sessions run the app and take screenshots.

### Crates

- `ophanim-core`: pure Rust, no `unsafe`. Drawing, undo, geometry, snapping, measuring, calibration, smoothing,
  Wii Remote messages, SVG export, files.
- `ophanim-win`: all Windows calls and `unsafe`. Finding, pairing, reading and writing the remote.
- `ophanim-app`: the UI. Never waits on the remote; a thread sends it events.

## 6. How it works

**Drawing.** A list of objects (stroke, line, rectangle, ellipse, picture, measurement), each with an id,
style and position, in `f64` mm. Every edit is a command that can be undone.

**Input.** Mouse and remote both become the same pointer events (position in display pixels, buttons, source).

```
remote report → dots → point → calibration → smoothing → pointer events → tools
mouse ───────────────────────────────────────────────────┘
```

- Smoothing is a One Euro filter: steady when slow, quick when fast. Strokes are simplified when finished.
- If the dots disappear mid-stroke, the stroke ends; it never jumps.
- The remote doesn't move the Windows pointer. Ophanim draws its own and passes presses to the toolbar, whose
  buttons are large enough to hit from afar.
- Raw remote messages can be recorded and replayed, so tests don't need the hardware.

**Starting button layout** (hand-held): B uses the tool, A selects and moves, hold ↓ to erase, ← → change tool, ↑ opens the tray,
− + change line width, 1 undo, 2 redo, Home shows or hides controls.

**Area.** A free shape closes when its ends meet. If its outline crosses itself, Ophanim says so rather
than show a wrong area.

**Pictures.** Originals are kept in the drawing; SVGs are redrawn sharp at their shown size. An SVG with real units comes in at
that size. Anything else asks for one known length.

**Export.** SVG is written in mm with pictures embedded. PNG is that same SVG drawn by `resvg`, so
the two always match; choose its resolution, and a black or clear background.

**Files.** A drawing is one JSON file with its pictures inside and a `schema_version`. Calibration belongs to
the display, so it lives in settings.

## 7. Milestones

Each ends in something to try. M0b can run beside M1 and M2, which need only a mouse.

| | Build | Done when |
|---|---|---|
| **M0a Skeleton** | Workspace, CI, lints, `AGENTS.md`, black window | Checks pass; the window opens on Windows and Linux |
| **M0b Remote test** | Small command-line tool: connect, show buttons and dots, record | Your remote connects twice in a row; steadiness and reach are measured in both modes; one is picked as default |
| **M1 Draw** | Pen, shapes, erase, select, color, undo, grid, snapping, full screen, save and open | A sketch survives closing and reopening |
| **M2 Real size** | Size calibration, scales, measurements and areas, Vertical and Plan | A 1 m line is within 5 mm of a tape on a squared-up projection |
| **M3 Remote** | Connect screen, pointer calibration, both modes, smoothing, buttons, large toolbar | A whole sketch is drawn, erased and undone without the mouse |
| **M4 Pictures and tray** | Import, scaling by known length, tray with starter shapes | A photo of a chair stands at its true height |
| **M5 Export and polish** | SVG, PNG, autosave, first-run guide, zip release | The SVG opens at the right size in Inkscape |

If time is short, M0a, M1 and M2 already make a useful mouse-only tool.

**Tests:** geometry, calibration, snapping, areas, undo and file round trips in the core; recorded messages
for the remote; screenshots for the UI. Tape-measure and pointing checks need a person, a projector and a remote.

## 8. After the MVP

1. Correct a skewed projection in software, from the four measured corners.
2. A clean canvas on the projector, with controls on the laptop.
3. MotionPlus gyro, to keep pointing when the sensor bar is out of view.
4. Two fixed remotes, so one still sees the pen when you block the other.
5. Text, layers, DXF.

## 9. Open questions

1. Mainly in the hand from a distance, or drawing at the wall with an IR pen?
2. Which remote (is `RVL-CNT-01-TR` on its label?), and is there a sensor bar or DolphinBar?
3. Typical projection size, and how far back can you stand?
4. Is Windows 11 only right, as with Seraphim?

## Sources

- [WiiBrew: Wii Remote](https://wiibrew.org/wiki/Wii_Remote): messages, camera, `-TR` behavior
- [Wiimote-HIDAPI](https://github.com/jloehr/Wiimote-HIDAPI): `WriteFile` on `-TR` remotes (tested on Windows 7)
- [Wiimote Whiteboard](https://wiki.ubc.ca/MET:Wiimote_Whiteboard): fixed remote with an IR pen
