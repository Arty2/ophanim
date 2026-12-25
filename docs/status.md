# Status

## Now

M0a and M1 of the [plan](../PLAN.md): a mouse-only drawing app.

**Works:** left button draws, right erases, middle or both drag; pen, line, rectangle; a person (1.83 m, 2.26 m to the raised hand) and one writing at a desk (1.35 × 0.875 m), both standing on the floor; eraser (parts of strokes and lines, other shapes whole); select, move,
scale by a corner, duplicate, delete; three colors, a picker and line width, also for the selection; undo and redo; dot grid;
snapping to points, in line with other objects, and to the grid; zoom and pan; full screen; new, open, save, save as,
drop a file; a question before losing changes; a toolbar that can be dragged anywhere. The bottom of the window is the floor.

**Not real yet:** sizes. Until the size calibration (M2), a pixel counts as 3 mm (`core/view.rs`).

## Verification

- Core: unit and property tests.
- The app was run on Linux with software drawing and a scripted mouse and keys, in a window and at 3782 × 1200: drawing, erasing,
  snapping, moving, undo, saving to and reopening a file, closing with unsaved changes, the toolbar and picker.
- Windows: lints pass for the Windows target. **Not run on Windows yet.** The file dialogs haven't been tried anywhere:
  the Linux container has none.

## Remaining

- M0b, the Wii Remote test tool: needs the remote, the sensor bar and a Windows 11 PC with Bluetooth.
- Settings (color, width, toolbar's place) aren't remembered; that comes with the settings file in M2.
- Rotating comes with pictures in M4.

## Next action

The owner picks what replaces the toolbar, from [`pointer-controls.html`](../design/mockups/pointer-controls.html). Then:

M2: size calibration, scales and measurements. Or M0b, if there's hardware to try it on.
