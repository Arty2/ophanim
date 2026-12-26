# Monitors

Asked for on 2026-12-25: draw a rectangle, press a button beside it, and it becomes a monitor that shows
what [Seraphim](https://github.com/Arty2/seraphim) shows. It's a way to try where screens go in a room, and what's
on them, before any is hung.

## What was built

The owner's choice (2026-12-26): the frame **connects as a remote device**, as a phone or tablet does. Nothing had to change in
Seraphim, and it works from another PC.

- **Show Seraphim…** in the menu of a rectangle or screen asks for the address and the PIN under *Devices* in Seraphim.
- Each frame is a device of its own there. Seraphim chooses which of its screens the frame shows; *Reveal* there makes the frame show its
  screen's letter.
- Ophanim draws the show itself from what devices are told (`core/show.rs`), as Seraphim's page does: timers, messages, pictures,
  masks, patterns and black. A part of Seraphim's own test vectors checks it. So it's sharp at any size, can be turned, drawn over
  and squared up, and the figure walks in front of it.
- The drawing only keeps a number for the frame. What lets it in stays on the PC (`core/link.rs`, `win/link.rs`, `app/link.rs`).

## Left out

- **Videos** show as their still, and a **live desktop** as a picture of 320 pixels, twice a second. Devices get both as
  H.264, which Windows' Media Foundation could decode.
- **Exports** show the frame with its test pattern.

## Other ways weighed

| | For | Against |
|---|---|---|
| Shared pictures through memory | The very same picture, videos too | Needs a change in Seraphim; the same PC only |
| Seraphim's page in a web view (WebView2) | Nothing to draw | It floats above the canvas: nothing can be drawn over it, and it can't turn. Adds a browser and its memory |
| Capturing Seraphim's window | Nothing to build in Seraphim | Doesn't work: its output windows are left out of captures on purpose |
