# The README's pictures

`capture.sh` retakes them from the current code on Linux, with the app's debug build on a virtual
screen:

```
bash docs/screenshots/capture.sh                        # all of them, in place
bash docs/screenshots/capture.sh /some/folder dial      # one of them, elsewhere
```

It needs, beyond Rust:

```
apt-get install xvfb xdotool imagemagick mesa-vulkan-drivers libxkbcommon-x11-0
pip install pillow
```

## What to keep the same

- Pictures side by side in the README have the same size in pixels **and** are taken at the same
  scale: retake a whole row, not one of it.
- `style-line`, `style-cell`, `style-clay` (720 × 862): one run and one crop, so that only the
  style differs. The map is hidden.
- `dial`, `context-ring`, `minimap` (680 × 680): their icons are about equally large. The first
  two have the dial at 150 % on a screen at scale 1; the minimap's buttons don't follow that
  setting, so it's taken at scale 2 with the map at 125 %.
- `window` (1920 × 1080): the first drawing with the usual settings.
- No pointer in any: with the pen it's a small ring of the line's width and color. A virtual
  screen starts with the mouse in its middle, so move it first.

## When the app changes

The script presses at fixed places. After a change to where the dial's or the menu's icons are,
open each picture and compare it with the README's alt text; a press that missed shows there.
Places are pixels of the screen: `xdotool mousemove` and `import -window root` find new ones.
`dictionary.png` isn't in the README and isn't retaken.
