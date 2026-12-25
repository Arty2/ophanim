# Status

## Now

M0a and M1 of the [plan](../PLAN.md): a mouse-only drawing app.

**Works:** left button draws, right erases, middle or both drag; pen, whose strokes become lines, circles, squares and so on when nearly those (can be switched off), line (key only), rectangle; a person (1.83 m, 2.26 m to the raised hand) and one writing at a desk (1.35 × 0.875 m), both standing on the floor; eraser (parts of strokes and lines, other shapes whole); select, move,
scale by a corner, duplicate, delete; colors, line width and line style (solid, dashed, dotted, dot dash), also for the selection; undo and redo; dot grid;
snapping to points, in line with other objects, and to the grid; zoom and pan; full screen; new, open, save, save as,
drop a file; the canvas kept over a restart (`core/session.rs`, `app/keeper.rs`); a puck that's dragged anywhere and opens into a dial of tools and colors
(white, the last two other colors, a picker), at the pointer when the middle button is held still; held on an object, a menu (to front, forward, backward, to back, duplicate, delete); versions A, B, C…;
sizes beside lines and rectangles, typed over there, in the dial or while drawing; numbered squares. The bottom of the window is the floor.
Pictures dropped or given on the command line (`app/pictures.rs`): read, checked and drawn by a helper process with limited memory and time (`app/helper.rs`); SVGs again at each size. Objects turn in
steps of 15° (wheel while held), flip, and scale by a step. No title bar (`app/chrome.rs`): logo, version, Debug and updates at the top left, the drawing's name in the middle, the window's
buttons at the top right, edges resize. Updater (`core/update/`, `app/updater.rs`), crash reports (`core/crash.rs`, `app/data.rs`) and Debug
(`app/debug.rs`), all from Seraphim.

**Not real yet:** sizes. Until the size calibration (M2), a pixel counts as 3 mm (`core/view.rs`).

## Verification

- Core: unit and property tests.
- The app was run on Linux with software drawing and a scripted mouse and keys, in a window and at 3782 × 1200: drawing, erasing,
  snapping, moving, undo, saving to and reopening a file, the puck, typed sizes, versions; turning, scaling, pictures of each kind and ones that are refused,
  restarting after closing and after being killed, Debug.
- CI: the checks have passed on GitHub, on Linux and Windows. **No build or release has been made yet.**
- Windows: lints pass for the Windows target. **Not run on Windows yet.** The file dialogs haven't been tried anywhere:
  the Linux container has none. Nor have dropping files, resizing by the edges, the lists of displays and devices,
  crash records, or a real update: those need Windows, and the last two releases.

## Remaining

- M0b, the Wii Remote test tool: needs the remote, the sensor bar and a Windows 11 PC with Bluetooth.
- The tool, recent colors, width and the puck's place aren't remembered yet.
- The remote's gestures (B with the arrows, turning by hand) are there as board functions and keys, waiting for the remote.
- Pictures: scaling by a known length, lock and fade (M4). Moving GIFs and video are a proposal.

## Next action

M2: size calibration, scales and measurements. Or M0b, if there's hardware to try it on.
