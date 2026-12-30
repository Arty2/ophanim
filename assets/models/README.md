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

When exporting from Blender: glTF Binary (.glb), +Y up, Loose Edges on, no compression. `cargo test -p ophanim-core made` says
whether the size and the movement are still what the rest of Ophanim counts on.
