# Changelog

What each release brings for the person using Ophanim: what's new, and the fixes that matter (crashes, lost work, things that didn't work at all). Every other fix is in the project's history on GitHub.

## v0.2.0 · unreleased

### New
- In progress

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
