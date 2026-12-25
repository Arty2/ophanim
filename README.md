# Ophanim

Draw at real size on a projected wall or floor, to prototype and compare real sizes. For Windows 11.

**Early days:** drawing with the mouse works. Real-size calibration, the Wii Remote, pictures and
export come next; see the [plan](PLAN.md) and [what works now](docs/status.md).

## Use

| | |
|---|---|
| Tools | Select **V**, pen **P**, line **L**, rectangle **R**, person **F**, person at a desk **D**, eraser **E** |
| Mouse | Left draws, right erases, middle (or left and right together) drags an object, or the view where there's none |
| Keep it regular | Hold **Shift**: 15° steps, squares, proportions |
| Move around | Wheel to zoom, **Space** and drag to pan, **Ctrl+0** to reset |
| Select | Click, drag around, **Ctrl** to add; drag a corner to scale |
| Edit | **Ctrl+Z** undo, **Ctrl+Y** redo, **Ctrl+D** duplicate, **Ctrl+A** all, **Del** delete |
| Show | Grid **G**, snapping **S**, full screen **F11**, hide controls **H** |
| Files | **Ctrl+N** new, **Ctrl+O** open, **Ctrl+S** save, **Ctrl+Shift+S** save as; or drop a drawing on the window |

## Build

Install [Rust](https://rustup.rs), then run `cargo run --release`.

## License

[GPL-3.0-only](LICENSE). Icons are IBM Carbon (Apache-2.0).
