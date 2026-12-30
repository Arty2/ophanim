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

## The Monitors panel (0.4.8)

Asked for on 2026-12-29, after a [sketch](../../design/mockups/monitors.html): every monitor in the scene in one list at the right.

- **A nickname** for each, kept in the drawing. It's what Seraphim lists the monitor as. Ophanim may change it (`POST /name`,
  Seraphim 0.6.7) until someone names the device in Seraphim: that name wins, comes back at once, and is greyed out here.
  An older Seraphim never lets it change.
- **Proportions**: landscape or portrait for the ready-made monitors, more for a screen, which keeps its diagonal.
- **Connect and Disconnect** for each. Every monitor is a device of its own, also a copy of a joined one. A disconnected
  one is kept in `seraphim.json` and stays in Seraphim's list, so it connects again without the PIN; the 8 that were disconnected
  last are kept. If Seraphim forgot it meanwhile, the box opens with the address and no PIN; if nothing answers, with
  neither. A name given in Seraphim stays locked
  while it's disconnected; another one can be changed, and is sent once it's connected again.
- **Connect** and Disconnect have the icons of the Context Ring, and no lines part the rows.
- **Disconnect all**, or Reconnect all once any is disconnected. Those that never joined stay as they are.
- **How it stands**: Ophanim says whether a monitor is upright (`POST /stand`), and Seraphim turns the virtual screen that only
  this one shows. A screen that's turned on its side counts, and keeps its picture upright. Turned in Seraphim, it stays that way
  until the monitor is turned again. Seen from the side a picture is still narrower, as a real one.
- **Numbers**, i, ii, iii, in the order the monitors were made.
- **Identify** shows the number on each monitor, and the nickname beside it, upright from any side, until it's pressed again or the panel closes.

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
