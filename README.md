# ◎ OPHANIM

Draw at real size on a projected wall or floor, to prototype and compare real sizes. For Windows 11.

**Early days:** drawing with the mouse works. Real-size calibration, the Wii Remote, pictures and
export come next; see the [plan](PLAN.md) and [what works now](docs/status.md).

## Use

| | |
|---|---|
| Tools | Select **V**, pen **P**, line **L**, rectangle **R**, person **F**, person at a desk **T**, eraser **E** |
| Puck | Hold the middle button still, or press **Home**, to open it at the pointer; or click it. Drag it anywhere. Colors are inside, tools around them, and the middle has the size and line width: click to type |
| Shapes | While on, a pen stroke that's nearly a line, circle, ellipse, square, rectangle or triangle becomes one; undo once to get your stroke back. Switch in the dial or with **X** |
| Sizes | Millimetres: type `2400` while drawing a line, `2400 @ 45` with an angle, `900x2100` for a rectangle; or click a size with the Select tool. `2.4m` works too. Show or hide **M** |
| Versions | **C** adds a copy (A, B, C…), **A** **D** or **←** **→** switch between them; one left empty goes away |
| Line width | **W** thicker, **S** thinner, or **↑** **↓**; or the wheel while the puck is open |
| Line style | **B**, or the dial: solid, dashed, dotted, dot dash, for new lines and the selection |
| Mouse | Left draws, right erases, middle (or left and right together) drags an object, or the view where there's none |
| Keep it regular | Hold **Shift**: 15° steps, squares, proportions |
| Move around | Wheel to zoom, **Space** and drag to pan, **Ctrl+0** to reset |
| Select | Click, drag around, **Ctrl** to add; drag a corner to scale |
| Edit | **-** undo, **+** redo, or **Ctrl+Z** **Ctrl+Y**, **Ctrl+D** duplicate, **Ctrl+A** all, **Del** delete |
| Show | Grid **G**, numbered squares **Q**, snapping **N**, full screen **F11**, hide the puck and labels **H** |
| Files | **Ctrl+N** new, **Ctrl+O** open, **Ctrl+S** save, **Ctrl+Shift+S** save as; or drop a drawing on the window |

## Build

Install [Rust](https://rustup.rs), then run `cargo run --release`.

## License

[GPL-3.0-only](LICENSE). Icons are IBM Carbon (Apache-2.0).
