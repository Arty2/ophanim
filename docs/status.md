# Status

## Now

M0a and M1 of the [plan](../PLAN.md): a mouse-only drawing app.

**Works:** left button draws, right erases, middle or both drag; pen, whose strokes become lines, circles, squares and so on when nearly those (can be switched off), line (key only), rectangle; a person (1.83 m, 2.26 m to the raised hand) and one writing at a desk (1.35 × 0.875 m), both standing on the floor; eraser (parts of strokes and lines, other shapes whole); select, move,
scale by a corner, duplicate, delete; colors, line width and line style (solid, dashed, dotted, dot dash), also for the selection; undo and redo; dot grid;
snapping to points, in line with other objects, and to the grid; zoom and pan; full screen; new, open, save, save as,
drop a file; a question before losing changes; a puck that's dragged anywhere and opens into a dial of tools and colors
(white, the last two other colors, a picker), at the pointer when the middle button is held still; held on an object, a menu (to front, forward, backward, to back, duplicate, delete); versions A, B, C…;
sizes beside lines and rectangles, typed over there, in the dial or while drawing; numbered squares. The bottom of the window is the floor.

**Not real yet:** sizes. Until the size calibration (M2), a pixel counts as 3 mm (`core/view.rs`).

## Verification

- Core: unit and property tests.
- The app was run on Linux with software drawing and a scripted mouse and keys, in a window and at 3782 × 1200: drawing, erasing,
  snapping, moving, undo, saving to and reopening a file, closing with unsaved changes, the puck, typed sizes, versions.
- CI (`.github/workflows/ci.yml`, from Seraphim): its scripts and lints pass on Linux. The workflow itself **hasn't run on GitHub
  yet**, so no build or release has been made with it.
- Windows: lints pass for the Windows target. **Not run on Windows yet.** The file dialogs haven't been tried anywhere:
  the Linux container has none.

## Remaining

- M0b, the Wii Remote test tool: needs the remote, the sensor bar and a Windows 11 PC with Bluetooth.
- Settings (tool, recent colors, width, puck's place) aren't remembered; that comes with the settings file in M2.
- Rotating comes with pictures in M4.

## Next action

M2: size calibration, scales and measurements. Or M0b, if there's hardware to try it on.
