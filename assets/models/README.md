# Models

Things in the room that are made in a 3D program. Each is one GLB file (glTF 2.0), built into Ophanim by
`crates/ophanim-core/src/made.rs`. The file is the source: open it in Blender, change it, and export it over itself.

- Metres, at real size, standing on the floor in the middle, with the front toward the viewer (+Z in glTF, -Y in Blender).
- As few sides as look right: some hundreds. Colors, pictures and lights are left out.
- Lines come from the outline and from edges sharper than about 30°. Loose edges are drawn as lines: a wire or a spoke.
- What moves is a node of its own, with its origin where it turns. The first animation moves it, from its start to its end, with
  linear keys. Ophanim says how far along it is.
- A node called `hoop` is a thin sheet, open at both ends, whose edges always have a line.

| File | Its animation |
|---|---|
| `fan.glb` | The blades go round once |

## People

Everyone who stands or moves. `core/people.rs` reads them and bends their skin by the bones; how the bones turn is in code
(`core/body.rs`, `core/rig.rs`). Only who sits in a drawing is still made in code (`core/figure.rs`).

| File | Who |
|---|---|
| `person-0.glb` | The drawn person |
| `person-1.glb` | A woman with long hair |
| `person-3.glb` | A heavy man |
| `person-4.glb` | A shorter, rounder woman with a bun |
| `child-0.glb` | A child |
| `child-1.glb` | With tails |
| `child-2.glb` | Rounder |
| `child-3.glb` | Thinner, with a bun |

- The number is the one drawings have for them (`core/build.rs`).
- They stand in an A pose, with the 17 bones of `core/bones.rs`, named as in VRM. Hair is a mesh of its own, on the head.
- They're modeled in quads, but GLB only holds triangles. To get every quad back in Blender: import, Edit Mode, select all, Face ›
  Tris to Quads, with Max Face Angle and Max Shape Angle at 180°.
- The palms are abstract, with a thumb and no fingers, so there are no bones for those.
- `person` has three shape keys, with both arms: `hanging`, `level` and `raised`, for the shoulders with the arms down, straight out and
  right up. `raised` also has the forearm and the larger hand of the arm that's raised in the drawing. They're how far a corner goes
  before the bones bend it, so that the skin doesn't fold.
- `person` has the same 810 corners in the same order in all of them, so that one can become another. Move corners rather than
  adding or removing any, or do it in all eight. Hair needn't match: it grows or goes.

When exporting from Blender: glTF Binary (.glb), +Y up, Loose Edges on, Shape Keys on without Use Sparse Accessor, no compression. `cargo test -p ophanim-core` says
whether the size, the bones and the movement are still what the rest of Ophanim counts on.
