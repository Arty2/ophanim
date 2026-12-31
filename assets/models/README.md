# Models

Things in the room that are made in a 3D program. Each is one GLB file (glTF 2.0), built into Ophanim by
`crates/ophanim-core/src/made.rs`. The file is the source: open it in Blender, change it, and export it over itself.

- Metres, at real size, standing on the floor, with the front toward the viewer (+Z in glTF, -Y in Blender). Keep where each begins at
  the left: code counts from there where a seat, a step or a screen is.
- As few sides as look right: some hundreds. Colors, pictures and lights are left out.
- Lines come from the outline and from sharp edges, as they're shaded: in Blender, Shade Smooth and Mark Sharp say which. What's shaded
  flat has a line at every edge between sides that aren't level with each other. A file without normals has them where it's sharper than
  about 30°. Loose edges are drawn as lines: a wire or a spoke.
- Two solids that touch at a corner are in two nodes (`seat-1`, `seat-2`), or they'd be taken for one that's open.
- What moves is a node of its own, with its origin where it turns. The first animation moves it, from its start to its end, with
  linear keys. Ophanim says how far along it is.
- A node called `hoop` is a thin sheet, open at both ends, whose edges always have a line. One whose name begins with `glass` is seen
  through, and has no lines.

| File | Its animation, and nodes that code knows by name |
|---|---|
| `fan.glb` | The blades go round once |
| `car.glb` | The four wheels go round once, ahead. Each is a node of its own, with its origin at its axle |
| `stand.glb` | The plate goes up |
| `monitor.glb` | The screen goes up, from its lowest to where the largest one is highest in portrait. `trolley`, `columns` and `mount` are always there, and one of `screen-85` and `screen-75`, which turns to portrait about its origin |
| `wall-monitor.glb` | None. `screen` turns to portrait about its origin |
| `wall-0.glb`, `wall-1.glb`, `wall-2.glb` | None. The movable wall with none, one or both of its ends open |
| `bicycle.glb` | None. `wheel-rear`, `wheel-front`, `cranks`, `pedal-left` and `pedal-right` turn about their own Z, which is the axle, and `steering`, with the fork, the bar and the front wheel on it, about its own Y (in Blender Y and Z). `core/play/riding.rs` counts on how large the wheels and the chain's two rings are |

All others stand still: `ball`, `balloon`, `bed`, `chair`, `coffee-table`, `door`, `easel`, `inox-chair`, `lounge`,
`movable-board`, `riser`, `rocket`, `shelf`, `sofa`, `stacking-chair`, `steps`, `stool` and `table`.

How high the car's axles are is in code too (`CAR_AXLE`), as its wheels turn by how far it goes: change both.

Still made in code (`core/furniture.rs`): plants and trees, which are grown from a number, so no two are the same; dogs; and blocks and
cylinders, which are as large as they're drawn. How large the screens are is in code too, as Seraphim's picture goes there: change both.

## Cat

`cat.glb` is every cat drawn, as one skin on bones. `core/cat.rs` reads it and bends its skin by the bones; how the bones turn
is in code (`core/beast.rs`).

- It stands over the middle of its body, 46 cm high to the tip of its tail, looking ahead. All bones are unturned at rest.
- `hips`, `spine`, `chest`, `neck` and `head`, with `leftEar` and `rightEar`. Each front leg is `leftUpperArm`, `leftLowerArm`,
  `leftHand` and `leftFingers`, each hind leg `leftUpperLeg`, `leftLowerLeg`, `leftFoot` and `leftToes`, and the same on the
  right. The tail is `tail1` to `tail9`, from the hips.
- The head looks ahead. As a cat is drawn, before it goes about, and as it comes near, it's turned to who looks.
- Keep the names of the bones: each is bent, and hides what's behind it, by its name.
- It's in triangles, not quads.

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
whether the size, the bones, the screens and the movement are still what the rest of Ophanim counts on.
