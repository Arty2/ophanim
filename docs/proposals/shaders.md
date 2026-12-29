# Three shaders, and perspective

Asked for on 2026-12-26. Built in 0.3.0, except that no speed was measured on a real graphics card. One setting for the whole drawing says how
things in the room look; the background stays black in all three.

| | What it is |
|---|---|
| **Line** | As now, and what a drawing begins with |
| **Cell** | Like a Japanese anime. Flat tones: lit, half lit and in shade, with hard shadows and dark lines. The tones are shades of each thing's ink |
| **Clay** | An architect's model, white or in the color of each thing: matte and rough as plaster put on by hand, with soft light, darker where things meet or are close (ambient occlusion), and fine lines on everything, that let through what they're on, so each is a darker shade of just what's there and never black. At first it was warm and uneven and moved like clay animation; changed on 2026-12-28 and 29 |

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
| Clay | 24, held in between | The roughness is on the things: it moves, turns and sways with them |

Only the things in the room step. The pointer, moving the view and the controls stay smooth, and Play works out where
things are as finely as now, so that nothing is harder to steer.

## Perspective

Built otherwise than first drafted. A switch in the settings and Shift+P, off at first, for all three shaders.

- **Things stay where they touch the floor**, at their real size; each is only seen from the eye. So it's a false perspective:
  what's farther stands no higher and is no smaller, and pointing, snapping and Play go on as if it were off.
- The eye is that of a standing person, or it's where the **Wii Remote** is, so that the room changes as one moves.
- Drawn lines, pictures, text and Monitors are on the wall, and stay as they are. From above there's none.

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
