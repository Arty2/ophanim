# Monitors

Asked for on 2026-12-25: draw a rectangle, press a button beside it, and it becomes a monitor that shows
what [Seraphim](https://github.com/Arty2/seraphim) shows. It's a way to try where screens go in a room, and what's
on them, before any is hung.

**It's possible, and doesn't need a web view.** Seraphim already has *virtual screens*: screens with no monitor
behind them. It draws a virtual screen's picture itself, at any size, without a window.

## How it could work

- **In Ophanim.** A selected rectangle has a small button at its corner, *Make a monitor*. The object keeps its real size and
  gets a frame, a size in inches, and a shape (16:9, 16:10, 21:9, upright). It's also useful alone, with a test pattern.
- **On the same PC.** The monitor asks Seraphim for a virtual screen, and Seraphim hands over its picture through shared
  memory, announced on a named pipe that only the same user can open. A thread in Ophanim copies each new picture to the canvas,
  where it can be scaled, turned and drawn over like any other.
- **Choosing.** The button lists Seraphim's virtual screens, and *New screen*, which makes one with the
  rectangle's proportions.

## Ways weighed

| | For | Against |
|---|---|---|
| Shared pictures (above) | Sharp, quick, no network; part of the canvas | Needs a change in Seraphim |
| Seraphim's page in a web view (WebView2) | Nothing to change in Seraphim; also from another PC | A web view floats above the canvas: nothing can be drawn over it, and it can't turn. Adds a browser and its memory, a certificate warning and a PIN |
| Speaking to Seraphim's remote directly | From another PC, part of the canvas | Ophanim would have to draw Seraphim's timers, masks and patterns itself, and keep up with each change |
| Capturing Seraphim's window | Nothing to build in Seraphim | Doesn't work: its output windows are left out of captures on purpose |

**Recommended:** shared pictures. Another PC can come later, by the remote's live video.

## Steps

1. The monitor object: button, frame, inches, test pattern. Ophanim only.
2. Seraphim shares a virtual screen's picture. This needs a proposal there too: today a virtual screen's timers are
   drawn by the browser that shows it, and videos play there as well.
3. Ophanim shows it, and says so when Seraphim isn't running.

## Open

1. Is Seraphim on the same PC as Ophanim, or on another?
2. Are timers and stills enough at first, or is video needed?
