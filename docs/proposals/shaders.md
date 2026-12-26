# Three shaders, and perspective

Asked for on 2026-12-26, for the next session. Nothing here is built yet. One setting for the whole drawing says how
things in the room look; the background stays black in all three. [Mockup](../../design/mockups/shaders.webp) of the
scene a new drawing begins with, in perspective.

| | What it is |
|---|---|
| **Line** | As now, and what a drawing begins with |
| **Cell** | Like a Japanese anime. Flat tones: lit, half lit and in shade, with hard shadows and dark lines. The tones are shades of each thing's ink |
| **Clay** | Everything in one matte, light material without lines: soft light, and darker where things meet or are close (ambient occlusion). It moves like clay animation |

- One light for all, from the top left and the viewer's side, on the wall and from above.
- Nothing falls on the background: no floor, no wall, no shadow there. Things do cast shadows on each other.
- What's drawn by hand, text, sizes and pictures stay as they are in all three.
- The choice is kept in the drawing. Exported SVGs stay lines; a PNG looks like the window.

- Line stays exactly as it is.
- What's only a single line, such as stems, a cat's tail or the wires of a bicycle, can't be lit. In Cell and Clay it's a
  thin tube, thinner than in the first mockup: about 8 mm.

## How it moves

| | Poses a second | |
|---|---|---|
| Line | As many as the display shows | As now |
| Cell | 12, held in between | Quick moves may use 24. Poses snap rather than glide |
| Clay | 12, held in between | Each pose a touch uneven, as if moved by hand, and the clay with it. *Reduce motion* leaves that out |

Only the things in the room step. The pointer, moving the view and the controls stay smooth, and Play works out where
things are as finely as now, so that nothing is harder to steer.

## Perspective

A switch in the settings, off at first, for all three shaders. [Stills](../../design/mockups/perspective.webp), off and
seen from 10, 5 and 2.5 m.

- **5 m** is the suggestion: things have depth, and nothing looks bent. At 2.5 m a ball at the side becomes an egg. The
  distance could also be the real one from where people stand to the wall.
- Eyes are 1.6 m above the floor, in the middle of what's drawn.
- **Real size holds in one plane only.** The stills take that of the people, 1.5 m from the wall: what's behind is drawn
  smaller, what's in front larger. Sizes beside things still tell the real ones. The settings say so in a sentence.
- Drawn lines, pictures and text are on the wall, and stay as they are.
- What's farther stands higher, as there's no floor to see. A ball before a pot is then below it, not on it.
- Pointing, dragging, snapping and the eraser must follow what's seen; that's most of the work. Play goes on as if it
  were off, and only the picture changes.
- From above it's left out at first: things on a floor projection should stay where they are.

## How

1. **Depth.** The furniture has solids already (`core/mesh.rs`). People, animals and trees are two flat drawings, so
   they need a body: their outline swollen like a balloon, limb by limb, which is what the mockup does for people and the
   cat. It has to follow their poses in Play. Stems, wires and bicycles become thin tubes.
2. **One pass** draws each thing's nearness and which way its surface faces, on the graphics card (`wgpu`, which the app
   uses already).
3. **Cell** needs only that, and short rays toward the light for its hard shadows.
4. **Clay** sends short rays through the same picture, a few at each pixel, and smooths the result. That's a fast stand-in
   for real ray tracing: it costs the same however many things there are, but knows nothing of what's hidden behind
   others.
5. The picture is only made again when something changed. While something moves, clay may use half the pixels.

Done when: the three look like the mockup on the wall and from above, and in clay, moving the view stays at the display's rate on a
laptop's built-in graphics at 3782 × 1200. Measure it before the looks are polished; without a graphics card that can,
only Line is offered.

## Order

1. Bodies for people, animals and trees, with a sheet of all models to look at.
2. The pass for nearness, then Cell. Then Clay, and its speed.
3. How it moves: 12 poses a second.
4. The setting, the menu and the Command Palette.
5. Perspective.

## Known from the mockup

- It isn't the app: a script made it from the app's own models, slowly. Its speed says nothing.
- Swollen bodies look right from where they're drawn. From the side they'd need the other drawing too.
- In Cell, leaves turned from the light go very dark; a lighter shade may suit a projector better.
- Cell takes the place of the shadows planned in [One room](model-space.md). Cross-hatched crowns for trees from there
  can follow in Line.
