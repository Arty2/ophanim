# Objects folder

Asked for on 2026-12-25, for a later version: the ready-made objects live in a folder beside the app, as patterns and
sounds do in Seraphim, so that anyone can add their own.

## What it is

```
ophanim.exe
assets\objects\
    door.svg
    sofa.svg
    My things\
        shelf.svg
```

- Each file is an object, and its name is what it's called: `shelf.svg` is found by typing `shelf` in the
  [palette](words.md), and stands in the tray of the plan. A folder in it is a group.
- **SVG** with a size in mm, cm or inches comes in at that size. A **PNG** or another picture, or an SVG without a real size,
  takes its height from its name: `poster 700mm.png`.
- **`.ophanim`** files work too: draw something, choose *Save as object* in its menu, and it's in the folder.
- Changes show without a restart. *Open the folder* is in the tray.
- Other words for an object, whether it stands on the floor, and what it does while it [plays](play.md) can go in a small text file
  beside it (`shelf.toml`). It's never needed.

## What to keep in mind

- **Updates** replace only the files that came with Ophanim. The user's own are never touched, as the updater already works that
  way. A shipped object that was changed goes to `update\previous`, so a changed copy should get its own name.
- A drawing keeps a copy of each object it shows, so it still opens on another PC, or once the file is gone.
- The files are read like dropped pictures: by the helper process, with the same limits. One that can't be read is
  left out and named in Debug.
- The standing person and the desk move there as well, if their lines can still be drawn in the chosen color and width:
  black lines in an SVG would take the pen's color.

## Open

1. If Ophanim's folder can't be written to, should objects also be read from `Documents\Ophanim`?
2. Should an object's lines take the pen's color and width, or keep their own?
